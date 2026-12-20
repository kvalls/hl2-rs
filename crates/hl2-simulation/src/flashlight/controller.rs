//! Player lifetime and authored input adapter for the portable flashlight rules.
use super::{Context, Flashlight};

#[derive(Default)]
pub struct PlayerFlashlight {
    state: Option<Flashlight>,
    enabled_requests: Vec<bool>,
    infinite_aux_power: bool,
}

impl PlayerFlashlight {
    pub fn state(&self) -> Option<&Flashlight> {
        self.state.as_ref()
    }

    pub fn set_infinite_aux_power(&mut self, infinite: bool) {
        self.infinite_aux_power = infinite;
        if let Some(state) = &mut self.state {
            state.suit_power.infinite = infinite;
        }
    }

    /// SDK SuitDeviceBreather uses auxiliary power even with an independent light battery.
    pub fn breather(&mut self, submerged: bool, now: f64) -> bool {
        const RATE: f32 = 6.7;
        let Some(state) = &mut self.state else {
            return false;
        };
        let power = &mut state.suit_power;
        if submerged {
            power.add(super::BREATHER_DEVICE, RATE);
        } else {
            power.remove(super::BREATHER_DEVICE, RATE, now);
        }
        submerged && power.power > 0.
    }

    pub fn sprint(&mut self, held: bool, allowed: bool, moving: bool, now: f64) -> bool {
        self.state
            .as_mut()
            .is_some_and(|state| state.sprint(held, allowed, moving, now))
    }

    /// Deferred so the host supplies the current game's drain rules, suit and clock.
    pub fn request_enabled(&mut self, enabled: bool) {
        self.enabled_requests.push(enabled);
    }

    /// Apply authored inputs, player impulses, death and optionally power progression.
    pub fn step(
        &mut self,
        legacy: bool,
        toggles: u32,
        alive: bool,
        dt: Option<f32>,
        context: Context,
    ) -> &mut Flashlight {
        let infinite = self.infinite_aux_power || context.infinite_aux_power;
        let context = Context {
            infinite_aux_power: infinite,
            ..context
        };
        let state = self.state.get_or_insert_with(|| Flashlight::new(legacy));
        state.suit_power.infinite = infinite;
        for enabled in self.enabled_requests.drain(..) {
            state.set_enabled(enabled, context);
        }
        if alive && context.suit {
            for _ in 0..toggles {
                state.toggle(context);
            }
        } else if state.on {
            // Death or losing the HEV suit extinguishes an active flashlight and blocks toggling.
            state.turn_off(context);
        }
        if !alive || !context.suit {
            state.sprint(false, false, false, context.now);
        }
        if let Some(dt) = dt {
            state.update(dt, context);
        }
        state
    }

    /// Campaign changes carry the player while the new level's clock starts afresh.
    pub fn rebase_clock(&mut self, previous: f64, next: f64) {
        if let Some(state) = &mut self.state {
            state.suit_power.all_off_at += next - previous;
        }
    }
}

#[cfg(test)]
mod tests;

#[test]
fn breather_drains_only_auxiliary_power() {
    let mut controller = PlayerFlashlight::default();
    let context = Context {
        suit: true,
        ..Default::default()
    };
    controller.step(false, 0, true, None, context);
    assert!(controller.breather(true, 0.));
    assert!(controller.state().unwrap().suit_power.breathing());
    assert!(controller.breather(true, 0.));
    let light = controller.step(false, 0, true, Some(10.), context);
    assert!((light.suit_power.power - 33.).abs() < 0.01);
    assert_eq!(light.power(), 100.);
    controller.step(false, 0, true, Some(5.), context);
    assert!(!controller.breather(true, 15.));
    controller.breather(false, 16.);
    assert!(!controller.state().unwrap().suit_power.breathing());
    assert!(!controller.state().unwrap().suit_power.active());
}

#[test]
fn infinite_aux_power_keeps_underwater_breather_charged() {
    let mut controller = PlayerFlashlight::default();
    let context = Context {
        suit: true,
        ..Default::default()
    };
    controller.set_infinite_aux_power(true);
    controller.step(false, 0, true, None, context);
    assert!(controller.breather(true, 0.));
    let light = controller.step(false, 0, true, Some(20.), context);
    assert_eq!(light.suit_power.power, 100.);
    assert!(!controller.breather(false, 20.));
    assert!(!controller.state().unwrap().suit_power.breathing());
    assert_eq!(controller.state().unwrap().suit_power.power, 100.);

    controller.set_infinite_aux_power(false);
    assert!(controller.breather(true, 21.));
    let light = controller.step(false, 0, true, Some(10.), context);
    assert!((light.suit_power.power - 33.).abs() < 0.01);
}
