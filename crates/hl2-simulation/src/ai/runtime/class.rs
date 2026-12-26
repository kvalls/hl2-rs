//! What each AI class answers for itself: its goals, requests, senses and schedule hooks.

use super::super::bird::{self, Bird};
use super::super::gunner::Gunner;
use super::super::host::ActivityRules;
use super::super::manhack::{self, Manhack};
use super::super::scanner::{self, Scanner};
use super::super::standoff::{Standoff, Tactics};
use super::{
    assault, headcrab, humanoid, zombie, AiActor, Behavior, CopRequest, Headcrab, Humanoid,
    Metropolice, Zombie, METROPOLICE_FOV, METROPOLICE_SOUNDS,
};
use serde::Serialize;

/// What an actor is, with what only that class keeps.
#[derive(Clone, Debug, Serialize)]
pub enum AiClass {
    Metropolice(Box<Metropolice>),
    Humanoid(Box<Humanoid>),
    Zombie(Box<Zombie>),
    Headcrab(Box<Headcrab>),
    Bird(Box<Bird>),
    Scanner(Box<Scanner>),
    Manhack(Box<Manhack>),
}

impl AiActor {
    pub(super) fn stop_navigation(
        &mut self,
        scene: &mut crate::entities::Scene,
        controller: &mut crate::npc::Controller,
    ) -> bool {
        let Some(key) = self.goal.take() else {
            return false;
        };
        controller.cancel(key);
        controller.forget(key);
        scene.ai_forget_move(key);
        true
    }

    pub(super) fn movement_target(
        &self,
        scene: &crate::entities::Scene,
        player: super::PlayerState,
    ) -> Option<glam::Vec3> {
        let player_target = self.class.cop().is_some() || self.follows_player();
        let command_goal = match &self.class {
            AiClass::Humanoid(h) => h.follow.as_ref().and_then(|f| f.destination()),
            _ => None,
        };
        let cop_target = self.class.cop().and_then(|c| c.target_entity);
        match cop_target {
            Some(t) if t != super::PLAYER => scene.states.get(t).map(|s| s.origin),
            _ => command_goal.or((player_target && !player.noclip).then_some(player.feet)),
        }
    }

    /// Following the player: a player-squad member or an `SF_CITIZEN_FOLLOW`
    /// citizen (the follow behavior's target is then supplied).
    pub fn follows_player(&self) -> bool {
        if self.squad.as_deref() == Some("player_squad") {
            return true;
        }
        matches!(&self.class, AiClass::Humanoid(h) if h.follow.as_ref().is_some_and(|f| f.sf_follow))
    }
}

impl AiClass {
    /// The class's own part of OnTakeDamage_Alive.
    pub fn hurt(&mut self, report: &crate::entities::NpcDamage, scene: &crate::entities::Scene) {
        if let Self::Manhack(m) = self {
            let health = scene.states.get(report.victim).map_or(0., |s| s.value);
            let max = scene.skill.get("sk_manhack_health", manhack::MAX_HEALTH);
            m.hurt(report, (health, max), scene.time);
        }
    }
    pub fn cop(&self) -> Option<&Metropolice> {
        match self {
            Self::Metropolice(cop) => Some(cop),
            _ => None,
        }
    }
    pub fn cop_mut(&mut self) -> Option<&mut Metropolice> {
        match self {
            Self::Metropolice(cop) => Some(cop),
            _ => None,
        }
    }
    pub fn humanoid(&self) -> Option<&Humanoid> {
        match self {
            Self::Humanoid(h) => Some(h),
            _ => None,
        }
    }
    /// The hosted CAI_FuncTankBehavior.
    pub fn gunner(&self) -> Option<&Gunner> {
        match self {
            Self::Metropolice(cop) => Some(&cop.gunner),
            Self::Humanoid(h) => Some(&h.gunner),
            _ => None,
        }
    }
    pub fn gunner_mut(&mut self) -> Option<&mut Gunner> {
        match self {
            Self::Metropolice(cop) => Some(&mut cop.gunner),
            Self::Humanoid(h) => Some(&mut h.gunner),
            _ => None,
        }
    }
    /// The hosted CAI_AssaultBehavior.
    pub fn assault(&self) -> Option<&assault::Assault> {
        match self {
            Self::Metropolice(cop) => cop.assault.as_ref(),
            Self::Humanoid(h) => h.assault.as_ref(),
            Self::Zombie(z) => z.assault.as_ref(),
            Self::Headcrab(h) => h.assault.as_ref(),
            Self::Bird(b) => b.assault.as_ref(),
            Self::Scanner(s) => s.assault.as_ref(),
            Self::Manhack(m) => m.assault.as_ref(),
        }
    }
    pub fn assault_mut(&mut self) -> &mut Option<assault::Assault> {
        match self {
            Self::Metropolice(cop) => &mut cop.assault,
            Self::Humanoid(h) => &mut h.assault,
            Self::Zombie(z) => &mut z.assault,
            Self::Headcrab(h) => &mut h.assault,
            Self::Bird(b) => &mut b.assault,
            Self::Scanner(s) => &mut s.assault,
            Self::Manhack(m) => &mut m.assault,
        }
    }
    /// The hosted CAI_StandoffBehavior (CreateBehaviors of the cop, the soldier and the
    /// player's companions).
    pub fn standoff(&self) -> Option<&Standoff> {
        match self {
            Self::Metropolice(cop) => cop.standoff.as_ref(),
            Self::Humanoid(h) => h.standoff.as_ref(),
            _ => None,
        }
    }
    pub fn standoff_mut(&mut self) -> Option<&mut Option<Standoff>> {
        match self {
            Self::Metropolice(cop) => Some(&mut cop.standoff),
            Self::Humanoid(h) => Some(&mut h.standoff),
            _ => None,
        }
    }
    /// What a running standoff's activities and searches respect.
    pub(super) fn tactics(&self) -> Tactics {
        let running = self.standoff().filter(|s| s.running);
        running.map(Standoff::tactics).unwrap_or_default()
    }
    /// m_flDistTooFar: a standoff knows no enemy too far away. (SF_NPC_LONG_RANGE is not read.)
    pub(super) fn dist_too_far(&self) -> f32 {
        if self.standoff().is_some_and(|s| s.running) {
            f32::MAX
        } else {
            1024.
        }
    }
    pub(super) fn requests_mut(&mut self) -> &mut Vec<CopRequest> {
        match self {
            Self::Metropolice(cop) => &mut cop.requests,
            Self::Humanoid(h) => &mut h.requests,
            Self::Zombie(z) => &mut z.requests,
            Self::Headcrab(h) => &mut h.requests,
            Self::Bird(b) => &mut b.requests,
            Self::Scanner(s) => &mut s.requests,
            Self::Manhack(m) => &mut m.requests,
        }
    }
    pub(super) fn behavior_mut(&mut self) -> &mut dyn Behavior {
        match self {
            Self::Metropolice(cop) => cop.as_mut(),
            Self::Humanoid(h) => h.as_mut(),
            Self::Zombie(z) => z.as_mut(),
            Self::Headcrab(h) => h.as_mut(),
            Self::Bird(b) => b.as_mut(),
            Self::Scanner(s) => s.as_mut(),
            Self::Manhack(m) => m.as_mut(),
        }
    }
    /// IRelationType: a scanner leaves the player alone while he is precriminal, whatever the
    /// class table says.
    pub(super) fn spares_precriminal(&self) -> bool {
        matches!(self, Self::Scanner(_))
    }
    /// NPC_TranslateActivity's rules for this class now: a manhack's blades are active once its
    /// deploy opened them (m_bBladesActive), so a packed one still idles shut.
    pub(super) fn activity_rules(&self) -> ActivityRules {
        ActivityRules {
            combine: matches!(self, Self::Humanoid(h) if h.kind == humanoid::Kind::Combine),
            walk_only: matches!(self, Self::Zombie(z) if z.kind != zombie::Kind::Fast),
            flies: matches!(self, Self::Manhack(m) if !m.blade_shut),
            mans_gun: self.gunner().is_some_and(|g| g.mounted),
        }
    }
    /// m_flFieldOfView.
    pub(super) fn field_of_view(&self) -> f32 {
        match self {
            Self::Metropolice(_) => METROPOLICE_FOV,
            Self::Humanoid(h) => h.kind.field_of_view(),
            Self::Zombie(_) => zombie::FIELD_OF_VIEW,
            Self::Headcrab(_) => headcrab::FIELD_OF_VIEW,
            Self::Bird(_) => bird::FIELD_OF_VIEW,
            Self::Scanner(_) => scanner::FIELD_OF_VIEW,
            Self::Manhack(_) => manhack::FIELD_OF_VIEW,
        }
    }
    /// GetSoundInterests.
    pub(super) fn sound_interests(&self) -> u32 {
        match self {
            Self::Metropolice(_) => METROPOLICE_SOUNDS,
            Self::Humanoid(h) => h.kind.sound_interests(),
            Self::Bird(b) => b.sound_interests(),
            Self::Scanner(s) => s.sound_interests(),
            Self::Manhack(m) => m.sound_interests(),
            // CAI_BaseNPC::GetSoundInterests (SOUND_PLAYER_VEHICLE has no source here).
            Self::Zombie(_) | Self::Headcrab(_) => {
                use super::senses::sound;
                sound::WORLD | sound::COMBAT | sound::PLAYER | sound::BULLET_IMPACT
            }
        }
    }
}
