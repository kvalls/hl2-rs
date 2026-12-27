use super::*;
use crate::flashlight::{SOUND_OFF, SOUND_ON};

fn context(now: f64, suit: bool) -> Context {
    Context {
        suit,
        now,
        ..Default::default()
    }
}

#[test]
fn suit_acquisition_unlocks_without_a_weapon_and_removal_extinguishes_and_blocks() {
    let mut player = PlayerFlashlight::default();
    assert!(!player.step(1, true, None, context(0., false)).on);
    assert!(player.step(1, true, None, context(1., true)).on);
    let lost_suit = player.step(0, true, None, context(2., false));
    assert!(!lost_suit.on);
    assert_eq!(lost_suit.sounds, [SOUND_ON, SOUND_OFF]);
    assert!(!player.step(1, true, None, context(3., false)).on);
    assert!(!player.step(1, true, None, context(4., false)).on);
}

#[test]
fn authored_disable_extinguishes_and_enable_only_restores_permission() {
    let mut player = PlayerFlashlight::default();
    player.step(1, true, Some(1.), context(1., true));
    player.request_enabled(false);
    let state = player.step(1, true, None, context(2., true));
    assert!(!state.on && state.disabled && !state.suit_power.active());
    assert_eq!(state.sounds, [SOUND_ON, SOUND_OFF]);
    player.request_enabled(true);
    assert!(!player.step(0, true, None, context(3., true)).on);
    assert!(player.step(1, true, None, context(4., true)).on);
}

#[test]
fn death_extinguishes_once_and_rejects_dead_impulses() {
    let mut player = PlayerFlashlight::default();
    player.step(1, true, None, context(0., true));
    let state = player.step(1, false, None, context(1., true));
    assert!(!state.on);
    assert_eq!(state.sounds, [SOUND_ON, SOUND_OFF]);
    player.step(10, false, None, context(2., true));
    assert_eq!(player.state().unwrap().sounds, [SOUND_ON, SOUND_OFF]);
}

#[test]
fn pause_preserves_the_battery_and_campaign_rebase_preserves_recharge_delay() {
    let mut player = PlayerFlashlight::default();
    let initial = player.step(1, true, Some(1.), context(100., true)).battery;
    assert!(initial < 100.);
    let paused = player.step(0, true, None, context(100., true));
    assert_eq!(paused.battery, initial);
    let sprint = |player: &mut PlayerFlashlight, on: bool| {
        let power = player.power().unwrap();
        power.set(crate::suit_power::Device::Sprint, on, 100.);
    };
    sprint(&mut player, true);
    player.step(0, true, Some(1.), context(100., true));
    sprint(&mut player, false);
    let off = player.state().unwrap().suit_power.power;
    player.rebase_clock(100., 0.);
    let early = player.step(0, true, Some(0.25), context(0.25, true));
    assert_eq!(early.suit_power.power, off);
    let later = player.step(0, true, Some(0.5), context(0.75, true));
    assert!(later.suit_power.power > off);
    assert!(
        PlayerFlashlight::default().state().is_none(),
        "a direct map load starts fresh"
    );
}

#[test]
fn authored_input_before_the_first_frame_applies_to_a_full_battery() {
    let mut player = PlayerFlashlight::default();
    player.request_enabled(false);
    let state = player.step(1, true, None, context(0., true));
    assert!(state.disabled && !state.on && state.battery == 100.);
}
