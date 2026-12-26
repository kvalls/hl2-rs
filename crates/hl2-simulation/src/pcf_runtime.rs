//! A particle system runtime for installed PCF definitions (`source_assets::pcf`): what burns
//! (C_EntityFlame, env_fire), splashes, a vortigaunt's charges, and the systems that maps place
//! (`info_particle_system`, [`crate::placed_systems`]).
//! The operator code of Source's particle library is not in the SDK (closed particles.lib), so
//! each supported operator follows its PCF parameters' documented meaning and the SDK's particle
//! attributes (public/particles/particles.h: 3 radius, 4 rotation, 7 alpha, 8 creation time, ...).
//! Movement Lock to Bone follows the model's center (no bones yet). Operators that are not
//! supported are counted in [`Diagnostics::unsupported`], not guessed; neither are the SpriteCard's
//! second sequence and frame blending. SpriteCard `$STARTFADESIZE` / `$ENDFADESIZE` fade a sprite
//! out as its height grows from that fraction of the screen height to the other.
mod draw;
mod fire_ops;
mod held;
mod initialize;
mod library;
mod noise;
mod operators;
mod paths;
mod points;
mod splash_ops;
mod strips;
mod vectors;

use glam::Vec3;
pub use held::Playing;
pub use library::{load, material_name, Library};
pub use points::{ControlPoints, Point};
use serde::Serialize;
use source_assets::pcf::{Operator, ParticleSystem};
use std::collections::BTreeMap;
use std::sync::Arc;

/// C_EntityFlame's system.
pub const BURNING_CHARACTER: &str = "burning_character";
/// C_VortigauntChargeToken's and C_VortigauntEffectDispel's.
pub const CHARGE_TOKEN: &str = "vortigaunt_charge_token";
pub const HAND_GLOW: &str = "vortigaunt_hand_glow";

/// Where sprites are seen from: the eye and its forward.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: Vec3,
    pub direction: Vec3,
}

/// The views of a frame: the world's, and the miniature sky's while it is in sight.
#[derive(Clone, Copy, Debug)]
pub struct Views {
    pub world: View,
    pub sky: Option<View>,
    /// Placed systems outside the view need no sprites: nothing else (a monitor) looks at them.
    pub alone: bool,
}

impl From<View> for Views {
    fn from(world: View) -> Self {
        Self {
            world,
            sky: None,
            alone: false,
        }
    }
}

#[derive(Clone, Debug)]
struct Particle {
    position: Vec3,
    previous: Vec3,
    created: f32,
    life: f32,
    radius: f32,
    initial_radius: f32,
    rotation: f32,
    color: Vec3,
    initial_color: Vec3,
    alpha: f32,
    initial_alpha: f32,
    sequence: usize,
    flip: bool,
    /// The particle's random-table index (per-particle randoms of operators).
    seed: u32,
    /// Degrees about world Z (SpriteCard orientation 1).
    yaw: f32,
    /// A trail's length, in seconds of its movement.
    trail: f32,
}

/// One running system and its children.
#[derive(Clone, Debug)]
struct Instance {
    system: Arc<ParticleSystem>,
    time: f32,
    delay: f32,
    emitted: f32,
    /// Instantaneous emitters already fired, by emitter index.
    bursts: u32,
    /// How many particles it ever made.
    made: u32,
    /// The previous step's seconds (0 before the first).
    step: f32,
    /// Its control points this step, where they were the step before, and those a parent's
    /// particles set.
    points: Vec<Point>,
    last: Vec<Vec3>,
    given: Vec<(usize, Vec3)>,
    particles: Vec<Particle>,
    children: Vec<Instance>,
}

#[derive(Clone, Debug)]
struct Effect {
    instance: Instance,
    points: ControlPoints,
    stopped: bool,
    /// Seconds left before the effect sleeps unseen (`time to sleep when not drawn`).
    awake: f32,
    /// A map's own system: only drawn where it is in view.
    placed: bool,
    /// It stands in the miniature sky.
    sky: bool,
    /// What its particles and control points take up since the last step.
    bounds: (Vec3, Vec3),
    /// Some of its colours take on the light around it.
    tinted: bool,
    /// Where that light was last looked up, and the light, as the screen shows it.
    light: Option<(Vec3, Vec3)>,
    /// The scene still plays it this frame.
    wanted: bool,
}

#[derive(Default, Serialize)]
pub struct Diagnostics {
    pub effects: usize,
    pub particles: usize,
    pub unsupported: BTreeMap<String, u32>,
    /// Materials that the sprites cannot show.
    pub not_drawn: std::collections::BTreeSet<String>,
}

/// The running effects, keyed by owner (an entity id).
#[derive(Default)]
pub struct Runtime {
    effects: BTreeMap<usize, Effect>,
    /// DispatchParticleEffect's ownerless effects, removed once spent.
    one_shots: Vec<Effect>,
    rng: u64,
    pub diagnostics: Diagnostics,
}

/// What a system's operators work with in one step.
struct Frame<'a> {
    /// The system's age and the step's seconds.
    t: f32,
    dt: f32,
    /// This step's seconds over the last one's.
    ratio: f32,
    points: &'a [Point],
    last: &'a [Vec3],
    /// The model's world bounds.
    model: (Vec3, Vec3),
    /// The light around the effect (gamma, at most 1).
    light: Vec3,
}

/// What all systems of an effect share in one step.
#[derive(Clone, Copy)]
struct Around {
    model: (Vec3, Vec3),
    light: Vec3,
    stopped: bool,
}

impl Frame<'_> {
    /// A control point; the system's own place stands in for one that nobody set.
    fn point(&self, number: usize) -> Point {
        let set = self.points.get(number).filter(|p| p.set);
        set.or(self.points.first()).copied().unwrap_or_default()
    }
    /// The control point an operator names.
    fn point_of(&self, op: &Operator) -> Point {
        self.point(point_number(op))
    }
    /// How far a control point went since the last step.
    fn moved(&self, number: usize) -> Vec3 {
        let number = if self.points.get(number).is_some_and(|p| p.set) {
            number
        } else {
            0
        };
        let last = self.last.get(number);
        last.map_or(Vec3::ZERO, |last| self.point(number).origin - *last)
    }
}

/// The control point an operator works with.
fn point_number(op: &Operator) -> usize {
    let number = (op.int("control_point_number")).or_else(|| op.int("control point number"));
    number.unwrap_or(0).max(0) as usize
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// The particle library's bias (retail C_OP_InterpolateRadius / C_OP_FadeOut: InitParams
/// stores 1/bias - 2, Operate divides x by (1 - x) * that + 1; bias 0 means 0.5).
fn bias(x: f32, amount: f32) -> f32 {
    let amount = if amount == 0. { 0.5 } else { amount };
    x / ((1. / amount - 2.) * (1. - x) + 1.)
}
/// A per-particle random in [0, 1) for one operator (the library's random table indexed
/// by the particle's seed plus the operator's offset).
fn particle_random(seed: u32, operator: usize) -> f32 {
    let mut x = seed ^ (operator as u32).wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}
fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

/// How strongly an operator works at `t` (the SDK's DmeParticleFunction keys "operator start
/// fadein" to "operator end fadeout"): it comes in and goes out between those times, which are
/// parts of a period where "operator fade oscillate" gives one, else seconds.
fn strength(op: &Operator, t: f32) -> f32 {
    let get = |name: &str| op.float(name).unwrap_or(0.);
    let (out_start, out_end) = (get("operator start fadeout"), get("operator end fadeout"));
    let (in_start, in_end) = (get("operator start fadein"), get("operator end fadein"));
    if out_start <= 0. && out_end <= 0. && in_start <= 0. && in_end <= 0. {
        return 1.;
    }
    let period = get("operator fade oscillate");
    let t = if period > 0. { (t / period).fract() } else { t };
    if t < in_start {
        0.
    } else if t < in_end {
        (t - in_start) / (in_end - in_start)
    } else if out_start <= 0. || t < out_start {
        1.
    } else if t < out_end {
        1. - (t - out_start) / (out_end - out_start)
    } else {
        0.
    }
}

impl Runtime {
    fn random(&mut self) -> f32 {
        self.rng = self
            .rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }
    /// A random point between two corners.
    fn random_between(&mut self, low: Vec3, high: Vec3) -> Vec3 {
        let [x, y, z] = [(); 3].map(|()| self.random());
        low + (high - low) * Vec3::new(x, y, z)
    }
    /// The systems the scene plays this frame, one per key: a new one starts, one that is gone or
    /// stopped emits no more and its live particles finish.
    pub fn play<'a>(
        &mut self,
        playing: impl Iterator<Item = Playing<'a>>,
        library: &Library,
        light: &dyn Fn(Vec3) -> Vec3,
    ) {
        for effect in self.effects.values_mut() {
            effect.wanted = false;
        }
        for p in playing {
            if p.stopped {
                self.follow(p.key, p.points);
                continue;
            }
            self.start(p.key, p.system, p.points, library);
            if let Some(effect) = self.effects.get_mut(&p.key) {
                effect.wanted = true;
                (effect.placed, effect.sky) = (p.placed, p.sky);
            }
        }
        for effect in self.effects.values_mut().filter(|e| !e.wanted) {
            effect.stopped = true;
        }
        for effect in self.effects.values_mut().chain(&mut self.one_shots) {
            effect.relight(light);
        }
    }
    /// Start (or keep) the effect `system` on `owner`; control points follow `points`.
    pub fn start(&mut self, owner: usize, system: &str, points: ControlPoints, library: &Library) {
        if self.follow(owner, points) {
            if let Some(effect) = self.effects.get_mut(&owner).filter(|e| e.stopped) {
                // Starting emission again grants a fresh sleep interval, as at creation.
                effect.awake = library.sleep_time(system);
                effect.stopped = false;
            }
            return;
        }
        if let Some(effect) = Self::effect(library, system, points) {
            self.effects.insert(owner, effect);
        }
    }
    fn effect(library: &Library, system: &str, points: ControlPoints) -> Option<Effect> {
        let instance = Self::instance(library, system, 0.)?;
        Some(Effect {
            tinted: instance.tinted(),
            light: None,
            instance,
            points,
            stopped: false,
            // Init's grace: one sleep interval before an unseen system may sleep.
            awake: library.sleep_time(system),
            placed: false,
            sky: false,
            bounds: points.model,
            wanted: true,
        })
    }
    /// The control points of `owner`'s effect moved; false when it has none any more.
    pub fn follow(&mut self, owner: usize, points: ControlPoints) -> bool {
        let Some(effect) = self.effects.get_mut(&owner) else {
            return false;
        };
        effect.points = points;
        true
    }
    fn instance(library: &Library, system: &str, delay: f32) -> Option<Instance> {
        let system = library.systems.get(system)?;
        let children = system.children.iter();
        Some(Instance {
            system: system.clone(),
            time: 0.,
            delay,
            emitted: 0.,
            bursts: 0,
            made: 0,
            step: 0.,
            points: Vec::new(),
            last: Vec::new(),
            given: Vec::new(),
            particles: Vec::new(),
            children: children
                .filter_map(|(child, delay)| Self::instance(library, child, *delay))
                .collect(),
        })
    }
    /// Stop emitting on `owner` (StopParticleEffects); live particles finish.
    pub fn stop(&mut self, owner: usize) {
        if let Some(effect) = self.effects.get_mut(&owner) {
            effect.stopped = true;
        }
    }
    pub fn active(&self, owner: usize) -> bool {
        self.effects.get(&owner).is_some_and(|e| !e.stopped)
    }
    pub fn owners(&self) -> Vec<usize> {
        self.effects.keys().copied().collect()
    }
    /// Advance every effect by `dt` seconds. As CParticleMgr::BuildParticleSimList, an
    /// effect with live particles sleeps once `views` (None: always seen) have not seen it for
    /// its system's `time to sleep when not drawn`; stopped effects run on to drain.
    pub fn simulate(&mut self, dt: f32, library: &Library, views: Option<&Views>) {
        let mut effects = std::mem::take(&mut self.effects);
        for effect in effects.values_mut() {
            self.step(effect, dt, library, views);
        }
        effects.retain(|_, e| !(e.stopped && Self::empty(&e.instance)));
        self.effects = effects;
        self.simulate_one_shots(dt, library, views);
        let all = self.effects.values().chain(&self.one_shots);
        self.diagnostics.effects = all.clone().count();
        self.diagnostics.particles = all.map(|e| Self::count(&e.instance)).sum();
    }
    fn step(&mut self, effect: &mut Effect, dt: f32, library: &Library, views: Option<&Views>) {
        if views.is_none_or(|v| effect.in_view(v)) {
            effect.awake = library.sleep_time(&effect.instance.system.name);
        } else if effect.awake > 0. {
            effect.awake -= dt;
        } else if !effect.stopped && !Self::empty(&effect.instance) {
            return;
        }
        let points = effect.points;
        self.simulate_instance(
            &mut effect.instance,
            points.all(),
            Around {
                model: points.model,
                light: effect.light.map_or(Vec3::ONE, |(_, light)| light),
                stopped: effect.stopped,
            },
            dt,
            library,
        );
        effect.bounds = effect.instance.bounds(points.model);
    }
    fn empty(instance: &Instance) -> bool {
        instance.particles.is_empty() && instance.children.iter().all(Self::empty)
    }
    fn count(instance: &Instance) -> usize {
        instance.particles.len() + instance.children.iter().map(Self::count).sum::<usize>()
    }
    fn unsupported(&mut self, name: &str) {
        let counts = &mut self.diagnostics.unsupported;
        if let Some(count) = counts.get_mut(name) {
            *count += 1;
        } else {
            counts.insert(name.to_owned(), 1);
        }
    }
    fn simulate_instance(
        &mut self,
        instance: &mut Instance,
        points: &[Point],
        around: Around,
        dt: f32,
        library: &Library,
    ) {
        let def = instance.system.clone();
        instance.take_points(points);
        instance.time += dt;
        let previous = std::mem::replace(&mut instance.step, dt);
        let t = instance.time - instance.delay;
        if t >= 0. {
            let mut particles = std::mem::take(&mut instance.particles);
            points::set_points(&def, &mut instance.points);
            let frame = Frame {
                t,
                dt,
                ratio: if previous > 0. { dt / previous } else { 1. },
                points: &instance.points,
                last: &instance.last,
                model: around.model,
                light: around.light,
            };
            let forces = fire_ops::random_forces(self, &def, t);
            for (index, op) in def.operators.iter().enumerate() {
                self.operate(op, index, &mut particles, &def.forces, forces, &frame);
            }
            held::pull(&def, &mut particles, &frame);
            self.constrain(&def, &mut particles, &frame);
            // Emitters.
            let most = def.max_particles.unwrap_or(1000).max(0) as usize;
            let new = if around.stopped {
                0
            } else {
                let sent = (&mut instance.emitted, &mut instance.bursts);
                self.emit(&def, sent, t, dt)
            };
            let sheet = library.sheet(&def);
            let old = particles.len();
            for _ in 0..new.min(most.saturating_sub(old)) {
                particles.push(self.initialize(&def, &frame, instance.made, sheet));
                instance.made = instance.made.wrapping_add(1);
            }
            self.constrain(&def, &mut particles[old..], &frame);
            instance.particles = particles;
            points::give_points(&def, instance);
        }
        for child in &mut instance.children {
            self.simulate_instance(child, &instance.points, around, dt, library);
        }
        instance.last.clear();
        (instance.last).extend(instance.points.iter().map(|p| p.origin));
    }
}

impl Effect {
    /// Looks up the light around it, again when it went 32 units ("tint update movement
    /// threshold", which no installed system sets otherwise).
    fn relight(&mut self, light: &dyn Fn(Vec3) -> Vec3) {
        let at = self.points.points[0].origin;
        let near = |(last, _): (Vec3, Vec3)| last.distance_squared(at) < 32. * 32.;
        if self.tinted && !self.light.is_some_and(near) {
            let seen = light(at).clamp(Vec3::ZERO, Vec3::ONE).powf(1. / 2.2);
            self.light = Some((at, seen));
        }
    }
    /// The view that sees it: the sky's for what stands in the miniature sky.
    fn view(&self, views: &Views) -> Option<View> {
        if self.sky {
            views.sky
        } else {
            Some(views.world)
        }
    }
    /// Whether the player may see it: within about 70° of the view (as env_steam's emission
    /// gate), with a margin of what it takes up, at least 256 units for rising flames and smoke.
    /// Only puts effects to sleep.
    fn in_view(&self, views: &Views) -> bool {
        self.within(views, 256.)
    }
    fn within(&self, views: &Views, least: f32) -> bool {
        let Some(view) = self.view(views) else {
            return false;
        };
        let (low, high) = if self.placed {
            self.bounds
        } else {
            self.points.model
        };
        let to = (low + high) * 0.5 - view.eye;
        let reach = ((high - low).length() * 0.5).max(least);
        to.dot(view.direction) >= to.length() * 0.34 - reach
    }
}

impl Instance {
    fn tinted(&self) -> bool {
        let mut own = self.system.initializers.iter();
        own.any(|op| op.float("tint_perc").is_some_and(|part| part > 0.))
            || self.children.iter().any(Self::tinted)
    }
    /// Its control points for this step: its parent's, over them those the parent's particles set.
    fn take_points(&mut self, points: &[Point]) {
        self.points.clear();
        self.points.extend_from_slice(points);
        for &(number, at) in &self.given {
            points::set(&mut self.points, number, at);
        }
    }
    /// What it takes up, its children and `around` included.
    fn bounds(&self, around: (Vec3, Vec3)) -> (Vec3, Vec3) {
        let points = self.points.iter().filter(|p| p.set).map(|p| (p.origin, 0.));
        let particles = self.particles.iter().map(|p| (p.position, p.radius));
        let own = points
            .chain(particles)
            .fold(around, |(low, high), (at, radius)| {
                (low.min(at - radius), high.max(at + radius))
            });
        self.children.iter().fold(own, |all, c| c.bounds(all))
    }
}

#[cfg(test)]
mod tests;
