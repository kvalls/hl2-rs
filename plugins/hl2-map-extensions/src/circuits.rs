//! Lamp circuits: lamps that go on and off together. A circuit's light is a layer of its own on
//! the lightmaps (`bake::layers`), scaled by a light style that its `light` entities switch, and
//! two relays, `<circuit>_on` and `<circuit>_off`, switch these with all else that a lamp has.
//! The relays hold its state: the one that would change nothing is disabled.

use crate::format::Circuit;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// Styles from here on are layers of extensions; the map's compiler numbers its own below.
pub(crate) const FIRST_STYLE: u16 = 64;
/// The circuit an entity belongs to.
pub(crate) const KEY: &str = "_circuit";

/// What a lamp in a circuit is made of: what follows its name in that of the part's entity, and
/// whether the part shows while the lamp is lit.
pub(crate) const LIGHT: Part = Part("_light", true);
pub(crate) const DYNAMIC: Part = Part("_dynamic", true);
pub(crate) const LIT: Part = Part("_lit", true);
pub(crate) const UNLIT: Part = Part("_unlit", false);
const PARTS: [Part; 4] = [LIGHT, DYNAMIC, LIT, UNLIT];

#[derive(Clone, Copy)]
pub(crate) struct Part(&'static str, bool);

impl Part {
    pub(crate) fn name(self, lamp: &str) -> String {
        format!("{lamp}{}", self.0)
    }
    /// The input that gives it the state it has while the lamp is lit, or while it is not.
    fn input(self, lit: bool) -> &'static str {
        match lit == self.1 {
            true => "TurnOn",
            false => "TurnOff",
        }
    }
    pub(crate) fn of(entity: &Entity) -> Option<Self> {
        let name = entity.get("targetname")?;
        PARTS.into_iter().find(|part| name.ends_with(part.0))
    }
}

/// A circuit's name begins those of its relays, which outputs and the console name.
pub(crate) fn check_name(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
    match !name.is_empty() && name.chars().all(plain) {
        true => Ok(()),
        false => Err(format!(
            "circuit {name:?}: a name is made of a-z, 0-9, _, - and ."
        )),
    }
}

/// Numbers the circuits of a file after all before it, has the lamps added from entity `from` on
/// start as the file says, and adds the relays. Returns what is wrong: relays named as something
/// the map has, which both would then answer to.
pub(crate) fn wire(
    circuits: &BTreeMap<String, Circuit>,
    world: &mut World,
    from: usize,
) -> Vec<String> {
    let mut clashes = Vec::new();
    if circuits.is_empty() {
        return clashes;
    }
    let taken = world.entities[..from].iter().filter_map(style);
    let first = taken.max().map_or(FIRST_STYLE, |last| last + 1);
    for (style, (name, circuit)) in (first..).zip(circuits) {
        for relay in [true, false].map(|on| relay_name(name, on)) {
            let named = |e: &Entity| {
                let other = e.get("targetname");
                other.is_some_and(|n| n.eq_ignore_ascii_case(&relay))
            };
            if world.entities.iter().any(named) {
                clashes.push(format!("circuit {name}: the map has a {relay} already"));
            }
        }
        let own = |e: &&mut Entity| e.get(KEY) == Some(name);
        let mut outputs = [true, false].map(|_| Vec::new());
        let mut origin = None;
        for entity in world.entities[from..].iter_mut().filter(own) {
            let Some(part) = Part::of(entity) else {
                continue;
            };
            start(entity, (part, style), circuit.on);
            let target = entity.get("targetname").unwrap_or_default();
            for (lit, outputs) in [true, false].into_iter().zip(&mut outputs) {
                outputs.push(format!("{target},{},,0,-1", part.input(lit)));
            }
            origin = origin.or_else(|| entity.get("origin").map(str::to_owned));
        }
        let origin = origin.unwrap_or_else(|| "0 0 0".to_owned());
        let relays = [true, false].into_iter().zip(outputs);
        let relays = relays.map(|(on, outputs)| relay((name, &origin), (on, circuit.on), outputs));
        world.entities.extend(relays);
    }
    clashes
}

/// The layer a `light` entity is baked into, if it is not the plain light.
pub(crate) fn style(entity: &Entity) -> Option<u16> {
    let style = entity.get("style").filter(|_| entity.class() == "light")?;
    style.trim().parse().ok().filter(|s| *s >= FIRST_STYLE)
}

/// Gives a part the state its circuit starts in. A `light_dynamic` has none: it starts lit.
fn start(entity: &mut Entity, (part, style): (Part, u16), on: bool) {
    let shown = on == part.1;
    let mut set = |key: &str, value: String| entity.properties.push((key.to_owned(), value));
    match part.0 {
        "_light" => {
            // Its spawnflag to start dark.
            set("style", style.to_string());
            set("spawnflags", u8::from(!shown).to_string());
        }
        "_dynamic" => {}
        _ => set("StartDisabled", u8::from(!shown).to_string()),
    }
}

/// The relay that switches the circuit on, or off; it leaves the turn to the other one.
fn relay(
    (circuit, origin): (&str, &str),
    (on, now): (bool, bool),
    mut outputs: Vec<String>,
) -> Entity {
    let name = |on| relay_name(circuit, on);
    outputs.push(format!("{},Disable,,0,-1", name(on)));
    outputs.push(format!("{},Enable,,0,-1", name(!on)));
    let own = [
        ("classname", "logic_relay".to_owned()),
        ("targetname", name(on)),
        (KEY, circuit.to_owned()),
        ("origin", origin.to_owned()),
        ("spawnflags", "0".to_owned()),
        ("StartDisabled", u8::from(on == now).to_string()),
    ];
    let outputs = outputs.into_iter().map(|output| ("OnTrigger", output));
    let own = own.into_iter().chain(outputs);
    Entity {
        properties: own.map(|(k, v)| (k.to_owned(), v)).collect(),
    }
}

fn relay_name(circuit: &str, on: bool) -> String {
    format!("{circuit}_{}", if on { "on" } else { "off" })
}

/// Console text about the layers a world has: how many, and what they take.
#[cfg(any(test, feature = "bevy"))]
pub(crate) fn status(world: &World) -> Option<String> {
    let own = |f: &&modkit_core::StyledLightmap| f.styles.iter().any(|(s, _)| *s >= FIRST_STYLE);
    let faces: Vec<_> = world.lightmap_styles.iter().filter(own).collect();
    let samples = |f: &modkit_core::StyledLightmap| {
        let bumps = f.bump_styles.iter().flatten().flatten();
        let all = f.styles.iter().chain(bumps);
        all.map(|(_, light)| size_of_val(&light[..])).sum::<usize>()
    };
    let bytes: usize = faces.iter().map(|f| samples(f)).sum();
    let styles = faces.iter().flat_map(|f| &f.styles).map(|(s, _)| *s);
    let layers: std::collections::BTreeSet<u16> = styles.filter(|s| *s >= FIRST_STYLE).collect();
    (!layers.is_empty()).then(|| {
        format!(
            "map_ext: {} switched light layers on {} faces, {:.1} MB",
            layers.len(),
            faces.len(),
            bytes as f64 / 1e6
        )
    })
}

/// Which circuits are on, by name.
#[cfg(any(test, feature = "bevy"))]
pub(crate) type States = BTreeMap<String, bool>;

/// The circuits' states in play; `enabled` tells whether an entity that is still there is.
#[cfg(any(test, feature = "bevy"))]
pub(crate) fn states(world: &World, enabled: impl Fn(usize) -> Option<bool>) -> States {
    let relays = switches(world);
    let states = relays.filter_map(|(name, id)| Some((name.to_owned(), !enabled(id)?)));
    states.collect()
}

/// The inputs that give the relays and every part of every circuit the state that the circuit had
/// `before`, or the one its file starts it in: entities, and what each takes.
#[cfg(any(test, feature = "bevy"))]
pub(crate) fn settle(
    world: &World,
    before: &States,
    enabled: impl Fn(usize) -> Option<bool>,
) -> Vec<(usize, &'static str)> {
    let present = |id: &usize| enabled(*id).is_some();
    let relays = switches(world).filter(|(_, id)| present(id));
    let now: States = relays
        .map(|(name, id)| {
            let starts = world.entities[id].get("StartDisabled") == Some("1");
            (name.to_owned(), before.get(name).copied().unwrap_or(starts))
        })
        .collect();
    let input = |(id, e): (usize, &Entity)| {
        let circuit = e.get(KEY)?;
        let on = *now.get(circuit).filter(|_| present(&id))?;
        let input = match e.class() {
            "logic_relay" => match e.get("targetname") == Some(&relay_name(circuit, on)) {
                true => "Disable",
                false => "Enable",
            },
            _ => Part::of(e)?.input(on),
        };
        Some((id, input))
    };
    let entities = world.entities.iter().enumerate();
    entities.filter_map(input).collect()
}

/// The relays that switch a circuit on: the circuit and their entity.
#[cfg(any(test, feature = "bevy"))]
fn switches(world: &World) -> impl Iterator<Item = (&str, usize)> {
    world.entities.iter().enumerate().filter_map(|(id, e)| {
        let circuit = e.get(KEY).filter(|_| e.class() == "logic_relay")?;
        let on = e.get("targetname") == Some(&relay_name(circuit, true));
        on.then_some((circuit, id))
    })
}
