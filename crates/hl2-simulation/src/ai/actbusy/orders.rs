//! ForceNPCToActBusy's parameter: "<npc> [hint] [teleport] [nearest] [$movement] [max time]".
use super::ActBusy;
use crate::ai::schedule::{AiNpc, Motor};
use crate::npc::MoveStyle;
use modkit_core::World;
use std::collections::BTreeSet;

/// What ForceNPCToActBusy asks for besides the NPC (CAI_ActBusyGoal::InputForceNPCToActBusy).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order<'a> {
    /// Every word that is none of the others: a hint node's name.
    pub hints: Vec<&'a str>,
    pub teleport: bool,
    pub nearest: bool,
    /// "$plaza_walk_all": the activity or sequence that takes the NPC there.
    pub movement: Option<&'a str>,
    /// "see:<entity>" (not reconstructed).
    pub see: Option<&'a str>,
    pub max_time: Option<f32>,
}
impl<'a> Order<'a> {
    /// The NPC's name and its order.
    pub fn parse(parameter: &'a str) -> (&'a str, Self) {
        let mut words = parameter.split_whitespace();
        let npc = words.next().unwrap_or("");
        let mut order = Self::default();
        for word in words {
            if word == "nearest" {
                order.nearest = true;
            } else if word.starts_with("teleport") {
                order.teleport = true;
            } else if let Some(entity) = word.strip_prefix("see:") {
                order.see = Some(entity);
            } else if let Some(movement) = word.strip_prefix('$') {
                order.movement = Some(movement);
            } else if let Ok(seconds) = word.parse() {
                order.max_time = Some(seconds);
            } else {
                order.hints.push(word);
            }
        }
        (npc, order)
    }
}

/// SetMovementActivity(m_ForcedActivity): an activity that walks or runs, else the move with the
/// named sequence.
pub fn move_style(movement: &str) -> MoveStyle {
    MoveStyle::parse(movement).unwrap_or(MoveStyle::Walk)
}

/// The sequences the map's ForceNPCToActBusy outputs send the NPC `name` with.
pub fn move_sequences(world: &World, name: &str) -> BTreeSet<String> {
    (world.entities.iter())
        .flat_map(|entity| &entity.properties)
        .filter(|(key, _)| key.starts_with("On"))
        .filter_map(|(key, value)| crate::entities::output(key, value))
        .filter(|output| output.input.eq_ignore_ascii_case("ForceNPCToActBusy"))
        .filter_map(|output| {
            let (npc, order) = Order::parse(&output.parameter);
            let movement = order.movement.filter(|_| npc.eq_ignore_ascii_case(name))?;
            matches!(move_style(movement), MoveStyle::Custom(_)).then(|| movement.to_owned())
        })
        .collect()
}

impl ActBusy {
    /// How the NPC goes to its hint: the forced activity, else a walk.
    pub(super) fn move_style(&self) -> MoveStyle {
        self.movement.as_deref().map_or(MoveStyle::Walk, move_style)
    }
    /// TASK_ACTBUSY_WALK_PATH_TO_BUSY.
    pub(super) fn start_walk_task(&self, npc: &mut AiNpc, motor: &mut dyn Motor) {
        let activity = self.movement.as_deref().unwrap_or("ACT_WALK");
        npc.activity = activity.to_owned();
        motor.set_movement_activity(activity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_reads_its_words_in_any_place() {
        let (npc, order) = Order::parse("citizen_platform_1 bench_1 $plaza_walk_all 0");
        assert_eq!(
            (npc, order.hints.as_slice()),
            ("citizen_platform_1", &["bench_1"][..])
        );
        assert_eq!(order.movement, Some("plaza_walk_all"));
        assert_eq!((order.max_time, order.teleport), (Some(0.), false));
        let (npc, order) = Order::parse("girl nearest clutch teleport see:!player");
        assert_eq!((npc, order.see), ("girl", Some("!player")));
        assert!(order.teleport && order.nearest && order.movement.is_none());
        assert_eq!(Order::parse(""), ("", Order::default()));
    }

    #[test]
    fn only_a_sequence_is_a_custom_move() {
        assert_eq!(move_style("ACT_RUN"), MoveStyle::Run);
        assert_eq!(move_style("run_all"), MoveStyle::custom("run_all"));
        let entity = |value: &str| modkit_core::Entity {
            properties: vec![(
                "OnTrigger".into(),
                format!("busy,ForceNPCToActBusy,{value},0,-1"),
            )],
        };
        let world = World {
            entities: vec![
                entity("man bench $plaza_walk_all 0"),
                entity("Man rail $ACT_RUN 0"),
            ],
            ..Default::default()
        };
        let moves = move_sequences(&world, "MAN");
        assert_eq!(moves, BTreeSet::from(["plaza_walk_all".to_owned()]));
        assert!(move_sequences(&world, "other").is_empty());
    }
}
