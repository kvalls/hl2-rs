//! Viewmodel and third-person/NPC brass and shotgun shell ejection (CL_EVENT_EJECTBRASS1 / EjectBrass).
//!
//! Tracks `CL_EVENT_EJECTBRASS1` (event 6001) on first-person viewmodel sequences and
//! NPC weapon world models, integrates ballistic bounce physics with gravity and surface
//! damping in Source units, computes impact sound probability/volume, and drives fade-out.
//!
//! Matches Source SDK `game/client/c_baseanimating.cpp` (`CL_EVENT_EJECTBRASS1`, 256-unit
//! viewer cull) and `game/client/c_te_legacytempents.cpp` (`CTempEnts::EjectBrass` /
//! `C_LocalTempEntity::Touch`).

use crate::gameplay::{Inventory, Weapon};
use glam::{Mat4, Quat, Vec3};
use modkit_core::World;
use std::collections::BTreeMap;

/// Client studio animation event ID for `CL_EVENT_EJECTBRASS1`.
pub const EVENT_EJECT_BRASS: i32 = 6001;
/// 1-based attachment index (`GetAttachment(2)`) for the ejection port.
pub const PORT_ATTACHMENT: usize = 2;
/// Maximum distance from the viewer eye to an NPC weapon world model (`256` units,
/// matching Source SDK `c_baseanimating.cpp` `CL_EVENT_EJECTBRASS1`).
pub const NPC_MAX_DISTANCE: f32 = 256.0;

pub const SHELL_MODEL: &str = "models/weapons/shell.mdl";
pub const RIFLE_SHELL_MODEL: &str = "models/weapons/rifleshell.mdl";
pub const SHOTGUN_SHELL_MODEL: &str = "models/weapons/shotgun_shell.mdl";

pub const BOUNCE_SHELL: &str = "Bounce.Shell";
pub const BOUNCE_SHOTGUN_SHELL: &str = "Bounce.ShotgunShell";

pub const MAX_ACTIVE_SHELLS: usize = 64;

pub const GRAVITY: f32 = 600.0;
pub const DAMPING: f32 = 0.5;
pub const REST_NORMAL: f32 = 0.9;
pub const REST_STEPS: f32 = 3.0;
pub const ANGLE_DAMPING: f32 = 0.9;

pub const SPEED_MIN: f32 = 150.0;
pub const SPEED_MAX: f32 = 200.0;
pub const WORLD_JITTER_XY: f32 = 64.0;
pub const WORLD_JITTER_Z: f32 = 64.0;
pub const MAX_SPIN_DEG: f32 = 1024.0;

pub const LIFE_BASE: f32 = 1.0;
pub const LIFE_JITTER: f32 = 1.0;
pub const FADE_DURATION: f32 = 2.0;

pub const SOUND_CHANCE: f32 = 0.25;
pub const SOUND_SURE_SPEED: f32 = 200.0;
pub const SOUND_FULL_SPEED: f32 = 350.0;

/// Ejected shell variant selected by `CL_EVENT_EJECTBRASS1` event options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellKind {
    Pistol,
    Rifle,
    Shotgun,
}

impl ShellKind {
    /// Parses `atoi(options)` from a `6001` animation event (`0`/`""` pistol, `1` rifle, `2` shotgun).
    pub fn from_options(options: &str) -> Option<Self> {
        let trimmed = options.trim();
        if trimmed.is_empty() {
            return Some(Self::Pistol);
        }
        let digits: String = trimmed
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '+')
            .collect();
        match digits.parse::<i32>().unwrap_or(0) {
            0 => Some(Self::Pistol),
            1 => Some(Self::Rifle),
            2 => Some(Self::Shotgun),
            _ => None,
        }
    }

    pub fn model(self) -> &'static str {
        match self {
            Self::Pistol => SHELL_MODEL,
            Self::Rifle => RIFLE_SHELL_MODEL,
            Self::Shotgun => SHOTGUN_SHELL_MODEL,
        }
    }

    pub fn bounce_sound(self) -> &'static str {
        match self {
            Self::Shotgun => BOUNCE_SHOTGUN_SHELL,
            Self::Pistol | Self::Rifle => BOUNCE_SHELL,
        }
    }

    /// Approximate outer `(diameter, length)` in Source units for the casing geometry.
    pub fn dimensions(self) -> (f32, f32) {
        match self {
            Self::Pistol => (0.45, 1.3),
            Self::Rifle => (0.50, 1.8),
            Self::Shotgun => (0.85, 2.5),
        }
    }
}

/// Simulated ballistic state for one ejected casing in Source world coordinates (Z-up).
#[derive(Clone, Debug)]
pub struct ShellState {
    pub kind: ShellKind,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Source `(pitch, yaw, roll)` in degrees.
    pub angles: Vec3,
    /// Angular velocity in degrees/sec `(pitch, yaw, roll)`.
    pub angular_velocity: Vec3,
    pub age: f32,
    /// Elapsed flight time since spawn or last bounce collision (seconds).
    pub segment_age: f32,
    pub life: f32,
    pub bounced: bool,
    pub resting: bool,
}

impl ShellState {
    /// Initializes a shell using Source `CTempEnts::EjectBrass` velocity, spin, and lifetime distributions.
    pub fn spawn(
        kind: ShellKind,
        position: Vec3,
        eject_dir: Vec3,
        gun_angles: Vec3,
        random: &mut impl FnMut() -> f32,
    ) -> Self {
        let speed = SPEED_MIN + random() * (SPEED_MAX - SPEED_MIN);
        let jitter = Vec3::new(
            (random() * 2.0 - 1.0) * WORLD_JITTER_XY,
            (random() * 2.0 - 1.0) * WORLD_JITTER_XY,
            random() * WORLD_JITTER_Z,
        );
        let velocity = eject_dir.normalize_or(Vec3::X) * speed + jitter;
        let angular_velocity = Vec3::new(
            (random() * 2.0 - 1.0) * MAX_SPIN_DEG,
            (random() * 2.0 - 1.0) * MAX_SPIN_DEG,
            (random() * 2.0 - 1.0) * MAX_SPIN_DEG,
        );
        Self {
            kind,
            position,
            velocity,
            angles: gun_angles,
            angular_velocity,
            age: 0.0,
            segment_age: 0.0,
            life: LIFE_BASE + random() * LIFE_JITTER,
            bounced: false,
            resting: false,
        }
    }

    pub fn rotation(&self) -> Quat {
        crate::physics::angles(self.angles)
    }

    /// Render alpha in `0.0..=1.0`, fading linearly over `FADE_DURATION` after `life`.
    pub fn alpha(&self) -> f32 {
        if self.age <= self.life {
            1.0
        } else {
            (1.0 - (self.age - self.life) / FADE_DURATION).clamp(0.0, 1.0)
        }
    }

    pub fn expired(&self) -> bool {
        self.age >= self.life + FADE_DURATION
    }
}

/// Result of a shell striking world geometry during a step.
#[derive(Clone, Copy, Debug)]
pub struct ShellHit {
    pub position: Vec3,
    pub normal: Vec3,
    pub impact_speed_z: f32,
}

/// Advances a shell by `dt` seconds against a world trace returning `(hit_pos, hit_normal)`.
pub fn step(
    shell: &mut ShellState,
    dt: f32,
    trace: impl Fn(Vec3, Vec3) -> Option<(Vec3, Vec3)>,
) -> Option<ShellHit> {
    shell.age += dt.max(0.0);
    if shell.resting || dt <= 0.0 {
        return None;
    }
    shell.segment_age += dt;
    shell.velocity.z -= GRAVITY * dt;
    let end = shell.position + shell.velocity * dt;
    shell.angles += shell.angular_velocity * dt;

    let Some((hit_pos, normal)) = trace(shell.position, end) else {
        shell.position = end;
        return None;
    };

    let impact_z = shell.velocity.z;
    let n = normal.normalize_or(Vec3::Z);
    shell.bounced = true;
    shell.segment_age = 0.0;
    shell.position = hit_pos + n * 0.25;

    let vn = shell.velocity.dot(n);
    if vn < 0.0 {
        shell.velocity = (shell.velocity - 2.0 * vn * n) * DAMPING;
    } else {
        shell.velocity *= DAMPING;
    }

    if n.z > REST_NORMAL && impact_z <= 0.0 && impact_z >= -REST_STEPS * GRAVITY * dt {
        shell.velocity = Vec3::ZERO;
        shell.angular_velocity = Vec3::ZERO;
        shell.resting = true;
    } else {
        shell.angular_velocity *= ANGLE_DAMPING;
    }

    Some(ShellHit {
        position: shell.position,
        normal: n,
        impact_speed_z: impact_z.abs(),
    })
}

pub fn should_sound(impact_speed_z: f32, random: &mut impl FnMut() -> f32) -> bool {
    impact_speed_z >= SOUND_SURE_SPEED || random() < SOUND_CHANCE
}

pub fn bounce_volume(impact_speed_z: f32) -> f32 {
    0.5 * (impact_speed_z / SOUND_FULL_SPEED).clamp(0.0, 1.0)
}

/// Retail `MainViewOrigin().DistToSqr(GetAbsOrigin()) < (256 * 256)` cull for third-person
/// / NPC `CL_EVENT_EJECTBRASS1` events.
pub fn within_npc_eject_distance(viewer_eye: Vec3, origin: Vec3) -> bool {
    viewer_eye.distance_squared(origin) < NPC_MAX_DISTANCE * NPC_MAX_DISTANCE
}

/// Default casing kind for an NPC weapon class when firing on move-and-shoot gesture
/// paths where world-model attack sequences do not advance. Matches `6001` options on the
/// installed `models/weapons/w_*.mdl` files.
pub fn npc_weapon_shell(class: &str) -> Option<ShellKind> {
    match class {
        "weapon_pistol" | "weapon_smg1" | "weapon_alyxgun" => Some(ShellKind::Pistol),
        "weapon_shotgun" | "weapon_annabelle" => Some(ShellKind::Shotgun),
        _ => None,
    }
}

/// Source `(pitch, yaw, 0)` degrees extracted from an attachment/world transform's `+X` axis.
pub fn angles_from_frame(frame: Mat4) -> Vec3 {
    let f = frame.x_axis.truncate().normalize_or(Vec3::X);
    Vec3::new(
        (-f.z).clamp(-1.0, 1.0).asin().to_degrees(),
        f.y.atan2(f.x).to_degrees(),
        0.0,
    )
}

/// Retained viewmodel cursor emitting `ShellKind`s when `CL_EVENT_EJECTBRASS1` (`6001`) passes.
#[derive(Default)]
pub struct ShellEjectTracker {
    cursor: crate::sounds::ViewmodelEventCursor,
}

impl ShellEjectTracker {
    pub fn events(
        &mut self,
        world: &World,
        inventory: &Inventory,
        weapons: &BTreeMap<String, Weapon>,
        time: f64,
    ) -> Vec<ShellKind> {
        self.cursor
            .collect(world, inventory, weapons, time, |event| {
                (event.id == EVENT_EJECT_BRASS)
                    .then(|| ShellKind::from_options(&event.options))
                    .flatten()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::{Clip, ClipEvent, ClipLayer, Rig};

    fn seq_rng(values: &[f32]) -> impl FnMut() -> f32 + '_ {
        let mut idx = 0usize;
        move || {
            let v = values[idx % values.len()];
            idx += 1;
            v
        }
    }

    #[test]
    fn shell_kind_parses_options() {
        assert_eq!(ShellKind::from_options(""), Some(ShellKind::Pistol));
        assert_eq!(ShellKind::from_options("0"), Some(ShellKind::Pistol));
        assert_eq!(ShellKind::from_options("1"), Some(ShellKind::Rifle));
        assert_eq!(ShellKind::from_options("2"), Some(ShellKind::Shotgun));
        assert_eq!(ShellKind::from_options("9"), None);
        assert_eq!(ShellKind::Shotgun.bounce_sound(), BOUNCE_SHOTGUN_SHELL);
        assert_eq!(ShellKind::Pistol.bounce_sound(), BOUNCE_SHELL);
    }

    #[test]
    fn step_applies_gravity_bounces_and_rests() {
        let mut rng = seq_rng(&[0.5]);
        let mut shell = ShellState::spawn(
            ShellKind::Pistol,
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::Y,
            Vec3::ZERO,
            &mut rng,
        );
        shell.velocity = Vec3::new(100.0, 0.0, -150.0);
        let hit = step(&mut shell, 0.02, |start, end| {
            (end.z <= 0.0 && start.z >= 0.0).then_some((Vec3::new(end.x, end.y, 0.0), Vec3::Z))
        })
        .expect("should bounce on z=0 plane");
        assert!(shell.bounced);
        assert!(!shell.resting);
        assert!((hit.impact_speed_z - 162.0).abs() < 1e-3);
        assert!(shell.velocity.z > 0.0);
        assert!((shell.velocity.x - 50.0).abs() < 1e-3);

        shell.position = Vec3::new(0.0, 0.0, 0.05);
        shell.velocity = Vec3::new(5.0, 0.0, 0.0);
        let dt = 0.01;
        step(&mut shell, dt, |_, end| {
            (end.z <= 0.0).then_some((Vec3::ZERO, Vec3::Z))
        });
        assert!(shell.resting);
        assert_eq!(shell.velocity, Vec3::ZERO);
        assert_eq!(shell.angular_velocity, Vec3::ZERO);
    }

    #[test]
    fn alpha_fades_linearly_after_life_expires() {
        let mut rng = seq_rng(&[0.0]);
        let mut shell =
            ShellState::spawn(ShellKind::Rifle, Vec3::ZERO, Vec3::X, Vec3::ZERO, &mut rng);
        assert!((shell.life - 1.0).abs() < 1e-4);
        assert!((shell.alpha() - 1.0).abs() < 1e-4);
        assert!(!shell.expired());

        shell.age = 2.0;
        assert!((shell.alpha() - 0.5).abs() < 1e-4);
        assert!(!shell.expired());

        shell.age = 3.0;
        assert!(shell.alpha().abs() < 1e-4);
        assert!(shell.expired());
    }

    #[test]
    fn bounce_sound_threshold_and_volume() {
        let mut zero = seq_rng(&[0.0]);
        let mut high = seq_rng(&[0.5]);
        assert!(should_sound(50.0, &mut zero));
        assert!(!should_sound(50.0, &mut high));
        assert!(should_sound(SOUND_SURE_SPEED, &mut high));
        assert!((bounce_volume(175.0) - 0.25).abs() < 1e-4);
        assert!((bounce_volume(700.0) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn tracker_emits_once_per_shot_and_resets_on_refire() {
        let mut world = World::default();
        let mut rig = Rig {
            view_bounds: (Vec3::ZERO, Vec3::ZERO),
            bones: vec![],
            clips: BTreeMap::new(),
            sequences: vec![],
            warnings: vec![],
            pose_parameters: vec![],
            autoplay: vec![],
            attachments: vec![],
            activities: Default::default(),
            nodes: Default::default(),
            hitboxes: vec![],
            bone_surfaces: vec![],
        };
        rig.clips.insert(
            "fire01".into(),
            Clip {
                events: vec![ClipEvent {
                    cycle: 0.25,
                    id: EVENT_EJECT_BRASS,
                    flags: 0,
                    name: String::new(),
                    options: "2".into(),
                }],
                fps: 30.0,
                looping: false,
                frames: vec![vec![]; 31],
                layer: ClipLayer::default(),
            },
        );
        world
            .rigs
            .insert("models/weapons/v_shotgun.mdl#0".into(), rig);

        let mut weapons = BTreeMap::new();
        weapons.insert(
            "weapon_shotgun".into(),
            Weapon {
                viewmodel: "models/weapons/v_shotgun.mdl".into(),
                ..Weapon::default()
            },
        );
        let mut inv = Inventory::default();
        inv.active = "weapon_shotgun".into();
        inv.animation = "fire01".into();
        inv.animation_at = 1.0;

        let mut tracker = ShellEjectTracker::default();
        assert!(tracker.events(&world, &inv, &weapons, 1.1).is_empty());
        assert_eq!(
            tracker.events(&world, &inv, &weapons, 1.3),
            vec![ShellKind::Shotgun]
        );
        assert!(tracker.events(&world, &inv, &weapons, 1.5).is_empty());

        inv.animation_at = 2.0;
        assert_eq!(
            tracker.events(&world, &inv, &weapons, 2.3),
            vec![ShellKind::Shotgun]
        );
    }

    #[test]
    fn npc_shell_helpers_match_retail_limits_and_weapons() {
        assert!(within_npc_eject_distance(
            Vec3::ZERO,
            Vec3::new(255.0, 0.0, 0.0)
        ));
        assert!(!within_npc_eject_distance(
            Vec3::ZERO,
            Vec3::new(256.0, 0.0, 0.0)
        ));
        assert_eq!(npc_weapon_shell("weapon_smg1"), Some(ShellKind::Pistol));
        assert_eq!(npc_weapon_shell("weapon_alyxgun"), Some(ShellKind::Pistol));
        assert_eq!(npc_weapon_shell("weapon_shotgun"), Some(ShellKind::Shotgun));
        assert_eq!(
            npc_weapon_shell("weapon_annabelle"),
            Some(ShellKind::Shotgun)
        );
        assert_eq!(npc_weapon_shell("weapon_ar2"), None);
        let rot = Mat4::from_rotation_z(90f32.to_radians());
        let ang = angles_from_frame(rot);
        assert!(ang.x.abs() < 1e-4 && (ang.y - 90.0).abs() < 1e-4);
    }

    #[test]
    fn segment_age_accumulates_and_resets_on_bounce() {
        let mut rng = seq_rng(&[0.5]);
        let mut shell = ShellState::spawn(
            ShellKind::Pistol,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::Y,
            Vec3::ZERO,
            &mut rng,
        );
        shell.velocity = Vec3::new(10.0, 0.0, -50.0);
        assert_eq!(shell.segment_age, 0.0);

        step(&mut shell, 0.015, |_, _| None);
        assert!((shell.segment_age - 0.015).abs() < 1e-6);
        step(&mut shell, 0.015, |_, _| None);
        assert!((shell.segment_age - 0.030).abs() < 1e-6);

        let hit = step(&mut shell, 0.02, |_, end| {
            Some((Vec3::new(end.x, end.y, 0.0), Vec3::Z))
        });
        assert!(hit.is_some());
        assert_eq!(shell.segment_age, 0.0);
        assert_eq!(ShellKind::Shotgun.dimensions(), (0.85, 2.5));
    }
}
