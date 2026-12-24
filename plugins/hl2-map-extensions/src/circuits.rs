//! Lamp circuits: lamps that go on and off together. A circuit's light is a layer of its own on
//! the lightmaps (`bake::layers`), scaled by a light style that its `light` entities switch, and
//! two relays, `<circuit>_on` and `<circuit>_off`, switch these with all else that a lamp has.
//! The relays hold its state: the one that would change nothing is disabled.

use crate::format::Circuit;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;
#[cfg(any(test, feature = "bevy"))]
use std::collections::BTreeSet;

/// Styles from here on are layers of extensions; the map's compiler numbers its own below.
pub(crate) const FIRST_STYLE: u16 = 64;
/// The circuit an entity belongs to.
pub(crate) const KEY: &str = "_circuit";

/// Of the leaf of a door that lets no light through when it is closed.
pub(crate) const SHUTS: &str = "_shuts_light";
const PASSES: &str = "_passes";
const OF: &str = "_of_style";

/// The lamp an entity belongs to, of one that breaks. Such a lamp has a layer of its own, so that
/// the others of its circuit stay lit without it.
pub(crate) const LAMP: &str = "_lamp";

/// What a lamp that goes out is made of: what follows its name in that of the part's entity, and
/// when the part shows.
pub(crate) const LIGHT: Part = Part("_light", Shows::Lit);
pub(crate) const BEAM: Part = Part("_beam", Shows::Lit);
pub(crate) const GLOW: Part = Part("_glow", Shows::Lit);
pub(crate) const HALO: Part = Part("_halo", Shows::Lit);
pub(crate) const SPARKS: Part = Part("_sparks", Shows::Never);
pub(crate) const DYNAMIC: Part = Part("_dynamic", Shows::Lit);
pub(crate) const LIT: Part = Part("_lit", Shows::Lit);
pub(crate) const UNLIT: Part = Part("_unlit", Shows::Unlit);
/// The model of one without an unlit one.
pub(crate) const MODEL: Part = Part("_model", Shows::Whole);
pub(crate) const BROKEN: Part = Part("_broken", Shows::Broken);
const PARTS: [Part; 10] = [
    LIGHT, DYNAMIC, LIT, UNLIT, MODEL, BROKEN, BEAM, GLOW, HALO, SPARKS,
];

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Part(&'static str, Shows);

#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Lit,
    Unlit,
    /// Lit or not.
    Whole,
    Broken,
    /// Nothing to see: it only acts as the lamp breaks.
    Never,
}

impl Part {
    pub(crate) fn name(self, lamp: &str) -> String {
        format!("{lamp}{}", self.0)
    }
    /// The input, with its parameter, that gives `entity` the state it has while the lamp is
    /// lit, or while it is not, if that makes a difference.
    fn input(self, lit: bool, entity: &Entity) -> Option<(&'static str, String)> {
        let on = match self.1 {
            Shows::Lit => lit,
            Shows::Unlit => !lit,
            Shows::Whole | Shows::Broken | Shows::Never => return None,
        };
        let none = String::new;
        Some(match entity.class() {
            "point_spotlight" => (if on { "LightOn" } else { "LightOff" }, none()),
            "env_sprite" => (if on { "ShowSprite" } else { "HideSprite" }, none()),
            // It has no on and off: dark, it is not drawn.
            "env_lightglow" => {
                let lit = entity.get(crate::effects::COLOR).filter(|_| on);
                ("Color", lit.unwrap_or("0 0 0").to_owned())
            }
            _ => (turn(on), none()),
        })
    }
    /// The inputs that `entity` takes when the lamp breaks. A light that is only killed leaves
    /// its layer as it was.
    pub(crate) fn breaking(self, entity: &Entity) -> &'static [&'static str] {
        let light = matches!(entity.class(), "light" | "light_spot" | "light_dynamic");
        match self.1 {
            Shows::Lit if light || entity.class() == "func_brush" => &["TurnOff", "Kill"],
            Shows::Lit if entity.class().starts_with("prop_") => &["TurnOff", "Kill"],
            Shows::Lit | Shows::Unlit | Shows::Whole => &["Kill"],
            Shows::Broken => &["TurnOn"],
            Shows::Never => &["SparkOnce"],
        }
    }
    pub(crate) fn of(entity: &Entity) -> Option<Self> {
        let name = entity.get("targetname")?;
        PARTS.into_iter().find(|part| name.ends_with(part.0))
    }
}

fn turn(on: bool) -> &'static str {
    if on { "TurnOn" } else { "TurnOff" }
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

/// Numbers the circuits of a file and its lamps that break, after all those before it. The lamps
/// added from entity `from` on start as the file says, and the relays are added. Returns what is
/// wrong: relays named as something the map has, which both would then answer to.
pub(crate) fn wire(
    circuits: &BTreeMap<String, Circuit>,
    world: &mut World,
    from: usize,
) -> Vec<String> {
    let mut clashes = crate::looks::twins(&mut world.entities, from);
    let first = next_style(&world.entities[..from]);
    let mut next = first + circuits.len() as u16;
    let own_layer = |e: &Entity| e.get(LAMP).or(e.get(crate::effects::PATTERNED)).is_some();
    let mut layer = |entity: &Entity, shared: u16| match own_layer(entity) {
        true if is_light(entity) => {
            next += 1;
            next - 1
        }
        _ => shared,
    };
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
            start(entity, (part, layer(entity, style)), circuit.on);
            let target = entity.get("targetname").unwrap_or_default();
            for (lit, outputs) in [true, false].into_iter().zip(&mut outputs) {
                let input = part.input(lit, entity).into_iter();
                outputs
                    .extend(input.map(|(input, value)| format!("{target},{input},{value},0,-1")));
            }
            origin = origin.or_else(|| entity.get("origin").map(str::to_owned));
        }
        let origin = origin.unwrap_or_else(|| "0 0 0".to_owned());
        let relays = [true, false].into_iter().zip(outputs);
        let relays = relays.map(|(on, outputs)| relay((name, &origin), (on, circuit.on), outputs));
        world.entities.extend(relays);
    }
    let alone = |e: &&mut Entity| own_layer(e) && e.get(KEY).is_none();
    for entity in world.entities[from..].iter_mut().filter(alone) {
        if let Some(part) = Part::of(entity) {
            start(entity, (part, layer(entity, 0)), true);
        }
    }
    flicker(&mut world.entities[from..]);
    clashes
}

/// The `light_dynamic` of a lamp with a pattern is scaled as its light is, for what has no
/// baked light.
fn flicker(entities: &mut [Entity]) {
    let patterned = entities
        .iter()
        .filter(|e| e.get(crate::effects::PATTERNED).is_some());
    let styles: Vec<(String, String)> = patterned
        .filter_map(|e| {
            let lamp = e.get("targetname")?.strip_suffix(LIGHT.0)?;
            Some((DYNAMIC.name(lamp), e.get("style")?.to_owned()))
        })
        .collect();
    for (name, style) in styles {
        let own = entities
            .iter_mut()
            .find(|e| e.get("targetname") == Some(&name));
        if let Some(entity) = own {
            entity.properties.push(("style".to_owned(), style));
        }
    }
}

/// A light the bake takes: all round or in a cone.
pub(crate) fn is_light(entity: &Entity) -> bool {
    matches!(entity.class(), "light" | "light_spot")
}

/// The layer a `light` entity is baked into, if it is not the plain light.
pub(crate) fn style(entity: &Entity) -> Option<u16> {
    let style = entity.get("style").filter(|_| is_light(entity))?;
    style.trim().parse().ok().filter(|s| *s >= FIRST_STYLE)
}

/// The first style that none of them has.
pub(crate) fn next_style(entities: &[Entity]) -> u16 {
    let taken = entities.iter().filter_map(style);
    taken.max().map_or(FIRST_STYLE, |last| last + 1)
}

/// The name of a door that lets no light through when it is closed, by its leaf: for its light
/// alone, as two buildings may give theirs the same `targetname`.
pub(crate) fn door(entity: &Entity) -> Option<&str> {
    entity.get(SHUTS)
}

/// Gives the door whose leaves are the entities from `from` on a name no other door has.
pub(crate) fn name_door(entities: &mut [Entity], from: usize, name: &str) {
    let taken = |own: &str| entities[..from].iter().any(|e| door(e) == Some(own));
    let more = (2..).map(|n| format!("{name}#{n}"));
    let own = std::iter::once(name.to_owned()).chain(more);
    let own = own.into_iter().find(|own| !taken(own)).unwrap_or_default();
    for entity in &mut entities[from..] {
        let keys = entity.properties.iter_mut().filter(|(k, _)| k == SHUTS);
        keys.for_each(|(_, value)| value.clone_from(&own));
    }
}

/// The entity of a layer with the light that comes through open doors: a light of its style that
/// shines only as they open. `of` is the style of the lamps it comes from, 0 of steady light.
pub(crate) fn passes(doors: &[&str], of: u16, style: u16) -> Entity {
    let own = [
        ("classname", "light".to_owned()),
        ("targetname", format!("passes_{style}_{}", doors[0])),
        ("style", style.to_string()),
        ("spawnflags", "1".to_owned()),
        (OF, of.to_string()),
    ];
    let doors = doors.iter().map(|door| (PASSES, (*door).to_owned()));
    Entity {
        properties: (own.into_iter().chain(doors))
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    }
}

/// The doors that light of a layer comes through, and the style it is of; see `passes`.
pub(crate) fn passage(entity: &Entity) -> Option<(Vec<&str>, u16)> {
    let of = entity.get(OF)?.parse().ok()?;
    let doors = entity.properties.iter().filter(|(key, _)| key == PASSES);
    Some((doors.map(|(_, door)| door.as_str()).collect(), of))
}

/// Gives a part the state its circuit starts in. A `light_dynamic` has none: it starts lit.
fn start(entity: &mut Entity, (part, style): (Part, u16), on: bool) {
    let shown = match part.1 {
        Shows::Lit => on,
        Shows::Unlit => !on,
        Shows::Whole | Shows::Broken | Shows::Never => return,
    };
    let class = entity.class().to_owned();
    match class.as_str() {
        // Effects start lit; dark, their spawnflag to be on is taken.
        "point_spotlight" | "env_sprite" => {
            if !shown {
                crate::fixtures::set(entity, "spawnflags", "0");
            }
            return;
        }
        "env_lightglow" => {
            if !shown {
                crate::fixtures::set(entity, "rendercolor", "0 0 0");
            }
            return;
        }
        _ => {}
    }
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

pub(crate) fn relay_name(circuit: &str, on: bool) -> String {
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
            "map_ext: {} light layers of lamps and doors on {} faces, {:.1} MB",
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

/// The inputs that give the relays and every part of every lamp the state that its circuit had
/// `before`, or the one its file starts it in: entities, and what each takes. A lamp that broke
/// stays so, and one that is whole again does not look broken.
#[cfg(any(test, feature = "bevy"))]
pub(crate) fn settle(
    world: &World,
    before: &States,
    enabled: impl Fn(usize) -> Option<bool>,
) -> Vec<(usize, &'static str, String)> {
    let present = |id: &usize| enabled(*id).is_some();
    let relays = switches(world).filter(|(_, id)| present(id));
    let now: States = relays
        .map(|(name, id)| {
            let starts = world.entities[id].get("StartDisabled") == Some("1");
            (name.to_owned(), before.get(name).copied().unwrap_or(starts))
        })
        .collect();
    // The glass of a lamp that was made anew is still there, dead, beside the new one.
    let glass = |whole: bool| -> BTreeSet<&str> {
        let all = world.entities.iter().enumerate();
        let own = all.filter(|(id, e)| e.class() == crate::breaks::CLASS && present(id) == whole);
        own.filter_map(|(_, e)| e.get(LAMP)).collect()
    };
    let broken = &glass(false) - &glass(true);
    let inputs = |(id, e): (usize, &Entity)| -> Vec<(usize, &'static str, String)> {
        let circuit = e.get(KEY);
        let on = circuit.map_or(e.get(LAMP).map(|_| true), |name| now.get(name).copied());
        let Some(on) = on.filter(|_| present(&id)) else {
            return Vec::new();
        };
        if e.class() == "logic_relay" {
            let done = circuit.map(|name| relay_name(name, on)).as_deref() == e.get("targetname");
            return vec![(id, if done { "Disable" } else { "Enable" }, String::new())];
        }
        let Some(part) = Part::of(e) else {
            return Vec::new();
        };
        if e.get(LAMP).is_some_and(|lamp| broken.contains(lamp)) {
            // Sparks flew as it broke.
            let again = part
                .breaking(e)
                .iter()
                .filter(|input| **input != "SparkOnce");
            return again.map(|input| (id, *input, String::new())).collect();
        }
        let whole = (part == BROKEN).then(|| (turn(false), String::new()));
        let input = part.input(on, e).or(whole);
        input
            .map(|(input, value)| (id, input, value))
            .into_iter()
            .collect()
    };
    let entities = world.entities.iter().enumerate();
    entities.flat_map(inputs).collect()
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
