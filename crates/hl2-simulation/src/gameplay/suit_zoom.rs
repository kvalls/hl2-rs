//! HEV suit zoom (`+zoom` / `-zoom`, `toggle_zoom`): CHL2_Player::StartZooming /
//! StopZooming / CheckSuitZoom (SDK game/server/hl2/hl2_player.cpp).
use super::Inventory;
use serde::Serialize;

/// SDK CHL2_Player::StartZooming target FOV (4:3 horizontal degrees).
pub const SUIT_ZOOM_FOV: i32 = 25;
/// SDK CHL2_Player::StartZooming transition rate in seconds.
pub const SUIT_ZOOM_IN_RATE: f32 = 0.4;
/// SDK CHL2_Player::StopZooming transition rate in seconds.
pub const SUIT_ZOOM_OUT_RATE: f32 = 0.2;

/// State of the player's HEV suit zoom (`m_HL2Local.m_bZooming` and held edge state).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SuitZoom {
    pub active: bool,
    held: bool,
}

impl Inventory {
    /// Whether the HEV suit zoom is currently active (`C_BasePlayer::IsZoomed` /
    /// `m_HL2Local.m_bZooming`).
    pub fn is_suit_zooming(&self) -> bool {
        self.suit_zoom.active
    }

    /// Starts HEV suit zoom (`CHL2_Player::StartZooming`). Requires an equipped suit,
    /// living player, and no conflicting weapon zoom (such as the crossbow scope).
    pub fn start_suit_zoom(&mut self, time: f64) -> bool {
        if !self.suit || self.health <= 0. || self.crossbow.in_zoom {
            return false;
        }
        if self.suit_zoom.active {
            return true;
        }
        self.fov.set(SUIT_ZOOM_FOV, SUIT_ZOOM_IN_RATE, time);
        self.suit_zoom.active = true;
        true
    }

    /// Stops HEV suit zoom and eases back to the default FOV (`CHL2_Player::StopZooming`).
    pub fn stop_suit_zoom(&mut self, time: f64) -> bool {
        if !self.suit_zoom.active {
            return false;
        }
        self.fov.set(0, SUIT_ZOOM_OUT_RATE, time);
        self.suit_zoom.active = false;
        true
    }

    /// Toggles HEV suit zoom (`CHL2_Player::ToggleZoom` / `toggle_zoom`).
    pub fn toggle_suit_zoom(&mut self, time: f64) -> bool {
        if self.suit_zoom.active {
            self.stop_suit_zoom(time);
            false
        } else {
            self.start_suit_zoom(time)
        }
    }

    /// Applies the `+zoom` / `-zoom` hold edge each tick (`CHL2_Player::CheckSuitZoom`).
    /// Edge-triggered on `held` so `toggle_zoom` stays active while `+zoom` is unpressed.
    pub fn sync_suit_zoom(&mut self, zoom_pressed: bool, dead: bool, time: f64) {
        if !self.suit || dead {
            self.suit_zoom.held = false;
            self.stop_suit_zoom(time);
            return;
        }
        if !zoom_pressed && self.suit_zoom.held {
            self.stop_suit_zoom(time);
        } else if zoom_pressed && !self.suit_zoom.held {
            self.start_suit_zoom(time);
        }
        self.suit_zoom.held = zoom_pressed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entities::Scene, physics::Physics};
    use modkit_core::World;

    fn suited_player() -> Inventory {
        Inventory {
            suit: true,
            health: 100.,
            ..Default::default()
        }
    }

    #[test]
    fn suit_zoom_requires_suit_and_living_player() {
        let mut inv = Inventory::default();
        assert!(!inv.start_suit_zoom(1.));
        assert!(!inv.is_suit_zooming());
        assert_eq!(inv.view_fov(1.), 75.);

        inv.suit = true;
        inv.health = 0.;
        assert!(!inv.start_suit_zoom(1.));
        assert!(!inv.is_suit_zooming());

        inv.sync_suit_zoom(true, true, 1.);
        assert!(!inv.is_suit_zooming());
    }

    #[test]
    fn hold_and_release_ramp_fov_along_sdk_splines() {
        let mut inv = suited_player();
        inv.sync_suit_zoom(true, false, 10.);
        assert!(inv.is_suit_zooming());
        assert!((inv.view_fov(10.) - 75.).abs() < 1e-4);
        // SimpleSpline(0.5) = 0.5 -> midpoint between 75 and 25 is 50.
        assert!((inv.view_fov(10.2) - 50.).abs() < 1e-4);
        assert!((inv.view_fov(10.4) - 25.).abs() < 1e-4);

        // Holding across frames does not retrigger or drop zoom.
        inv.sync_suit_zoom(true, false, 10.5);
        assert!(inv.is_suit_zooming());
        assert!((inv.view_fov(10.5) - 25.).abs() < 1e-4);

        // Releasing +zoom eases back to default over 0.2 s.
        inv.sync_suit_zoom(false, false, 11.);
        assert!(!inv.is_suit_zooming());
        assert!((inv.view_fov(11.) - 25.).abs() < 1e-4);
        assert!((inv.view_fov(11.1) - 50.).abs() < 1e-4);
        assert!((inv.view_fov(11.2) - 75.).abs() < 1e-4);
    }

    #[test]
    fn toggle_zoom_survives_unpressed_sync_ticks() {
        let mut inv = suited_player();
        assert!(inv.toggle_suit_zoom(2.));
        assert!(inv.is_suit_zooming());

        // Subsequent ticks where +zoom is not held must not cancel toggle_zoom.
        inv.sync_suit_zoom(false, false, 2.2);
        assert!(inv.is_suit_zooming());
        assert!((inv.view_fov(2.4) - 25.).abs() < 1e-4);

        assert!(!inv.toggle_suit_zoom(3.));
        assert!(!inv.is_suit_zooming());
        assert!((inv.view_fov(3.2) - 75.).abs() < 1e-4);
    }

    #[test]
    fn crossbow_and_suit_zoom_do_not_override_each_other() {
        let mut inv = suited_player();
        assert!(inv.start_suit_zoom(1.));
        inv.toggle_zoom(1.1);
        assert!(!inv.crossbow.in_zoom);
        assert!(inv.is_suit_zooming());
        assert_eq!(inv.fov.target, SUIT_ZOOM_FOV);

        inv.stop_suit_zoom(2.);
        inv.toggle_zoom(3.);
        assert!(inv.crossbow.in_zoom);
        assert!(!inv.start_suit_zoom(3.1));
        assert!(!inv.is_suit_zooming());
    }

    #[test]
    fn strip_weapons_keeps_suit_zoom_while_removing_suit_clears_it() {
        let mut inv = suited_player();
        inv.fov.default_fov = 90.;
        let mut physics = Physics::default();
        let world = World::default();
        let mut scene = Scene::new(&world);

        assert!(inv.start_suit_zoom(1.));
        inv.strip_weapons(&mut physics, &mut scene, &world);
        assert!(inv.is_suit_zooming());
        assert_eq!(inv.fov.target, SUIT_ZOOM_FOV);
        assert_eq!(inv.fov.default_fov, 90.);

        inv.remove_all_items(&mut physics, &mut scene, &world, true);
        assert!(!inv.is_suit_zooming());
        assert!(!inv.suit);
        assert_eq!(inv.fov.target, 0);
        assert_eq!(inv.fov.default_fov, 90.);
        assert_eq!(inv.view_fov(2.), 90.);
    }
}
