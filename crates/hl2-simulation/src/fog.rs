//! World fog (`env_fog_controller`) and 3D-skybox fog (`sky_camera`) state and evaluation
//! (Source SDK `game/server/fogcontroller.cpp`, `game/server/SkyCamera.cpp`,
//! `game/client/viewrender.cpp`). From @OrbitalMan's PR #5.
//!
//! The installed game differs from the SDK in two ways: with HDR it takes `fogcolor_hdr` and
//! `fogcolor2_hdr` where a map gives them another value than black, and its distances are measured
//! from the eye only where the map says `fogradial`, not on every official map.

use glam::Vec3;
use modkit_core::{parse_vec3, Entity, World};

const CHANGE_PRIMARY: u8 = 1;
const CHANGE_SECONDARY: u8 = 2;
const CHANGE_START: u8 = 4;
const CHANGE_END: u8 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedFog {
    pub color_srgb: [f32; 3],
    pub start: f32,
    pub end: f32,
    pub max_density: f32,
    pub radial: bool,
    pub farz: Option<f32>,
}

#[derive(Clone, Debug)]
struct FogParams {
    enable: bool,
    blend: bool,
    radial: bool,
    color_primary: [u8; 3],
    color_secondary: [u8; 3],
    /// What HDR uses in their place.
    color_hdr: [Option<[u8; 3]>; 2],
    dir_primary: Vec3,
    start: f32,
    end: f32,
    max_density: f32,
}

#[derive(Clone, Debug)]
struct FogTransition {
    changed: u8,
    duration: f32,
    lerp_end_time: Option<f64>,
    color_primary_lerp_to: [u8; 3],
    color_secondary_lerp_to: [u8; 3],
    start_lerp_to: f32,
    end_lerp_to: f32,
}

#[derive(Clone, Debug)]
pub struct FogController {
    pub entity: usize,
    pub targetname: String,
    pub master: bool,
    params: FogParams,
    farz: f32,
    transition: FogTransition,
}

#[derive(Clone, Debug)]
pub struct SkyFog {
    pub scale: f32,
    params: FogParams,
}

#[derive(Clone, Debug, Default)]
pub struct FogState {
    pub controllers: Vec<FogController>,
    pub active: Option<usize>,
    pub sky: Option<SkyFog>,
}

fn number_or(entity: &Entity, key: &str, default: f32) -> f32 {
    entity
        .get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn flag_or(entity: &Entity, key: &str, default: bool) -> bool {
    entity
        .get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(default, |v| v != 0.)
}

/// Source `AngleVectors(angles, &forward) * -1.0` (`fogcontroller.cpp` `Activate`).
fn neg_forward_from_angles(angles: Vec3) -> Vec3 {
    let (p, y) = (angles.x.to_radians(), angles.y.to_radians());
    let forward = Vec3::new(p.cos() * y.cos(), p.cos() * y.sin(), -p.sin());
    -forward
}

pub fn parse_color_bytes(raw: &str, default: [u8; 3]) -> [u8; 3] {
    let mut parts = raw.split_whitespace();
    let (Some(r), Some(g), Some(b)) = (parts.next(), parts.next(), parts.next()) else {
        return parse_vec3(raw).map_or(default, |v| {
            [v.x, v.y, v.z].map(|c| c.round().clamp(0., 255.) as u8)
        });
    };
    let parse = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite());
    match (parse(r), parse(g), parse(b)) {
        (Some(r), Some(g), Some(b)) => [r, g, b].map(|c| c.round().clamp(0., 255.) as u8),
        _ => default,
    }
}

impl FogParams {
    /// The two colours a view uses: the map's HDR ones where it has them and HDR is on.
    fn colors(&self, hdr: bool) -> [[u8; 3]; 2] {
        let [primary, secondary] = self.color_hdr.map(|color| color.filter(|_| hdr));
        [
            primary.unwrap_or(self.color_primary),
            secondary.unwrap_or(self.color_secondary),
        ]
    }
}

fn parse_fog_params(entity: &Entity) -> FogParams {
    let color = |key: &str| {
        entity
            .get(key)
            .map_or([255; 3], |raw| parse_color_bytes(raw, [255; 3]))
    };
    let hdr = |key: &str| {
        let color = parse_color_bytes(entity.get(key)?, [0; 3]);
        (color != [0; 3]).then_some(color)
    };
    let use_angles = flag_or(entity, "use_angles", false);
    let dir_primary = if use_angles {
        let angles = entity
            .get("angles")
            .and_then(parse_vec3)
            .unwrap_or(Vec3::ZERO);
        neg_forward_from_angles(angles)
    } else {
        entity.get("fogdir").and_then(parse_vec3).unwrap_or(Vec3::X)
    };
    FogParams {
        enable: flag_or(entity, "fogenable", false),
        blend: flag_or(entity, "fogblend", false),
        radial: flag_or(entity, "fogradial", false),
        color_primary: color("fogcolor"),
        color_secondary: color("fogcolor2"),
        color_hdr: [hdr("fogcolor_hdr"), hdr("fogcolor2_hdr")],
        dir_primary: dir_primary.normalize_or_zero(),
        start: number_or(entity, "fogstart", 500.),
        end: number_or(entity, "fogend", 2000.),
        max_density: number_or(entity, "fogmaxdensity", 1.).clamp(0., 1.),
    }
}

fn blend_bytes_to_srgb(
    primary: [u8; 3],
    secondary: [u8; 3],
    dir: Vec3,
    blend: bool,
    forward: Vec3,
) -> [f32; 3] {
    let p = primary.map(|c| f32::from(c) / 255.);
    if !blend {
        return p;
    }
    let s = secondary.map(|c| f32::from(c) / 255.);
    let fwd = forward.normalize_or_zero();
    let d = dir.normalize_or_zero();
    let t = if fwd == Vec3::ZERO || d == Vec3::ZERO {
        0.5
    } else {
        (0.5 * fwd.dot(d) + 0.5).clamp(0., 1.)
    };
    [
        p[0] * t + s[0] * (1. - t),
        p[1] * t + s[1] * (1. - t),
        p[2] * t + s[2] * (1. - t),
    ]
}

fn lerp_byte(a: u8, b: u8, t: f32) -> u8 {
    let fa = f32::from(a);
    let fb = f32::from(b);
    (fa + (fb - fa) * t).round().clamp(0., 255.) as u8
}

/// Gives `live` the new value of what a map says otherwise now; whether it does.
fn take<T: PartialEq>(live: &mut T, old: T, new: T) -> bool {
    let changed = old != new;
    if changed {
        *live = new;
    }
    changed
}

impl FogParams {
    /// Takes over what `new` says otherwise than `old`; which of a transition's values did.
    fn follow(&mut self, old: Self, new: Self) -> u8 {
        take(&mut self.enable, old.enable, new.enable);
        take(&mut self.blend, old.blend, new.blend);
        take(&mut self.color_hdr, old.color_hdr, new.color_hdr);
        take(&mut self.radial, old.radial, new.radial);
        take(&mut self.dir_primary, old.dir_primary, new.dir_primary);
        take(&mut self.max_density, old.max_density, new.max_density);
        let primary = take(
            &mut self.color_primary,
            old.color_primary,
            new.color_primary,
        );
        let secondary = take(
            &mut self.color_secondary,
            old.color_secondary,
            new.color_secondary,
        );
        let start = take(&mut self.start, old.start, new.start);
        let end = take(&mut self.end, old.end, new.end);
        let changed = [
            (primary, CHANGE_PRIMARY),
            (secondary, CHANGE_SECONDARY),
            (start, CHANGE_START),
            (end, CHANGE_END),
        ];
        let changed = changed.iter().filter(|(changed, _)| *changed);
        changed.map(|(_, bit)| bit).sum()
    }
}

impl FogTransition {
    fn new(params: &FogParams, duration: f32) -> Self {
        Self {
            changed: 0,
            duration,
            lerp_end_time: None,
            color_primary_lerp_to: params.color_primary,
            color_secondary_lerp_to: params.color_secondary,
            start_lerp_to: params.start,
            end_lerp_to: params.end,
        }
    }
}

impl FogController {
    fn new(id: usize, entity: &Entity) -> Self {
        let params = parse_fog_params(entity);
        let duration = number_or(entity, "foglerptime", 0.).max(0.);
        Self {
            entity: id,
            targetname: entity.get("targetname").unwrap_or("").to_owned(),
            master: (number_or(entity, "spawnflags", 0.) as u32) & 1 != 0,
            transition: FogTransition::new(&params, duration),
            farz: number_or(entity, "farz", -1.),
            params,
        }
    }

    /// Takes over what `new` says otherwise than `old`: a transition to a value that did ends,
    /// and what inputs set stays where the map says the same.
    fn follow(&mut self, old: Self, new: Self) {
        take(&mut self.farz, old.farz, new.farz);
        let (from, to) = (&mut self.transition, new.transition);
        take(&mut from.duration, old.transition.duration, to.duration);
        let changed = self.params.follow(old.params, new.params);
        from.changed &= !changed;
        if changed & CHANGE_PRIMARY != 0 {
            from.color_primary_lerp_to = to.color_primary_lerp_to;
        }
        if changed & CHANGE_SECONDARY != 0 {
            from.color_secondary_lerp_to = to.color_secondary_lerp_to;
        }
        if changed & CHANGE_START != 0 {
            from.start_lerp_to = to.start_lerp_to;
        }
        if changed & CHANGE_END != 0 {
            from.end_lerp_to = to.end_lerp_to;
        }
    }
}

impl FogState {
    /// Takes in entity `id` if it is a fog controller; the map's first one or its master is on.
    pub fn spawn_one(&mut self, world: &World, id: usize) {
        let entity = &world.entities[id];
        if entity.class() == "env_fog_controller" {
            self.controllers.push(FogController::new(id, entity));
            let first = || Self::default_controller_index(&self.controllers);
            self.active = self.active.or_else(first);
        }
    }

    /// Takes out a controller; if it was the one in use, the map's default is.
    pub fn remove(&mut self, id: usize) {
        let Some(at) = self.controllers.iter().position(|c| c.entity == id) else {
            return;
        };
        self.controllers.remove(at);
        self.active = match self.active {
            Some(active) if active == at => Self::default_controller_index(&self.controllers),
            Some(active) if active > at => Some(active - 1),
            active => active,
        };
    }

    /// Takes over what entity `id`, a controller or the 3D skybox's camera, says otherwise than
    /// `before`.
    pub fn follow(&mut self, world: &World, id: usize, before: &Entity) {
        let now = &world.entities[id];
        if let Some(live) = self.controllers.iter_mut().find(|c| c.entity == id) {
            live.follow(FogController::new(id, before), FogController::new(id, now));
        } else if let Some(sky) = self.sky.as_mut().filter(|_| now.class() == "sky_camera") {
            sky.params
                .follow(parse_fog_params(before), parse_fog_params(now));
        }
    }

    pub fn new(world: &World) -> Self {
        let mut controllers = Vec::new();
        let mut sky = None;
        for (id, entity) in world.entities.iter().enumerate() {
            match entity.class() {
                "env_fog_controller" => controllers.push(FogController::new(id, entity)),
                "sky_camera" if sky.is_none() => {
                    let params = parse_fog_params(entity);
                    let scale = number_or(entity, "scale", 16.);
                    sky = Some(SkyFog { scale, params });
                }
                _ => {}
            }
        }
        let active = Self::default_controller_index(&controllers);
        Self {
            controllers,
            active,
            sky,
        }
    }

    /// The last master, else the first (`CFogSystem::LevelInitPostEntity`).
    fn default_controller_index(controllers: &[FogController]) -> Option<usize> {
        controllers
            .iter()
            .rposition(|c| c.master)
            .or_else(|| (!controllers.is_empty()).then_some(0))
    }

    /// Commits any pending transition targets into `params` and clears the transition.
    fn commit_transition(params: &mut FogParams, tr: &mut FogTransition) {
        if tr.changed & CHANGE_PRIMARY != 0 {
            params.color_primary = tr.color_primary_lerp_to;
        }
        if tr.changed & CHANGE_SECONDARY != 0 {
            params.color_secondary = tr.color_secondary_lerp_to;
        }
        if tr.changed & CHANGE_START != 0 {
            params.start = tr.start_lerp_to;
        }
        if tr.changed & CHANGE_END != 0 {
            params.end = tr.end_lerp_to;
        }
        tr.changed = 0;
        tr.lerp_end_time = None;
    }

    /// Commits finished `StartFogTransition` lerps (SDK `CFogController::SetLerpValues`).
    pub fn step(&mut self, time: f64) {
        for controller in &mut self.controllers {
            if let Some(end_time) = controller.transition.lerp_end_time {
                if time >= end_time {
                    Self::commit_transition(&mut controller.params, &mut controller.transition);
                }
            }
        }
    }

    /// Resolves world fog parameters for `forward_source` (Source coordinates) at `time`.
    pub fn world_sample(&self, forward_source: Vec3, time: f64, hdr: bool) -> Option<ResolvedFog> {
        let controller = self.active.and_then(|idx| self.controllers.get(idx))?;
        if !controller.params.enable {
            return None;
        }
        let [mut primary, mut secondary] = controller.params.colors(hdr);
        let mut start = controller.params.start;
        let mut end = controller.params.end;
        let tr = &controller.transition;
        if let Some(lerp_end) = tr.lerp_end_time {
            if tr.duration > 0. && time < lerp_end {
                let pct = (1. - (lerp_end - time) as f32 / tr.duration).clamp(0., 1.);
                if tr.changed & CHANGE_PRIMARY != 0 {
                    primary = std::array::from_fn(|i| {
                        lerp_byte(primary[i], tr.color_primary_lerp_to[i], pct)
                    });
                }
                if tr.changed & CHANGE_SECONDARY != 0 {
                    secondary = std::array::from_fn(|i| {
                        lerp_byte(secondary[i], tr.color_secondary_lerp_to[i], pct)
                    });
                }
                if tr.changed & CHANGE_START != 0 {
                    start += (tr.start_lerp_to - start) * pct;
                }
                if tr.changed & CHANGE_END != 0 {
                    end += (tr.end_lerp_to - end) * pct;
                }
            }
        }
        let color_srgb = blend_bytes_to_srgb(
            primary,
            secondary,
            controller.params.dir_primary,
            controller.params.blend,
            forward_source,
        );
        Some(ResolvedFog {
            color_srgb,
            start,
            end,
            max_density: controller.params.max_density,
            radial: controller.params.radial,
            farz: (controller.farz > 0.).then_some(controller.farz),
        })
    }

    /// Resolves 3D-skybox fog parameters scaled into sky-camera space (`viewrender.cpp:4822-4829`).
    pub fn sky_sample(&self, forward_source: Vec3, hdr: bool) -> Option<ResolvedFog> {
        let sky = self.sky.as_ref()?;
        if !sky.params.enable {
            return None;
        }
        let inv_scale = if sky.scale > 0. { 1. / sky.scale } else { 1. };
        let [primary, secondary] = sky.params.colors(hdr);
        let color_srgb = blend_bytes_to_srgb(
            primary,
            secondary,
            sky.params.dir_primary,
            sky.params.blend,
            forward_source,
        );
        Some(ResolvedFog {
            color_srgb,
            start: sky.params.start * inv_scale,
            end: sky.params.end * inv_scale,
            max_density: sky.params.max_density,
            radial: sky.params.radial,
            farz: None,
        })
    }

    /// Switches active fog controller via `player` `SetFogController` input.
    pub fn select_by_name(&mut self, name: &str) -> bool {
        if name.is_empty() {
            self.active = Self::default_controller_index(&self.controllers);
            return true;
        }
        if let Some(index) = self
            .controllers
            .iter()
            .position(|c| c.targetname.eq_ignore_ascii_case(name))
        {
            self.active = Some(index);
            return true;
        }
        false
    }

    /// Handles `env_fog_controller` inputs (`fogcontroller.cpp:33-48`).
    pub fn input(
        &mut self,
        entity: usize,
        input: &str,
        parameter: &str,
        value: f32,
        time: f64,
    ) -> bool {
        let Some(controller) = self.controllers.iter_mut().find(|c| c.entity == entity) else {
            return false;
        };
        match input {
            "turnon" => controller.params.enable = true,
            "turnoff" => controller.params.enable = false,
            "setstartdist" => controller.params.start = value,
            "setenddist" => controller.params.end = value,
            "setmaxdensity" => controller.params.max_density = value.clamp(0., 1.),
            "setcolor" => {
                controller.params.color_primary =
                    parse_color_bytes(parameter, controller.params.color_primary);
            }
            "setcolorsecondary" => {
                controller.params.color_secondary =
                    parse_color_bytes(parameter, controller.params.color_secondary);
            }
            "setfarz" => controller.farz = value,
            "setangles" => {
                if let Some(angles) = parse_vec3(parameter) {
                    controller.params.dir_primary =
                        neg_forward_from_angles(angles).normalize_or_zero();
                }
            }
            "setradial" => controller.params.radial = value != 0.,
            "setcolorlerpto" => {
                controller.transition.changed |= CHANGE_PRIMARY;
                controller.transition.color_primary_lerp_to =
                    parse_color_bytes(parameter, controller.transition.color_primary_lerp_to);
            }
            "setcolorsecondarylerpto" => {
                controller.transition.changed |= CHANGE_SECONDARY;
                controller.transition.color_secondary_lerp_to =
                    parse_color_bytes(parameter, controller.transition.color_secondary_lerp_to);
            }
            "setstartdistlerpto" => {
                controller.transition.changed |= CHANGE_START;
                controller.transition.start_lerp_to = value;
            }
            "setenddistlerpto" => {
                controller.transition.changed |= CHANGE_END;
                controller.transition.end_lerp_to = value;
            }
            "startfogtransition" => {
                if controller.transition.duration <= 0. {
                    Self::commit_transition(&mut controller.params, &mut controller.transition);
                } else {
                    controller.transition.lerp_end_time =
                        Some(time + f64::from(controller.transition.duration));
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Scene;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn parses_master_fog_controller_and_use_angles() {
        let world = World {
            name: "d1_trainstation_02".into(),
            entities: vec![
                entity(&[
                    ("classname", "env_fog_controller"),
                    ("targetname", "fog_first"),
                    ("fogenable", "1"),
                    ("fogcolor", "10 20 30"),
                ]),
                entity(&[
                    ("classname", "env_fog_controller"),
                    ("targetname", "fog_master"),
                    ("spawnflags", "1"),
                    ("fogenable", "1"),
                    ("fogblend", "1"),
                    ("fogcolor", "200 100 0"),
                    ("fogcolor2", "0 100 200"),
                    ("use_angles", "1"),
                    ("angles", "0 90 0"),
                    ("fogstart", "512"),
                    ("fogend", "20000"),
                    ("fogmaxdensity", "0.8"),
                    ("farz", "4096"),
                ]),
            ],
            ..Default::default()
        };
        let fog = FogState::new(&world);
        assert_eq!(fog.active, Some(1));
        // angles 0 90 0 -> forward +Y -> dir_primary -Y
        let aligned = fog.world_sample(Vec3::NEG_Y, 0., true).unwrap();
        assert_eq!(aligned.color_srgb, [200. / 255., 100. / 255., 0.]);
        assert_eq!(aligned.start, 512.);
        assert_eq!(aligned.end, 20000.);
        assert!((aligned.max_density - 0.8).abs() < 1e-6);
        assert_eq!(aligned.farz, Some(4096.));
        // Only a map that says so has its distances measured from the eye.
        assert!(!aligned.radial);

        let opposite = fog.world_sample(Vec3::Y, 0., true).unwrap();
        assert_eq!(opposite.color_srgb, [0., 100. / 255., 200. / 255.]);

        let perp = fog.world_sample(Vec3::X, 0., true).unwrap();
        assert!((perp.color_srgb[0] - 100. / 255.).abs() < 1e-5);
        assert!((perp.color_srgb[2] - 100. / 255.).abs() < 1e-5);
    }

    #[test]
    fn sky_camera_scales_range_and_blends_directionally() {
        let ep1 = World {
            name: "test_sky".into(),
            entities: vec![entity(&[
                ("classname", "sky_camera"),
                ("scale", "16"),
                ("fogenable", "1"),
                ("fogblend", "1"),
                ("fogcolor", "222 169 69"),
                ("fogcolor2", "72 80 98"),
                ("fogdir", "1 0 0"),
                ("fogstart", "10000"),
                ("fogend", "100000"),
            ])],
            ..Default::default()
        };
        let ep1_fog = FogState::new(&ep1);
        let prim = ep1_fog.sky_sample(Vec3::X, true).unwrap();
        assert!((prim.start - 625.).abs() < 1e-4);
        assert!((prim.end - 6250.).abs() < 1e-4);
        assert!((prim.color_srgb[0] - 222. / 255.).abs() < 1e-5);
        let sec = ep1_fog.sky_sample(Vec3::NEG_X, true).unwrap();
        assert!((sec.color_srgb[0] - 72. / 255.).abs() < 1e-5);
    }

    #[test]
    fn hdr_takes_the_colours_a_map_gives_it_and_black_is_none() {
        // d2_coast_05's controller: an HDR colour, but none for the other direction.
        let world = World {
            entities: vec![entity(&[
                ("classname", "env_fog_controller"),
                ("fogenable", "1"),
                ("fogblend", "1"),
                ("fogradial", "1"),
                ("fogdir", "1 0 0"),
                ("fogcolor", "189 202 201"),
                ("fogcolor2", "104 119 130"),
                ("fogcolor_hdr", "136 143 148"),
                ("fogcolor2_hdr", "0 0 0"),
            ])],
            ..Default::default()
        };
        let fog = FogState::new(&world);
        let color = |forward, hdr| {
            let sample = fog.world_sample(forward, 0., hdr).unwrap();
            assert!(sample.radial);
            sample.color_srgb.map(|c| (c * 255.).round())
        };
        assert_eq!(color(Vec3::X, true), [136., 143., 148.]);
        assert_eq!(color(Vec3::X, false), [189., 202., 201.]);
        assert_eq!(color(Vec3::NEG_X, true), [104., 119., 130.]);
    }

    #[test]
    fn controller_inputs_transition_and_player_switch() {
        let world = World {
            name: "test".into(),
            entities: vec![
                entity(&[
                    ("classname", "env_fog_controller"),
                    ("targetname", "fog_a"),
                    ("fogenable", "1"),
                    ("fogcolor", "0 0 0"),
                    ("fogstart", "100"),
                    ("fogend", "1000"),
                    ("foglerptime", "2"),
                ]),
                entity(&[
                    ("classname", "env_fog_controller"),
                    ("targetname", "fog_b"),
                    ("fogenable", "0"),
                    ("fogcolor", "255 0 0"),
                    ("fogstart", "50"),
                    ("fogend", "500"),
                ]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.fog.world_sample(Vec3::X, 0., true).is_some());

        assert!(scene.send_named("fog_a", "SetColorLerpTo", "200 100 50", 0.));
        assert!(scene.send_named("fog_a", "SetStartDistLerpTo", "300", 0.));
        assert!(scene.send_named("fog_a", "SetEndDistLerpTo", "3000", 0.));
        assert!(scene.send_named("fog_a", "StartFogTransition", "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        scene.tick(&world, Vec3::ZERO, 1.0);
        let mid = scene.fog.world_sample(Vec3::X, scene.time, true).unwrap();
        assert!((mid.start - 200.).abs() < 1.);
        assert!((mid.end - 2000.).abs() < 5.);
        assert!((mid.color_srgb[0] - 100. / 255.).abs() < 0.02);

        scene.tick(&world, Vec3::ZERO, 1.1);
        let done = scene.fog.world_sample(Vec3::X, scene.time, true).unwrap();
        assert!((done.start - 300.).abs() < 1e-4);
        assert!((done.end - 3000.).abs() < 1e-4);

        assert!(scene.send_named("!player", "SetFogController", "fog_b", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert!(scene.fog.world_sample(Vec3::X, scene.time, true).is_none());

        assert!(scene.send_named("fog_b", "TurnOn", "", 0.));
        assert!(scene.send_named("fog_b", "SetColor", "10 20 30", 0.));
        assert!(scene.send_named("fog_b", "SetColorSecondary", "40 50 60", 0.));
        assert!(scene.send_named("fog_b", "SetStartDist", "10", 0.));
        assert!(scene.send_named("fog_b", "SetEndDist", "20", 0.));
        assert!(scene.send_named("fog_b", "SetMaxDensity", "0.5", 0.));
        assert!(scene.send_named("fog_b", "SetFarZ", "8192", 0.));
        assert!(scene.send_named("fog_b", "SetRadial", "0", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        let b = scene.fog.world_sample(Vec3::X, scene.time, true).unwrap();
        assert_eq!(b.start, 10.);
        assert_eq!(b.end, 20.);
        assert!((b.max_density - 0.5).abs() < 1e-6);
        assert_eq!(b.farz, Some(8192.));
        assert!(!b.radial);
    }

    #[test]
    fn changed_fog_keeps_what_inputs_made_of_the_rest() {
        let fog = |name: &str, color: &str, end: &str| {
            entity(&[
                ("classname", "env_fog_controller"),
                ("targetname", name),
                ("fogenable", "1"),
                ("fogcolor", color),
                ("fogend", end),
                ("foglerptime", "2"),
            ])
        };
        let sky = |end: &str| {
            entity(&[
                ("classname", "sky_camera"),
                ("fogenable", "1"),
                ("fogend", end),
            ])
        };
        let mut world = World {
            entities: vec![
                fog("a", "0 0 0", "1000"),
                fog("b", "9 9 9", "50"),
                sky("160"),
            ],
            ..Default::default()
        };
        let mut state = FogState::new(&world);
        state.select_by_name("b");
        assert!(state.input(1, "setstartdist", "7", 7., 0.));
        assert!(state.input(1, "setcolorlerpto", "0 0 255", 0., 0.));
        assert!(state.input(1, "setenddistlerpto", "90", 90., 0.));
        assert!(state.input(1, "startfogtransition", "", 0., 0.));
        let change = |world: &mut World, state: &mut FogState, id: usize, now: Entity| {
            let before = std::mem::replace(&mut world.entities[id], now);
            state.follow(world, id, &before);
        };
        change(&mut world, &mut state, 1, fog("b", "255 0 0", "50"));
        let half = state.world_sample(Vec3::X, 1., true).unwrap();
        assert_eq!(half.color_srgb, [1., 0., 0.], "the map's, at once");
        assert_eq!((half.start, half.end), (7., 70.), "still on its way");
        change(&mut world, &mut state, 2, sky("320"));
        assert_eq!(state.sky_sample(Vec3::X, true).unwrap().end, 20.);
        // One that goes leaves the choice as it is, unless it was the one in use.
        state.remove(0);
        assert_eq!(state.world_sample(Vec3::X, 1., true).unwrap().start, 7.);
        state.remove(1);
        assert_eq!(state.world_sample(Vec3::X, 1., true), None);
        state.spawn_one(&world, 0);
        assert_eq!(state.world_sample(Vec3::X, 1., true).unwrap().end, 1000.);
    }
}
