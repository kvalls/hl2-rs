//! The renderers that draw strips and not cards: `render_rope`, one band through a system's
//! particles in the order they were made, and `render_sprite_trail`, a sprite drawn out along
//! each particle's way. Both turn their flat side to the eye.
use super::draw::{color, Layout};
use super::{Instance, Library, Particle, View};
use crate::projectile_visuals::Quad;
use glam::Vec3;
use source_assets::pcf::Operator;

/// One end of a piece of a strip: its middle, half its width across, its place in the texture.
#[derive(Clone, Copy)]
struct End {
    at: Vec3,
    across: Vec3,
    v: f32,
}

fn piece(layout: &Layout, from: End, to: End, [left, right]: [f32; 2], color: [u8; 4]) -> Quad {
    Quad {
        material: layout.material.to_owned(),
        positions: [
            from.at - from.across,
            to.at - to.across,
            to.at + to.across,
            from.at + from.across,
        ],
        color,
        uv: [[left, from.v], [left, to.v], [right, to.v], [right, from.v]],
    }
}

/// Sideways to a strip that goes along `way`, as the eye sees it.
fn across(view: &View, at: Vec3, way: Vec3) -> Vec3 {
    way.cross(at - view.eye).normalize_or_zero()
}

/// A smooth curve through b and c, a and d being what comes before and after.
fn curve([a, b, c, d]: [Vec3; 4], t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    ((b * 2.) + (c - a) * t + (a * 2. - b * 5. + c * 4. - d) * t2 + (b * 3. - a - c * 3. + d) * t3)
        * 0.5
}

/// render_rope: "subdivision_count" pieces between two particles, a texel every "texel_size"
/// units along it, the texture moving on by "texture_scroll_rate" texels a second.
pub(super) fn rope(
    op: &Operator,
    layout: &Layout,
    instance: &Instance,
    view: &View,
    library: &Library,
    quads: &mut Vec<Quad>,
) {
    let particles = &instance.particles;
    let pieces = op.int("subdivision_count").unwrap_or(3).max(1);
    let texel = op.float("texel_size").unwrap_or(4.).max(1e-3);
    let height = library.heights.get(layout.material).copied();
    let height = height.unwrap_or(256.).max(1.);
    let scroll = op.float("texture_scroll_rate").unwrap_or(0.) * instance.time / height;
    let mut v = scroll.fract();
    let mut last: Option<End> = None;
    for (i, pair) in particles.windows(2).enumerate() {
        let [from, to] = pair else { continue };
        let before = i.checked_sub(1).map_or(from, |i| &particles[i]);
        let after = particles.get(i + 2).unwrap_or(to);
        let points = [before, from, to, after].map(|p| p.position);
        let mut at = points[1];
        for step in 1..=pieces {
            let t = step as f32 / pieces as f32;
            let next = curve(points, t);
            let way = next - at;
            let radius = |t: f32| from.radius + (to.radius - from.radius) * t;
            let start = last.unwrap_or(End {
                at,
                across: across(view, at, way) * from.radius,
                v,
            });
            v += way.length() / (texel * height);
            let end = End {
                at: next,
                across: across(view, next, way) * radius(t),
                v,
            };
            let shade = Particle {
                color: from.color.lerp(to.color, t),
                alpha: from.alpha + (to.alpha - from.alpha) * t,
                ..from.clone()
            };
            quads.push(piece(
                layout,
                start,
                end,
                [0., 1.],
                color(layout, &shade, view, 1.),
            ));
            (at, last) = (next, Some(end));
        }
    }
}

/// render_sprite_trail: from the particle back along its way, as long as it goes in its own
/// "trail length" seconds, within "min length" and "max length"; a new one grows to that in
/// "length fade in time".
pub(super) fn trail(
    op: &Operator,
    layout: &Layout,
    (instance, p): (&Instance, &Particle),
    view: &View,
    quads: &mut Vec<Quad>,
) {
    let way = p.position - p.previous;
    let age = instance.time - instance.delay - p.created;
    let grow = op.float("length fade in time").unwrap_or(0.);
    let grown = if grow > 0. { (age / grow).min(1.) } else { 1. };
    let least = op.float("min length").unwrap_or(0.);
    let most = op.float("max length").unwrap_or(2000.).max(least);
    let speed = way.length() / instance.step.max(1e-4);
    let length = (speed * p.trail * grown).clamp(least, most);
    if way.length_squared() < 1e-12 || length <= 0. {
        return;
    }
    let [left, top, right, bottom] = layout.frame(p, age.max(0.));
    let side = across(view, p.position, way) * p.radius.min(length);
    let end = |back: f32, v: f32| End {
        at: p.position - way.normalize() * back,
        across: side,
        v,
    };
    quads.push(piece(
        layout,
        end(0., top),
        end(length, bottom),
        [left, right],
        color(layout, p, view, 1.),
    ));
}

#[cfg(test)]
mod tests {
    use super::super::{ControlPoints, Runtime};
    use super::*;
    use source_assets::pcf::{ParticleSystem, Value};
    use std::sync::Arc;

    fn op(function: &str, params: &[(&str, f32)]) -> Operator {
        Operator {
            function: function.into(),
            params: (params.iter())
                .map(|(k, v)| (k.to_string(), Value::Float(*v)))
                .collect(),
        }
    }
    fn drawn(renderer: Operator, places: &[Vec3]) -> Vec<Quad> {
        let mut library = Library::default();
        let system = ParticleSystem {
            name: "strip".into(),
            material: Some("m".into()),
            renderers: vec![renderer],
            ..Default::default()
        };
        library.systems.insert("strip".into(), Arc::new(system));
        library.heights.insert("m".into(), 10.);
        let mut runtime = Runtime::default();
        runtime.start(1, "strip", ControlPoints::at(Vec3::ZERO), &library);
        let instance = &mut runtime.effects.get_mut(&1).unwrap().instance;
        instance.step = 0.1;
        instance.particles = (places.iter())
            .map(|at| Particle {
                previous: *at - Vec3::X * 10.,
                radius: 2.,
                ..Particle::new(*at, 0.)
            })
            .collect();
        let view = View {
            eye: Vec3::Y * -100.,
            direction: Vec3::Y,
        };
        runtime.draw(&view, &library)
    }

    #[test]
    fn a_rope_is_one_band_through_its_particles() {
        let places = [Vec3::ZERO, Vec3::X * 30., Vec3::X * 60.];
        let rope = op(
            "render_rope",
            &[("subdivision_count", 3.), ("texel_size", 1.)],
        );
        let quads = drawn(rope, &places);
        assert_eq!(quads.len(), 6);
        for pair in quads.windows(2) {
            assert_eq!(pair[0].positions[1], pair[1].positions[0], "no gap");
            assert_eq!(pair[0].uv[1], pair[1].uv[0]);
        }
        let (first, last) = (&quads[0], &quads[5]);
        assert!(((first.positions[3] - first.positions[0]).length() - 4.).abs() < 1e-3);
        assert!((last.positions[1].x - 60.).abs() < 1e-3);
        assert!(
            (last.uv[1][1] - 6.).abs() < 1e-3,
            "60 units of a 10-texel texture"
        );
    }

    #[test]
    fn a_trail_is_as_long_as_its_time_within_its_bounds() {
        let length = |renderer: Operator| {
            let quads = drawn(renderer, &[Vec3::ZERO]);
            assert_eq!(quads.len(), 1);
            (quads[0].positions[0] - quads[0].positions[1]).length()
        };
        // 100 units a second for the default 0.1 s.
        assert!((length(op("render_sprite_trail", &[])) - 10.).abs() < 1e-3);
        let short = op("render_sprite_trail", &[("max length", 4.)]);
        assert!((length(short) - 4.).abs() < 1e-3);
        let long = op("render_sprite_trail", &[("min length", 50.)]);
        assert!((length(long) - 50.).abs() < 1e-3);
    }
}
