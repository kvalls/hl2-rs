//! Whom an NPC's shots spare: friends standing in the way and squadmates beside the line of fire
//! (CBaseCombatWeapon and CAI_BaseNPC::WeaponLOSCondition, PointInSpread).
use super::{
    conditions::{
        Cond, COND_WEAPON_BLOCKED_BY_FRIEND, COND_WEAPON_PLAYER_IN_SPREAD,
        COND_WEAPON_SIGHT_OCCLUDED,
    },
    host::GUN_HEIGHT,
    metropolice::{segment_hits_box, PLAYER},
    senses::SightWorld,
};
use crate::npc_probe::ActorHull;
use glam::Vec3;

/// Nobody further beside the line of fire than this is in its way.
const BESIDE: f32 = 96.;
/// The cosine between the shot and somebody near it that is too little for a weapon's spread.
const SPREAD: f32 = 0.99145;
/// How wide the human hull is.
pub const HUMAN_WIDTH: f32 = 26.;

/// Whom an armed NPC must not hit, as it begins to think.
#[derive(Clone, Debug, Default)]
pub struct Spared {
    /// Everybody else's body, and whether the NPC hates it.
    pub bodies: Vec<(ActorHull, bool)>,
    /// Feet and hull width of its squadmates.
    pub mates: Vec<(Vec3, f32)>,
    /// The player's middle, where the NPC minds him: a companion.
    pub player: Option<Vec3>,
}

impl Spared {
    /// What keeps `me`, standing at `feet`, from hitting `target` on its enemy; None for a clear
    /// shot.
    pub fn in_the_way(
        &self,
        sight: &dyn SightWorld,
        (me, feet): (usize, Vec3),
        (enemy, target): (usize, Vec3),
    ) -> Option<Cond> {
        let gun = feet + Vec3::Z * GUN_HEIGHT;
        if !sight.visible(gun, target, &[me, enemy]) {
            return Some(COND_WEAPON_SIGHT_OCCLUDED);
        }
        let hit = |body: &ActorHull| {
            let id = body.entity.unwrap_or(PLAYER);
            let (low, high) = (body.feet + body.hull.mins, body.feet + body.hull.maxs);
            id != me && id != enemy && segment_hits_box(gun, target, low, high)
        };
        let far = |(body, _): &(ActorHull, bool)| body.feet.distance_squared(gun);
        let first = (self.bodies.iter())
            .filter(|(body, _)| hit(body))
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        if first.is_some_and(|&(_, hated)| !hated) {
            return Some(COND_WEAPON_BLOCKED_BY_FRIEND);
        }
        let beside = |(place, width): (Vec3, f32)| in_spread(feet, target, place, width);
        if self.player.is_some_and(|at| beside((at, HUMAN_WIDTH))) {
            return Some(COND_WEAPON_PLAYER_IN_SPREAD);
        }
        let mate = self.mates.iter().any(|&mate| beside(mate));
        mate.then_some(COND_WEAPON_BLOCKED_BY_FRIEND)
    }
}

/// CAI_BaseNPC::PointInSpread: somebody `width` wide at `point` is nearer than the target and
/// close to the line of fire: within the weapon's spread, or his body may reach it.
fn in_spread(from: Vec3, target: Vec3, point: Vec3, width: f32) -> bool {
    let (line, to) = (target - from, point - from);
    let off = |to: Vec3, line: Vec3| match line.length_squared() < 1e-5 {
        true => to.length(),
        false => to.reject_from(line).length(),
    };
    let flat = |v: Vec3| v.truncate().extend(0.);
    if off(flat(to), flat(line)) >= BESIDE || line.length() <= to.length() {
        return false;
    }
    // The directions lose their height only after they are made one long.
    let dot = flat(line.normalize_or_zero()).dot(flat(to.normalize_or_zero()));
    dot > SPREAD || dot > 0. && off(to, line) < width * std::f32::consts::SQRT_2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc_probe::Hull;

    struct Open;
    impl SightWorld for Open {
        fn visible(&self, _: Vec3, _: Vec3, _: &[usize]) -> bool {
            true
        }
    }

    const EYES: Vec3 = Vec3::new(400., 0., 64.);
    fn mates(place: Vec3) -> Spared {
        Spared {
            mates: vec![(place, HUMAN_WIDTH)],
            ..Default::default()
        }
    }
    fn check(spared: &Spared) -> Option<Cond> {
        spared.in_the_way(&Open, (1, Vec3::ZERO), (2, EYES))
    }

    #[test]
    fn a_squadmate_beside_the_line_of_fire_holds_the_shot_back() {
        let blocked = Some(COND_WEAPON_BLOCKED_BY_FRIEND);
        assert_eq!(check(&mates(Vec3::new(100., 0., 0.))), blocked);
        // Within 26 x 1.414 units of the line, however wide the angle is there.
        assert_eq!(check(&mates(Vec3::new(100., 30., 0.))), blocked);
        assert_eq!(check(&mates(Vec3::new(100., 40., 0.))), None);
        // Far off, the spread of the shots is wider than he is; not further than 96 units.
        let far = |mate: Vec3| {
            let eyes = Vec3::new(2000., 0., 64.);
            mates(mate).in_the_way(&Open, (1, Vec3::ZERO), (2, eyes))
        };
        assert_eq!(far(Vec3::new(1500., 90., 0.)), blocked);
        assert_eq!(far(Vec3::new(1500., 100., 0.)), None);
        // Behind the shooter and beyond the enemy he is safe.
        assert_eq!(check(&mates(Vec3::new(-60., 0., 0.))), None);
        assert_eq!(check(&mates(Vec3::new(460., 0., 0.))), None);
    }

    #[test]
    fn a_body_in_the_way_stops_the_shot_unless_it_is_hated() {
        let body = |entity, x: f32| ActorHull {
            entity,
            feet: Vec3::new(x, 0., 0.),
            hull: Hull {
                mins: Vec3::new(-13., -13., 0.),
                maxs: Vec3::new(13., 13., 72.),
            },
        };
        let with = |bodies: Vec<(ActorHull, bool)>| {
            check(&Spared {
                bodies,
                ..Default::default()
            })
        };
        let blocked = Some(COND_WEAPON_BLOCKED_BY_FRIEND);
        assert_eq!(with(vec![(body(Some(5), 200.), false)]), blocked);
        assert_eq!(with(vec![(body(Some(5), 200.), true)]), None);
        // The nearest one takes the shot: the player in front of a friend.
        let two = vec![(body(Some(5), 300.), false), (body(None, 100.), true)];
        assert_eq!(with(two), None);
        // Its own body and the enemy's never count.
        let own = vec![(body(Some(1), 0.), false), (body(Some(2), 400.), false)];
        assert_eq!(with(own), None);
    }

    #[test]
    fn a_companion_does_not_shoot_past_the_players_ear() {
        let spared = Spared {
            player: Some(Vec3::new(120., 12., 36.)),
            ..Default::default()
        };
        assert_eq!(check(&spared), Some(COND_WEAPON_PLAYER_IN_SPREAD));
    }
}
