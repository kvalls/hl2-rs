//! Places to sit that a fixture has: an `info_node_hint` per seat, which the game's actbusy
//! uses like a map's own bench, and a walk point to it. A character walks to the spot, turns
//! its back to the furniture and sits down onto it with the animation's own movement.

use glam::Vec3;
use modkit_core::{Entity, World};
use serde::Deserialize;

/// Sitting down, sitting and standing up: every person's model has it.
const ACTIVITY: &str = "ACT_BUSY_SIT_CHAIR";
/// ai_hint.h HINT_WORLD_WORK_POSITION.
const WORK_POSITION: &str = "12";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// Where a character stands before it sits, in the fixture's frame: along the wall, up
    /// from its foot and out from it.
    pub offset: [f32; 3],
    /// Turned from facing away from the wall.
    #[serde(default)]
    pub yaw: f32,
    /// A name of `scripts/actbusy.txt`.
    #[serde(default)]
    pub activity: Option<String>,
}

/// What a map file calls the seats of one placed fixture.
#[derive(Clone, Debug, Default)]
pub(crate) struct Named {
    /// Seats are `<name>_seat<n>`, from 0.
    pub name: Option<String>,
    /// The hint group of the characters that may use them by themselves.
    pub group: Option<String>,
}

/// Adds the seats' hints and walk points. `name` and `group` are used when `named` has none;
/// `spot` is where a point of the fixture's frame is in the map and `yaw` faces away from the
/// wall.
pub(crate) fn add(
    world: &mut World,
    seats: &[Seat],
    named: &Named,
    (name, group): (&str, &str),
    (spot, yaw): (impl Fn([f32; 3]) -> Vec3, f32),
) {
    let name = named.name.as_deref().unwrap_or(name);
    let group = named.group.as_deref().unwrap_or(group);
    for (n, seat) in seats.iter().enumerate() {
        let at = spot(seat.offset);
        let activity = seat.activity.as_deref().unwrap_or(ACTIVITY);
        world.nav.points.push(at);
        world.entities.push(Entity {
            properties: [
                ("classname", "info_node_hint".to_owned()),
                ("targetname", format!("{name}_seat{n}")),
                ("origin", format!("{} {} {}", at.x, at.y, at.z)),
                (
                    "angles",
                    format!("0 {} 0", (yaw + seat.yaw).rem_euclid(360.)),
                ),
                ("hinttype", WORK_POSITION.to_owned()),
                ("hintactivity", activity.to_owned()),
                ("Group", group.to_owned()),
                ("MinimumState", "1".to_owned()),
                ("MaximumState", "3".to_owned()),
            ]
            .map(|(k, v)| (k.to_owned(), v))
            .into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seat_is_a_hint_facing_out_and_a_walk_point() {
        let mut world = World::default();
        let seats = [Seat {
            offset: [1., 0., 2.],
            yaw: 90.,
            activity: None,
        }];
        let named = Named {
            name: Some("sofa".into()),
            group: None,
        };
        let spot = |[x, y, z]: [f32; 3]| Vec3::new(x, z, y);
        add(
            &mut world,
            &seats,
            &named,
            ("other", "den_seats"),
            (spot, 300.),
        );
        assert_eq!(world.nav.points, [Vec3::new(1., 2., 0.)]);
        let hint = &world.entities[0];
        assert_eq!(hint.get("targetname"), Some("sofa_seat0"));
        assert_eq!(hint.get("Group"), Some("den_seats"));
        assert_eq!(hint.get("angles"), Some("0 30 0"));
        assert_eq!(hint.get("hintactivity"), Some(ACTIVITY));
    }
}
