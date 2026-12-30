//! The groups of marks in the installed scripts/decals_subrect.txt, and which of one a hit leaves.
use super::Impacts;

/// UTIL_BloodDecalTrace's "Blood" and "YellowBlood".
pub(super) const BLOOD: [&str; 6] = [
    "decals/blood1_subrect",
    "decals/blood2_subrect",
    "decals/blood3_subrect",
    "decals/blood4_subrect",
    "decals/blood5_subrect",
    "decals/blood6_subrect",
];
pub(super) const YELLOW_BLOOD: [&str; 6] = [
    "decals/yblood1_subrect",
    "decals/yblood2_subrect",
    "decals/yblood3_subrect",
    "decals/yblood4_subrect",
    "decals/yblood5_subrect",
    "decals/yblood6_subrect",
];

impl Impacts {
    /// CDecalEmitterSystem::GetDecalIndexForName: any one of a group's `count` marks. In the
    /// installed script they all have the same weight.
    pub(super) fn pick(&mut self, count: usize) -> usize {
        self.dice.int(0, count as i32 - 1) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_of_a_group_turns_up_and_in_no_fixed_order() {
        let mut impacts = Impacts::default();
        let picks: Vec<usize> = (0..600).map(|_| impacts.pick(BLOOD.len())).collect();
        for n in 0..BLOOD.len() {
            let count = picks.iter().filter(|p| **p == n).count();
            assert!((70..130).contains(&count), "{n}: {count}");
        }
        // What follows one mark is any of them, itself included.
        let repeats = picks.windows(2).filter(|p| p[0] == p[1]).count();
        assert!((70..130).contains(&repeats), "{repeats}");
    }
}
