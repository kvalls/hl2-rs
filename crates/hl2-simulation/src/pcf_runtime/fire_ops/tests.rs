use super::*;
use source_assets::pcf::Value;

fn op(function: &str, params: &[(&str, Value)]) -> Operator {
    Operator {
        function: function.into(),
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    }
}

fn particle(seed: u32) -> Particle {
    Particle {
        position: Vec3::new(10., 0., 0.),
        previous: Vec3::new(10., 0., 0.),
        created: 0.,
        life: 2.,
        radius: 10.,
        initial_radius: 10.,
        rotation: 0.,
        color: Vec3::ONE,
        initial_color: Vec3::ONE,
        alpha: 0.8,
        initial_alpha: 0.8,
        sequence: 0,
        flip: false,
        seed,
        yaw: 0.,
        trail: 0.1,
    }
}

#[test]
fn fade_and_decay_ramps_in_and_out_then_kills_at_life_end() {
    let fade = op(
        "Alpha Fade and Decay",
        &[
            ("start_alpha", Value::Float(0.)),
            ("end_fade_in_time", Value::Float(0.25)),
            ("start_fade_out_time", Value::Float(0.5)),
        ],
    );
    let alpha_at = |t: f32| {
        let mut ps = vec![particle(1)];
        fade_and_decay(&fade, &mut ps, t);
        ps.first().map(|p| p.alpha)
    };
    assert!((alpha_at(0.25).unwrap() - 0.4).abs() < 1e-5);
    assert!((alpha_at(0.75).unwrap() - 0.8).abs() < 1e-5);
    assert!((alpha_at(1.5).unwrap() - 0.4).abs() < 1e-5);
    assert_eq!(alpha_at(2.), None);
}

#[test]
fn spin_roll_turns_by_its_rate() {
    let spin_op = op(
        "Rotation Spin Roll",
        &[("spin_rate_degrees", Value::Int(90))],
    );
    let mut ps = vec![particle(1)];
    spin(&spin_op, "spin", &mut ps, 0.5, 0.5);
    assert_eq!(ps[0].rotation, 45.);
}

#[test]
fn cull_random_removes_its_share_by_the_window_end() {
    let cull_op = op(
        "Cull Random",
        &[
            ("Cull Percentage", Value::Float(0.9)),
            ("Cull Start Time", Value::Float(0.)),
            ("Cull End Time", Value::Float(0.1)),
        ],
    );
    let mut ps: Vec<_> = (0..1000).map(|s| particle(s * 7919)).collect();
    cull(&cull_op, 0, &mut ps, 0.25);
    assert!((60..=140).contains(&ps.len()), "{}", ps.len());
}

#[test]
fn twist_pushes_around_the_axis_through_the_control_point() {
    let twist_op = op(
        "twist around axis",
        &[
            ("twist axis", Value::Vector3([0., 0., 1.])),
            ("amount of force", Value::Float(15.)),
        ],
    );
    let force = twist(
        twists(&[twist_op], Quat::IDENTITY).unwrap(),
        Vec3::new(10., 0., 5.),
        Vec3::ZERO,
    );
    assert!(force.abs_diff_eq(Vec3::new(0., 15., 0.), 1e-5), "{force}");
}

#[test]
fn oscillate_moves_only_inside_its_window() {
    let oscillate = op(
        "Oscillate Scalar",
        &[
            ("oscillation field", Value::Int(3)),
            ("oscillation rate min", Value::Float(10.)),
            ("oscillation rate max", Value::Float(10.)),
            ("oscillation frequency min", Value::Float(0.)),
            ("oscillation frequency max", Value::Float(0.)),
            ("end time min", Value::Float(0.5)),
            ("end time max", Value::Float(0.5)),
        ],
    );
    let mut runtime = Runtime::default();
    let mut ps = vec![particle(1)];
    // Phase 0.5: sin(pi / 2) = 1, so the radius grows by rate * dt.
    runtime.oscillate(&oscillate, 0, &mut ps, 0.5, 0.1);
    assert!((ps[0].radius - 11.).abs() < 1e-5);
    runtime.oscillate(&oscillate, 0, &mut ps, 1.5, 0.1);
    assert!((ps[0].radius - 11.).abs() < 1e-5);
}
