use super::*;
use modkit_core::Entity;

const ID: usize = 0;

fn world() -> World {
    let own = |(key, value): (&str, &str)| (key.to_owned(), value.to_owned());
    let vortigaunt = [
        ("classname", "npc_vortigaunt"),
        ("ArmorRechargeEnabled", "0"),
        ("OnFinishedChargingTarget", "done,Add,1,0,-1"),
    ];
    let counter = [("classname", "math_counter"), ("targetname", "done")];
    let entity = |keys: &[(&str, &str)]| Entity {
        properties: keys.iter().copied().map(own).collect(),
    };
    World {
        entities: vec![entity(&vortigaunt), entity(&counter)],
        ..Default::default()
    }
}

/// The installed gesture is not here: 2 seconds stand for it.
fn healer() -> Healer {
    Healer {
        cycle: 0.,
        seconds: 2.,
        gesture: Arc::new(ChoreoScene::of_gesture("gest_heal")),
        left: None,
        next: 0.,
        done: false,
    }
}

/// Runs until the map hears that he is done; how long that took.
fn charge(scene: &mut Scene, world: &World, inventory: &mut Inventory) -> Option<f64> {
    let begun = scene.time;
    for _ in 0..2000 {
        let feet = Vec3::new(200., 0., 0.);
        scene.tick(world, feet, 0.015);
        let suit = Suit {
            feet,
            crouched: false,
            inventory,
        };
        scene.charge_suits(world, suit, 0.015);
        if scene.states[1].value > 0. {
            return Some(scene.time - begun);
        }
    }
    None
}

#[test]
fn he_waits_for_the_leave_then_fills_the_suit_and_tells() {
    let world = world();
    let (mut scene, mut inventory) = (Scene::new(&world), Inventory::default());
    scene.parts.charging.healers.insert(ID, healer());
    assert_eq!(charge(&mut scene, &world, &mut inventory), None);
    assert_eq!(inventory.armor, 0.);
    scene.allow_recharge(ID, true);
    // 1.04 s until his hand is up, six charges half to a whole second apart, one second more.
    let took = charge(&mut scene, &world, &mut inventory).unwrap();
    assert!((4.5..7.2).contains(&took), "{took}");
    for _ in 0..200 {
        charge(&mut scene, &world, &mut inventory);
    }
    // Each gives four to six, never more than thirty in all.
    assert!(
        (24. ..=30.).contains(&inventory.armor),
        "{}",
        inventory.armor
    );
    assert!(scene.parts.charging.healers.is_empty() && scene.parts.charging.charges.is_empty());
}

#[test]
fn a_full_suit_gets_one_charge_and_keeps_its_armor() {
    let world = world();
    let (mut scene, mut inventory) = (Scene::new(&world), Inventory::default());
    inventory.armor = 80.;
    scene.allow_recharge(ID, true);
    scene.parts.charging.healers.insert(ID, healer());
    let took = charge(&mut scene, &world, &mut inventory).unwrap();
    assert!((2.0..2.2).contains(&took), "{took}");
    assert_eq!(inventory.armor, 80.);
}
