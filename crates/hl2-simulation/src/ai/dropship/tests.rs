use super::super::track_pather::Paths;
use super::*;
use modkit_core::World;

fn ship(pairs: &[(&str, &str)]) -> Dropship {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    let common = [("classname", CLASS), ("origin", "0 0 800")];
    let entity = Entity {
        properties: common.iter().chain(pairs).map(own).collect(),
    };
    let mut ship = Dropship::for_entity(0, &entity).unwrap();
    ship.craft.start(0.);
    // On its way somewhere: one that hovers where it wants to be goes down right there.
    ship.pather.desired = entity.origin() + Vec3::X * 500.;
    ship
}

/// Its flight over a flat floor at the height of zero, a think at a time.
struct Flown {
    ship: Dropship,
    now: f64,
    pad: Option<Spot>,
    /// The soldier outside is alive and still on his way.
    leaving: bool,
    paths: Paths,
    /// What it did, and when.
    log: Vec<(f64, Command)>,
}

impl Flown {
    fn new(ship: Dropship) -> Self {
        let track = |name: &str, target: &str, origin: &str| Entity {
            properties: [
                ("classname", "path_track"),
                ("targetname", name),
                ("target", target),
                ("origin", origin),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .to_vec(),
        };
        Self {
            ship,
            now: 0.,
            pad: None,
            leaving: false,
            paths: Paths::new(&World {
                entities: vec![
                    track("a", "b", "0 0 800"),
                    track("b", "c", "3000 0 800"),
                    track("c", "", "9000 0 800"),
                ],
                ..World::default()
            }),
            log: Vec::new(),
        }
    }

    fn tell(&mut self, input: &str, parameter: &str, named: Option<Named>) -> bool {
        let sees = |_: Vec3, _: Vec3| true;
        let view = look(&self.ship, (&self.paths, self.now), &sees);
        let mut out = Vec::new();
        let known = self.ship.input(&view, (input, parameter), named, &mut out);
        self.log.extend(out.into_iter().map(|c| (self.now, c)));
        known
    }

    /// Thinks for so long, or until it did what is asked for.
    fn run(&mut self, seconds: f64, until: impl Fn(&Command) -> bool) -> Option<Command> {
        for _ in 0..(seconds * 10.).round() as usize {
            self.now += 0.1;
            let low = self.ship.hull().mins.z;
            let facts = Facts {
                altitude: self.ship.body().origin.z + low,
                land: self.pad.filter(|_| self.ship.land_at.is_some()),
                pickup: None,
                troop_leaving: self.leaving,
                activity_done: false,
                sight: None,
            };
            let sees = |_: Vec3, _: Vec3| true;
            let view = look(&self.ship, (&self.paths, self.now), &sees);
            let mut out = Vec::new();
            self.ship.think(&view, &facts, &mut out);
            let body = &mut self.ship.flight.body;
            body.turn(0.1);
            body.origin += body.velocity * 0.1;
            if body.origin.z < -low {
                body.origin.z = -low;
                body.velocity.z = 0.;
            }
            let found = out.iter().copied().find(|c| until(c));
            self.log.extend(out.into_iter().map(|c| (self.now, c)));
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn at(&self) -> Vec3 {
        self.ship.body().origin
    }
}

fn look<'a>(
    ship: &Dropship,
    (paths, now): (&'a Paths, f64),
    sees: &'a dyn Fn(Vec3, Vec3) -> bool,
) -> View<'a> {
    let body = ship.body();
    View {
        now,
        paths,
        origin: body.origin,
        center: body.origin,
        velocity: body.velocity,
        enemy: None,
        sees,
    }
}

const PAD: Named = Named {
    id: 9,
    origin: Vec3::new(2500., 600., 0.),
    health: 0.,
};

/// With its container over a pad that faces north.
fn landing(pairs: &[(&str, &str)]) -> Flown {
    let common = [
        ("CrateType", "1"),
        ("LandTarget", "pad"),
        ("NPCTemplate", "one"),
        ("NPCTemplate2", "two"),
        ("Dustoff1", "here"),
    ];
    let pairs: Vec<_> = common.iter().chain(pairs).copied().collect();
    let mut flown = Flown::new(ship(&pairs));
    flown.ship.carried = Some(5);
    flown.pad = Some(Spot {
        center: PAD.origin,
        origin: PAD.origin,
        yaw: 90.,
    });
    flown
}

#[test]
fn it_lands_on_its_pad_and_lets_two_soldiers_out_before_it_leaves() {
    let mut f = landing(&[]);
    assert!(f.tell("landtakecrate", "2", Some(PAD)));
    let first = f.run(60., |c| matches!(c, Command::Troop(_)));
    assert_eq!(first, Some(Command::Troop(0)), "{:?}", f.ship.landing);
    let at = f.at();
    assert!(at.truncate().distance(PAD.origin.truncate()) < 80., "{at}");
    assert!((at.z - 60.).abs() < 1., "its container stands: {at}");
    let yaw = f.ship.body().angles.y;
    assert!(angle_diff(yaw, 90.).abs() <= TURNED, "{yaw}");
    let did = |f: &Flown, wanted: Command| f.log.iter().any(|(_, c)| *c == wanted);
    assert!(did(&f, Command::Container("open_idle")));
    assert!(f.log.iter().any(|(_, c)| matches!(c, Command::Burn(..))));
    // The first is out; his end of the run brings the second at once.
    f.ship.troop_out(Some(20));
    f.leaving = true;
    f.run(3., |_| false);
    assert!((f.ship.thrust - IDLE_THRUST).abs() < 1e-3, "it idles");
    f.tell("npcfinishdustoff", "one", None);
    assert!(did(&f, Command::Dustoff(20, 0)));
    assert!(did(&f, Command::Troop(1)));
    f.ship.troop_out(Some(21));
    let last = f.now;
    f.tell("npcfinishdustoff", "two", None);
    assert!(did(&f, Command::Dustoff(21, 1)));
    let done = f.run(30., |c| *c == Command::Fire("OnFinishedDropoff"));
    assert!(done.is_some());
    assert!(f.at().z - 60. > LIFTED && f.now - last > LEAVE_DELAY);
    assert!(did(&f, Command::Container("close_idle")));
    assert_eq!(f.ship.carried, Some(5), "it takes the container along");
    assert_eq!(f.ship.lose_container().0, "OnCrateShotDownAfterDropoff");
}

#[test]
fn a_soldier_who_dies_on_his_way_does_not_hold_it() {
    let mut f = landing(&[]);
    f.tell("landleavecrate", "2", Some(PAD));
    f.run(60., |c| *c == Command::Troop(0)).unwrap();
    // Somebody stands there: it asks again a second later.
    f.ship.troop_blocked(f.now);
    let asked = f.now;
    assert!(f.run(5., |c| *c == Command::Troop(0)).is_some());
    assert!((f.now - asked - TROOP_RETRY).abs() < 0.11);
    f.ship.troop_out(Some(20));
    // He is dead: the next comes out, and then it leaves without its container.
    assert!(f.run(1., |c| *c == Command::Troop(1)).is_some());
    f.ship.troop_out(None);
    let left = f.run(3., |c| matches!(c, Command::Release(..)));
    assert_eq!(left, Some(Command::Release(5, Vec3::ZERO)));
    assert_eq!(f.ship.carried, None);
}

#[test]
fn it_waits_on_the_ground_until_it_is_told() {
    let mut f = landing(&[("spawnflags", "32768")]);
    f.tell("landtakecrate", "1", Some(PAD));
    assert!(f.run(60., |c| matches!(c, Command::Troop(_))).is_none());
    assert_eq!(f.ship.landing, Landing::Touchdown);
    f.tell("stopwaitingfordropoff", "", None);
    assert!(f.run(0.3, |c| *c == Command::Troop(0)).is_some());
}

#[test]
fn shot_down_with_soldiers_aboard_it_tells_how_many() {
    let mut f = landing(&[]);
    f.tell("landtakecrate", "4", Some(PAD));
    f.run(60., |c| *c == Command::Troop(0)).unwrap();
    f.ship.troop_out(Some(20));
    let (output, left) = f.ship.lose_container();
    assert_eq!(output, "OnCrateShotDownBeforeDropoff");
    assert_eq!(left, Some(3.));
    // It flies on without it.
    assert_eq!(f.ship.landing, Landing::No);
    assert!(!f.ship.armed());
}

#[test]
fn it_flies_its_path_and_drops_its_car_where_it_is_told() {
    let mut f = Flown::new(ship(&[("CrateType", "-2"), ("target", "a")]));
    f.ship.carried = Some(7);
    assert!(f.tell("flytospecifictrackviapath", "c", None));
    f.run(6., |_| false);
    let at = f.at();
    assert!(at.x > 2000. && at.y.abs() < 300., "{at}");
    assert!((at.z - 800.).abs() < 300., "{at}");
    let car = Named { id: 7, ..PAD };
    // The input is for the car it carries, and only for that.
    f.tell("dropapc", "", None);
    assert_eq!(f.ship.carried, Some(7));
    f.tell(
        "dropapc",
        "",
        Some(Named {
            health: 750.,
            ..car
        }),
    );
    assert_eq!(f.ship.carried, None);
    let whole = Command::Release(7, Vec3::ZERO);
    assert_eq!(
        f.log[f.log.len() - 2].1,
        whole,
        "one that drives falls straight"
    );
    assert_eq!(f.log[f.log.len() - 1].1, Command::Fire("OnFinishedDropoff"));
    f.ship.carried = Some(7);
    f.tell("dropapc", "", Some(car));
    let Command::Release(7, velocity) = f.log[f.log.len() - 2].1 else {
        panic!("{:?}", f.log.last());
    };
    assert!(velocity.x > 100. && velocity.z <= 0., "{velocity}");
}

#[test]
fn it_picks_something_up() {
    let mut f = Flown::new(ship(&[]));
    f.tell("pickup", "box", Some(PAD));
    assert_eq!(f.ship.landing, Landing::Swooping);
    // It is not there any more.
    f.ship.picking_up = None;
    f.run(0.1, |_| false);
    assert_eq!(f.ship.landing, Landing::No);
    assert!(!f.tell("nosuchinput", "", None));
    assert!(INPUTS.iter().all(|input| f.tell(input, "", None)));
}
