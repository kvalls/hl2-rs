//! Mounted guns: `CFuncTank` and `CFuncTankGun` (Source SDK `server/hl2/func_tank.cpp`). A brush,
//! or the gun of the model it hangs on (the Combine's emplacement guns), turns toward its target,
//! the player's crosshair or its gunner's enemy, and fires. The numbers and rules are the SDK's;
//! retail is not compared yet.

use crate::entities::{named, number, Scene};
use crate::npc_weapons::NpcShot;
use crate::physics::Physics;
use glam::{Mat4, Vec3};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

mod aim;
mod fire;
pub use aim::{turn, Axis, Mount};
#[cfg(test)]
mod tests;

/// The spawnflags (SF_TANK_*).
const ACTIVE: u32 = 0x1;
const LINE_OF_SIGHT: u32 = 0x10;
const CAN_CONTROL: u32 = 0x20;
const AIM_AT_POSITION: u32 = 0x80;
const NOT_SOLID: u32 = 0x8000;

/// The classes this module drives.
pub const CLASSES: &[&str] = &["func_tank", "func_tankairboatgun"];

/// The `bullet` key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bullet {
    None,
    Small,
    Medium,
    Large,
}

/// The `effecthandling` key: whose flash, tracer and sound the gun has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effects {
    Own,
    Ar2,
    CombineCannon,
}

/// Who is at the gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gunner {
    Player,
    Npc(usize),
}

/// What an active gun aims at by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player,
    Entity(usize),
}

/// Bullets of a mounted gun, for the path every NPC's bullets take.
#[derive(Clone, Debug)]
pub struct TankShot {
    pub tank: usize,
    pub shot: NpcShot,
    /// `bullet_damage_vs_player`.
    pub player_damage: f32,
}

/// Where the player is and looks, and whether he holds the attack key.
#[derive(Clone, Copy, Debug, Default)]
pub struct Operator {
    pub feet: Vec3,
    pub eye: Vec3,
    pub direction: Vec3,
    pub crouched: bool,
    pub dead: bool,
    pub attack: bool,
}

impl Operator {
    fn center(&self) -> Vec3 {
        self.feet + Vec3::Z * if self.crouched { 18. } else { 36. }
    }
}

/// The pose parameters of the model a gun belongs to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GunPose {
    pub yaw: (String, f32),
    pub pitch: (String, f32),
}

impl GunPose {
    /// Writes its angles over the model's normalized pose parameters.
    pub fn apply(&self, rig: &modkit_core::animation::Rig, params: &mut [f32]) {
        for (name, value) in [&self.yaw, &self.pitch] {
            if let Some(i) = rig.pose_parameter(name) {
                params[i] = rig.pose_parameters[i].normalize(*value);
            }
        }
    }
}

/// One mounted gun.
#[derive(Clone, Debug)]
pub struct FuncTank {
    pub mount: Mount,
    pub flags: u32,
    /// The yaw of its center in the world.
    pub center_yaw: f32,
    /// What it hangs on, and the attachments its base and its barrel take there.
    parent: Option<usize>,
    base_attachment: Option<String>,
    barrel_attachment: Option<String>,
    /// The pose parameters that turn the model's own gun (yaw, pitch).
    pose: Option<(String, String)>,
    /// The frame it hangs in, as of its last think.
    frame: Mat4,
    mounted: bool,
    pub fire_rate: f32,
    spread: f32,
    bullet: Bullet,
    pub damage: f32,
    pub damage_player: f32,
    effects: Effects,
    persistence: f32,
    persistence2: f32,
    burst_until: f32,
    pub range: (f32, f32),
    ammo: i32,
    target_name: String,
    pub target: Option<Target>,
    target_position: Vec3,
    sight: Vec3,
    pub gunner: Option<Gunner>,
    next_think: f64,
    pub next_attack: f64,
    /// When it last fired by itself; None after it lost its target.
    fired: Option<f64>,
    seen: f64,
    ready: bool,
    burst: u32,
    burst_time: f32,
    /// The barrel's frame when a flash is due.
    pub flash: Option<Mat4>,
    seed: u64,
}

impl FuncTank {
    pub fn for_entity(id: usize, e: &Entity) -> Option<Self> {
        CLASSES.contains(&e.class()).then_some(())?;
        let key = |name: &str| number(e, name, 0.);
        let text = |name: &str| {
            let value = e.get(name).map(str::trim).filter(|v| !v.is_empty());
            value.map(str::to_owned)
        };
        let axis = |name: &str| Axis {
            rate: key(&format!("{name}rate")),
            range: key(&format!("{name}range")),
            tolerance: key(&format!("{name}tolerance")),
            ..Axis::default()
        };
        Some(Self {
            mount: Mount {
                origin: Vec3::ZERO,
                pitch: axis("pitch"),
                yaw: axis("yaw"),
                barrel: Vec3::new(key("barrel"), key("barrely"), key("barrelz")),
            },
            // The position to aim at only comes with its input.
            flags: key("spawnflags") as u32 & !AIM_AT_POSITION,
            center_yaw: 0.,
            parent: None,
            base_attachment: text("gun_base_attach"),
            barrel_attachment: text("gun_barrel_attach"),
            pose: text("gun_yaw_pose_param").zip(text("gun_pitch_pose_param")),
            frame: Mat4::IDENTITY,
            mounted: false,
            fire_rate: key("firerate"),
            spread: fire::spread(key("firespread")),
            bullet: Bullet::from_key(key("bullet")),
            damage: key("bullet_damage"),
            damage_player: key("bullet_damage_vs_player"),
            effects: match key("effecthandling") as i32 {
                1 => Effects::Ar2,
                2 => Effects::CombineCannon,
                _ => Effects::Own,
            },
            persistence: key("persistence"),
            persistence2: key("persistence2"),
            burst_until: 0.,
            range: (key("minRange"), key("maxRange")),
            ammo: number(e, "ammo_count", -1.) as i32,
            target_name: String::new(),
            target: None,
            target_position: Vec3::ZERO,
            sight: Vec3::ZERO,
            gunner: None,
            next_think: 1.,
            next_attack: 0.,
            fired: None,
            seen: 0.,
            ready: false,
            burst: 0,
            burst_time: 0.,
            flash: None,
            seed: (id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
        })
    }

    pub fn active(&self) -> bool {
        self.flags & ACTIVE != 0
    }

    pub fn controllable(&self) -> bool {
        self.flags & CAN_CONTROL != 0
    }

    /// InRange2: at least the shortest range and, when there is one, at most the longest.
    pub fn in_range(&self, distance: f32) -> bool {
        let (near, far) = self.range;
        distance >= near && (far <= 0. || distance <= far)
    }

    /// CFuncTank::Spawn: the gun takes the base attachment of the model it hangs on, its barrel
    /// is measured with the model's gun straight, and its center is where it then points.
    fn mount(&mut self, world: &World, scene: &mut Scene, id: usize) {
        let e = &world.entities[id];
        let spec = e.get("parentname").unwrap_or("");
        let name = spec.split(',').next().unwrap_or("").trim();
        self.parent = named(world, name).filter(|parent| *parent != id);
        let state = &scene.states[id];
        let own = Mat4::from_rotation_translation(state.rotation, state.origin);
        let mut local = own;
        self.frame = Mat4::IDENTITY;
        if let Some(parent) = self.parent {
            if let Some((yaw, pitch)) = &self.pose {
                let straight = GunPose {
                    yaw: (yaw.clone(), 0.),
                    pitch: (pitch.clone(), 0.),
                };
                scene.parts.guns.insert(parent, straight);
            }
            let names = [&self.base_attachment, &self.barrel_attachment];
            let names = names.map(|name| name.as_deref().unwrap_or(""));
            let frames = scene.attachment_frames(world, parent, &names);
            self.pose = self.pose.take().filter(|_| frames[0].is_some());
            let over = &scene.states[parent];
            self.frame = frames[0]
                .unwrap_or_else(|| Mat4::from_rotation_translation(over.rotation, over.origin));
            local = match frames[0] {
                Some(_) => Mat4::IDENTITY,
                None => self.frame.inverse() * own,
            };
            match frames[1] {
                Some(muzzle) => {
                    let gun = self.frame * local;
                    let tip = muzzle.w_axis.truncate();
                    self.mount.barrel = gun.inverse().transform_point3(tip);
                }
                None => self.barrel_attachment = None,
            }
        }
        let forward = local.transform_vector3(Vec3::X).normalize_or(Vec3::X);
        self.mount.origin = local.w_axis.truncate();
        self.mount.yaw.angle = forward.y.atan2(forward.x).to_degrees();
        self.mount.pitch.angle = -forward.z.clamp(-1., 1.).asin().to_degrees();
        if self.pose.is_some() {
            self.mount.yaw.angle = number(e, "gun_yaw_pose_center", 0.);
            self.mount.pitch.angle = number(e, "gun_pitch_pose_center", 0.);
        }
        self.mount.yaw.center = self.mount.yaw.angle;
        self.mount.pitch.center = self.mount.pitch.angle;
        self.place(scene, id);
        let ahead = scene.states[id].rotation * Vec3::X;
        self.center_yaw = ahead.y.atan2(ahead.x).to_degrees();
        // EF_NODRAW and SOLID_NONE: the model has the gun.
        if self.pose.is_some() || self.flags & NOT_SOLID != 0 {
            scene.states[id].visible = false;
        }
        self.sight = self.barrel(world, scene, id).w_axis.truncate();
        self.mounted = true;
        if self.active() {
            scene.fire(id, "OnReadyToFire", id);
        }
    }

    /// UpdateMatrix: the frame of what it hangs on, now.
    fn refresh_frame(&mut self, world: &World, scene: &Scene) {
        let Some(parent) = self.parent else {
            return;
        };
        let base = self.base_attachment.as_deref().filter(|_| self.pose.is_some());
        let state = &scene.states[parent];
        let own = || Mat4::from_rotation_translation(state.rotation, state.origin);
        self.frame = base
            .and_then(|name| scene.attachment_frames(world, parent, &[name])[0])
            .unwrap_or_else(own);
    }

    /// The gun's pose in the world, and the model's pose parameters.
    fn place(&self, scene: &mut Scene, id: usize) {
        let turned = fire::frame_rotation(&self.frame) * self.mount.rotation();
        let state = &mut scene.states[id];
        state.origin = self.frame.transform_point3(self.mount.origin);
        state.rotation = turned.normalize();
        if let Some((parent, (yaw, pitch))) = self.parent.zip(self.pose.as_ref()) {
            let pose = GunPose {
                yaw: (yaw.clone(), self.mount.yaw.angle),
                pitch: (pitch.clone(), self.mount.pitch.angle),
            };
            scene.parts.guns.insert(parent, pose);
        }
    }

    /// Angles that aim the barrel at a point in the world.
    pub fn angles_to(&self, point: Vec3) -> (f32, f32) {
        self.mount.aim_at(self.frame.inverse().transform_point3(point))
    }

    /// LostTarget: once after it fired.
    fn lose_target(&mut self, scene: &mut Scene, id: usize) {
        if self.fired.take().is_some() {
            scene.fire(id, "OnLoseTarget", id);
        }
    }

    /// TankActivate.
    pub fn activate(&mut self, now: f64) {
        self.flags |= ACTIVE;
        self.next_think = now + 0.1;
        self.fired = Some(now);
    }

    /// TankDeactivate.
    pub fn deactivate(&mut self) {
        self.flags &= !ACTIVE;
        self.fired = None;
        self.mount.stop();
    }
}

/// The map's mounted guns.
#[derive(Clone, Debug, Default)]
pub struct Tanks {
    pub all: BTreeMap<usize, FuncTank>,
    /// This tick's bullets.
    pub shots: Vec<TankShot>,
}

impl Tanks {
    pub fn new(world: &World) -> Self {
        let entities = world.entities.iter().enumerate();
        Self {
            all: entities
                .filter_map(|(id, e)| Some((id, FuncTank::for_entity(id, e)?)))
                .collect(),
            shots: Vec::new(),
        }
    }
}

/// What the guns see this tick.
struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: Operator,
    now: f64,
}

/// Every gun turns, thinks when it is due, and is placed.
pub fn tick(world: &World, scene: &mut Scene, physics: &Physics, player: Operator, dt: f32) {
    if scene.tanks.all.is_empty() {
        return;
    }
    let mut tanks = std::mem::take(&mut scene.tanks);
    let stage = Stage {
        world,
        physics,
        player,
        now: scene.time,
    };
    for (&id, tank) in &mut tanks.all {
        if scene.states[id].killed {
            continue;
        }
        if !tank.mounted {
            tank.mount(world, scene, id);
        }
        if tank.mount.pitch.speed != 0. || tank.mount.yaw.speed != 0. {
            tank.mount.advance(dt);
            tank.place(scene, id);
        }
        if stage.now >= tank.next_think {
            tank.think(id, &stage, scene, &mut tanks.shots);
        }
    }
    scene.tanks = tanks;
}

impl FuncTank {
    /// CFuncTank::Think and TrackTarget.
    fn think(&mut self, id: usize, stage: &Stage, scene: &mut Scene, shots: &mut Vec<TankShot>) {
        let now = stage.now;
        self.refresh_frame(stage.world, scene);
        self.mount.stop();
        if !self.ready && self.next_attack <= now {
            scene.fire(id, "OnReadyToFire", id);
            self.ready = true;
        }
        if !self.active() {
            self.next_think = now + 2.;
            return;
        }
        self.next_think = now + 0.1;
        self.track(id, stage, scene, shots);
        self.place(scene, id);
    }

    /// The target's eyes, its middle, and whether it lives.
    fn target_place(target: Target, stage: &Stage, scene: &Scene) -> Option<(Vec3, Vec3, bool)> {
        match target {
            Target::Player => {
                let player = &stage.player;
                Some((player.eye, player.center(), !player.dead))
            }
            Target::Entity(other) => {
                let state = scene.states.get(other).filter(|s| !s.killed)?;
                let class = stage.world.entities[other].class();
                let middle = if class.starts_with("npc_") {
                    state.origin + Vec3::Z * crate::ai_hull::center_height(class)
                } else {
                    state.origin
                };
                Some((middle, middle, !state.dead()))
            }
        }
    }

    /// FindTarget: the nearest entity of the name; `!player` is the player.
    fn find_target(&self, stage: &Stage, scene: &Scene, id: usize) -> Option<Target> {
        let name = self.target_name.as_str();
        if name.eq_ignore_ascii_case("!player") || name.eq_ignore_ascii_case("player") {
            return Some(Target::Player);
        }
        let from = scene.states[id].origin;
        let entities = stage.world.entities.iter().enumerate();
        entities
            .filter(|(other, e)| {
                let named = e.get("targetname");
                !name.is_empty()
                    && !scene.states[*other].killed
                    && named.is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .map(|(other, _)| other)
            .min_by(|a, b| {
                let far = |n: usize| scene.states[n].origin.distance_squared(from);
                far(*a).total_cmp(&far(*b))
            })
            .map(Target::Entity)
    }

    /// AimFuncTankAtTarget: an active gun without a gunner turns to its target while that is in
    /// range and, with the flag, in sight, and fires within its tolerance.
    fn track(&mut self, id: usize, stage: &Stage, scene: &mut Scene, shots: &mut Vec<TankShot>) {
        let now = stage.now;
        let barrel = self.barrel(stage.world, scene, id);
        let from = barrel.w_axis.truncate();
        let at_position = self.flags & AIM_AT_POSITION != 0;
        let target = self.target.and_then(|t| Some((t, Self::target_place(t, stage, scene)?)));
        let eyes = match (at_position, target) {
            (true, _) => self.target_position,
            (false, Some((_, (eyes, ..)))) => eyes,
            (false, None) => {
                self.target = self.find_target(stage, scene, id);
                self.lose_target(scene, id);
                return;
            }
        };
        if !self.in_range(eyes.distance(from)) {
            if self.target.take().is_some() {
                self.lose_target(scene, id);
            }
            return;
        }
        let needs_sight = self.flags & LINE_OF_SIGHT != 0;
        let sees = |to: Vec3| Self::clear((id, self.parent), stage, target.map(|t| t.0), from, to);
        let mut in_sight = at_position;
        if at_position {
            self.sight = self.target_position;
        } else if let Some((_, (_, middle, true))) = target.filter(|_| !needs_sight || sees(eyes)) {
            in_sight = true;
            self.sight = middle;
        }
        let angles = self.angles_to(self.sight);
        let (pitch, yaw, limited) = self.mount.head_for(angles);
        if in_sight && !limited {
            // One that was hidden for a while gets half a second.
            if now - self.seen >= 1. && now > self.next_attack {
                self.next_attack = now + 0.5;
            }
            self.seen = now;
            self.burst_until = 0.;
        }
        let on_target =
            pitch.abs() <= self.mount.pitch.tolerance && yaw.abs() <= self.mount.yaw.tolerance;
        let middle = target.map(|(_, (_, middle, _))| middle);
        let fires = self.may_fire(now)
            && (on_target || needs_sight)
            && (!needs_sight
                || middle.is_none_or(|to| {
                    Self::clear((id, self.parent), stage, target.map(|t| t.0), from, to)
                }));
        if !fires {
            self.lose_target(scene, id);
            return;
        }
        if self.fired.is_none() {
            scene.fire(id, "OnAquireTarget", id);
        }
        let count = self.fire_at_rate(now);
        if count > 0 {
            let forward = scene.states[id].rotation * Vec3::X;
            self.fire((id, count), (barrel, forward), false, scene, shots);
        }
    }

    /// Whether nothing but the target stands between `from` and `to`.
    fn clear(
        (id, parent): (usize, Option<usize>),
        stage: &Stage,
        target: Option<Target>,
        from: Vec3,
        to: Vec3,
    ) -> bool {
        let mut ignore = vec![id];
        ignore.extend(parent);
        if let Some(Target::Entity(other)) = target {
            ignore.push(other);
        }
        stage.physics.projectile_ray(from, to, &ignore).is_none()
    }
}

impl Scene {
    /// The inputs of a mounted gun; false for one it does not know.
    pub(crate) fn tank_input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        parameter: &str,
    ) -> bool {
        let now = self.time;
        let Some(mut tank) = self.tanks.all.remove(&id) else {
            return false;
        };
        let value = parameter.trim().parse::<f32>().unwrap_or(0.);
        let known = match input {
            "activate" => {
                tank.activate(now);
                true
            }
            "deactivate" => {
                tank.deactivate();
                true
            }
            "setfirerate" => {
                tank.fire_rate = value;
                true
            }
            "setdamage" => {
                tank.damage = value.trunc();
                true
            }
            "setmaxrange" => {
                tank.range.1 = value;
                true
            }
            "settargetentityname" | "settargetentity" => {
                tank.target_name = parameter.trim().to_owned();
                tank.flags &= !AIM_AT_POSITION;
                let player = Operator::default();
                tank.target = tank.named_target(world, self, id, player);
                true
            }
            "cleartargetentity" => {
                tank.target_name.clear();
                tank.target = None;
                tank.flags &= !AIM_AT_POSITION;
                true
            }
            "settargetposition" | "settargetdir" => {
                let to = modkit_core::parse_vec3(parameter).unwrap_or(Vec3::ZERO);
                // SetTargetDir takes the barrel's length squared along the direction.
                tank.target_position = if input == "settargetdir" {
                    self.states[id].origin + to * tank.mount.barrel.length_squared()
                } else {
                    to
                };
                tank.target = None;
                tank.flags |= AIM_AT_POSITION;
                true
            }
            _ => false,
        };
        self.tanks.all.insert(id, tank);
        known
    }
}

impl FuncTank {
    fn named_target(
        &self,
        world: &World,
        scene: &Scene,
        id: usize,
        _player: Operator,
    ) -> Option<Target> {
        let name = self.target_name.as_str();
        if name.eq_ignore_ascii_case("!player") || name.eq_ignore_ascii_case("player") {
            return Some(Target::Player);
        }
        let from = scene.states[id].origin;
        (world.entities.iter().enumerate())
            .filter(|(other, e)| {
                !name.is_empty()
                    && scene.states.get(*other).is_some_and(|s| !s.killed)
                    && e.get("targetname").is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .map(|(other, _)| other)
            .min_by(|a, b| {
                let far = |n: usize| scene.states[n].origin.distance_squared(from);
                far(*a).total_cmp(&far(*b))
            })
            .map(Target::Entity)
    }
}
