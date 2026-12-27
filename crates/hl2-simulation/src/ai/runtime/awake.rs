//! Which NPCs look and listen at all (CAI_BaseNPC::GatherConditions, CAI_Senses), and which
//! NPCs they see.

use super::super::relationships::Disposition;
use super::super::senses::{self, SightWorld, Viewer};
use super::super::state::NpcState;
use super::{AiRuntime, PlayerState};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

const SF_WAIT_TILL_SEEN: u32 = 1;
const SF_ALWAYS_THINK: u32 = 1024;
/// CBasePlayer::Spawn's m_flFieldOfView (a cosine): NPCs take it for what the player looks at.
const PLAYER_LOOKS_AT: f32 = 0.766;

/// What the spawnflags say about an NPC's senses.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Attention {
    /// SF_NPC_WAIT_TILL_SEEN, until the player has seen it.
    unseen: bool,
    always: bool,
}

impl Attention {
    pub(super) fn new(flags: u32) -> Self {
        Self {
            unseen: flags & SF_WAIT_TILL_SEEN != 0,
            always: flags & SF_ALWAYS_THINK != 0,
        }
    }
}

impl AiRuntime {
    /// Whether an NPC looks and listens at this think: with the player in its PVS, in combat,
    /// or if it always thinks, but not at its first one (no state yet). One that waits to be seen begins when the player faces it with
    /// nothing in between (CAI_Senses::WaitingUntilSeen).
    pub(super) fn attends(
        &mut self,
        id: usize,
        scene: &Scene,
        sight: &impl SightWorld,
        player: &PlayerState,
    ) -> bool {
        let Some(actor) = self.actors.get_mut(&id) else {
            return false;
        };
        let near = actor.npc.state != NpcState::None
            && (actor.attention.always
                || actor.npc.state == NpcState::Combat
                || scene.look_targets.in_pvs(id));
        if !near || !actor.attention.unseen {
            return near;
        }
        let (eye, center) = (player.eye(), scene.states[id].origin + Vec3::Z * 8.);
        let ahead = (center - eye).truncate().normalize_or_zero();
        let faced = ahead.dot(player.facing.truncate().normalize_or_zero()) > PLAYER_LOOKS_AT;
        let seen = faced
            && eye.distance(center) < senses::LOOK_DISTANCE
            && sight.visible(eye, center, &[id]);
        actor.attention.unseen = !seen;
        seen
    }

    /// Hated, live NPCs in the view cone and look distance with a line of sight to their
    /// center (DESIGN 14n step 1). Nobody notices one that still waits for the player to see it.
    pub(super) fn sighted(
        &mut self,
        (world, scene): (&World, &Scene),
        viewer: &Viewer,
        sight: &impl SightWorld,
        precriminal: bool,
        sees_height: impl Fn(f32) -> bool,
    ) -> Vec<(usize, Vec3)> {
        self.npc_ids.get_or_insert_with(|| {
            let npcs = world.entities.iter().enumerate();
            npcs.filter(|(_, e)| e.class().starts_with("npc_"))
                .map(|(i, _)| i)
                .collect()
        });
        let (id, eye) = (viewer.entity, viewer.eye);
        let far = viewer.look_distance * viewer.look_distance;
        let npc_ids = self.npc_ids.as_deref().unwrap_or_default();
        (npc_ids.iter().copied())
            .filter(|&other| {
                let Some(state) = scene.states.get(other) else {
                    return false;
                };
                let center = state.origin + Vec3::Z * 36.;
                other != id
                    && !state.dead()
                    && state.is_visible()
                    && sees_height(state.origin.z)
                    && center.distance_squared(eye) <= far
                    && senses::in_view_cone(viewer, center)
                    && !(self.actors.get(&other)).is_some_and(|a| a.attention.unseen)
                    && self.npc_disposition(world, id, other, precriminal) == Disposition::HT
                    && sight.visible(eye, center, &[id, other])
            })
            .map(|other| (other, scene.states[other].origin))
            .collect()
    }
}
