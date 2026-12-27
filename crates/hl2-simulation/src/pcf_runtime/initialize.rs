//! The initializers: what a new particle starts with.
use super::{lerp, noise, paths, point_number, Frame, Particle, Runtime};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem};
use source_assets::vtf::SheetSequence;

type Sheet<'a> = Option<&'a Vec<SheetSequence>>;

impl Particle {
    /// A particle with nothing but a place and a time.
    pub(super) fn new(position: Vec3, created: f32) -> Self {
        Self {
            position,
            previous: position,
            created,
            life: 1.,
            radius: 5.,
            initial_radius: 5.,
            rotation: 0.,
            color: Vec3::ONE,
            initial_color: Vec3::ONE,
            alpha: 1.,
            initial_alpha: 1.,
            sequence: 0,
            flip: false,
            seed: 0,
            yaw: 0.,
            trail: 0.1,
        }
    }
}

/// A particle being made: its speed is only known once every initializer has run.
struct New {
    p: Particle,
    velocity: Vec3,
    /// How many the system made before it.
    made: u32,
}

/// A number between two of an operator's, by a random one raised to its exponent.
fn between(op: &Operator, [low, high]: [&str; 2], defaults: [f32; 2], r: f32) -> f32 {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    lerp(get(low, defaults[0]), get(high, defaults[1]), r)
}

fn on(op: &Operator, name: &str) -> bool {
    op.int(name).unwrap_or(0) != 0
}

impl Runtime {
    pub(super) fn initialize(
        &mut self,
        def: &ParticleSystem,
        frame: &Frame,
        made: u32,
        sheet: Sheet,
    ) -> Particle {
        let [r, g, b, a] = def.color.unwrap_or([255; 4]).map(|c| f32::from(c) / 255.);
        let mut new = New {
            p: Particle {
                radius: def.radius.unwrap_or(5.),
                color: Vec3::new(r, g, b),
                alpha: a,
                seed: (self.random() * u32::MAX as f32) as u32,
                ..Particle::new(frame.point(0).origin, frame.t)
            },
            velocity: Vec3::ZERO,
            made,
        };
        // Initializers run in order; `remap initial scalar` reads fields set before it.
        for op in &def.initializers {
            let r = self.random();
            let known = looks(op, r, &mut new.p, (sheet, frame.light))
                || self.places(op, r, &mut new, frame)
                || self.remaps(op, &mut new, frame);
            if !known {
                self.unsupported(&op.function);
            }
        }
        let New {
            mut p, velocity, ..
        } = new;
        p.previous = p.position - velocity * frame.dt;
        p.initial_radius = p.radius;
        p.initial_color = p.color;
        p.initial_alpha = p.alpha;
        p
    }

    /// The initializers that give a place or a speed; false for any other.
    fn places(&mut self, op: &Operator, r: f32, new: &mut New, frame: &Frame) -> bool {
        let point = frame.point_of(op);
        let p = &mut new.p;
        match op.function.as_str() {
            "Position on Model Random" => p.position = self.on_model(op, r, frame),
            "Position Within Sphere Random" => {
                let (off, speed) = self.in_sphere(op, r, point.rotation);
                p.position = point.origin + off;
                new.velocity += speed;
            }
            "Position Within Box Random" => {
                let corner = |name: &str| op.vector(name).unwrap_or_default();
                let off = self.random_between(corner("min"), corner("max"));
                p.position = point.origin + off;
            }
            "Position Along Path Sequential" => {
                p.position = paths::sequential(op, p, new.made, frame);
                let most = op.float("maximum distance").unwrap_or(0.);
                p.position += self.random_between(Vec3::splat(-most), Vec3::splat(most));
            }
            "Position Modify Offset Random" => {
                let corner = |name: &str| op.vector(name).unwrap_or_default();
                let mut offset = self.random_between(corner("offset min"), corner("offset max"));
                if on(op, "offset in local space 0/1") {
                    offset = point.rotation * offset;
                }
                if on(op, "offset proportional to radius 0/1") {
                    offset *= p.radius;
                }
                p.position += offset;
            }
            "Position Modify Warp Random" => {
                let warp = self.warp(op, frame.t);
                let turn = if on(op, "local coordinate space") {
                    point.rotation
                } else {
                    glam::Quat::IDENTITY
                };
                let off = turn.inverse() * (p.position - point.origin);
                p.position = point.origin + turn * (off * warp);
            }
            "Velocity Noise" => {
                let part = noise::draw_vector(op, p.position, frame.t);
                let low = op.vector("output minimum").unwrap_or_default();
                let high = op.vector("output maximum").unwrap_or_default();
                let velocity = low + (high - low) * part;
                new.velocity += if on(op, "Apply Velocity in Local Space (0/1)") {
                    point.rotation * velocity
                } else {
                    velocity
                };
            }
            _ => return false,
        }
        true
    }

    /// Position Modify Warp Random: how much farther out a particle starts, on each axis. With a
    /// transition time the size goes from the first to the second instead.
    fn warp(&mut self, op: &Operator, t: f32) -> Vec3 {
        let size = |name: &str| op.vector(name).unwrap_or(Vec3::ONE);
        let (mut from, mut to) = (size("warp min"), size("warp max"));
        let start = op.float("warp transition start time").unwrap_or(0.);
        let time = op.float("warp transition time (treats min/max as start/end sizes)");
        let time = time.unwrap_or(0.);
        if time <= 0. {
            return self.random_between(from, to);
        }
        if on(op, "reverse warp (0/1)") {
            std::mem::swap(&mut from, &mut to);
        }
        from.lerp(to, ((t - start) / time).clamp(0., 1.))
    }

    /// Position on Model Random: CParticleSystemQuery::
    /// GetRandomPointsOnControllingObjectHitBox (SDK particlesystemquery.cpp):
    /// the best of tries + 1 candidates (at least 6 with a direction bias),
    /// each a random hitbox point with u, v, w in [1 - scale, scale]; goodness
    /// = U(0, 72) + dot(point - CP, bias), + 1000 inside the model ("force to
    /// be inside model" is the try count). The model's world bounds stand in
    /// for its hitboxes (one box; point-in-model = inside the bounds).
    fn on_model(&mut self, op: &Operator, r: f32, frame: &Frame) -> Vec3 {
        let tries = op.int("force to be inside model").unwrap_or(0).max(0) as usize;
        let scale = op.float("hitbox scale").unwrap_or(1.);
        let bias = op.vector("direction bias").unwrap_or_default();
        let tries = if bias.length_squared() > 1e-8 {
            tries.max(5)
        } else {
            tries
        };
        let (low, high) = frame.model;
        let mut best = (f32::MIN, (low + high) * 0.5);
        for attempt in 0..=tries {
            let mut uvw = [0f32; 3];
            for (i, value) in uvw.iter_mut().enumerate() {
                let draw = if attempt == 0 && i == 0 {
                    r
                } else {
                    self.random()
                };
                *value = lerp(1. - scale, scale, draw);
            }
            let point = low + (high - low) * Vec3::from_array(uvw);
            let from = point - frame.point(0).origin;
            let mut goodness = self.random() * 72. + from.dot(bias);
            let inside = uvw.iter().all(|u| (0. ..=1.).contains(u));
            if tries > 0 && inside {
                goodness += 1000.;
            }
            if goodness > best.0 {
                best = (goodness, point);
            }
        }
        best.1
    }

    /// The initializers that make one field of another or of noise; false for any other.
    fn remaps(&mut self, op: &Operator, new: &mut New, frame: &Frame) -> bool {
        let p = &mut new.p;
        match op.function.as_str() {
            "Remap Noise to Scalar" => {
                let part = noise::draw(op, p.position, frame.t);
                let v = between(op, ["output minimum", "output maximum"], [0., 1.], part);
                match op.int("output field").unwrap_or(-1) {
                    3 => p.radius = v,
                    4 => p.rotation = v,
                    7 => p.alpha = v,
                    1 => p.life = v,
                    _ => self.unsupported("Remap Noise to Scalar field"),
                }
            }
            // The particle starts already aged by a part of its life. Runs after the lifetime
            // initializers in every installed system.
            "Lifetime Pre-Age Noise" => {
                let part = noise::draw(op, p.position, frame.t);
                let ages = ["start age minimum", "start age maximum"];
                p.created -= p.life * between(op, ages, [0., 1.], part);
            }
            "remap initial scalar" => self.remap_scalar(op, p, frame),
            "remap scalar to vector" => {
                let Some(f) = self.remapped(op, p, frame) else {
                    return true;
                };
                let low = op.vector("output minimum").unwrap_or_default();
                let high = op.vector("output maximum").unwrap_or(Vec3::ONE);
                let v = low.lerp(high, f);
                let point = frame.point(point_number(op));
                match op.int("output field").unwrap_or(0) {
                    6 => p.color = v,
                    0 if on(op, "use local system") => {
                        p.position = point.origin + point.rotation * v;
                    }
                    0 => p.position = v,
                    _ => self.unsupported("remap scalar to vector field"),
                }
            }
            _ => return false,
        }
        true
    }

    /// How far a particle's input field is between the input's bounds; none outside the part of
    /// the system's life that the operator works in.
    fn remapped(&mut self, op: &Operator, p: &Particle, frame: &Frame) -> Option<f32> {
        let time = |name: &str| op.float(name).filter(|t| *t >= 0.);
        let from = time("emitter lifetime start time (seconds)");
        let until = time("emitter lifetime end time (seconds)");
        if from.is_some_and(|s| frame.t < s) || until.is_some_and(|e| frame.t >= e) {
            return None;
        }
        let input = match op.int("input field").unwrap_or(8) {
            8 => frame.t,
            3 => p.radius,
            7 => p.alpha,
            1 => p.life,
            4 => p.rotation,
            _ => {
                self.unsupported("remap initial scalar input");
                return None;
            }
        };
        let low = op.float("input minimum").unwrap_or(0.);
        let high = op.float("input maximum").unwrap_or(1.);
        Some(((input - low) / (high - low).max(1e-6)).clamp(0., 1.))
    }

    fn remap_scalar(&mut self, op: &Operator, p: &mut Particle, frame: &Frame) {
        let Some(f) = self.remapped(op, p, frame) else {
            return;
        };
        let v = between(op, ["output minimum", "output maximum"], [0., 1.], f);
        let field = match op.int("output field").unwrap_or(3) {
            3 => &mut p.radius,
            7 => &mut p.alpha,
            4 => &mut p.rotation,
            1 => &mut p.life,
            10 => &mut p.trail,
            _ => return self.unsupported("remap initial scalar output"),
        };
        if on(op, "output is scalar of initial random range") {
            *field *= v;
        } else {
            *field = v;
        }
    }
}

/// The initializers of how a particle looks and how long it lives; false for any other.
fn looks(op: &Operator, r: f32, p: &mut Particle, (sheet, light): (Sheet, Vec3)) -> bool {
    let raised = |name: &str| r.powf(op.float(name).unwrap_or(1.));
    match op.function.as_str() {
        "Alpha Random" => {
            let r = raised("alpha_random_exponent");
            p.alpha = between(op, ["alpha_min", "alpha_max"], [255.; 2], r) / 255.;
        }
        "Color Random" => {
            let ends = ["color1", "color2"].map(|name| op.color(name).unwrap_or([255; 4]));
            let mix = |i: usize| lerp(f32::from(ends[0][i]), f32::from(ends[1][i]), r) / 255.;
            // "tint_perc": how far the light around the system colours it.
            let tint = op.float("tint_perc").unwrap_or(0.);
            p.color = Vec3::new(mix(0), mix(1), mix(2)) * Vec3::ONE.lerp(light, tint);
        }
        "Lifetime Random" => {
            let r = raised("lifetime_random_exponent");
            p.life = between(op, ["lifetime_min", "lifetime_max"], [1.; 2], r);
        }
        "lifetime from sequence" => {
            let fps = op.float("Frames Per Second").unwrap_or(30.).max(1e-3);
            if let Some(seq) = sheet.and_then(|s| s.get(p.sequence)) {
                p.life = seq.frames.len() as f32 / fps;
            }
        }
        "Radius Random" => {
            let r = raised("radius_random_exponent");
            p.radius = between(op, ["radius_min", "radius_max"], [1.; 2], r);
        }
        "Rotation Random" => {
            let r = raised("rotation_random_exponent");
            let offsets = ["rotation_offset_min", "rotation_offset_max"];
            p.rotation =
                op.float("rotation_initial").unwrap_or(0.) + between(op, offsets, [0., 360.], r);
        }
        "Rotation Yaw Random" => {
            let r = raised("yaw_random_exponent");
            let offsets = ["yaw_offset_min", "yaw_offset_max"];
            p.yaw = op.float("yaw_initial").unwrap_or(0.) + between(op, offsets, [0., 360.], r);
        }
        "Rotation Yaw Flip Random" => p.flip = r < op.float("Flip Percentage").unwrap_or(0.5),
        "Sequence Random" => {
            let get = |name: &str| op.int(name).unwrap_or(0).max(0);
            let (low, high) = (get("sequence_min"), get("sequence_max"));
            let span = (high - low + 1).max(1) as f32;
            p.sequence = (low + ((r * span) as i32).min(high - low)).max(0) as usize;
        }
        "Trail Length Random" => {
            let r = raised("length_random_exponent");
            p.trail = between(op, ["length_min", "length_max"], [0.1; 2], r);
        }
        // Sets the second sequence (SpriteCard's dual sequence). A quad has one UV rect here, so
        // only the first (Sequence Random) is drawn.
        "Sequence Two Random" => {}
        _ => return false,
    }
    true
}
