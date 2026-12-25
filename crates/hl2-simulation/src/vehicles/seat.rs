//! The driver's seat (`CPropVehicleDriveable`): who may get in and out, the entry and exit
//! animations, the engine with its two locks, and the outputs that follow.

/// A vehicle's own limits for its seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatRules {
    /// Faster than this (inches per second) nobody gets in or out (`m_flMinimumSpeedToEnterExit`).
    pub max_speed_to_use: f32,
}

/// What an animation of the seat is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Entering { left: f32 },
    Exiting { left: f32 },
}

/// What the rest of the game has to do after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatEvent {
    /// The output `PlayerOn`; the player is held in the seat from here on.
    PlayerOn,
    /// The output `PlayerOff`; the player stands at the exit point.
    PlayerOff,
    EngineOn,
    EngineOff,
    /// The entry animation is over, the driver has the controls.
    Seated,
}

/// The state of the vehicle at the moment somebody uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// Inches per second, without a direction.
    pub speed: f32,
    /// Height of the vehicle's up direction: below 0 it lies on its back (`IsOverturned`).
    pub up: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    rules: SeatRules,
    /// `VehicleLocked`, `Lock` and `Unlock`.
    locked: bool,
    /// `TurnOff` keeps the engine off until `TurnOn`.
    engine_locked: bool,
    engine_on: bool,
    occupied: bool,
    motion: Option<Motion>,
    handbrake: bool,
}

impl Seat {
    pub fn new(rules: SeatRules, locked: bool) -> Self {
        Self {
            rules,
            locked,
            engine_locked: false,
            engine_on: false,
            occupied: false,
            motion: None,
            handbrake: false,
        }
    }

    pub fn occupied(&self) -> bool {
        self.occupied
    }

    pub fn engine_on(&self) -> bool {
        self.engine_on
    }

    pub fn handbrake(&self) -> bool {
        self.handbrake
    }

    pub fn entering(&self) -> bool {
        matches!(self.motion, Some(Motion::Entering { .. }))
    }

    pub fn exiting(&self) -> bool {
        matches!(self.motion, Some(Motion::Exiting { .. }))
    }

    /// The driver steers only with a running engine and outside of the animations (`SetupMove`).
    pub fn drives(&self) -> bool {
        self.occupied && self.engine_on && !self.engine_locked && self.motion.is_none()
    }

    /// `CanEnterVehicle`: a free, upright, unlocked and nearly standing vehicle.
    pub fn can_enter(&self, stand: Stand) -> bool {
        !self.occupied
            && !self.locked
            && stand.up >= 0.
            && stand.speed <= self.rules.max_speed_to_use
    }

    /// `CanExitVehicle`: nearly standing, unlocked and in no animation.
    pub fn can_exit(&self, stand: Stand) -> bool {
        self.occupied
            && !self.locked
            && self.motion.is_none()
            && stand.speed <= self.rules.max_speed_to_use
    }

    /// Seats the player. `animation` is the entry animation's length; without one the seat is
    /// taken at once and the engine starts.
    pub fn enter(&mut self, animation: Option<f32>) -> Vec<SeatEvent> {
        self.occupied = true;
        let mut events = vec![SeatEvent::PlayerOn];
        match animation {
            Some(left) => self.motion = Some(Motion::Entering { left }),
            None => {
                events.extend(self.start_engine());
                events.push(SeatEvent::Seated);
            }
        }
        events
    }

    /// Starts to leave. Without an animation the player is out at once.
    pub fn exit(&mut self, animation: Option<f32>) -> Vec<SeatEvent> {
        if !self.occupied {
            return Vec::new();
        }
        match animation {
            Some(left) => {
                self.motion = Some(Motion::Exiting { left });
                Vec::new()
            }
            None => self.leave(),
        }
    }

    /// Runs the entry and exit animations.
    pub fn advance(&mut self, dt: f32) -> Vec<SeatEvent> {
        match self.motion {
            Some(Motion::Entering { left }) if left > dt => {
                self.motion = Some(Motion::Entering { left: left - dt });
                Vec::new()
            }
            Some(Motion::Exiting { left }) if left > dt => {
                self.motion = Some(Motion::Exiting { left: left - dt });
                Vec::new()
            }
            Some(Motion::Entering { .. }) => {
                self.motion = None;
                let mut events: Vec<_> = self.start_engine().into_iter().collect();
                events.push(SeatEvent::Seated);
                events
            }
            Some(Motion::Exiting { .. }) => self.leave(),
            None => Vec::new(),
        }
    }

    fn leave(&mut self) -> Vec<SeatEvent> {
        self.occupied = false;
        self.motion = None;
        let mut events = vec![SeatEvent::PlayerOff];
        events.extend(self.stop_engine());
        events
    }

    /// A locked engine does not start; the handbrake goes on instead (`StartEngine`).
    fn start_engine(&mut self) -> Option<SeatEvent> {
        if self.engine_locked {
            self.handbrake = true;
            return None;
        }
        (!std::mem::replace(&mut self.engine_on, true)).then_some(SeatEvent::EngineOn)
    }

    fn stop_engine(&mut self) -> Option<SeatEvent> {
        std::mem::take(&mut self.engine_on).then_some(SeatEvent::EngineOff)
    }

    /// The inputs of `CPropVehicleDriveable`; anything else is left to the vehicle.
    pub fn input(&mut self, input: &str) -> Option<Vec<SeatEvent>> {
        let input = input.to_ascii_lowercase();
        let event = match input.as_str() {
            "lock" => {
                self.locked = true;
                None
            }
            "unlock" => {
                self.locked = false;
                None
            }
            "turnon" => {
                self.engine_locked = false;
                self.start_engine()
            }
            "turnoff" => {
                self.engine_locked = true;
                self.stop_engine()
            }
            "handbrakeon" => {
                self.handbrake = true;
                None
            }
            "handbrakeoff" => {
                self.handbrake = false;
                None
            }
            _ => return None,
        };
        Some(event.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: SeatRules = SeatRules {
        max_speed_to_use: 10.,
    };
    const STILL: Stand = Stand { speed: 0., up: 1. };

    #[test]
    fn a_locked_fast_or_overturned_vehicle_takes_nobody() {
        let seat = Seat::new(RULES, false);
        assert!(seat.can_enter(STILL));
        assert!(seat.can_enter(Stand { speed: 10., up: 1. }));
        assert!(!seat.can_enter(Stand { speed: 11., up: 1. }));
        assert!(!seat.can_enter(Stand {
            speed: 0.,
            up: -0.1
        }));
        let mut locked = Seat::new(RULES, true);
        assert!(!locked.can_enter(STILL));
        locked.input("Unlock").unwrap();
        assert!(locked.can_enter(STILL));
    }

    #[test]
    fn the_engine_starts_when_the_entry_animation_ends() {
        let mut seat = Seat::new(RULES, false);
        assert_eq!(seat.enter(Some(1.)), [SeatEvent::PlayerOn]);
        assert!(seat.entering() && !seat.drives() && !seat.can_exit(STILL));
        assert!(!seat.can_enter(STILL), "one driver only");
        assert_eq!(seat.advance(0.5), []);
        assert_eq!(seat.advance(0.6), [SeatEvent::EngineOn, SeatEvent::Seated]);
        assert!(seat.drives() && seat.can_exit(STILL));
        assert!(!seat.can_exit(Stand { speed: 50., up: 1. }));
    }

    #[test]
    fn leaving_fires_the_output_and_stops_the_engine() {
        let mut seat = Seat::new(RULES, false);
        seat.enter(None);
        assert_eq!(seat.exit(Some(0.5)), []);
        assert!(seat.exiting() && !seat.drives());
        assert_eq!(
            seat.advance(0.5),
            [SeatEvent::PlayerOff, SeatEvent::EngineOff]
        );
        assert!(!seat.occupied());
        assert_eq!(seat.exit(None), []);
    }

    #[test]
    fn a_locked_engine_stays_off_and_pulls_the_handbrake() {
        let mut seat = Seat::new(RULES, false);
        assert_eq!(seat.input("TurnOff"), Some(vec![]));
        assert_eq!(seat.enter(None), [SeatEvent::PlayerOn, SeatEvent::Seated]);
        assert!(!seat.drives() && seat.handbrake());
        assert_eq!(seat.input("TurnOn"), Some(vec![SeatEvent::EngineOn]));
        seat.input("HandBrakeOff").unwrap();
        assert!(seat.drives() && !seat.handbrake());
        assert_eq!(seat.input("TurnOff"), Some(vec![SeatEvent::EngineOff]));
        assert!(!seat.drives());
        assert_eq!(seat.input("EnableGun"), None);
    }
}
