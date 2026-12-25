//! The driver's seat (`CPropVehicleDriveable`): who may get in and out, the entry and exit
//! animations, the engine with its two locks, and the outputs that follow.

/// A class's own rules for its seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatRules {
    /// Faster than this nobody gets in or out (`m_flMinimumSpeedToEnterExit`, compared with the
    /// speed in whole miles per hour).
    pub max_speed: f32,
    /// The engine starts as the driver gets in, not when he sits (`CPropAirboat::EnterVehicle`).
    pub starts_at_once: bool,
}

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
    /// The entry animation is over, the driver has the controls.
    Seated,
}

/// The vehicle at the moment somebody uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// Whole miles per hour, without a direction.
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
        }
    }

    pub fn occupied(&self) -> bool {
        self.occupied
    }

    pub fn engine_on(&self) -> bool {
        self.engine_on
    }

    /// An entry or exit animation runs.
    pub fn moving(&self) -> bool {
        self.motion.is_some()
    }

    /// The driver steers only with a running engine and outside of the animations (`SetupMove`).
    pub fn drives(&self) -> bool {
        self.occupied && self.engine_on && !self.engine_locked && self.motion.is_none()
    }

    /// `CanEnterVehicle`: a free, upright, unlocked and nearly standing vehicle.
    pub fn can_enter(&self, stand: Stand) -> bool {
        !self.occupied && !self.locked && stand.up >= 0. && stand.speed <= self.rules.max_speed
    }

    /// `CanExitVehicle`: nearly standing, unlocked and in no animation.
    pub fn can_exit(&self, stand: Stand) -> bool {
        self.occupied
            && !self.locked
            && self.motion.is_none()
            && stand.speed <= self.rules.max_speed
    }

    /// Seats the player. `animation` is the entry animation's length; without one he sits at
    /// once.
    pub fn enter(&mut self, animation: Option<f32>) -> Vec<SeatEvent> {
        self.occupied = true;
        self.motion = animation.map(|left| Motion::Entering { left });
        if self.rules.starts_at_once || self.motion.is_none() {
            self.start_engine();
        }
        match self.motion {
            Some(_) => vec![SeatEvent::PlayerOn],
            None => vec![SeatEvent::PlayerOn, SeatEvent::Seated],
        }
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
        match &mut self.motion {
            None => Vec::new(),
            Some(Motion::Entering { left } | Motion::Exiting { left }) if *left > dt => {
                *left -= dt;
                Vec::new()
            }
            Some(Motion::Exiting { .. }) => self.leave(),
            Some(Motion::Entering { .. }) => {
                self.motion = None;
                self.start_engine();
                vec![SeatEvent::Seated]
            }
        }
    }

    fn leave(&mut self) -> Vec<SeatEvent> {
        self.occupied = false;
        self.motion = None;
        self.engine_on = false;
        vec![SeatEvent::PlayerOff]
    }

    /// A locked engine does not start.
    fn start_engine(&mut self) {
        self.engine_on |= !self.engine_locked;
    }

    /// The inputs of `CPropVehicleDriveable` that change the seat, in lower case.
    pub fn input(&mut self, input: &str) -> bool {
        match input {
            "lock" => self.locked = true,
            "unlock" => self.locked = false,
            "turnon" => {
                self.engine_locked = false;
                self.engine_on = true;
            }
            "turnoff" => {
                self.engine_locked = true;
                self.engine_on = false;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: SeatRules = SeatRules {
        max_speed: 10.,
        starts_at_once: false,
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
        assert!(locked.input("unlock"));
        assert!(locked.can_enter(STILL));
    }

    #[test]
    fn the_driver_has_the_controls_when_the_entry_animation_ends() {
        let mut seat = Seat::new(RULES, false);
        assert_eq!(seat.enter(Some(1.)), [SeatEvent::PlayerOn]);
        assert!(seat.moving() && !seat.engine_on() && !seat.can_exit(STILL));
        assert!(!seat.can_enter(STILL), "one driver only");
        assert_eq!(seat.advance(0.5), []);
        assert_eq!(seat.advance(0.6), [SeatEvent::Seated]);
        assert!(seat.drives() && seat.can_exit(STILL));
        assert!(!seat.can_exit(Stand { speed: 50., up: 1. }));
        let rules = SeatRules {
            starts_at_once: true,
            ..RULES
        };
        let mut boat = Seat::new(rules, false);
        boat.enter(Some(1.));
        assert!(boat.engine_on() && !boat.drives());
    }

    #[test]
    fn leaving_tells_and_stops_the_engine() {
        let mut seat = Seat::new(RULES, false);
        assert_eq!(seat.enter(None), [SeatEvent::PlayerOn, SeatEvent::Seated]);
        assert_eq!(seat.exit(Some(0.5)), []);
        assert!(seat.moving() && !seat.drives());
        assert_eq!(seat.advance(0.5), [SeatEvent::PlayerOff]);
        assert!(!seat.occupied() && !seat.engine_on());
        assert_eq!(seat.exit(None), []);
    }

    #[test]
    fn a_locked_engine_stays_off() {
        let mut seat = Seat::new(RULES, false);
        assert!(seat.input("turnoff"));
        seat.enter(None);
        assert!(!seat.drives());
        seat.input("turnon");
        assert!(seat.drives());
        seat.input("turnoff");
        assert!(!seat.drives());
        assert!(!seat.input("enablegun"));
    }
}
