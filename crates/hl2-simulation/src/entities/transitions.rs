//! CAI_BaseNPC::MaintainActivity: an activity on another node of its model's graph than the one
//! an NPC stands on is reached through the sequence that links the two. A cop who has come
//! running with his pistol held raises it before he aims (`Rig::transition`).

use super::{sequence_finish, Scene};
use modkit_core::World;
use std::collections::BTreeMap;

/// What follows a transition (m_nIdealSequence and its activity), and when.
#[derive(Clone, Debug)]
struct Goal {
    sequence: String,
    activity: String,
    due: f64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Transitions {
    playing: BTreeMap<usize, Goal>,
    /// The walk an NPC has ended since its animation was set last: a pose follows that one, not
    /// the one before the walk.
    walked: BTreeMap<usize, String>,
}
impl Transitions {
    pub(super) fn walked(&mut self, id: usize, sequence: String) {
        self.walked.insert(id, sequence);
    }
    /// Another animation has begun.
    pub(super) fn forget(&mut self, id: usize) {
        self.playing.remove(&id);
        self.walked.remove(&id);
    }
}

impl Scene {
    /// SetIdealActivity: the model's weighted sequence for `activity` (or a sequence by its name),
    /// at once or after a transition. False when the rig has none.
    pub fn ai_set_ideal_activity(&mut self, world: &World, id: usize, activity: &str) -> bool {
        let Some(sequence) = self.pick_sequence(world, id, activity, None) else {
            // Tells what is missing.
            return self.ai_set_activity(world, id, activity);
        };
        if let Some(goal) = self.transitions.playing.get_mut(&id) {
            (goal.sequence, goal.activity) = (sequence, activity.to_owned());
            return true;
        }
        self.advance_to(world, id, &sequence, activity)
    }

    /// AdvanceToIdealActivity.
    fn advance_to(&mut self, world: &World, id: usize, sequence: &str, activity: &str) -> bool {
        let Some((link, due)) = self.transition_to(world, id, sequence) else {
            return self.ai_set_activity(world, id, sequence);
        };
        if !self.animate(world, id, &link, false) {
            return self.ai_set_activity(world, id, sequence);
        }
        // IsActivityFinished: only the ideal sequence itself can be.
        self.ai_sequence_end.insert(id, f64::INFINITY);
        let (sequence, activity) = (sequence.to_owned(), activity.to_owned());
        let goal = Goal {
            sequence,
            activity,
            due,
        };
        self.transitions.playing.insert(id, goal);
        true
    }

    /// The sequence that leads from what the NPC shows to `sequence`, and when it will have played.
    pub(super) fn transition_to(
        &self,
        world: &World,
        id: usize,
        sequence: &str,
    ) -> Option<(String, f64)> {
        let shown = &self.states.get(id)?.animation;
        let from = self.transitions.walked.get(&id).unwrap_or(shown);
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let link = rig.transition(from, sequence)?;
        let due = self.time + sequence_finish(rig.clips.get(link)?);
        Some((link.to_owned(), due))
    }

    /// SetActivity of a walk or a run: it needs no transition, and waits for one that plays.
    pub fn ai_set_movement_activity(&mut self, world: &World, id: usize, activity: &str) -> bool {
        self.transition_left(id).is_none() && self.ai_set_activity(world, id, activity)
    }

    /// MaintainActivity at an NPC's think: a transition that has played makes way for what it leads
    /// to. The activity that has begun by that, if one has.
    pub fn ai_maintain_activity(&mut self, world: &World, id: usize) -> Option<String> {
        let goal = self.transitions.playing.get(&id)?;
        if self.time < goal.due {
            return None;
        }
        let Goal {
            sequence, activity, ..
        } = self.transitions.playing.remove(&id)?;
        self.advance_to(world, id, &sequence, &activity);
        self.transition_left(id).is_none().then_some(activity)
    }

    /// How many seconds the NPC's transition still takes; `None`: it is in none.
    pub fn transition_left(&self, id: usize) -> Option<f64> {
        let goal = self.transitions.playing.get(&id)?;
        Some((goal.due - self.time).max(0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::{Clip, Rig, Sequence};
    use modkit_core::{Entity, ModelInstance};

    const TICK: f32 = 0.015;

    /// A cop whose sequences stand on the nodes the installed police model has.
    fn cop() -> (World, Scene) {
        let clip = |frames: usize, looping| Clip {
            events: Vec::new(),
            fps: 10.,
            looping,
            frames: vec![Vec::new(); frames],
            layer: Default::default(),
        };
        let on = |name: &str, activity: &str, order, nodes| Sequence {
            nodes,
            ..Sequence::new(name, activity, 1, order)
        };
        let rig = Rig {
            clips: [
                ("pistolidle1", clip(11, true)),
                ("run_hold_pistol", clip(11, true)),
                ("standtoshootpistol", clip(4, false)),
                ("pistolangryidle2", clip(11, true)),
                ("shootp1", clip(6, false)),
            ]
            .map(|(name, clip)| (name.to_owned(), clip))
            .into(),
            sequences: vec![
                on("pistolidle1", "ACT_IDLE_PISTOL", 0, (1, 1)),
                on("run_hold_pistol", "ACT_RUN_PISTOL", 1, (1, 1)),
                on("standtoshootpistol", "ACT_TRANSITION", 2, (1, 2)),
                on("pistolangryidle2", "ACT_IDLE_ANGRY_PISTOL", 3, (2, 2)),
                on("shootp1", "ACT_RANGE_ATTACK_PISTOL", 4, (2, 2)),
            ],
            ..Default::default()
        };
        let entity = Entity {
            properties: [("classname", "npc_metropolice"), ("model", "cop.mdl")]
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .into(),
        };
        let instance = ModelInstance {
            background: false,
            model: "cop.mdl".into(),
            origin: glam::Vec3::ZERO,
            angles: glam::Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_metropolice".into(),
            solid: false,
            solid_mode: None,
            look: Default::default(),
            entity: Some(0),
        };
        let world = World {
            entities: vec![entity],
            rigs: [(instance.asset_key(), rig)].into(),
            model_instances: vec![instance],
            ..Default::default()
        };
        let scene = Scene::new(&world);
        (world, scene)
    }

    /// Thinks until the transition is over; what has begun then, and how long it took.
    fn plays(world: &World, scene: &mut Scene) -> (String, f64) {
        let start = scene.time;
        for _ in 0..200 {
            scene.tick(world, glam::Vec3::ZERO, TICK);
            assert_eq!(scene.states[0].animation, "standtoshootpistol");
            assert!(!scene.ai_activity_finished(0));
            if let Some(activity) = scene.ai_maintain_activity(world, 0) {
                return (activity, scene.time - start);
            }
        }
        panic!("the transition does not end");
    }

    #[test]
    fn a_cop_raises_his_pistol_before_he_aims() {
        let (world, mut scene) = cop();
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_IDLE_PISTOL"));
        assert_eq!(scene.states[0].animation, "pistolidle1");
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_IDLE_ANGRY_PISTOL"));
        assert_eq!(scene.states[0].animation, "standtoshootpistol");
        // What he is to do changes meanwhile: the transition plays on, the new one follows it.
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_RANGE_ATTACK_PISTOL"));
        let (activity, took) = plays(&world, &mut scene);
        assert_eq!(activity, "ACT_RANGE_ATTACK_PISTOL");
        assert!((0.29..0.35).contains(&took), "{took}");
        assert_eq!(scene.states[0].animation, "shootp1");
        assert_eq!(scene.transition_left(0), None);
        // A run needs no transition from there; one that has begun it does not cut short.
        assert!(scene.ai_set_movement_activity(&world, 0, "ACT_RUN_PISTOL"));
        assert_eq!(scene.states[0].animation, "run_hold_pistol");
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_RANGE_ATTACK_PISTOL"));
        assert!(!scene.ai_set_movement_activity(&world, 0, "ACT_RUN_PISTOL"));
        assert_eq!(plays(&world, &mut scene).0, "ACT_RANGE_ATTACK_PISTOL");
        // From one aiming sequence to the other there is nothing between.
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_IDLE_ANGRY_PISTOL"));
        assert_eq!(scene.states[0].animation, "pistolangryidle2");
    }

    #[test]
    fn after_a_run_the_run_decides_not_the_pose_before_it() {
        let (world, mut scene) = cop();
        assert!(scene.ai_set_activity(&world, 0, "pistolangryidle2"));
        scene.transitions.walked(0, "run_hold_pistol".into());
        assert!(scene.ai_reselect_activity(&world, 0, "ACT_IDLE_ANGRY_PISTOL"));
        assert_eq!(scene.states[0].animation, "standtoshootpistol");
        assert_eq!(plays(&world, &mut scene).0, "pistolangryidle2");
        // Without a run he keeps the pose he has.
        assert!(!scene.ai_reselect_activity(&world, 0, "ACT_IDLE_ANGRY_PISTOL"));
        // Another animation, a script's say, ends a transition.
        assert!(scene.ai_set_activity(&world, 0, "pistolidle1"));
        assert!(scene.ai_set_ideal_activity(&world, 0, "ACT_IDLE_ANGRY_PISTOL"));
        assert!(scene.animate(&world, 0, "run_hold_pistol", false));
        assert_eq!(scene.transition_left(0), None);
        assert_eq!(scene.ai_maintain_activity(&world, 0), None);
    }
}
