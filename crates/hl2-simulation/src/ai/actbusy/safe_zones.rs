//! Combat actbusy selection and damage decisions (Source SDK game/server/hl2/ai_behavior_actbusy.cpp).
//! The host supplies the live collision bounds and NPC relationships. Scheduling, including
//! consumption of the awareness condition, stays with the actor.

use super::ActBusy;
use crate::ai::relationships::Disposition;
use glam::Vec3;
use modkit_core::Entity;

/// One snapshot per combat goal, shared by its actors. Each actor keeps its own deadline.
#[derive(Debug)]
pub struct SafeZones {
    bounds: Vec<(Vec3, Vec3)>,
}

/// Which damage notification the busy actor received.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Injured {
    Actor,
    PlayerSquadmate,
    OtherSquadmate,
}

impl SafeZones {
    /// Gather world-space bounds on enable and restore. Disabled triggers still have bounds.
    /// The caller can resolve static brushes with `base_helicopter::brush_box` and supply
    /// transformed bounds for moving volumes. An ordinary goal needs no snapshot.
    pub fn collect(
        goal: &Entity,
        entities: &[Entity],
        mut world_bounds: impl FnMut(usize) -> Option<(Vec3, Vec3)>,
    ) -> Option<Self> {
        if goal.get("type")?.trim().parse::<i32>().ok()? != 1 {
            return None;
        }
        let mut bounds = Vec::new();
        if let Some(name) = goal.get("SafeZone").filter(|s| !s.is_empty()) {
            for (id, volume) in entities.iter().enumerate() {
                if volume.is_named(name) {
                    bounds.extend(world_bounds(id));
                }
            }
        }
        Some(Self { bounds })
    }

    fn contains(&self, center: Vec3) -> bool {
        self.bounds
            .iter()
            .any(|&(min, max)| center.cmpgt(min).all() && center.cmplt(max).all())
    }

    /// Only the safe-zone veto on a fresh selection. The host checks other prerequisites.
    /// Offer all active NPCs with the actor's current disposition and their world-space
    /// centers, including NPCs outside its view. Presence alone never raises awareness.
    pub fn blocks_selection(
        &self,
        actor: &ActBusy,
        needs_exit_animation: bool,
        now: f64,
        defer_until: Option<f64>,
        active_npcs: impl IntoIterator<Item = (Disposition, Vec3)>,
    ) -> bool {
        if actor.busy || actor.forced || needs_exit_animation || !actor.enabled {
            return false;
        }
        defer_until.is_some_and(|until| now < until)
            || (!self.bounds.is_empty()
                && active_npcs.into_iter().any(|(relation, center)| {
                    matches!(
                        relation,
                        Disposition::ER | Disposition::HT | Disposition::FR
                    ) && self.contains(center)
                }))
    }

    /// A returned deadline signals awareness and replaces this actor's previous deadline.
    /// None leaves both unchanged. The attacker's disposition does not gate damage.
    pub fn damage_defer_until(
        &self,
        injured: Injured,
        attacker_center: Option<Vec3>,
        now: f64,
    ) -> Option<f64> {
        (injured != Injured::OtherSquadmate && self.contains(attacker_center?)).then_some(now + 4.)
    }
}

#[cfg(test)]
mod tests {
    use super::{ActBusy, Disposition, Entity, Injured, SafeZones, Vec3};
    use crate::ai::base_helicopter::brush_box;
    use modkit_core::{BrushModel, World};

    fn entity<const N: usize>(keys: [(&str, &str); N]) -> Entity {
        Entity {
            properties: keys.map(|(key, value)| (key.into(), value.into())).into(),
        }
    }

    fn unit_zone() -> SafeZones {
        SafeZones {
            bounds: vec![(-Vec3::ONE, Vec3::ONE)],
        }
    }

    fn enabled() -> ActBusy {
        ActBusy {
            enabled: true,
            ..ActBusy::default()
        }
    }

    #[test]
    fn ordinary_goals_do_not_resolve_volumes() {
        let volumes = [entity([("targetname", "inn")])];
        for goal in [
            entity([("SafeZone", "inn")]),
            entity([("type", "0"), ("SafeZone", "inn")]),
            entity([("type", "2"), ("SafeZone", "inn")]),
        ] {
            assert!(SafeZones::collect(&goal, &volumes, |_| unreachable!()).is_none());
        }
    }

    #[test]
    fn unnamed_or_unresolved_zones_skip_the_npc_scan() {
        let volumes = [entity([("targetname", "")])];
        for name in ["", "missing"] {
            let goal = entity([("type", "1"), ("SafeZone", name)]);
            let zones = SafeZones::collect(&goal, &volumes, |_| unreachable!()).unwrap();
            let npcs = std::iter::from_fn(|| panic!("queried active NPCs"));
            assert!(!zones.blocks_selection(&enabled(), false, 1., None, npcs));
            assert_eq!(
                zones.damage_defer_until(Injured::Actor, Some(Vec3::ZERO), 1.),
                None
            );
        }
    }

    #[test]
    fn collects_all_named_disabled_brushes_and_rebuilds_on_restore() {
        let goal = entity([("type", "1"), ("safezone", "Inn")]);
        let trigger = |origin| {
            entity([
                ("classname", "trigger_multiple"),
                ("targetname", "inn"),
                ("StartDisabled", "1"),
                ("origin", origin),
                ("model", "*1"),
            ])
        };
        let world = World {
            entities: vec![
                trigger("0 0 0"),
                entity([("targetname", "other")]),
                trigger("3 0 0"),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                mins: -Vec3::ONE,
                maxs: Vec3::ONE,
                ..BrushModel::default()
            }],
            ..World::default()
        };
        let zones = SafeZones::collect(&goal, &world.entities, |id| {
            assert_ne!(id, 1);
            brush_box(&world, &world.entities[id])
        })
        .unwrap();
        assert!(zones.contains(Vec3::ZERO));
        assert!(zones.contains(Vec3::X * 3.));
        assert!(!zones.contains(Vec3::X * 1.5));

        let restored = SafeZones::collect(&goal, &world.entities, |id| {
            (id == 2).then_some((Vec3::splat(8.), Vec3::splat(10.)))
        })
        .unwrap();
        assert!(!restored.contains(Vec3::ZERO));
        assert!(!restored.contains(Vec3::X * 3.));
        assert!(restored.contains(Vec3::splat(9.)));
    }

    #[test]
    fn all_six_faces_are_excluded_but_another_volume_can_include_the_center() {
        let mut zones = unit_zone();
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for face in [axis, -axis] {
                assert!(!zones.contains(face));
                assert!(zones.contains(face * 0.999));
                assert!(!zones.contains(face * 1.001));
            }
        }
        zones.bounds.push((Vec3::ZERO, Vec3::splat(2.)));
        assert!(zones.contains(Vec3::new(1., 0.5, 0.5)));
    }

    #[test]
    fn selection_uses_active_npc_centers_and_the_actors_dispositions() {
        let zones = unit_zone();
        let actor = enabled();
        let center = Vec3::ZERO;
        let feet = center - Vec3::Z * 36.;
        let others = [
            (Disposition::HT, feet),
            (Disposition::LI, center),
            (Disposition::NU, center),
        ];
        assert!(!zones.blocks_selection(&actor, false, 1., None, others));
        for relation in [Disposition::HT, Disposition::FR, Disposition::ER] {
            let npcs = others.into_iter().chain([(relation, center)]);
            assert!(zones.blocks_selection(&actor, false, 1., None, npcs));
        }
        assert!(!zones.blocks_selection(&actor, false, 1., None, []));
    }

    #[test]
    fn only_damage_to_the_actor_or_player_squadmate_from_inside_signals_awareness() {
        let zones = unit_zone();
        for injured in [Injured::Actor, Injured::PlayerSquadmate] {
            assert_eq!(
                zones.damage_defer_until(injured, Some(Vec3::ZERO), 3.),
                Some(7.)
            );
            assert_eq!(zones.damage_defer_until(injured, Some(Vec3::X), 3.), None);
            assert_eq!(zones.damage_defer_until(injured, None, 3.), None);
        }
        assert_eq!(
            zones.damage_defer_until(Injured::OtherSquadmate, Some(Vec3::ZERO), 3.),
            None
        );
    }

    #[test]
    fn repeated_damage_renews_only_the_injured_actors_deadline() {
        let zones = unit_zone();
        let actor = enabled();
        let first = zones.damage_defer_until(Injured::Actor, Some(Vec3::ZERO), 2.);
        let renewed = zones.damage_defer_until(Injured::Actor, Some(Vec3::ZERO), 3.);
        assert!(!zones.blocks_selection(&actor, false, 6., first, []));
        assert!(zones.blocks_selection(&actor, false, 6.999, renewed, []));
        assert!(!zones.blocks_selection(&actor, false, 7., renewed, []));
        assert!(zones.blocks_selection(
            &actor,
            false,
            7.,
            renewed,
            [(Disposition::HT, Vec3::ZERO)]
        ));
    }

    #[test]
    fn busy_forced_and_exit_do_not_wait_or_consult_occupants() {
        let zones = unit_zone();
        for (busy, forced, exit) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let actor = ActBusy {
                busy,
                forced,
                ..enabled()
            };
            for deadline in [Some(10.), None] {
                let npcs = std::iter::from_fn(|| panic!("queried active NPCs"));
                assert!(!zones.blocks_selection(&actor, exit, 9., deadline, npcs));
            }
        }
    }
}
