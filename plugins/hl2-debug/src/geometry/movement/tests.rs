use super::*;
use glam::Quat;
use hl2_map_edit::brush::{self, Sides, Texture};
use hl2_simulation::npc::network::Link;

/// Looks along +X from 200 units before the origin, a little above the floor.
fn camera() -> Camera {
    Camera {
        origin: Vec3::new(-200., 0., 60.),
        forward: Vec3::X,
        right: -Vec3::Y,
        up: Vec3::Z,
        vertical_fov: 90f32.to_radians(),
        size: [800, 600],
    }
}

fn node(origin: Vec3, node_type: u8) -> Node {
    Node {
        origin,
        yaw: 0.,
        hull_z_offsets: [0.; 10],
        node_type,
        info: 0,
        zone: 0,
    }
}

/// Four nodes ahead and one out of range, joined in a row by the four ways to travel.
fn graph() -> Graph {
    let row = [NODE_GROUND, NODE_GROUND, NODE_GROUND, NODE_CLIMB, NODE_AIR];
    let place = |n: usize| Vec3::new(if n == 4 { 5000. } else { n as f32 * 60. }, 40., 0.);
    let link = |n: usize, bits: u8| Link {
        source: n,
        destination: n + 1,
        accepted_move_types: [bits; 10],
    };
    Graph {
        version: 37,
        map_revision: 1,
        nodes: (row.iter().enumerate())
            .map(|(n, kind)| node(place(n), *kind))
            .collect(),
        links: vec![link(0, 1), link(1, 2), link(2, 8), link(3, 4)],
        hammer_ids: vec![0; 5],
        trailing_bytes: Vec::new(),
    }
}

/// Two crates: brush 0 off to the side, and brush 1.
fn world() -> World {
    let mut world = World::default();
    let sides = Sides::all("m/a", Texture::default());
    for y in [100., 200.] {
        let min = Vec3::new(50., y, 0.);
        let max = min + 40.;
        brush::add(&mut world, Aabb { min, max }, &sides, brush::SOLID);
    }
    world
}

fn person(y: f32, contacts: Vec<(Ink, Solid)>) -> Mover {
    let min = Vec3::new(0., y, 0.);
    let max = min + Vec3::new(26., 26., 72.);
    let bounds = Aabb { min, max };
    Mover { bounds, contacts }
}

struct Setup {
    world: World,
    graph: Graph,
    movers: Vec<Mover>,
    state: LinkState,
    clear: fn(Vec3, Vec3) -> bool,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            world: world(),
            graph: graph(),
            movers: Vec::new(),
            state: LinkState::Open,
            clear: |_, _| true,
        }
    }
}
impl Setup {
    fn draw(&self, survey: &mut Survey) -> (Vec<Line>, Vec<String>) {
        let camera = camera();
        let pose = |_: usize| Some((Vec3::ZERO, Quat::IDENTITY));
        survey.look(&self.world, &camera, &pose, 3);
        let scene = Scene {
            world: &self.world,
            network: Some(&self.graph),
            link_state: &|_| self.state,
            movers: &self.movers,
            pose: &pose,
            clear: &self.clear,
        };
        let (lines, labels) = survey.movement(&scene, &camera);
        let names = labels.iter().map(|(_, name)| name.clone());
        (lines.to_vec(), names.collect())
    }
    fn count(&self, ink: Ink) -> usize {
        let lines = self.draw(&mut Survey::default()).0;
        lines.iter().filter(|line| line.ink == ink).count()
    }
}

#[test]
fn nodes_and_links_are_told_apart_by_how_they_are_travelled() {
    let setup = Setup::default();
    // Three squares and a link; a box, its pointer and a link; a link to a node out of range.
    assert_eq!(setup.count(Ink::Ground), 3 * 4 + 1);
    assert_eq!(setup.count(Ink::Jump), 1);
    assert_eq!(setup.count(Ink::Climb), 12 + 1 + 1);
    assert_eq!(setup.count(Ink::Air), 1);
    for (state, ink) in [(LinkState::Stale, Ink::Stale), (LinkState::Off, Ink::Off)] {
        let setup = Setup {
            state,
            ..Default::default()
        };
        assert_eq!((setup.count(ink), setup.count(Ink::Jump)), (4, 0));
    }
}

#[test]
fn what_is_far_fades_and_what_is_hidden_is_left_out() {
    let mut setup = Setup::default();
    setup.graph.nodes[2].origin.x = 700.;
    let lines = setup.draw(&mut Survey::default()).0;
    let alphas = lines.iter().filter(|l| l.ink == Ink::Ground);
    let (low, high) = alphas.fold((1f32, 0f32), |(lo, hi), l| {
        (lo.min(l.alpha), hi.max(l.alpha))
    });
    assert!(high == 1. && low < 0.5 && low > FAINT, "{low} {high}");

    let mut survey = Survey::default();
    assert!(!setup.draw(&mut survey).0.is_empty());
    setup.clear = |_, _| false;
    (0..PARTS).for_each(|_| drop(setup.draw(&mut survey)));
    assert!(setup.draw(&mut survey).0.is_empty());
}

#[test]
fn an_npc_shows_its_box_and_what_it_meets_once_in_the_most_telling_colour() {
    let mut setup = Setup {
        movers: vec![
            person(
                -20.,
                vec![
                    (Ink::Footing, Solid::Brush(1)),
                    (Ink::Footing, Solid::Unnamed),
                ],
            ),
            person(
                20.,
                vec![
                    (Ink::Footing, Solid::Brush(0)),
                    (Ink::Stopped, Solid::Brush(1)),
                ],
            ),
        ],
        ..Default::default()
    };
    assert_eq!(setup.count(Ink::Npc), 24);
    assert_eq!(
        (setup.count(Ink::Footing), setup.count(Ink::Stopped)),
        (12, 12)
    );
    let (lines, names) = setup.draw(&mut Survey::default());
    assert_eq!(names, ["brush 1"]);
    assert_eq!(lines.last().unwrap().ink, Ink::Stopped, "on top");
    setup.clear = |_, _| false;
    assert_eq!(setup.count(Ink::Npc) + setup.count(Ink::Stopped), 0);
}

#[test]
fn a_clip_brush_of_an_entity_is_outlined_though_nobody_sees_it() {
    let mut setup = Setup::default();
    let mut clip = setup.world.brushes[0].clone();
    clip.contents = 0x20000;
    setup.world.brush_models.push(modkit_core::BrushModel {
        id: 3,
        brushes: vec![clip],
        ..Default::default()
    });
    let keys = [("classname", "func_brush"), ("model", "*3")];
    let properties = keys.map(|(k, v)| (k.into(), v.into())).to_vec();
    setup
        .world
        .entities
        .push(modkit_core::Entity { properties });
    setup.movers = vec![person(-20., vec![(Ink::Stopped, Solid::Entity(0))])];
    let (lines, names) = setup.draw(&mut Survey::default());
    assert_eq!(lines.iter().filter(|l| l.ink == Ink::Stopped).count(), 12);
    assert_eq!(names, ["entity 0 func_brush"]);
}
