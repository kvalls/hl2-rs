//! Switches on the wall: an unseen `func_button` around a fixture triggers the relays of the
//! circuits that it controls (`circuits`).

use crate::Catalog;
use crate::breaks;
use crate::circuits;
use crate::format::{Circuit, EntityKit, Fixture};
use crate::geometry::Aabb;
use crate::placed::{WINDOW, spawn_model};
use crate::plan::RoomFixture;
use glam::Vec3;
use modkit_core::world_extension::ModelShapes;
use modkit_core::{Brush, Entity, World};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// SF_BUTTON_DONTMOVE, SF_BUTTON_USE_ACTIVATES and SF_BUTTON_LOCKED of the SDK.
const FLAGS: u32 = 1 | 1024;
const LOCKED: u32 = 2048;
/// The installed `Buttons.snd14`, a light switch, and the sound most locked buttons of the maps have.
const CLICK: u8 = 14;
const LOCKED_SOUND: &str = "2";
const DELAY: f32 = 0.5;
/// How far the button is around the fixture.
const AROUND: f32 = 1.;
/// What it controls, how it is pressed and how many entities it is around, until `fit`.
const CONTROLS: &str = "_controls";
const MODE: &str = "_mode";
const ENTITIES: &str = "_entities";
const DELAY_KEY: &str = "_delay";

#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "serde_json::Value")]
pub enum Switch {
    Enabled(bool),
    Custom(Settings),
}

// Keep the offending key in the message.
impl TryFrom<serde_json::Value> for Switch {
    type Error = String;

    fn try_from(value: serde_json::Value) -> Result<Self, String> {
        match value {
            serde_json::Value::Bool(on) => Ok(Self::Enabled(on)),
            other => serde_json::from_value(other)
                .map(Self::Custom)
                .map_err(|e| format!("switch: {e}")),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    mode: Option<Mode>,
    delay: Option<f32>,
    sound: Option<Sound>,
    locked: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Each press switches the circuits over.
    #[default]
    Toggle,
    /// A press switches them for as long as the delay, then back to how they start.
    Push,
}

/// The number of an installed `Buttons.snd<n>`, or `false` for none.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(try_from = "serde_json::Value")]
pub struct Sound(u8);

impl TryFrom<serde_json::Value> for Sound {
    type Error = String;

    fn try_from(value: serde_json::Value) -> Result<Self, String> {
        let number = value.as_u64().and_then(|n| u8::try_from(n).ok());
        let none = (value == false).then_some(0);
        let number = number.or(none).map(Self);
        number.ok_or(format!("sound {value} is no number of a button's sound"))
    }
}

/// A switch as it is placed.
#[derive(Clone, Debug)]
pub struct Placed {
    controls: Vec<String>,
    mode: Mode,
    delay: f32,
    sound: u8,
    locked: bool,
}

/// The switch that a fixture is with its descriptor's keys and those of its place, which win.
pub(crate) fn placed(
    kit: &Fixture,
    (switch, controls): (Option<&Switch>, Option<&Vec<String>>),
    catalog: &Catalog,
) -> Result<Option<Placed>, String> {
    if controls.is_none() && matches!(switch, Some(Switch::Enabled(false))) {
        return Ok(None);
    }
    let mut on = false;
    let mut all = Settings::default();
    for switch in [kit.switch.as_ref(), switch].into_iter().flatten() {
        on = !matches!(switch, Switch::Enabled(false));
        if let Switch::Custom(own) = switch {
            all.mode = own.mode.or(all.mode);
            all.delay = own.delay.or(all.delay);
            all.sound = own.sound.or(all.sound);
            all.locked = own.locked.or(all.locked);
        }
    }
    let controls = controls.or(kit.controls.as_ref());
    let controls = controls.cloned().unwrap_or_default();
    match (on, controls.is_empty()) {
        (false, true) => return Ok(None),
        (false, false) => {
            return Err(format!("controls: fixture {} is no switch", kit.id));
        }
        (true, true) => return Err(format!("switch {} needs \"controls\"", kit.id)),
        (true, false) => {}
    }
    let mut seen = BTreeSet::new();
    if let Some(twice) = controls.iter().find(|name| !seen.insert(*name)) {
        return Err(format!("controls: {twice} is there twice"));
    }
    let delay = all.delay.unwrap_or(DELAY);
    if !(delay.is_finite() && delay > 0.) {
        return Err(format!("switch: delay {delay} is not above 0"));
    }
    check_shape(kit, catalog)?;
    Ok(Some(Placed {
        controls,
        mode: all.mode.unwrap_or_default(),
        delay,
        sound: all.sound.map_or(CLICK, |sound| sound.0),
        locked: all.locked.unwrap_or_default(),
    }))
}

/// Whether it is a model with a shape, and no sprite.
fn is_studio(model: &str) -> bool {
    model.to_ascii_lowercase().ends_with(".mdl")
}

/// Refuses a fixture with nothing to press, and one that can be carried away from its button.
fn check_shape(kit: &Fixture, catalog: &Catalog) -> Result<(), String> {
    let own = || kit.entities.iter().filter_map(|id| catalog.entity(id));
    if own().any(|e| e.classname.starts_with("prop_physics")) {
        return Err(format!("switch: fixture {} is a loose prop", kit.id));
    }
    let model = |e: &EntityKit| e.keyvalues.get("model").is_some_and(|m| is_studio(m));
    if kit.parts.is_empty() && !own().any(model) {
        return Err(format!("switch: fixture {} has nothing to press", kit.id));
    }
    Ok(())
}

impl Placed {
    pub(crate) fn controls(&self) -> &[String] {
        &self.controls
    }

    /// Adds the button, around the fixture's `boxes` and to be fitted around its models, which
    /// are the `entities` last ones.
    pub(crate) fn add(&self, world: &mut World, name: &str, entities: usize, boxes: Aabb) {
        let flags = FLAGS | if self.locked { LOCKED } else { 0 };
        let mode = match self.mode {
            Mode::Toggle => "toggle",
            Mode::Push => "push",
        };
        let wait = match self.mode {
            Mode::Toggle => self.delay,
            Mode::Push => DELAY,
        };
        let own = [
            ("spawnflags", flags.to_string()),
            // A push button is soon out again, to be pressed once more before the way back.
            ("wait", wait.to_string()),
            (DELAY_KEY, self.delay.to_string()),
            ("sounds", self.sound.to_string()),
            ("locked_sound", LOCKED_SOUND.to_owned()),
            (CONTROLS, self.controls.join(" ")),
            (MODE, mode.to_owned()),
            (ENTITIES, entities.to_string()),
        ];
        let own = own.map(|(k, v)| (k.to_owned(), v)).into();
        let origin = (boxes.min + boxes.max) / 2.;
        let local = Aabb {
            min: boxes.min - origin,
            max: boxes.max - origin,
        };
        // A point is a fixture without boxes.
        let (brushes, local) = match boxes.is_empty() {
            true => (Vec::new(), local),
            false => {
                let local = local.expanded(AROUND);
                (vec![local.brush(WINDOW)], local)
            }
        };
        let shape = (Vec::new(), brushes, local);
        let name = format!("{name}_button");
        spawn_model(world, ("func_button", &name, origin), shape, &own);
    }
}

/// Finishes the buttons among the entities from `from` on, where their buildings stand: each
/// goes around its models too, and gets the relays of its circuits. Returns what is wrong:
/// buttons that have no shape.
pub(crate) fn fit(
    world: &mut World,
    from: usize,
    circuits: &BTreeMap<String, Circuit>,
    models: &dyn ModelShapes,
) -> Vec<String> {
    let mut problems = Vec::new();
    for id in from..world.entities.len() {
        let button = &world.entities[id];
        let Some(controls) = button.get(CONTROLS).map(str::to_owned) else {
            continue;
        };
        let name = button.get("targetname").unwrap_or_default().to_owned();
        let delay = button.get(DELAY_KEY).unwrap_or_default().to_owned();
        let delay = (button.get(MODE) == Some("push")).then_some(delay);
        if !surround(world, id, models) {
            problems.push(format!("switch {name} has no shape to press"));
        }
        let (outputs, back) = wire(&controls, circuits, (&name, delay.as_deref()));
        let own = &mut world.entities[id].properties;
        own.retain(|(k, _)| ![CONTROLS, MODE, ENTITIES, DELAY_KEY].contains(&k.as_str()));
        let outputs = outputs.into_iter();
        own.extend(outputs.map(|output| ("OnPressed".to_owned(), output)));
        world.entities.extend(back);
    }
    problems
}

/// Puts a box around each model of button `id`, turned as the model is. False if the button has
/// none in the end, nor boxes of its own.
fn surround(world: &mut World, id: usize, models: &dyn ModelShapes) -> bool {
    let button = &world.entities[id];
    let origin = button.origin();
    let count = button.get(ENTITIES).and_then(|n| n.parse().ok());
    let shapes = world.entities[id - count.unwrap_or(0).min(id)..id].iter();
    let shapes = shapes.filter_map(|e| {
        let model = e.get("model").filter(|m| is_studio(m))?;
        let own = breaks::own_bounds(breaks::points(e, model, models))?;
        Some(turned(own.expanded(AROUND), e, origin))
    });
    let shapes: Vec<(Brush, Aabb)> = shapes.collect();
    let model = button.get("model").and_then(|m| m[1..].parse().ok());
    let mut all = world.brush_models.iter_mut();
    let Some(model) = all.find(|m| Some(m.id) == model) else {
        return false;
    };
    for (brush, shape) in shapes {
        let own = Aabb {
            min: model.mins,
            max: model.maxs,
        };
        let own = match model.brushes.is_empty() {
            true => shape,
            false => own.union(shape),
        };
        (model.mins, model.maxs) = (own.min, own.max);
        model.brushes.push(brush);
    }
    !model.brushes.is_empty()
}

/// A box in the frame of an entity as a brush around `origin`, and the room it takes there.
fn turned(own: Aabb, entity: &Entity, origin: Vec3) -> (Brush, Aabb) {
    let (at, turn) = breaks::place(entity);
    let at = at - origin;
    let corner = |n: usize| {
        let pick = |axis: usize| [own.min, own.max][n >> axis & 1][axis];
        at + turn * Vec3::from_array(std::array::from_fn(pick))
    };
    let bounds = breaks::own_bounds((0..8).map(corner)).unwrap_or(own);
    let mut brush = own.brush(WINDOW);
    for plane in &mut brush.planes {
        plane.normal = turn * plane.normal;
        plane.distance += plane.normal.dot(at);
    }
    crate::angled::bevel(&mut brush, bounds);
    (brush, bounds)
}

/// What a press sends, and the relays that a push button has for the way back. These wait for
/// its `delay`; a press on any switch of the circuit ends that wait.
fn wire(
    controls: &str,
    circuits: &BTreeMap<String, Circuit>,
    (button, delay): (&str, Option<&str>),
) -> (Vec<String>, Vec<Entity>) {
    let (mut outputs, mut relays) = (Vec::new(), Vec::new());
    for name in controls.split(' ') {
        let on = circuits.get(name).is_none_or(|circuit| circuit.on);
        let relay = |on| circuits::relay_name(name, on);
        // No circuit has this sign in its name, so the pattern finds no relay of another.
        let waits = format!("{name}~back_");
        outputs.push(format!("{waits}*,CancelPending,,0,-1"));
        let Some(delay) = delay else {
            // The one that would change nothing is disabled.
            outputs.extend([true, false].map(|on| format!("{},Trigger,,0,-1", relay(on))));
            continue;
        };
        let back = format!("{waits}{button}");
        outputs.extend([
            format!("{},Trigger,,0,-1", relay(!on)),
            format!("{back},Trigger,,0,-1"),
        ]);
        let own = [
            ("classname", "logic_relay".to_owned()),
            ("targetname", back),
            ("spawnflags", "0".to_owned()),
            ("OnTrigger", format!("{},Trigger,,{delay},-1", relay(on))),
        ];
        relays.push(Entity {
            properties: own.map(|(k, v)| (k.to_owned(), v)).into(),
        });
    }
    (outputs, relays)
}

/// Refuses a switch of a circuit the file does not have, and one on a lamp that breaks: the
/// button would take its damage.
pub(crate) fn check(
    fixture: &RoomFixture,
    circuits: &BTreeMap<String, Circuit>,
) -> Result<(), String> {
    let Some(switch) = &fixture.switch else {
        return Ok(());
    };
    let unknown = |name: &&String| !circuits.contains_key(*name);
    if let Some(name) = switch.controls().iter().find(unknown) {
        return Err(format!(
            "{}: controls: unknown circuit {name}",
            fixture.path
        ));
    }
    match fixture.health {
        Some(_) => Err(format!("{}: a lamp that breaks is no switch", fixture.path)),
        None => Ok(()),
    }
}
