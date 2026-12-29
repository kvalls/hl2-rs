//! Dog's pickup and throw decisions (Source SDK game/server/hl2/npc_dog.cpp).
//! The host resolves input entities, moves bodies and confirms a hold at the actual
//! pickup or catch. Selecting an object alone never gives Dog possession.
use super::zombie::dist_approx_2d;
use glam::Vec3;

/// A candidate with a physics body and collision data, in entity search order.
#[derive(Clone, Copy, Debug)]
pub struct Candidate<'a> {
    pub entity: usize,
    pub class: &'a str,
    pub center: Vec3,
    pub mass: f32,
    pub movable: bool,
    pub player_held: bool,
    /// Either debris collision group.
    pub debris: bool,
    pub visible: bool,
}

/// A name can designate a non-prop, including a roller mine. An unresolved name leaves
/// the target empty. Only an empty name or a known unreachable target starts a prop scan.
pub fn find_pickup<'a>(
    name: &str,
    resolve: impl FnOnce(&str) -> Option<usize>,
    unreachable: &[usize],
    origin: Vec3,
    eye_z: f32,
    candidates: impl IntoIterator<Item = Candidate<'a>>,
) -> Option<usize> {
    if !name.is_empty() {
        let id = resolve(name)?;
        if !unreachable.contains(&id) {
            return Some(id);
        }
    }

    let mut best = None;
    let mut nearest = 99_999.;
    for prop in candidates {
        if prop.class != "prop_physics"
            || unreachable.contains(&prop.entity)
            || prop.mass > 250.
            || prop.center.z > eye_z
            || !prop.movable
            || prop.player_held
            || prop.debris
            || !prop.visible
        {
            continue;
        }
        let distance = dist_approx_2d(origin, prop.center);
        if distance < nearest {
            best = Some(prop.entity);
            nearest = distance;
        }
    }
    best
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Idle,
    CatchThrow,
    WaitAndCatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
    pub entity: usize,
    pub held: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Request<'a> {
    SetPickupTarget(&'a str),
    StartCatchThrowBehavior(&'a str),
    StopCatchThrowBehavior,
    StartWaitAndCatch,
    StopWaitAndCatch,
    /// The input caller, which can differ from the activator.
    PlayerPickupObject(Option<usize>),
    SetThrowArcModifier(f32),
    /// Already resolved in the caller and activator context. None clears the override.
    SetThrowTarget(Option<usize>),
}

/// The host releases a held body at the gun before resolving any new search.
#[must_use]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change<'a> {
    pub release: Option<usize>,
    /// Some("") requests the automatic physics prop search.
    pub search: Option<&'a str>,
    /// Interrupt the previous object task even if there was no held body.
    pub lost_object: bool,
}

#[derive(Debug)]
pub struct CatchThrow {
    pub mode: Mode,
    /// The behavior's recurring search name, independent of a one-off pickup request.
    pub object_name: Option<String>,
    pub object: Option<Object>,
    pub throw_target: Option<usize>,
    pub arc_modifier: f32,
    pub catch_until: f64,
    pub next_swat: f64,
}

impl Default for CatchThrow {
    fn default() -> Self {
        Self {
            mode: Mode::Idle,
            object_name: None,
            object: None,
            throw_target: None,
            arc_modifier: 1.,
            catch_until: 0.,
            next_swat: 0.,
        }
    }
}

impl CatchThrow {
    /// Handle one request in delivery order. The host supplies the search result before
    /// delivering the next input, even when both were due on the same tick.
    pub fn apply<'a>(&mut self, request: Request<'a>) -> Change<'a> {
        let mut change = Change::default();
        match request {
            Request::SetThrowTarget(target) => self.throw_target = target,
            Request::SetThrowArcModifier(arc) => self.arc_modifier = arc,
            Request::SetPickupTarget(name) => {
                change.release = self.release();
                change.search = Some(name);
            }
            Request::PlayerPickupObject(caller) => {
                let accepts = self.mode == Mode::WaitAndCatch
                    || (self.mode == Mode::CatchThrow && self.object_name.is_some());
                if accepts && self.object.map(|o| o.entity) != caller {
                    change.release = self.release();
                    self.object = caller.map(|entity| Object {
                        entity,
                        held: false,
                    });
                }
            }
            Request::StartCatchThrowBehavior(name) => {
                self.restart(Mode::CatchThrow, &mut change);
                self.object_name = (!name.is_empty()).then(|| name.to_owned());
                change.search = Some(name);
            }
            Request::StartWaitAndCatch => self.restart(Mode::WaitAndCatch, &mut change),
            Request::StopCatchThrowBehavior => {
                self.restart(Mode::Idle, &mut change);
                self.object_name = None;
            }
            Request::StopWaitAndCatch => self.restart(Mode::Idle, &mut change),
        }
        change
    }

    fn release(&mut self) -> Option<usize> {
        self.object.take().filter(|o| o.held).map(|o| o.entity)
    }

    fn restart(&mut self, mode: Mode, change: &mut Change<'_>) {
        change.release = self.release();
        change.lost_object = true;
        self.mode = mode;
        self.catch_until = 0.;
        self.next_swat = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::{find_pickup, Candidate, CatchThrow, Change, Mode, Object, Request, Vec3};

    fn prop(entity: usize, x: f32, y: f32) -> Candidate<'static> {
        Candidate {
            entity,
            class: "prop_physics",
            center: Vec3::new(x, y, 64.),
            mass: 250.,
            movable: true,
            player_held: false,
            debris: false,
            visible: true,
        }
    }

    fn nearest(props: &[Candidate<'_>]) -> Option<usize> {
        find_pickup(
            "",
            |_| unreachable!(),
            &[],
            Vec3::ZERO,
            64.,
            props.iter().copied(),
        )
    }

    fn carrying() -> CatchThrow {
        CatchThrow {
            mode: Mode::CatchThrow,
            object_name: Some("basket".into()),
            object: Some(Object {
                entity: 5,
                held: true,
            }),
            throw_target: Some(11),
            catch_until: 12.,
            next_swat: 9.,
            ..CatchThrow::default()
        }
    }

    #[test]
    fn explicit_name_can_choose_a_non_prop_without_scanning_or_substituting() {
        for expected in [Some(19), None] {
            let candidates = std::iter::from_fn(|| panic!("unexpected prop scan"));
            let found = find_pickup(
                "ball",
                |name| {
                    assert_eq!(name, "ball");
                    expected
                },
                &[],
                Vec3::ZERO,
                64.,
                candidates,
            );
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn a_known_unreachable_name_allows_other_props_but_excludes_failed_objects() {
        let candidates = [prop(1, 0., 0.), prop(2, 1., 0.), prop(3, 5., 0.)];
        assert_eq!(
            find_pickup("box", |_| Some(1), &[1, 2], Vec3::ZERO, 64., candidates),
            Some(3)
        );
    }

    #[test]
    fn automatic_search_uses_horizontal_manhattan_distance_and_first_on_ties() {
        let mut low = prop(2, -7., 0.);
        low.center.z = -150.;
        assert_eq!(nearest(&[prop(1, 4., 4.), low, prop(3, 0., 7.)]), Some(2));
        assert_eq!(nearest(&[prop(1, 99_999., 0.)]), None);
    }

    #[test]
    fn automatic_search_accepts_the_mass_and_height_limits_but_skips_ineligible_props() {
        let good = prop(1, 5., 0.);
        let mut bad = [prop(2, 0., 1.); 7];
        bad[0].class = "npc_rollermine";
        bad[1].mass += 0.1;
        bad[2].center.z += 0.1;
        bad[3].movable = false;
        bad[4].player_held = true;
        bad[5].debris = true;
        bad[6].visible = false;
        assert_eq!(nearest(&bad), None);
        for item in bad {
            assert_eq!(nearest(&[item, good]), Some(1));
        }
    }

    #[test]
    fn one_off_pickup_preserves_the_recurring_name_and_deadlines() {
        let mut state = carrying();
        let change = state.apply(Request::SetPickupTarget(""));
        assert_eq!(change.release, Some(5));
        assert_eq!(change.search, Some(""));
        assert!(!change.lost_object);
        assert_eq!(state.object, None);
        assert_eq!(state.mode, Mode::CatchThrow);
        assert_eq!(state.object_name.as_deref(), Some("basket"));
        assert_eq!((state.catch_until, state.next_swat), (12., 9.));
        assert_eq!(state.apply(Request::SetPickupTarget("box")).release, None);
    }

    #[test]
    fn restarting_with_a_new_name_drops_the_old_body_and_interrupts_the_old_task() {
        let mut state = carrying();
        let change = state.apply(Request::StartCatchThrowBehavior("ball"));
        assert_eq!(change.release, Some(5));
        assert_eq!(change.search, Some("ball"));
        assert!(change.lost_object);
        assert_eq!(state.object_name.as_deref(), Some("ball"));
        assert_eq!(state.throw_target, Some(11));
        assert_eq!(state.object, None);
        assert_eq!((state.catch_until, state.next_swat), (0., 0.));
    }

    #[test]
    fn stop_interrupts_even_an_unheld_search_without_releasing_an_unowned_body() {
        let mut state = carrying();
        state.object.as_mut().unwrap().held = false;
        let change = state.apply(Request::StopCatchThrowBehavior);
        assert!(change.lost_object);
        assert_eq!(change.release, None);
        assert_eq!(change.search, None);
        assert_eq!(state.mode, Mode::Idle);
        assert_eq!(state.object_name, None);
        assert_eq!(state.object, None);
        assert_eq!((state.catch_until, state.next_swat), (0., 0.));
    }

    #[test]
    fn wait_tracks_the_player_pickup_caller_without_claiming_its_body() {
        let mut state = carrying();
        let wait = state.apply(Request::StartWaitAndCatch);
        assert_eq!(wait.release, Some(5));
        assert_eq!(wait.search, None);
        assert_eq!(state.mode, Mode::WaitAndCatch);
        assert_eq!(
            state.apply(Request::PlayerPickupObject(Some(9))),
            Change::default()
        );
        assert_eq!(
            state.object,
            Some(Object {
                entity: 9,
                held: false
            })
        );
        let stop = state.apply(Request::StopWaitAndCatch);
        assert!(stop.lost_object);
        assert_eq!(state.object, None);
        assert_eq!(state.mode, Mode::Idle);
    }

    #[test]
    fn player_pickup_replaces_a_different_named_object_only_once() {
        let mut state = carrying();
        assert_eq!(
            state.apply(Request::PlayerPickupObject(Some(5))),
            Change::default()
        );
        let change = state.apply(Request::PlayerPickupObject(Some(9)));
        assert_eq!(change.release, Some(5));
        assert_eq!(
            state.object,
            Some(Object {
                entity: 9,
                held: false
            })
        );
        assert_eq!((state.catch_until, state.next_swat), (12., 9.));
        assert_eq!(
            state.apply(Request::PlayerPickupObject(Some(9))),
            Change::default()
        );
    }

    #[test]
    fn idle_and_automatic_modes_ignore_player_pickups() {
        let mut state = CatchThrow::default();
        let pickup = Request::PlayerPickupObject(Some(8));
        assert_eq!(state.apply(pickup), Change::default());
        assert_eq!(state.object, None);
        let start = state.apply(Request::StartCatchThrowBehavior(""));
        assert_eq!(start.search, Some(""));
        assert_eq!(state.object_name, None);
        assert_eq!(state.apply(pickup), Change::default());
        assert_eq!(state.object, None);
    }

    #[test]
    fn aim_settings_preserve_the_held_object_and_can_clear_the_target() {
        let mut state = carrying();
        assert_eq!(state.arc_modifier, 1.);
        let before = state.object;
        assert_eq!(
            state.apply(Request::SetThrowArcModifier(0.6)),
            Change::default()
        );
        assert_eq!(
            state.apply(Request::SetThrowTarget(None)),
            Change::default()
        );
        assert_eq!(state.arc_modifier, 0.6);
        assert_eq!(state.throw_target, None);
        assert_eq!(state.object, before);
    }
}
