//! Mounted guns: `CFuncTank` and `CFuncTankGun` (Source SDK `server/hl2/func_tank.cpp`). A brush,
//! or the gun of the model it hangs on (the Combine's emplacement guns), turns toward its target,
//! the player's crosshair or its gunner's enemy, and fires. The numbers and rules are the SDK's;
//! retail is not compared yet.

use crate::entities::{named, number, Scene};
use crate::npc_weapons::NpcShot;
use crate::physics::Physics;
use glam::{Mat4, Quat, Vec3};
use modkit_core::movement::TICK;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

mod aim;
mod crew;
mod fire;
mod inputs;
mod track;
pub use aim::{turn, Axis, Mount};
pub use crew::{Call, Crew, Gunner, Operator};
pub(crate) use fire::scatter;
use fire::{Bullet, Effects};
pub use track::Target;
#[cfg(test)]
mod tests;

/// SF_TANK_*, the spawnflags.
const ACTIVE: u32 = 0x1;
const LINE_OF_SIGHT: u32 = 0x10;
const CAN_CONTROL: u32 = 0x20;
const AIM_AT_POSITION: u32 = 0x80;
const AIM_ASSISTANCE: u32 = 0x100;
const NPC_CONTROLLABLE: u32 = 0x400;
const NPC_SET_CONTROLLER: u32 = 0x800;
const ALLOW_PLAYER_HITS: u32 = 0x1000;
const IGNORE_RANGE_IN_VIEWCONE: u32 = 0x2000;
const NOT_SOLID: u32 = 0x8000;

/// The classes this module drives.
pub const CLASSES: &[&str] = &["func_tank"];
/// What every gun sounds like; `cannon_sound` is the one only some maps need.
pub const SOUNDS: &[&str] = &["Func_Tank.BeginUse", "Weapon_functank.Single"];

/// CFuncTank::Precache: the shot of the combine cannon, on a map that has a gun with its effects
/// (the episodes; Half-Life 2 has no such sound script).
pub fn cannon_sound(world: &World) -> Option<&'static str> {
    let cannon = |e: &Entity| {
        let effects = fire::Effects::from_key(number(e, "effecthandling", 0.));
        CLASSES.contains(&e.class()) && effects == fire::Effects::CombineCannon
    };
    (world.entities.iter().any(cannon)).then_some(fire::CANNON_SHOT)
}

/// SetNextThink(curtime + delay): Source rounds a delay to whole ticks.
fn wake(now: f64, delay: f64) -> f64 {
    let tick = f64::from(TICK);
    now + (delay / tick).round() * tick - 1e-6
}

/// The pose parameters that turn the gun of a model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GunPose {
    pub yaw: (String, f32),
    pub pitch: (String, f32),
}

impl GunPose {
    /// Writes its angles over the model's normalized pose parameters.
    pub fn apply(&self, rig: &modkit_core::animation::Rig, params: &mut [f32]) {
        for (name, value) in [&self.yaw, &self.pitch] {
            rig.set_pose(params, name, *value);
        }
    }
}

/// What a gun hangs on: a model whose attachments and pose parameters it takes, or anything else.
#[derive(Clone, Debug)]
struct Hold {
    parent: Option<usize>,
    /// `gun_base_attach` and `gun_barrel_attach`.
    base: Option<String>,
    barrel: Option<String>,
    /// `gun_yaw_pose_param` and `gun_pitch_pose_param`.
    pose: Option<(String, String)>,
    /// The frame the gun turns in, and where its parent was then.
    frame: Mat4,
    seen: Option<(Vec3, Quat)>,
}

/// One mounted gun.
#[derive(Clone, Debug)]
pub struct FuncTank {
    pub mount: Mount,
    pub flags: u32,
    /// The yaw of its center in the world (m_yawCenterWorld).
    pub center_yaw: f32,
    hold: Hold,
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
    /// `minRange` and `maxRange`.
    pub range: (f32, f32),
    /// Bullets left; -1 is endless.
    pub ammo: i32,
    target_name: String,
    pub target: Option<Target>,
    target_position: Vec3,
    /// Where it last saw its target.
    sight: Vec3,
    pub crew: Crew,
    next_think: f64,
    pub next_attack: f64,
    /// When it last fired by itself; None after it lost its target.
    fired: Option<f64>,
    seen: f64,
    ready: bool,
    burst: u32,
    burst_time: f32,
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
        // The position to aim at only comes with its input.
        let flags = key("spawnflags") as u32 & !AIM_AT_POSITION;
        Some(Self {
            mount: Mount {
                origin: Vec3::ZERO,
                pitch: axis("pitch"),
                yaw: axis("yaw"),
                barrel: Vec3::new(key("barrel"), key("barrely"), key("barrelz")),
            },
            flags,
            center_yaw: 0.,
            hold: Hold {
                parent: None,
                base: text("gun_base_attach"),
                barrel: text("gun_barrel_attach"),
                pose: text("gun_yaw_pose_param").zip(text("gun_pitch_pose_param")),
                frame: Mat4::IDENTITY,
                seen: None,
            },
            mounted: false,
            fire_rate: key("firerate"),
            spread: fire::spread(key("firespread")),
            bullet: Bullet::from_key(key("bullet")),
            damage: key("bullet_damage"),
            damage_player: key("bullet_damage_vs_player"),
            effects: Effects::from_key(key("effecthandling")),
            persistence: key("persistence"),
            persistence2: key("persistence2"),
            burst_until: 0.,
            range: (key("minRange"), key("maxRange")),
            ammo: number(e, "ammo_count", -1.) as i32,
            target_name: String::new(),
            target: None,
            target_position: Vec3::ZERO,
            sight: Vec3::ZERO,
            crew: Crew::for_entity(e),
            next_think: if flags & (ACTIVE | CAN_CONTROL) != 0 {
                1.
            } else {
                f64::MAX
            },
            next_attack: 0.,
            fired: None,
            seen: 0.,
            ready: false,
            burst: 0,
            burst_time: 0.,
            seed: (id as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
        })
    }

    pub fn active(&self) -> bool {
        self.flags & ACTIVE != 0
    }

    /// IsControllable: someone may take it.
    pub fn controllable(&self) -> bool {
        self.flags & CAN_CONTROL != 0
    }

    /// The model it belongs to, or whatever else it hangs on.
    pub fn parent(&self) -> Option<usize> {
        self.hold.parent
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
        self.hold.parent = named(world, name).filter(|parent| *parent != id);
        let state = &scene.states[id];
        let own = Mat4::from_rotation_translation(state.rotation, state.origin);
        let local = match self.hold.parent {
            Some(parent) => self.take_hold(world, scene, parent, own),
            None => own,
        };
        let forward = local.transform_vector3(Vec3::X).normalize_or(Vec3::X);
        self.mount.origin = local.w_axis.truncate();
        self.mount.yaw.angle = forward.y.atan2(forward.x).to_degrees();
        self.mount.pitch.angle = -forward.z.clamp(-1., 1.).asin().to_degrees();
        if self.hold.pose.is_some() {
            self.mount.yaw.angle = number(e, "gun_yaw_pose_center", 0.);
            self.mount.pitch.angle = number(e, "gun_pitch_pose_center", 0.);
        }
        self.mount.yaw.center = self.mount.yaw.angle;
        self.mount.pitch.center = self.mount.pitch.angle;
        self.place(scene, id);
        let ahead = scene.states[id].rotation * Vec3::X;
        self.center_yaw = ahead.y.atan2(ahead.x).to_degrees();
        // EF_NODRAW and SOLID_NONE: the model has the gun.
        if self.hold.pose.is_some() || self.flags & NOT_SOLID != 0 {
            scene.states[id].visible = false;
        }
        self.sight = self.barrel(world, scene, id).w_axis.truncate();
        self.mounted = true;
        if self.active() {
            scene.fire(id, "OnReadyToFire", id);
        }
    }

    /// The frame of what it hangs on, and the gun's own pose in it.
    fn take_hold(&mut self, world: &World, scene: &mut Scene, parent: usize, own: Mat4) -> Mat4 {
        if let Some((yaw, pitch)) = &self.hold.pose {
            let straight = GunPose {
                yaw: (yaw.clone(), 0.),
                pitch: (pitch.clone(), 0.),
            };
            scene.parts.guns.insert(parent, straight);
        }
        let names = [&self.hold.base, &self.hold.barrel].map(|n| n.as_deref().unwrap_or(""));
        let frames = scene.attachment_frames(world, parent, &names);
        let on_model = frames[0].is_some();
        self.hold.pose = self.hold.pose.take().filter(|_| on_model);
        let over = &scene.states[parent];
        self.hold.seen = Some((over.origin, over.rotation));
        self.hold.frame =
            frames[0].unwrap_or(Mat4::from_rotation_translation(over.rotation, over.origin));
        let local = if on_model {
            Mat4::IDENTITY
        } else {
            self.hold.frame.inverse() * own
        };
        match frames[1] {
            Some(muzzle) => {
                let gun = self.hold.frame * local;
                let tip = muzzle.w_axis.truncate();
                self.mount.barrel = gun.inverse().transform_point3(tip);
            }
            None => self.hold.barrel = None,
        }
        local
    }

    /// UpdateMatrix: the frame of what it hangs on, now.
    fn refresh_frame(&mut self, world: &World, scene: &Scene) {
        let Some(parent) = self.hold.parent else {
            return;
        };
        let state = &scene.states[parent];
        self.hold.seen = Some((state.origin, state.rotation));
        let base = self.hold.base.as_deref();
        let base = base.filter(|_| self.hold.pose.is_some());
        self.hold.frame = base
            .and_then(|name| scene.attachment_frames(world, parent, &[name])[0])
            .unwrap_or_else(|| Mat4::from_rotation_translation(state.rotation, state.origin));
    }

    /// The gun's pose in the world, and the model's pose parameters.
    fn place(&self, scene: &mut Scene, id: usize) {
        let frame = &self.hold.frame;
        let turned = frame.to_scale_rotation_translation().1.normalize() * self.mount.rotation();
        let state = &mut scene.states[id];
        state.origin = frame.transform_point3(self.mount.origin);
        state.rotation = turned.normalize();
        if let Some((parent, (yaw, pitch))) = self.hold.parent.zip(self.hold.pose.as_ref()) {
            let pose = GunPose {
                yaw: (yaw.clone(), self.mount.yaw.angle),
                pitch: (pitch.clone(), self.mount.pitch.angle),
            };
            scene.parts.guns.insert(parent, pose);
        }
    }

    /// Angles that aim the barrel at a point in the world.
    fn angles_to(&self, point: Vec3) -> (f32, f32) {
        let local = self.hold.frame.inverse().transform_point3(point);
        self.mount.aim_at(local)
    }

    /// Everything of one tick: it turns, its player fires, and it thinks when it is due.
    fn tick(&mut self, id: usize, stage: &Stage, scene: &mut Scene, out: &mut Orders) {
        if !self.mounted {
            if scene.template_pending(id) {
                return;
            }
            self.mount(stage.world, scene, id);
        }
        let parent = self.hold.parent.map(|p| &scene.states[p]);
        let moved = parent.map(|s| (s.origin, s.rotation)) != self.hold.seen;
        if moved {
            self.refresh_frame(stage.world, scene);
        }
        let turning = self.mount.turning();
        self.mount.advance(TICK);
        if moved || turning {
            self.place(scene, id);
        }
        if self.crew.gunner == Some(Gunner::Player) {
            self.player_tick(id, stage, scene, out);
        }
        if stage.now >= self.next_think {
            self.think(id, stage, scene, out);
        }
    }

    /// CFuncTank::Think and TrackTarget.
    fn think(&mut self, id: usize, stage: &Stage, scene: &mut Scene, out: &mut Orders) {
        let now = stage.now;
        let unclaimed = self.controllable() && self.crew.gunner.is_none();
        if unclaimed && self.crew.next_search <= now {
            if self.crew.wants_npcs && now > 5. && self.calls_anyone() {
                out.calls.push((id, Call::Nearest));
            }
            self.crew.next_search = wake(now, 2.);
            self.next_think = self.crew.next_search;
        }
        self.refresh_frame(stage.world, scene);
        self.mount.stop();
        if !self.ready && self.next_attack <= now {
            scene.fire(id, "OnReadyToFire", id);
            self.ready = true;
        }
        if self.crew.manned {
            let point = self.crew_target(id, stage, scene);
            self.mount.head_for(self.angles_to(point));
            self.next_think = wake(now, 0.05);
            return;
        }
        if !self.active() {
            self.next_think = if unclaimed {
                self.crew.next_search
            } else {
                f64::MAX
            };
            return;
        }
        self.next_think = wake(now, 0.1);
        self.track(id, stage, scene, out);
    }
}

/// What the guns see this tick.
pub struct Stage<'a> {
    pub world: &'a World,
    pub physics: &'a Physics,
    pub player: Operator,
    pub now: f64,
}

/// What the guns ask of the stages after theirs.
#[derive(Clone, Debug, Default)]
pub struct Orders {
    /// Bullets, for the path every NPC's bullets take.
    pub shots: Vec<NpcShot>,
    /// Muzzle flashes: the model, and the options of its flash event.
    pub flashes: Vec<(usize, String)>,
    /// Guns that call for a gunner.
    pub calls: Vec<(usize, Call)>,
    /// Gunners, at the gun or on their way, who are to leave it.
    pub dismissed: Vec<usize>,
    /// Where the player's shots are heard (SOUND_COMBAT, FUNCTANK_FIREVOLUME).
    pub noises: Vec<Vec3>,
}

/// The map's mounted guns.
#[derive(Clone, Debug, Default)]
pub struct Tanks {
    pub all: BTreeMap<usize, FuncTank>,
    pub out: Orders,
}

impl Tanks {
    pub fn new(world: &World) -> Self {
        let entities = world.entities.iter().enumerate();
        Self {
            all: entities
                .filter_map(|(id, e)| Some((id, FuncTank::for_entity(id, e)?)))
                .collect(),
            out: Orders::default(),
        }
    }

    /// The gun the player holds (his m_hUseEntity).
    pub fn player_gun(&self) -> Option<usize> {
        let mut guns = self.all.iter();
        guns.find(|(_, tank)| tank.crew.gunner == Some(Gunner::Player))
            .map(|(&id, _)| id)
    }
}

/// The guns' part of a tick, after the player's move and before the NPCs think.
pub fn tick(world: &World, scene: &mut Scene, physics: &Physics, player: Operator) {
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
        if !scene.states[id].killed {
            tank.tick(id, &stage, scene, &mut tanks.out);
        } else if tank.crew.gunner.is_some() {
            // UpdateOnRemove.
            tanks.out.dismissed.extend(tank.crew.npc());
            tank.stop_control(id, scene);
        }
    }
    scene.tanks = tanks;
}
