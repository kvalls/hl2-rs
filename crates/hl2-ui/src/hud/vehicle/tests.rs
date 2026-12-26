use super::*;
use crate::hud::{animations, event_rules};
use hl2_simulation::gameplay::{Inventory, Weapon};
use source_ui::canvas::Canvas;
use std::collections::BTreeMap;

const EVENTS: [&str; 6] = [
    "AmmoEmpty",
    "AmmoDecreased",
    "AmmoIncreased",
    "WeaponUsesClips",
    "WeaponDoesNotUseClips",
    "WeaponChanged",
];

/// Every event marks a property of its own, so the running animations tell what was started.
fn script() -> String {
    let property = [
        ("Blur", "1"),
        ("Alpha", "1"),
        ("TextColor", "\"1 1 1 1\""),
        ("FgColor", "\"1 1 1 1\""),
        ("BgColor", "\"1 1 1 1\""),
        ("AuxPowerColor", "\"1 1 1 1\""),
    ];
    (EVENTS.iter().zip(property))
        .map(|(event, (property, value))| {
            format!("event {event}\n{{\nAnimate HudAmmo {property} {value} Linear 0 9\n}}\n")
        })
        .collect()
}

#[test]
fn a_vehicle_with_a_gun_counts_its_rounds_and_the_weapon_comes_back_as_a_new_one() {
    let settings = Entry {
        key: "Settings".into(),
        value: source_assets::keyvalues::Value::Block(Vec::new()),
    };
    let (rules, events) = (
        animations(&script()).unwrap(),
        event_rules(&script()).unwrap(),
    );
    let weapon = Weapon {
        ammo_type: "Pistol".into(),
        ..Default::default()
    };
    let weapons = BTreeMap::from([("weapon_pistol".to_owned(), weapon)]);
    let mut inv = Inventory::default();
    inv.active = "weapon_pistol".into();
    inv.owned.insert("weapon_pistol".into(), 18);
    let mut effects = NumericHudEffects::new(&settings);
    let mut time = 0.;
    let mut seen = |effects: &mut NumericHudEffects, vehicle| {
        effects.animations.clear();
        effects.vehicle = vehicle;
        time += 0.1;
        effects.observe(&inv, &weapons, time, &rules, &events, &settings);
        effects.animations.len()
    };
    assert_eq!(
        seen(&mut effects, None),
        3,
        "18 rounds, clips, a new weapon"
    );
    assert_eq!(seen(&mut effects, None), 0);
    assert_eq!(seen(&mut effects, Some(-1)), 0, "a vehicle without a gun");
    assert_eq!(effects.active, "");
    assert_eq!(seen(&mut effects, None), 2, "the same count, a new weapon");
    assert_eq!(seen(&mut effects, Some(100)), 3, "the gun");
    assert_eq!(seen(&mut effects, Some(99)), 1, "a round less");
    assert_eq!(seen(&mut effects, Some(99)), 0);
    assert_eq!(seen(&mut effects, None), 3, "on foot again");
}

#[test]
#[ignore = "requires an owned installed Half-Life 2 copy"]
fn installed_panel_hides_the_weapon_and_shows_the_gun_in_a_vehicle() {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let canvas = Canvas::default();
    canvas.resize(1280., 720.);
    let hud = WeaponHud::load(&vfs, canvas.clone()).unwrap();
    let weapons = hl2_simulation::gameplay::definitions(&vfs).unwrap();
    let mut inv = Inventory::default();
    inv.suit = true;
    inv.give("weapon_smg1", &weapons, 0.);
    inv.active = "weapon_smg1".into();
    inv.refill_ammo(&weapons);
    let mut time = 0.;
    let mut quads = |vehicle| {
        hud.set_vehicle(vehicle);
        for _ in 0..2 {
            time += 5.;
            canvas.drain();
            hud.draw_status(&inv, &weapons, &Default::default(), time);
        }
        canvas.drain().len()
    };
    let (foot, boat, gun) = (quads(None), quads(Some(-1)), quads(Some(100)));
    assert!(boat < gun && gun < foot, "{foot} {boat} {gun}");
    assert_eq!(quads(None), foot);
}
