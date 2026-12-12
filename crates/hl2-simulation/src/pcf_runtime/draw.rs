//! render_animated_sprites: one quad per live particle, its sheet frame chosen by age, laid
//! out by the renderer's SpriteCard orientation (Source SDK
//! `materialsystem/stdshaders/spritecard_vsxx.fxc`): 0 faces the camera, 1 turns about
//! world Z (its right axis yawed by the particle's yaw, fading out within twice its radius
//! of the eye), 2 lies flat on the ground. The particle's roll turns the quad in its plane.
use super::{material_name, smooth, Instance, Library, Particle, Runtime, View};
use crate::projectile_visuals::Quad;
use glam::Vec3;
use source_assets::pcf::Operator;
use source_assets::vtf::SheetSequence;

/// How one system's renderer lays out and animates its sprites.
struct Layout<'a> {
    material: String,
    orientation: i32,
    rate: f32,
    /// "use animation rate as FPS": `rate` is frames per second, else cycles per life.
    fps: bool,
    sheet: Option<&'a Vec<SheetSequence>>,
    fade: Option<(f32, f32)>,
    overbright: f32,
}

impl Runtime {
    /// The quads of every running effect, one-shots included.
    pub fn draw(&self, view: &View, library: &Library) -> Vec<Quad> {
        let mut quads = Vec::new();
        let instances = self.effects.values().chain(&self.one_shots);
        for effect in instances {
            draw_instance(&effect.instance, view, library, &mut quads);
        }
        quads
    }
}

fn layout<'a>(instance: &Instance, library: &'a Library) -> Option<Layout<'a>> {
    let def = library.systems.get(&instance.system)?;
    let material = def.material.as_deref().map(material_name)?;
    let renderer: Option<&Operator> = def
        .renderers
        .iter()
        .find(|r| r.function == "render_animated_sprites");
    Some(Layout {
        orientation: renderer
            .and_then(|r| r.int("orientation_type"))
            .unwrap_or(0),
        rate: renderer
            .and_then(|r| r.float("animation rate"))
            .unwrap_or(1.),
        fps: renderer
            .and_then(|r| r.int("use animation rate as FPS"))
            .unwrap_or(0)
            != 0,
        sheet: library.sheets.get(&material),
        fade: library.fade_size.get(&material).copied(),
        overbright: library.overbright(&material),
        material,
    })
}

fn draw_instance(instance: &Instance, view: &View, library: &Library, quads: &mut Vec<Quad>) {
    for child in &instance.children {
        draw_instance(child, view, library, quads);
    }
    let Some(layout) = layout(instance, library) else {
        return;
    };
    let t = instance.time - instance.delay;
    // Far particles first (alpha blending).
    let mut order: Vec<&Particle> = instance.particles.iter().collect();
    order.sort_by(|a, b| {
        b.position
            .distance_squared(view.eye)
            .total_cmp(&a.position.distance_squared(view.eye))
    });
    for p in order {
        let rect = frame(&layout, p, (t - p.created).max(0.));
        let (right, up, near) = axes(view, p, layout.orientation);
        let (s, c) = p.rotation.to_radians().sin_cos();
        let r = (right * c + up * s) * p.radius;
        let u = (up * c - right * s) * p.radius;
        let (mut u0, v0, mut u1, v1) = (rect[0], rect[1], rect[2], rect[3]);
        if p.flip {
            std::mem::swap(&mut u0, &mut u1);
        }
        // SpriteCard $OVERBRIGHTFACTOR scales the colour (clamped to the vertex colour's
        // range).
        let color = ((p.color * layout.overbright).clamp(Vec3::ZERO, Vec3::ONE) * 255.).round();
        let alpha = p.alpha.clamp(0., 1.) * screen_fade(view, p, layout.fade) * near;
        quads.push(Quad {
            material: layout.material.clone(),
            positions: [
                p.position - r - u,
                p.position - r + u,
                p.position + r + u,
                p.position + r - u,
            ],
            color: [
                color.x as u8,
                color.y as u8,
                color.z as u8,
                (alpha * 255.).round() as u8,
            ],
            uv: [[u0, v1], [u0, v0], [u1, v0], [u1, v1]],
        });
    }
}

/// The sheet rectangle for a particle `age` seconds old.
fn frame(layout: &Layout, p: &Particle, age: f32) -> [f32; 4] {
    let sheet = layout.sheet;
    let Some(seq) = sheet.and_then(|s| s.get(p.sequence % s.len().max(1))) else {
        return [0., 0., 1., 1.];
    };
    let n = seq.frames.len().max(1);
    let cycle = if layout.fps {
        age * layout.rate / n as f32
    } else {
        age / p.life.max(1e-3) * layout.rate
    };
    let frac = if seq.clamp {
        cycle.min(0.999)
    } else {
        cycle.fract()
    };
    let frame = ((frac * n as f32) as usize).min(n - 1);
    seq.frames
        .get(frame)
        .and_then(|f| f.images.first())
        .copied()
        .unwrap_or([0., 0., 1., 1.])
}

/// The quad's right and up axes for the orientation, and the near fade (orientation 1).
pub(super) fn axes(view: &View, p: &Particle, orientation: i32) -> (Vec3, Vec3, f32) {
    match orientation {
        1 => {
            let to = p.position - view.eye;
            let distance = to.length();
            let right = Vec3::Z.cross(to).normalize_or(Vec3::X);
            let (s, c) = p.yaw.to_radians().sin_cos();
            let right = Vec3::new(right.x * c + right.y * s, right.y * c - right.x * s, 0.);
            // Closer than half its radius the shader collapses the sprite; within twice
            // its radius it fades by smoothstep(radius / 2, radius, distance).
            let near = if distance < p.radius * 2. {
                let f = (distance - p.radius * 0.5) / (p.radius * 0.5).max(1e-3);
                smooth(f.clamp(0., 1.))
            } else {
                1.
            };
            (right, Vec3::Z, near)
        }
        // pos + radius x (y1, x1, 0): the quad's horizontal corner offset runs along Y.
        2 => (Vec3::Y, Vec3::X, 1.),
        _ => {
            let right = view.direction.cross(Vec3::Z).normalize_or(Vec3::Y);
            (right, right.cross(view.direction).normalize_or(Vec3::Z), 1.)
        }
    }
}

/// SpriteCard's size fade: 1 while the radius is under `start` times the eye distance, 0
/// past `end`, linear between.
fn screen_fade(view: &View, p: &Particle, fade: Option<(f32, f32)>) -> f32 {
    let Some((start, end)) = fade else {
        return 1.;
    };
    let size = p.radius / p.position.distance(view.eye).max(1.);
    1. - ((size - start) / (end - start).max(1e-3)).clamp(0., 1.)
}
