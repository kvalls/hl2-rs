//! A small random stream (xorshift) for what retail draws with `random->RandomFloat` and
//! `RandomInt`. The same seed gives the same draws, so a replay repeats itself.
use glam::Vec3;

pub(crate) struct Random(pub u64);
impl Default for Random {
    fn default() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
}
impl Random {
    /// 0 to 1, without 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u32 << 24) as f32
    }
    pub fn float(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    /// `lo` to `hi`, both included.
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + ((hi - lo + 1) as f32 * self.unit()) as i32
    }
    pub fn vector(&mut self, lo: f32, hi: f32) -> Vec3 {
        Vec3::new(self.float(lo, hi), self.float(lo, hi), self.float(lo, hi))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_cover_their_range_and_repeat_for_a_seed() {
        let (mut one, mut same, mut other) = (Random(7), Random(7), Random(8));
        let draws = |r: &mut Random| (0..3000).map(|_| r.int(-1, 2)).collect::<Vec<_>>();
        let first = draws(&mut one);
        assert_eq!(first, draws(&mut same));
        assert_ne!(first, draws(&mut other));
        for n in -1..=2 {
            let count = first.iter().filter(|d| **d == n).count();
            assert!((650..850).contains(&count), "{n}: {count}");
        }
        assert!(first.iter().all(|d| (-1..=2).contains(d)));

        let mut random = Random::default();
        let floats: Vec<f32> = (0..3000).map(|_| random.float(3., 5.)).collect();
        assert!(floats.iter().all(|f| (3. ..5.).contains(f)));
        let mean = floats.iter().sum::<f32>() / floats.len() as f32;
        assert!((mean - 4.).abs() < 0.05, "{mean}");
    }
}
