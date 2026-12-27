//! What a system looks like, by each of its renderers. render_animated_sprites: one quad per live
//! particle, its sheet frame chosen by age, laid
//! out by the renderer's SpriteCard orientation (Source SDK
//! `materialsystem/stdshaders/spritecard_vsxx.fxc`): 0 faces the camera, 1 turns about
//! world Z (its right axis yawed by the particle's yaw, fading out within twice its radius
//! of the eye), 2 lies flat on the ground. The particle's roll turns the quad in its plane.
//! The strips are in [`strips`].
use super::{smooth, strips, Instance, Library, Particle, Runtime, View, Views};
use crate::projectile_visuals::Quad;
use glam::Vec3;
use source_assets::pcf::Operator;
use source_assets::vtf::SheetSequence;

/// How one renderer of a system lays out and animates its sprites.
pub(super) struct Layout<'a> {
    pub material: &'a str,
    orientation: i32,
    rate: f32,
    /// "use animation rate as FPS": `rate` is frames per second, else cycles per life.
    fps: bool,
    /// "animation_fit_lifetime": once through the frames in a life.
    fit: bool,
    sheet: Option<&'a Vec<SheetSequence>>,
    fade: Option<(f32, f32)>,
    overbright: f32,
}

impl Runtime {
    /// The quads of every running effect, one-shots included, as one view sees them.
    pub fn draw(&self, view: &View, library: &Library) -> Vec<Quad> {
        let (mut world, mut sky) = (Vec::new(), Vec::new());
        let quads = [&mut world, &mut sky];
        self.draw_layers(&(*view).into(), library, &|_| true, quads);
        world
    }
    /// The quads of the world and those of the miniature sky, in `known` materials.
    pub fn draw_layers(
        &self,
        views: &Views,
        library: &Library,
        known: &dyn Fn(&str) -> bool,
        quads: [&mut Vec<Quad>; 2],
    ) {
        for effect in self.effects.values().chain(&self.one_shots) {
            let unseen = effect.placed && views.alone && !effect.within(views, 0.);
            if let Some(view) = effect.view(views).filter(|_| !unseen) {
                let quads = &mut *quads[usize::from(effect.sky)];
                draw_instance(&effect.instance, &view, (library, known), quads);
            }
        }
    }
}

fn layout<'a>(
    instance: &'a Instance,
    renderer: &Operator,
    library: &'a Library,
) -> Option<Layout<'a>> {
    let material = instance.system.material.as_deref()?;
    let on = |name: &str| renderer.int(name).unwrap_or(0) != 0;
    Some(Layout {
        orientation: renderer.int("orientation_type").unwrap_or(0),
        rate: renderer.float("animation rate").unwrap_or(1.),
        fps: on("use animation rate as FPS"),
        fit: on("animation_fit_lifetime"),
        sheet: library.sheets.get(material),
        fade: library.fade_size.get(material).copied(),
        overbright: library.overbright(material),
        material,
    })
}

fn draw_instance(
    instance: &Instance,
    view: &View,
    (library, known): (&Library, &dyn Fn(&str) -> bool),
    quads: &mut Vec<Quad>,
) {
    for child in &instance.children {
        draw_instance(child, view, (library, known), quads);
    }
    let (def, particles) = (&instance.system, &instance.particles);
    let Some(first) = particles.first() else {
        return;
    };
    if !def.material.as_deref().is_some_and(known) {
        return;
    }
    let most = def.float("maximum draw distance").unwrap_or(100_000.);
    if first.position.distance_squared(view.eye) > most * most {
        return;
    }
    for renderer in &def.renderers {
        let Some(layout) = layout(instance, renderer, library) else {
            return;
        };
        let trails = renderer.function == "render_sprite_trail";
        match renderer.function.as_str() {
            "render_rope" => strips::rope(renderer, &layout, instance, view, library, quads),
            "render_sprite_trail" | "render_animated_sprites" => {
                for p in sorted(particles, view, def.int("Sort particles") != Some(0)) {
                    if trails {
                        strips::trail(renderer, &layout, (instance, p), view, quads);
                    } else {
                        let age = instance.time - instance.delay - p.created;
                        quads.push(card(&layout, p, age.max(0.), view));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Far particles first (alpha blending), or as they were made.
fn sorted<'a>(particles: &'a [Particle], view: &View, sort: bool) -> Vec<&'a Particle> {
    let mut order: Vec<&Particle> = particles.iter().collect();
    if sort {
        order.sort_by(|a, b| {
            let far = |p: &Particle| p.position.distance_squared(view.eye);
            far(b).total_cmp(&far(a))
        });
    }
    order
}

fn card(layout: &Layout, p: &Particle, age: f32, view: &View) -> Quad {
    let rect = layout.frame(p, age);
    let (right, up, near) = axes(view, p, layout.orientation);
    let (s, c) = p.rotation.to_radians().sin_cos();
    let r = (right * c + up * s) * p.radius;
    let u = (up * c - right * s) * p.radius;
    let (mut u0, v0, mut u1, v1) = (rect[0], rect[1], rect[2], rect[3]);
    if p.flip {
        std::mem::swap(&mut u0, &mut u1);
    }
    Quad {
        material: layout.material.to_owned(),
        positions: [
            p.position - r - u,
            p.position - r + u,
            p.position + r + u,
            p.position + r - u,
        ],
        color: color(layout, p, view, near),
        uv: [[u0, v1], [u0, v0], [u1, v0], [u1, v1]],
    }
}

/// A particle's colour. SpriteCard $OVERBRIGHTFACTOR scales it (clamped to the vertex colour's
/// range); close to the eye it fades.
pub(super) fn color(layout: &Layout, p: &Particle, view: &View, near: f32) -> [u8; 4] {
    let color = (p.color * layout.overbright).clamp(Vec3::ZERO, Vec3::ONE);
    let alpha = p.alpha.clamp(0., 1.) * screen_fade(view, p, layout.fade) * near;
    (color.extend(alpha).to_array()).map(|c| (c * 255.).round() as u8)
}

impl Layout<'_> {
    /// The sheet rectangle for a particle `age` seconds old.
    pub(super) fn frame(&self, p: &Particle, age: f32) -> [f32; 4] {
        let sheet = self.sheet;
        let Some(seq) = sheet.and_then(|s| s.get(p.sequence % s.len().max(1))) else {
            return [0., 0., 1., 1.];
        };
        let n = seq.frames.len().max(1);
        let part = age / p.life.max(1e-3);
        let cycle = match (self.fit, self.fps) {
            (true, _) => part,
            (false, true) => age * self.rate / n as f32,
            (false, false) => part * self.rate,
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
