//! A cop's shove and the blows of his stunstick (SDK npc_metropolice.cpp OnAnimEventShove,
//! weapon_stunstick.cpp).
use super::{
    forward, segment_hits_box, Context, CopRequest, Metropolice, PLAYER, STUNSTICK_DAMAGE,
};
use glam::Vec3;

impl Metropolice {
    /// The swept melee box hits the player's hull (CheckTraceHullAttack without the
    /// world trace; the runtime checks the line of sight).
    pub(super) fn hull_hits_player(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> bool {
        let Some(player) = self.player else {
            return false;
        };
        let box_min = player.feet + Vec3::new(-16., -16., 0.) - maxs;
        let box_max = player.feet + Vec3::new(16., 16., 72.) - mins;
        segment_hits_box(start, end, box_min, box_max)
    }
    /// OnAnimEventShove: 16 units ahead from the body center, 15 DMG_CLUB, view punch
    /// (8, 14, 0) and a 250 u/s push; damage only once the player is a criminal.
    pub(super) fn shove(&mut self, ctx: &Context) {
        let forward = forward(ctx.yaw);
        let start = ctx.origin + Vec3::Z * 36.;
        if !self.hull_hits_player(
            start,
            start + forward * 16.,
            Vec3::splat(-16.),
            Vec3::splat(16.),
        ) {
            return;
        }
        let player = self.player.expect("hit implies a player");
        let mut push = (player.feet - ctx.origin).normalize_or_zero();
        if !player.on_ground {
            push.z = 0.;
        }
        self.requests.push(CopRequest::PlayerHit {
            damage: self.player_damage(15., player.suit),
            punch: Vec3::new(8., 14., 0.),
            impulse: push * 250.,
            fade: None,
            knock_out: false,
        });
        self.requests
            .push(CopRequest::Sound("NPC_Metropolice.Shove"));
    }
    /// The CTraceFilterMetroPolice rule: a precriminal player takes no damage; with the
    /// suit, a quarter.
    pub(super) fn player_damage(&self, damage: f32, suit: bool) -> f32 {
        if self.precriminal {
            0.
        } else if suit {
            damage * 0.25
        } else {
            damage
        }
    }
    /// CWeaponStunStick EVENT_WEAPON_MELEE_HIT: a 32-unit swing from the shoot position
    /// (toward the enemy when within 0.8 of facing), box (-16,-16,-40)..(16,16,16).
    pub(super) fn stunstick_hit(&mut self, ctx: &Context, knock_out: bool) {
        let mut direction = forward(ctx.yaw);
        let start = ctx.origin + Vec3::Z * 60.;
        // Toward GetEnemy()->WorldSpaceCenter() (an NPC enemy: feet + 36), else the player.
        let enemy_center = match ctx.enemy {
            Some((id, feet)) if id != PLAYER => Some(feet + Vec3::Z * 36.),
            _ => self.player.map(|p| p.center),
        };
        if let Some(center) = enemy_center {
            let delta = (center - start).normalize_or_zero();
            if delta
                .truncate()
                .normalize_or_zero()
                .dot(direction.truncate())
                > 0.8
            {
                direction = delta;
            }
        }
        if !self.hull_hits_player(
            start,
            start + direction * 32.,
            Vec3::new(-16., -16., -40.),
            Vec3::splat(16.),
        ) {
            self.requests.push(CopRequest::Swing {
                start,
                end: start + direction * 32.,
                mins: Vec3::new(-16., -16., -40.),
                maxs: Vec3::splat(16.),
                damage: self.stunstick_damage(),
            });
            return;
        }
        let player = self.player.expect("hit implies a player");
        self.requests.push(CopRequest::Sound("melee_hit"));
        let yaw_kick = -48. + 24. * ctx.random;
        if knock_out {
            self.requests.push(CopRequest::PlayerHit {
                damage: self.player_damage(self.stunstick_damage(), player.suit),
                punch: Vec3::new(-16., yaw_kick, 2.),
                impulse: Vec3::ZERO,
                fade: Some((
                    [255, 255, 255, 255],
                    0.2,
                    1.,
                    crate::player_damage::FFADE_OUT
                        | crate::player_damage::FFADE_PURGE
                        | crate::player_damage::FFADE_STAYOUT,
                )),
                knock_out: true,
            });
            return;
        }
        // StunnedTarget.
        self.last_attack = ctx.now;
        self.player_hits += 1;
        self.requests.push(CopRequest::Output("OnStunnedPlayer"));
        let mut push = if player.on_me {
            Vec3::new(direction.x, direction.y, 0.)
        } else {
            player.feet - ctx.origin
        }
        .normalize_or_zero()
            * 500.;
        if !player.on_ground {
            push.z = 0.;
        }
        self.requests.push(CopRequest::PlayerHit {
            damage: self.player_damage(self.stunstick_damage(), player.suit),
            punch: Vec3::new(-16., yaw_kick, 2.),
            impulse: push,
            fade: Some(([128, 0, 0, 128], 0.5, 0.1, crate::player_damage::FFADE_IN)),
            knock_out: false,
        });
    }
    /// sk_npc_dmg_stunstick, set by the runtime from skill.cfg.
    pub(super) fn stunstick_damage(&self) -> f32 {
        STUNSTICK_DAMAGE.with(|d| d.get())
    }
}
