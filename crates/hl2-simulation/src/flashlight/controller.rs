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

    /// The suit's power, once there is a player.
    pub fn power(&mut self) -> Option<&mut crate::suit_power::SuitPower> {
        self.state.as_mut().map(|state| &mut state.suit_power)
    }

    pub fn set_infinite_aux_power(&mut self, infinite: bool) {
        self.infinite_aux_power = infinite;
        if let Some(state) = &mut self.state {
            state.suit_power.infinite = infinite;
        }
    }

    /// Deferred so the host supplies the suit and clock.
    pub fn request_enabled(&mut self, enabled: bool) {
        self.enabled_requests.push(enabled);
    }

    /// Apply authored inputs, player impulses, death and optionally power progression.
    pub fn step(
        &mut self,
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
        let state = self.state.get_or_insert_default();
        state.suit_power.infinite = infinite;
        for enabled in self.enabled_requests.drain(..) {
            state.set_enabled(enabled);
        }
        if alive && context.suit {
            for _ in 0..toggles {
                state.toggle(context);
            }
        } else if state.on {
            // Death or losing the HEV suit extinguishes an active flashlight and blocks toggling.
            state.turn_off();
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
