//! What `player_speedmod` and `point_clientcommand` do to the local player (Source SDK
//! `game/server/player.cpp` CMovementSpeedMod, `game/server/client.cpp` CPointClientCommand).
//!
//! `ModifySpeed` sets the player's lagged movement value, which `CGameMovement` multiplies
//! into the frame time (`game/shared/gamemovement.cpp`), so acceleration, friction and
//! gravity all slow together. A value other than 1 also disables the flashlight and the
//! buttons the spawnflags name; 1 restores them.

use modkit_core::movement::Input;

pub const SF_SUPPRESS_JUMP: u32 = 1 << 2;
pub const SF_SUPPRESS_DUCK: u32 = 1 << 3;
pub const SF_SUPPRESS_SPRINT: u32 = 1 << 5;

#[derive(Debug, Clone)]
pub struct PlayerMods {
    lagged: f32,
    /// The spawnflags of the `player_speedmod` that disabled buttons (SDK `DisableButtons`).
    disabled: u32,
    /// Console lines `point_clientcommand` sent; the host drains and runs them.
    pub client_commands: Vec<String>,
}

impl Default for PlayerMods {
    fn default() -> Self {
        Self {
            lagged: 1.,
            disabled: 0,
            client_commands: Vec::new(),
        }
    }
}

impl PlayerMods {
    /// The multiplier of the movement step's time (`GetLaggedMovementValue`).
    pub fn time_scale(&self) -> f32 {
        self.lagged
    }

    /// `InputSpeedMod`: returns whether the flashlight is enabled afterwards.
    pub fn modify_speed(&mut self, value: f32, flags: u32) -> bool {
        self.lagged = value.max(0.);
        if value != 1. {
            self.disabled |= flags;
        } else {
            self.disabled &= !flags;
        }
        value == 1.
    }

    /// Takes the disabled buttons out of a movement input.
    pub fn mask(&self, input: &mut Input) {
        if self.disabled & SF_SUPPRESS_JUMP != 0 {
            input.jump = false;
        }
        if self.disabled & SF_SUPPRESS_DUCK != 0 {
            input.crouch = false;
        }
        if self.disabled & SF_SUPPRESS_SPRINT != 0 {
            input.sprint = false;
        }
    }

    /// `point_clientcommand`'s `Command`: an empty value does nothing.
    pub fn client_command(&mut self, line: &str) {
        let line = line.trim();
        if !line.is_empty() {
            self.client_commands.push(line.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modify_speed_scales_time_and_restores_on_one() {
        let mut mods = PlayerMods::default();
        assert_eq!(mods.time_scale(), 1.);
        assert!(!mods.modify_speed(0.2, SF_SUPPRESS_JUMP));
        assert_eq!(mods.time_scale(), 0.2);
        let mut input = Input {
            jump: true,
            crouch: true,
            ..Input::default()
        };
        mods.mask(&mut input);
        assert!(!input.jump && input.crouch);
        assert!(mods.modify_speed(1., SF_SUPPRESS_JUMP));
        input.jump = true;
        mods.mask(&mut input);
        assert!(input.jump && mods.time_scale() == 1.);
    }

    #[test]
    fn client_command_ignores_empty_values() {
        let mut mods = PlayerMods::default();
        mods.client_command("  ");
        mods.client_command("give item_suit");
        assert_eq!(mods.client_commands, vec!["give item_suit"]);
    }
}
