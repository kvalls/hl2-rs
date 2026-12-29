//! What the light styles are worth now, for the lights of the map that have one: the lamps that
//! flicker or that something switches. The simulation sets the values; whoever holds the map's
//! lighting reads the same ones.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The styles a light of the map can have (MAX_LIGHTSTYLES), one bit each in a [`StyleMark`].
const STYLES: usize = 64;

/// The number of a style that can change. Light of style 0 is steady.
pub(super) fn changing(style: i32) -> Option<usize> {
    let style = usize::try_from(style).ok()?;
    (1..STYLES).contains(&style).then_some(style)
}

/// The styles that the light of a place depends on, and how many changes of the values it has seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleMark {
    styles: u64,
    seen: u32,
}

/// The values of the styles: how much of their full brightness lights with them give.
#[derive(Debug)]
pub struct StyleValues {
    values: [AtomicU32; STYLES],
    /// How many times values have changed, and at which of these times each style did last.
    changes: AtomicU32,
    last: [AtomicU32; STYLES],
}

impl Default for StyleValues {
    /// Every lamp is on, for whoever reads a map that nobody plays.
    fn default() -> Self {
        let all = |value: u32| std::array::from_fn(|_| AtomicU32::new(value));
        Self {
            values: all(1f32.to_bits()),
            changes: AtomicU32::new(0),
            last: all(0),
        }
    }
}

impl StyleValues {
    /// How much of its full brightness a light with `style` gives.
    pub fn value(&self, style: i32) -> f32 {
        changing(style).map_or(1., |s| f32::from_bits(self.values[s].load(Relaxed)))
    }

    /// Takes the values of the styles, by number.
    pub fn set(&self, values: &[f32]) {
        let change = self.changes.load(Relaxed).wrapping_add(1);
        let mut changed = false;
        for ((held, last), value) in self.values.iter().zip(&self.last).zip(values) {
            let value = value.to_bits();
            if held.load(Relaxed) != value {
                held.store(value, Relaxed);
                last.store(change, Relaxed);
                changed = true;
            }
        }
        if changed {
            self.changes.store(change, Relaxed);
        }
    }

    /// The mark of light that is made now and depends on `styles`, a bit for each.
    pub(super) fn mark(&self, styles: u64) -> StyleMark {
        StyleMark {
            styles,
            seen: self.changes.load(Relaxed),
        }
    }

    /// Whether light with this mark is out of date: one of its styles has changed.
    pub fn changed_since(&self, mark: StyleMark) -> bool {
        let changes = self.changes.load(Relaxed);
        if mark.styles == 0 || mark.seen == changes {
            return false;
        }
        let one_changed = (1..STYLES)
            .filter(|style| mark.styles >> style & 1 != 0)
            .any(|style| self.last[style].load(Relaxed) > mark.seen);
        // A mark from the future is one of another map.
        one_changed || mark.seen > changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_is_out_of_date_only_when_one_of_its_own_styles_changed() {
        let values = StyleValues::default();
        assert_eq!([0, 33, 63].map(|s| values.value(s)), [1.; 3]);
        let bit = |style: u32| 1u64 << style;
        let (none, one, both) = (
            values.mark(0),
            values.mark(bit(33)),
            values.mark(bit(33) | bit(36)),
        );
        let mut now = [1.; STYLES];
        now[36] = 0.;
        values.set(&now);
        assert_eq!((values.value(36), values.value(33)), (0., 1.));
        let changed = [none, one, both].map(|mark| values.changed_since(mark));
        assert_eq!(changed, [false, false, true]);
        // The same values again are no change, and what was made since is up to date.
        let since = values.mark(bit(36));
        values.set(&now);
        assert!(!values.changed_since(since));
        // Style 0 is steady whatever it is set to, and a number past the engine's is not a lamp's.
        now[0] = 0.;
        values.set(&now);
        assert_eq!([-1, 0, 64].map(|s| values.value(s)), [1.; 3]);
        // The mark of a map with more changes than this one has had.
        let other = StyleMark {
            styles: bit(40),
            seen: 100,
        };
        assert!(values.changed_since(other));
    }
}
