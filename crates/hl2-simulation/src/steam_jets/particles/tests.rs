use super::*;
use crate::steam_jets::tests::world;

fn jets(class: &str, keys: &[(&str, &str)]) -> SteamJets {
    let mut jets = SteamJets::default();
    jets.spawn(&world(class, keys));
    jets
}

fn run(particles: &mut JetParticles, jets: &SteamJets, time: f64, seen: bool) -> Vec<Quad> {
    let pose = |_| Some((Vec3::ZERO, Quat::IDENTITY));
    let visible = |_, _| seen;
    let light = |_| Vec3::splat(0.5);
    let view = View {
        time,
        eye: Vec3::new(-200., 0., 0.),
        direction: Vec3::X,
        pose: &pose,
        visible: &visible,
        light: &light,
    };
    let mut out = Vec::new();
    particles.frame(jets, &view, &mut out);
    out
}

const STEAM: &[(&str, &str)] = &[
    ("InitialState", "1"),
    ("Speed", "100"),
    ("JetLength", "100"),
    ("Rate", "20"),
    ("StartSize", "10"),
    ("EndSize", "20"),
    ("rendercolor", "255 128 0"),
];

#[test]
fn timed_event_fires_at_once_then_at_the_rate() {
    let mut next = 0.;
    assert_eq!(events(&mut next, 0.05, 0.), 1);
    assert_eq!(events(&mut next, 0.05, 0.1), 2);
    assert_eq!(events(&mut next, 0.05, 0.02), 0);
    assert!((next - 0.03).abs() < 1e-6);
    let mut next = 0.;
    assert_eq!(events(&mut next, f32::INFINITY, 1.), 1, "rate 0 puffs once");
    assert_eq!(events(&mut next, f32::INFINITY, 1.), 0);
}

#[test]
fn steam_puffs_follow_the_rate_and_die_after_jet_length_over_speed() {
    let jets = jets("env_steam", STEAM);
    let mut particles = JetParticles::default();
    for step in 0..=10 {
        run(&mut particles, &jets, f64::from(step) * 0.05, true);
    }
    // One at once, then one every 0.05 s over 0.5 s.
    assert_eq!(particles.live(), 11);
    for step in 11..=40 {
        run(&mut particles, &jets, f64::from(step) * 0.05, true);
    }
    // Life 1 s: about 20 live.
    assert!(
        (19..=21).contains(&particles.live()),
        "{}",
        particles.live()
    );
    let quads = run(&mut particles, &jets, 2.05, true);
    assert!(!quads.is_empty());
    assert!(quads
        .iter()
        .all(|q| q.material == crate::steam_jets::STEAM_MATERIAL));
    // Non-emissive: world light 0.5 × rendercolor.
    assert!(quads.iter().all(|q| q.color[0] == 128 && q.color[2] == 0));
}

#[test]
fn unseen_jets_emit_nothing_and_off_jets_drain() {
    let mut jets = jets("env_steam", STEAM);
    let mut particles = JetParticles::default();
    run(&mut particles, &jets, 0., false);
    run(&mut particles, &jets, 0.5, false);
    assert_eq!(particles.live(), 0);
    run(&mut particles, &jets, 0.6, true);
    run(&mut particles, &jets, 0.7, true);
    let live = particles.live();
    assert!(live > 0);
    // Emitting and out of view: frozen.
    run(&mut particles, &jets, 3., false);
    assert_eq!(particles.live(), live);
    jets.input(0, "turnoff", "");
    for step in 0..20 {
        run(&mut particles, &jets, 3. + f64::from(step) * 0.1, false);
    }
    assert_eq!(
        particles.live(),
        0,
        "off jets keep simulating until their puffs die"
    );
}

#[test]
fn smoke_stacks_build_up_unseen_for_five_seconds() {
    let jets = jets(
        "env_smokestack",
        &[
            ("InitialState", "1"),
            ("Speed", "30"),
            ("JetLength", "180"),
            ("Rate", "10"),
            ("StartSize", "10"),
            ("EndSize", "15"),
            ("BaseSpread", "20"),
            ("renderamt", "255"),
            ("rendercolor", "200 100 50"),
        ],
    );
    let mut particles = JetParticles::default();
    for step in 0..=40 {
        run(&mut particles, &jets, f64::from(step) * 0.1, false);
    }
    assert!(particles.live() >= 40);
    let live = particles.live();
    run(&mut particles, &jets, 6., false);
    run(&mut particles, &jets, 6.1, false);
    assert_eq!(particles.live(), live, "after 5 s only seen stacks emit");
    let quads = run(&mut particles, &jets, 6.2, true);
    assert!(quads.iter().all(|q| q.color[..3] == [200, 100, 50]));
}

#[test]
fn smoke_stack_alpha_follows_the_cosine_curve() {
    let jets = jets(
        "env_smokestack",
        &[
            ("Speed", "10"),
            ("JetLength", "10"),
            ("StartSize", "4"),
            ("EndSize", "8"),
        ],
    );
    let jet = &jets.jets[&0];
    let state = State {
        spawn_origin: Vec3::ZERO,
        puffs: Vec::new(),
        next_event: 0.,
        interval: 1.,
        ramp: None,
        started: 0.,
    };
    let puff = |age| Puff {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        age,
        roll: 0.,
        roll_rate: 0.,
        life: 0.,
    };
    assert!(
        shade(jet, &state, &puff(0.)).is_none(),
        "transparent at birth"
    );
    let (_, alpha, size) = shade(jet, &state, &puff(0.5)).unwrap();
    assert!((alpha - 1.).abs() < 1e-5 && (size - 6.).abs() < 1e-5);
    let (_, alpha, _) = shade(jet, &state, &puff(0.75)).unwrap();
    assert!(
        (alpha - 0.25).abs() < 1e-5,
        "squared past half life: {alpha}"
    );
}

#[test]
fn steamjet_faces_left_and_a_new_map_resets_its_puffs() {
    let jets_left = jets("env_steamjet", STEAM);
    let (forward, right, _) = axes(&jets_left.jets[&0], Quat::IDENTITY);
    assert!(forward.distance(Vec3::Y) < 1e-6 && right.distance(Vec3::X) < 1e-6);
    let mut particles = JetParticles::default();
    run(&mut particles, &jets_left, 0., true);
    assert_eq!(particles.live(), 1);
    let moved = jets("env_steam", &[STEAM, &[("origin", "1 2 3")]].concat());
    run(&mut particles, &moved, 0.01, true);
    assert_eq!(
        particles.live(),
        1,
        "the old jet's puff is gone, the new one puffed"
    );
}

#[test]
fn a_speed_change_gives_new_steam_puffs_the_new_life() {
    let mut jets = jets("env_steam", STEAM);
    let mut particles = JetParticles::default();
    run(&mut particles, &jets, 0., true);
    jets.jets.get_mut(&0).expect("jet").speed = 50.;
    run(&mut particles, &jets, 0.05, true);
    let lives: Vec<f32> = particles.states[&0].puffs.iter().map(|p| p.life).collect();
    assert_eq!(
        lives,
        [1., 2.],
        "the first puff keeps 100/100, the next takes 100/50"
    );
}
