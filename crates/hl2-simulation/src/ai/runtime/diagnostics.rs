//! AI runtime counters and event logs (serialized into reports).
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Diagnostics {
    pub thinks: u64,
    /// Barnacle tongues that took hold, bites at the mouth and prey let go.
    pub barnacle_grabs: u32,
    pub barnacle_bites: u32,
    pub barnacle_releases: u32,
    /// NPC falls that ended (entity, z, what the trace hit, start solid, fraction); the
    /// last 16.
    pub fall_landings: Vec<(usize, f32, Option<usize>, bool, f32)>,
    /// Falling NPCs pushed out of the player's box before their step (tick-order overlap).
    pub player_box_pushouts: u32,
    /// SCHED_ZOMBIE_ATTACKITEM claws that struck their obstructor.
    pub obstructor_swats: u32,
    /// CNPC_Combine flush-grenade checks by outcome (out_of_range, moving, no_toss, ready).
    pub grenade_checks: BTreeMap<String, u32>,
    /// Melee swings that struck an NPC.
    pub npc_melee_hits: u64,
    pub scripted_skips: u64,
    pub sentences: u64,
    /// Sentences FOkToMakeSound refused (equal or lower priority while speaking).
    pub culled_sentences: u64,
    pub player_hits: u64,
    pub unknown_goals: BTreeMap<String, u32>,
    /// AI move requests the npc Controller refused, by reason.
    pub blocked_moves: BTreeMap<String, u32>,
    /// NPC weapon shots fired and pellets that struck the player (host-counted).
    pub shots_fired: u64,
    pub bullet_hits_on_player: u64,
    /// Player-ally concepts by outcome ("TLK_WOUND:spoken", "TLK_STARTCOMBAT:semaphore").
    pub ally_speech: BTreeMap<String, u32>,
    /// Sentence groups spoken, and those MatchesCriteria refused (e.g. IN_SQUAD lines of
    /// an NPC without a squad of two).
    pub sentence_groups: BTreeMap<String, u32>,
    pub criteria_refused: BTreeMap<String, u32>,
    /// Squad events: joins, deaths, SquadNewEnemy enemies given, memories shared.
    pub squad_events: BTreeMap<String, u32>,
    /// g_interactionHitByPlayerThrownPhysObj dispatches.
    pub thrown_object_hits: u64,
}
