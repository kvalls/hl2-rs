//! A scanner's spotlight (DESIGN 14o session 47): where the beam points and where it ends. The rules
//! are the SDK's SpotlightCreate, SpotlightTargetPos, SpotlightCurrentPos and SpotlightUpdate, run
//! once per think; `runtime::scanners` traces the beam and the host draws it.

use crate::projectile_visuals::Quad;
use glam::Vec3;
use serde::Serialize;

/// The beam's material and the halo at its start.
pub const BEAM_SPRITE: &str = "sprites/glow_test02";
pub const HALO_SPRITE: &str = "sprites/light_glow03";
/// SPOTLIGHT_WIDTH at the full length of the beam.
const WIDTH: f32 = 32.;
/// SpotlightLength where a map leaves it out or gives nothing usable.
pub const DEFAULT_REACH: f32 = 500.;
/// How far a new beam looks for what it lands on.
pub const FIRST_TRACE: f32 = 2024.;
/// How far ahead the turn rate reckons from: the beam turns slower the longer it is.
const TURN_REACH: f32 = 50.;
/// The share of last think's turning that carries over, and the most it can turn in one.
const TURN_KEEP: f32 = 0.4;
const MOST_TURN: f32 = 1.;
/// How fast the end chases the point the beam lands on, per unit away; past `END_JUMP` it jumps.
const END_CHASE: f32 = 10.;
const END_JUMP: f32 = 200.;
/// How bright the beam is at its start, of 255: its 32 at SetHDRColorScale's 0.75, since the owned
/// game runs with HDR.
const BRIGHTNESS: f32 = 24.;
/// SetHaloScale, and the HDR scale the halo's white takes as the beam's color does.
const HALO_SIZE: f32 = 32.;
const HDR_SCALE: f32 = 0.75;
/// How many widths from the beam's line the view starts to see it dim and its halo grow.
const NEAR_LINE: f32 = 4.;
/// On patrol it sweeps ahead of its flight: how far ahead against the noise, and how much noise.
const SWEEP_AHEAD: f32 = 5.;
const SWEEP_NOISE: f32 = 2.5;
const SWEEP_REACH: f32 = 2024.;
/// How long it stays off after being shot, after a flash, on the way to a photograph and after
/// swinging behind the body.
pub const OFF_AFTER_HIT: f64 = 2.;
pub const OFF_AFTER_FLASH: f64 = 1.;
pub const OFF_FOR_PHOTO: f64 = 2.;
pub const OFF_WHEN_BEHIND: f64 = 3.;

/// A lit spotlight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Spotlight {
    /// m_vSpotlightDir and m_vSpotlightAngVelocity.
    pub direction: Vec3,
    pub turning: Vec3,
    /// The end of the beam (the spotlight_end entity) and its speed.
    pub end: Vec3,
    pub end_velocity: Vec3,
    /// SpotlightLength.
    pub reach: f32,
}

/// What the host draws (CBeam with FBEAM_SHADEOUT): a scanner's or a point_spotlight's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub entity: usize,
    pub start: Vec3,
    pub end: Vec3,
    /// Half of what it is drawn wide, at the start and at the end (DrawSegs doubles a width).
    pub width: f32,
    pub end_width: f32,
    /// Its color, and its brightness of 255 with the HDR color scale applied.
    pub color: [u8; 3],
    pub intensity: f32,
    /// SetHaloScale (half the halo's side) and the HDR scale on the halo's color.
    pub halo_size: f32,
    pub halo_hdr: f32,
}

impl Spotlight {
    /// A beam just lit, pointing along `direction` and landing at `end`.
    pub fn new(direction: Vec3, end: Vec3, reach: f32) -> Self {
        Self {
            direction,
            turning: Vec3::ZERO,
            end,
            end_velocity: Vec3::ZERO,
            reach,
        }
    }
    /// One think of the beam swinging toward `target`: it has momentum, and a long beam turns
    /// slower, so its end moves over the ground at about the same pace.
    pub fn swing(&mut self, origin: Vec3, target: Vec3) {
        let wanted = (target - origin).normalize_or_zero();
        let rate = (TURN_REACH / self.end.distance(origin).max(1.)).atan();
        let turn = rate * (wanted - self.direction);
        self.turning = TURN_KEEP * self.turning + (1. - TURN_KEEP) * turn;
        self.turning = self.turning.clamp_length_max(MOST_TURN);
        self.direction = (self.direction + self.turning).normalize_or(self.direction);
    }
    /// How far a think's trace looks along the beam.
    pub fn trace_reach(&self) -> f32 {
        2. * self.reach
    }
    /// Where the beam now lands: the end sets off for it, or jumps there when it is far off, as
    /// over the edge of a roof.
    pub fn land(&mut self, landing: Vec3) {
        let away = landing - self.end;
        let chase = away * END_CHASE;
        if chase.length() > END_JUMP {
            self.end_velocity = chase.normalize_or_zero() * END_JUMP;
            self.end = landing;
        } else {
            self.end_velocity = chase;
        }
    }
    /// A tick of the end's travel.
    pub fn carry(&mut self, dt: f32) {
        self.end += self.end_velocity * dt;
    }
    /// What the host draws, from where the light is this frame.
    pub fn beam(&self, entity: usize, start: Vec3) -> Beam {
        let width = WIDTH * self.end.distance(start) / self.reach;
        Beam {
            entity,
            start,
            end: self.end,
            width,
            end_width: width,
            color: [255; 3],
            intensity: BRIGHTNESS,
            halo_size: HALO_SIZE,
            halo_hdr: HDR_SCALE,
        }
    }
}

/// The glow at a beam's start, as seen from one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo {
    pub at: Vec3,
    /// The beam's color, which the halo takes.
    pub color: [u8; 3],
    /// Half its side, in units.
    pub size: f32,
    pub brightness: f32,
    pub entity: usize,
    /// The pixel-visibility proxy's size: view_beams.cpp's estimate 1 + halo scale x width /
    /// end width, 1 to 8 units.
    pub proxy: f32,
}

/// `value`'s place between `from` and `to`, carried over to between `low` and `high`.
fn remap(value: f32, (from, to): (f32, f32), (low, high): (f32, f32)) -> f32 {
    low + (high - low) * (value - from) / (to - from)
}

impl Beam {
    /// Whether any of it lies ahead of a view at `eye` looking along `direction`.
    pub fn ahead_of(&self, eye: Vec3, direction: Vec3) -> bool {
        direction.dot(self.start - eye) > 0. || direction.dot(self.end - eye) > 0.
    }
    /// How far `eye` is from the beam's line, which runs on past its end.
    fn distance_to_line(&self, eye: Vec3) -> f32 {
        let along = (self.end - self.start).normalize_or_zero();
        let offset = eye - self.start;
        (offset - along * offset.dot(along)).length()
    }
    /// A beam aimed at the view dims out: it would fill the screen otherwise.
    fn dimming(&self, eye: Vec3) -> f32 {
        let distance = self.distance_to_line(eye);
        let near = self.width * NEAR_LINE;
        if distance >= near {
            return 1.;
        }
        remap(distance, (near, self.width), (1., 0.)).clamp(0., 1.)
    }
    /// The halo as seen from `eye`, when that is in front of the light. It grows as the view
    /// nears the line and brightens as it comes round to face the light.
    pub fn halo(&self, eye: Vec3) -> Option<Halo> {
        let along = (self.end - self.start).normalize_or_zero();
        let facing = along.dot((eye - self.start).normalize_or_zero());
        if facing <= 0. {
            return None;
        }
        let near = self.width * NEAR_LINE;
        let grown = remap(
            self.distance_to_line(eye),
            (near, self.width * 0.5),
            (1., 2.),
        );
        let fade = facing * 2.;
        Some(Halo {
            at: self.start,
            color: self.color,
            size: grown.clamp(1., 2.) * self.halo_size,
            brightness: (fade * fade).clamp(0., 1.) * self.halo_hdr,
            entity: self.entity,
            proxy: (1. + self.halo_size * self.width / self.end_width.max(f32::EPSILON))
                .clamp(1., 8.),
        })
    }
    /// DrawBeamWithHalo's two segments make one strip whose edges face the view. FBEAM_SHADEOUT
    /// takes its color from full at the start to none at the end whatever the fade length, since
    /// the end is never short of it; the texture's v runs along with it and the host's shader
    /// fades by that.
    pub fn quad(&self, eye: Vec3) -> Option<Quad> {
        let run = self.end - self.start;
        let side = |point: Vec3, width: f32| run.cross(point - eye).normalize_or_zero() * width;
        let near = side(self.start, self.width);
        let far = side(self.end, self.end_width);
        let dimming = self.dimming(eye) * lamp_beam_alpha(self.start, eye);
        if dimming <= 0. || near == Vec3::ZERO || far == Vec3::ZERO {
            return None;
        }
        let shade = dimming * self.intensity / 255.;
        let [red, green, blue] = self.color.map(|c| (f32::from(c) * shade).round() as u8);
        Some(Quad {
            material: BEAM_SPRITE.into(),
            positions: [
                self.start - near,
                self.start + near,
                self.end + far,
                self.end - far,
            ],
            color: [red, green, blue, 255],
            uv: [[1., 0.], [0., 0.], [0., 1.], [1., 1.]],
        })
    }
}

/// BEAM_SPRITE's material binds the `lampbeam` proxy (owned sprites/glow_test02.vmt; SDK
/// lampbeamproxy.cpp): its $alpha is 1 - |z| of the direction from the view to the beam entity,
/// whose origin is the beam's start, so a beam seen from straight below or above vanishes.
fn lamp_beam_alpha(start: Vec3, eye: Vec3) -> f32 {
    1. - (start - eye).normalize_or_zero().z.abs()
}

/// The patrol's sweep: ahead of its flight, tipped down by the noise, a long way off.
pub fn sweep_target(origin: Vec3, velocity: Vec3, bob: Vec3, now: f32) -> Vec3 {
    let wave = |rate: f32| rate * now + rate;
    let ahead = velocity.truncate().normalize_or_zero().extend(0.) * SWEEP_AHEAD;
    let noise = Vec3::new(
        wave(bob.x).sin(),
        wave(bob.y).cos(),
        -wave(bob.z).cos().abs(),
    ) * SWEEP_NOISE;
    origin + (ahead + noise) * SWEEP_REACH
}

/// A key's beam length: what is not a positive number gets the default.
pub fn reach_from(key: Option<&str>) -> f32 {
    let given = key.and_then(|value| value.trim().parse::<f32>().ok());
    given.filter(|&reach| reach > 0.).unwrap_or(DEFAULT_REACH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pointing_down() -> Spotlight {
        Spotlight::new(Vec3::NEG_Z, Vec3::NEG_Z * 200., DEFAULT_REACH)
    }

    #[test]
    fn it_swings_toward_its_target_without_snapping() {
        let mut light = pointing_down();
        let target = Vec3::new(200., 0., -200.);
        light.swing(Vec3::ZERO, target);
        assert!(light.direction.x > 0., "{:?}", light.direction);
        let wanted = target.normalize();
        assert!(light.direction.dot(wanted) < 0.95, "{:?}", light.direction);
    }

    #[test]
    fn its_turning_carries_over_so_it_gathers_speed() {
        let mut light = pointing_down();
        let target = Vec3::new(200., 0., -200.);
        light.swing(Vec3::ZERO, target);
        let first = light.turning.length();
        light.swing(Vec3::ZERO, target);
        assert!(light.turning.length() > first);
    }

    #[test]
    fn a_long_beam_turns_slower_than_a_short_one() {
        let turned = |distance: f32| {
            let mut light = Spotlight::new(Vec3::NEG_Z, Vec3::NEG_Z * distance, DEFAULT_REACH);
            light.swing(Vec3::ZERO, Vec3::X);
            light.direction.x
        };
        assert!(turned(100.) > turned(1000.));
    }

    #[test]
    fn it_settles_on_a_target_that_holds_still() {
        let mut light = pointing_down();
        let target = Vec3::new(100., 0., -200.);
        for _ in 0..200 {
            light.swing(Vec3::ZERO, target);
        }
        assert!(light.direction.dot(target.normalize()) > 0.9999);
    }

    #[test]
    fn its_turning_has_a_limit() {
        let mut light = Spotlight::new(Vec3::X, Vec3::X * 0.5, DEFAULT_REACH);
        light.turning = Vec3::NEG_X * 3.;
        light.swing(Vec3::ZERO, Vec3::NEG_X);
        assert!(light.turning.length() <= MOST_TURN + 1e-4);
    }

    #[test]
    fn the_end_chases_a_near_landing_and_jumps_to_a_far_one() {
        let mut light = pointing_down();
        let start = light.end;
        light.land(start + Vec3::X * 10.);
        assert_eq!(light.end, start);
        assert_eq!(light.end_velocity, Vec3::X * 100.);
        light.carry(0.05);
        assert_eq!(light.end, start + Vec3::X * 5.);

        let far = start + Vec3::X * 300.;
        light.land(far);
        assert_eq!(light.end, far);
        assert!((light.end_velocity.length() - END_JUMP).abs() < 1e-3);
    }

    #[test]
    fn the_width_grows_with_the_length() {
        let mut light = Spotlight::new(Vec3::NEG_Z, Vec3::NEG_Z * 250., 500.);
        assert_eq!(light.beam(3, Vec3::ZERO).width, 16.);
        light.end = Vec3::NEG_Z * 1000.;
        assert_eq!(light.beam(3, Vec3::ZERO).width, 64.);
    }

    fn beam() -> Beam {
        Beam {
            entity: 3,
            start: Vec3::ZERO,
            end: Vec3::NEG_Z * 400.,
            width: 32.,
            end_width: 32.,
            color: [255; 3],
            intensity: BRIGHTNESS,
            halo_size: HALO_SIZE,
            halo_hdr: HDR_SCALE,
        }
    }

    #[test]
    fn the_beam_is_one_strip_twice_its_width_whose_texture_runs_along_it() {
        let quad = beam().quad(Vec3::new(300., 0., -200.)).expect("in view");
        // 24 before the lampbeam alpha, which is 1 - 200 / 360.6 from this view.
        assert_eq!(quad.color, [11, 11, 11, 255]);
        let [a, b, c, d] = quad.positions;
        assert!((a.distance(b) - 64.).abs() < 1e-3 && (c.distance(d) - 64.).abs() < 1e-3);
        assert_eq!((a + b) / 2., Vec3::ZERO);
        assert_eq!((c + d) / 2., Vec3::NEG_Z * 400.);
        assert_eq!(quad.uv.map(|uv| uv[1]), [0., 0., 1., 1.]);
    }

    #[test]
    fn seen_straight_along_its_length_it_has_no_width_to_draw() {
        assert_eq!(beam().quad(Vec3::Z * 100.), None);
    }

    #[test]
    fn a_beam_wholly_behind_the_view_is_not_ahead_of_it() {
        let side = Vec3::new(-300., 0., -200.);
        assert!(beam().ahead_of(side, Vec3::X));
        assert!(!beam().ahead_of(side, Vec3::NEG_X));
        // One end in front is enough.
        assert!(beam().ahead_of(Vec3::Z * -200., Vec3::Z));
    }

    #[test]
    fn it_dims_out_as_the_view_nears_its_line() {
        // The beam runs down the z axis, 32 wide: dimming starts at 128 units and ends at 32.
        let at = |x: f32| Vec3::new(x, 0., -200.);
        assert_eq!(beam().dimming(at(128.)), 1.);
        assert_eq!(beam().dimming(at(500.)), 1.);
        assert_eq!(beam().dimming(at(80.)), 0.5);
        assert_eq!(beam().dimming(at(32.)), 0.);
        assert_eq!(beam().dimming(at(5.)), 0.);
        assert_eq!(beam().quad(at(20.)), None);
        let shade = |x: f32| beam().quad(at(x)).expect("lit").color[0];
        // Half of 24, times the lampbeam alpha 1 - 200 / 215.4 this close under the light.
        assert_eq!(shade(80.), 1);
    }

    #[test]
    fn the_lampbeam_alpha_hides_a_beam_seen_from_straight_below_or_above() {
        assert_eq!(lamp_beam_alpha(Vec3::ZERO, Vec3::new(300., 0., 0.)), 1.);
        assert_eq!(lamp_beam_alpha(Vec3::ZERO, Vec3::NEG_Z * 300.), 0.);
        assert_eq!(lamp_beam_alpha(Vec3::ZERO, Vec3::Z * 300.), 0.);
        assert!((lamp_beam_alpha(Vec3::ZERO, Vec3::new(300., 0., -300.)) - 0.2929).abs() < 1e-3);
    }

    #[test]
    fn behind_the_light_there_is_no_halo() {
        assert_eq!(beam().halo(Vec3::Z * 50.), None);
        assert_eq!(beam().halo(Vec3::new(100., 0., 50.)), None);
    }

    #[test]
    fn the_halo_grows_toward_the_line_and_stays_at_the_light() {
        let far = beam().halo(Vec3::new(200., 0., -600.)).expect("in front");
        assert_eq!(far.size, HALO_SIZE);
        assert_eq!(far.at, Vec3::ZERO);
        let on_line = beam().halo(Vec3::new(4., 0., -300.)).expect("in front");
        assert_eq!(on_line.size, HALO_SIZE * 2.);
    }

    #[test]
    fn the_halo_brightens_as_the_view_comes_round_to_face_the_light() {
        let side = beam().halo(Vec3::new(400., 0., -100.)).expect("in front");
        let ahead = beam().halo(Vec3::new(10., 0., -300.)).expect("in front");
        assert!(side.brightness < ahead.brightness);
        assert_eq!(ahead.brightness, HDR_SCALE);
    }

    #[test]
    fn a_patrol_sweeps_down_and_ahead_of_its_flight() {
        let origin = Vec3::Z * 500.;
        let target = sweep_target(origin, Vec3::X * 100., Vec3::ONE, 0.5);
        assert!(target.x > origin.x, "{target:?}");
        assert!(target.z < origin.z, "{target:?}");
    }

    #[test]
    fn a_climb_or_a_stop_leaves_the_sweep_with_only_its_noise() {
        let origin = Vec3::ZERO;
        let climbing = sweep_target(origin, Vec3::Z * 100., Vec3::ONE, 0.5);
        let stopped = sweep_target(origin, Vec3::ZERO, Vec3::ONE, 0.5);
        assert_eq!(climbing, stopped);
    }

    #[test]
    fn the_length_key_falls_back_on_anything_unusable() {
        assert_eq!(reach_from(Some("800")), 800.);
        assert_eq!(reach_from(Some(" 0 ")), DEFAULT_REACH);
        assert_eq!(reach_from(Some("-5")), DEFAULT_REACH);
        assert_eq!(reach_from(Some("far")), DEFAULT_REACH);
        assert_eq!(reach_from(None), DEFAULT_REACH);
    }
}
