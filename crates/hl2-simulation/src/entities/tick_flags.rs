//! Class-derived per-tick work bits, cached in [`State`](super::State).

use super::movers;

/// The per-tick work an entity class can have, cached in its [`State`] at
/// spawn (classes never change): the tick loop tests these bits instead of
/// comparing class strings for every entity every tick.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct TickFlags(u8);

impl TickFlags {
    const SCRIPTED_SEQUENCE: u8 = 1 << 0;
    const MOVER: u8 = 1 << 1;
    const TRIGGER: u8 = 1 << 2;
    const LOGIC_TIMER: u8 = 1 << 3;

    pub fn of(class: &str) -> Self {
        let mut bits = 0;
        if class == "scripted_sequence" {
            bits |= Self::SCRIPTED_SEQUENCE;
        }
        if movers::moves(class) {
            bits |= Self::MOVER;
        }
        if class.starts_with("trigger_") {
            bits |= Self::TRIGGER;
        }
        if class == "logic_timer" {
            bits |= Self::LOGIC_TIMER;
        }
        Self(bits)
    }

    fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }

    pub fn scripted_sequence(self) -> bool {
        self.has(Self::SCRIPTED_SEQUENCE)
    }

    pub fn mover(self) -> bool {
        self.has(Self::MOVER)
    }

    pub fn trigger(self) -> bool {
        self.has(Self::TRIGGER)
    }

    pub fn logic_timer(self) -> bool {
        self.has(Self::LOGIC_TIMER)
    }
}
