//! Map styles: other looks of a map, in the `styles` list of its files. What a file says at its top
//! level is the look without one. A style says only what it changes and is laid over that, and may
//! add what a map file has.

use crate::format::{MapExtension, check_reflection};
use crate::live::Check;
use crate::outdoors::{self, Outdoors};
use crate::{Catalog, Library, check_overlaps};
use modkit_core::{Surface, World, look};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The name for no style: the map as its files have it.
pub(crate) const DEFAULT: &str = "default";
/// What a map file holds that a style has in its own way.
const OWN: [&str; 3] = ["style", "materials", "reflections"];
/// What a style has from its file, and what only the file has.
const OF_FILE: [&str; 5] = ["game", "map", "name", "styles", "placed"];

/// A style of a map file.
#[derive(Clone, Debug)]
pub(crate) struct Style {
    name: String,
    text: String,
    values: Values,
    /// Its sky, sun and fog.
    outdoors: outdoors::Keys,
    /// What it adds to its map, as a map file of its own.
    added: Option<MapExtension>,
}

/// What a style sets by name; `None` takes a value back to that of the installed map.
#[derive(Clone, Debug, Default, Deserialize)]
struct Values {
    #[serde(default)]
    materials: Swatches,
    #[serde(default)]
    reflections: BTreeMap<String, Option<f32>>,
}

/// The material shown in place of each.
type Swatches = BTreeMap<String, Shown>;

#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
pub(crate) struct Shown(#[serde(with = "hl2_map_edit::material::optional")] Option<String>);

impl Style {
    /// Reads one a `file` lists; what it adds is not checked against the descriptors yet.
    fn read(listed: &Map<String, Value>, file: &MapExtension) -> Result<Self, String> {
        let mut rest = listed.clone();
        let name = rest.get("style").and_then(Value::as_str);
        let name = name.ok_or("no \"style\", its name")?.to_ascii_lowercase();
        let named = |e: String| format!("{name}: {e}");
        check_name(&name)?;
        if let Some(key) = OF_FILE.iter().find(|key| rest.contains_key(**key)) {
            return Err(named(format!("{key}: only the map file itself has it")));
        }
        let own = OWN.iter().filter_map(|key| rest.remove_entry(*key));
        let own: Map<String, Value> = own.collect();
        let values = serde_json::from_value(own.into()).map_err(|e| named(e.to_string()))?;
        let mut values: Values = values;
        values.check().map_err(named)?;
        let outdoors = outdoors::KEYS.iter();
        let outdoors = outdoors.filter_map(|key| rest.remove_entry(*key)).collect();
        Outdoors::read(&outdoors).map_err(named)?;
        let added = match rest.is_empty() {
            true => None,
            false => {
                let of = [("game", &file.game), ("map", &file.map), ("name", &name)];
                rest.extend(of.map(|(k, v)| (k.to_owned(), v.clone().into())));
                let added = serde_json::from_value(rest.into());
                Some(added.map_err(|e| named(e.to_string()))?)
            }
        };
        Ok(Self {
            name,
            text: Value::from(listed.clone()).to_string(),
            values,
            outdoors,
            added,
        })
    }
}

impl MapExtension {
    /// Reads the styles it lists: enough to tell a name that is not there, what they show in
    /// place of what and a key they cannot have.
    pub(crate) fn read_styles(&mut self) -> Result<(), String> {
        check_materials(&mut self.materials)?;
        Outdoors::read(&self.outdoors())?;
        let styles = self.styles.iter().map(|listed| Style::read(listed, self));
        let styles = styles.collect::<Result<Vec<_>, _>>();
        let styles = styles.map_err(|e| format!("style {e}"))?;
        for (i, style) in styles.iter().enumerate() {
            if styles[..i].iter().any(|other| other.name == style.name) {
                return Err(format!("style {} is there twice", style.name));
            }
        }
        self.looks = styles;
        Ok(())
    }

    /// Reads its styles whole. They build with the descriptors of the file, and their own.
    pub(crate) fn prepare_styles(&mut self, shared: &Catalog) -> Result<(), String> {
        self.read_styles()?;
        let catalog = self.local.as_deref().unwrap_or(shared);
        for style in &mut self.looks {
            let Some(added) = &mut style.added else {
                continue;
            };
            added
                .prepare(catalog)
                .map_err(|e| format!("style {}: {e}", style.name))?;
            if added.local.is_none() {
                added.local.clone_from(&self.local);
            }
        }
        Ok(())
    }

    /// A material or, of a style, a reflection that another file of its map sets too: which of
    /// the two would count is not said anywhere.
    pub(crate) fn shared(&self, other: &Self) -> Option<String> {
        fn both<V>(a: &BTreeMap<String, V>, b: &BTreeMap<String, V>) -> Option<String> {
            a.keys().find(|key| b.contains_key(*key)).cloned()
        }
        let twice = |a: &outdoors::Keys, b: &outdoors::Keys| {
            a.keys().find(|key| b.contains_key(*key)).cloned()
        };
        let material = both(&self.materials, &other.materials).map(|key| format!("material {key}"));
        let material = material.or_else(|| twice(&self.outdoors(), &other.outdoors()));
        let styles = self.looks.iter().flat_map(|a| {
            let same = other.looks.iter().filter(|b| b.name == a.name);
            same.map(move |b| (a, b))
        });
        let mut styles = styles.filter_map(|(a, b)| {
            let material = both(&a.values.materials, &b.values.materials);
            let reflection = || both(&a.values.reflections, &b.values.reflections);
            let what = material.map(|key| format!("material {key}"));
            let what = what.or_else(|| Some(format!("reflection {}", reflection()?)));
            let what = what.or_else(|| twice(&a.outdoors, &b.outdoors))?;
            Some(format!("{what} of style {}", a.name))
        });
        material.or_else(|| styles.next())
    }

    /// Refuses a material that its map does not have or that cannot be shown by name; those of a
    /// map's own count only on the map that is there.
    fn check_swatches(&self, map: &str, check: &Check) -> Result<(), String> {
        let there = |name: &&String| match name.strip_prefix("maps/") {
            Some(own) => own
                .split_once('/')
                .is_some_and(|(own, _)| own.eq_ignore_ascii_case(map)),
            None => true,
        };
        let styles = self.looks.iter();
        let styles = styles.map(|s| (format!("style {}: ", s.name), &s.values.materials));
        for (style, swatches) in [(String::new(), &self.materials)].into_iter().chain(styles) {
            for (from, Shown(to)) in swatches {
                // Only the map file itself has the variants that were compiled for a map.
                let from = Some(from).filter(|from| !from.starts_with("maps/"));
                for name in from.into_iter().chain(to).filter(there) {
                    check(name).map_err(|e| format!("{}: {style}materials: {e}", self.stem()))?;
                }
            }
        }
        let own = self.outdoors();
        let styles = self
            .looks
            .iter()
            .map(|s| (format!("style {}: ", s.name), &s.outdoors));
        for (style, keys) in [(String::new(), &own)].into_iter().chain(styles) {
            let read = Outdoors::read(keys).and_then(|read| read.check_materials(check));
            read.map_err(|e| format!("{}: {style}{e}", self.stem()))?;
        }
        Ok(())
    }
}

impl Values {
    fn check(&mut self) -> Result<(), String> {
        check_materials(&mut self.materials)?;
        let strengths = self.reflections.iter();
        let mut strengths = strengths.filter_map(|(name, value)| Some((name, (*value)?)));
        strengths.try_for_each(|(name, value)| check_reflection(name, value))
    }
}

/// Refuses names of materials that are none, and has the new ones in lower case.
fn check_materials(swatches: &mut Swatches) -> Result<(), String> {
    for (from, Shown(to)) in swatches {
        let plain = !from.trim().is_empty()
            && from.trim() == from
            && *from == from.to_ascii_lowercase()
            && look::base(from) == from;
        if !plain {
            return Err(format!(
                "materials: {from:?} is not the path of a material in lower case"
            ));
        }
        if let Some(to) = to {
            *to = to.to_ascii_lowercase();
            if to.trim().is_empty() {
                return Err(format!("materials: {from}: no material"));
            }
            hl2_map_edit::edit::covers(to).map_err(|e| format!("materials: {from}: {e}"))?;
        }
    }
    Ok(())
}

/// A style's name is a word of a command.
fn check_name(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
    if name == DEFAULT {
        return Err(format!(
            "{name}: that is the map file without a style; set it at its top level"
        ));
    }
    match !name.is_empty() && name.chars().all(plain) {
        true => Ok(()),
        false => Err(format!("{name:?}: a name is made of a-z, 0-9, _, - and .")),
    }
}

/// Refuses the name of a style that none of these files has.
pub(crate) fn check_used(files: &[MapExtension], used: &str) -> Result<(), String> {
    let mut names: Vec<&str> = files
        .iter()
        .flat_map(|f| &f.looks)
        .map(|s| &*s.name)
        .collect();
    names.push(DEFAULT);
    if names.iter().any(|name| name.eq_ignore_ascii_case(used)) {
        return Ok(());
    }
    names.sort_unstable();
    names.dedup();
    Err(format!("no style {used}; there are {}", names.join(", ")))
}

/// Refuses materials that files of `game` name and that cannot be shown.
pub(crate) fn check_shown(
    files: &[MapExtension],
    (game, map): (&str, &str),
    check: &Check,
) -> Result<(), String> {
    let mut own = files.iter().filter(|f| f.game.eq_ignore_ascii_case(game));
    own.try_for_each(|file| file.check_swatches(map, check))
}

/// The styles of a set's map files.
impl Library {
    /// The set with this style in use; refuses a name that no file has, and one that names a
    /// circuit of a map file again.
    pub(crate) fn using(self, used: &str) -> Result<Self, String> {
        check_used(&self.maps, used)?;
        let style = used.to_ascii_lowercase();
        let set = Self { style, ..self };
        let added = set.added().map(|(file, _)| file);
        check_overlaps(&set.maps.iter().chain(added).collect::<Vec<_>>())?;
        Ok(set)
    }

    /// The style in use as each file that has it says.
    fn in_use<'a>(&'a self) -> impl Iterator<Item = (&'a MapExtension, &'a Style)> {
        let of = |file: &'a MapExtension| {
            let mut styles = file.looks.iter();
            styles.find(|s| s.name == self.style).map(|s| (file, s))
        };
        self.maps.iter().filter_map(of)
    }

    fn in_use_on<'a>(&'a self, game: &'a str, map: &'a str) -> impl Iterator<Item = &'a Style> {
        let own = self
            .in_use()
            .filter(move |(file, _)| file.is_for(game, map));
        own.map(|(_, style)| style)
    }

    /// What the style in use adds to maps: map files, each with its text.
    pub(crate) fn added(&self) -> impl Iterator<Item = (&MapExtension, &str)> {
        let added = self.in_use();
        added.filter_map(|(_, style)| Some((style.added.as_ref()?, style.text.as_str())))
    }

    /// The materials shown in place of others on a map.
    pub(crate) fn materials(&self, game: &str, map: &str) -> Materials {
        let files = self.maps.iter().filter(|file| file.is_for(game, map));
        let mut shown: BTreeMap<_, _> = files.flat_map(|file| &file.materials).collect();
        for style in self.in_use_on(game, map) {
            shown.extend(&style.values.materials);
        }
        let shown = shown.into_iter();
        let shown = shown.map(|(from, to)| (from.clone(), to.0.clone()));
        Materials {
            map: map.to_ascii_lowercase(),
            shown: shown.collect(),
        }
    }

    /// The sky, sun and fog of a map: what its files say, with the style over it.
    pub(crate) fn outdoors(&self, game: &str, map: &str) -> Outdoors {
        let mut keys = outdoors::Keys::new();
        for file in self.maps.iter().filter(|file| file.is_for(game, map)) {
            outdoors::lay(&mut keys, &file.outdoors());
        }
        for style in self.in_use_on(game, map) {
            outdoors::lay(&mut keys, &style.outdoors);
        }
        // Each part was read before.
        Outdoors::read(&keys).unwrap_or_default()
    }

    /// Sets the strength the style has reflections at on a map; counts the names. `installed` has
    /// the map's own.
    pub(crate) fn reflect(
        &self,
        (game, map): (&str, &str),
        world: &mut World,
        installed: &BTreeMap<String, f32>,
    ) -> usize {
        let mut values = 0;
        for (name, value) in self
            .in_use_on(game, map)
            .flat_map(|s| &s.values.reflections)
        {
            match value.or_else(|| installed.get(name).copied()) {
                Some(value) => world.reflections.insert(name.clone(), value),
                None => world.reflections.remove(name),
            };
            values += 1;
        }
        values
    }

    /// For `map_ext status`: the style in use, if the files have any, and which of them do for a
    /// map or for all.
    pub(crate) fn style_status(&self, on: Option<&(String, String)>) -> Option<String> {
        if self.maps.iter().all(|file| file.looks.is_empty()) {
            return None;
        }
        if self.style == DEFAULT {
            return Some(format!("map_ext: style {DEFAULT}"));
        }
        let own = |file: &MapExtension| on.is_none_or(|(game, map)| file.is_for(game, map));
        let files = self.in_use().filter(|(file, _)| own(file));
        let files: Vec<String> = files.map(|(file, _)| file.stem()).collect();
        let files = match files.is_empty() {
            true => "not of this map".to_owned(),
            false => files.join(", "),
        };
        Some(format!("map_ext: style {} ({files})", self.style))
    }
}

/// The materials shown in place of others, by path. An installed map has a variant of a material
/// for each place that reflects, which goes with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Materials {
    map: String,
    /// `None`: that one stays, whatever is shown in place of what it is a variant of.
    shown: BTreeMap<String, Option<String>>,
}

impl Materials {
    pub(crate) fn is_empty(&self) -> bool {
        self.shown.values().all(Option::is_none)
    }

    /// Whether some material is shown as `name`.
    #[cfg(feature = "bevy")]
    pub(crate) fn shows(&self, name: &str) -> bool {
        let mut shown = self.shown.values().flatten();
        shown.any(|to| look::base(to) == look::base(name))
    }

    /// What is shown in place of a material, which keeps the look it had where the new one has
    /// none of its own.
    fn of(&self, name: &str) -> Option<String> {
        let base = look::base(name).to_ascii_lowercase();
        let to = self.shown.get(&base);
        let to = to.or_else(|| self.shown.get(plain(&base, &self.map)))?;
        let to = to.as_ref()?;
        Some(match look::of(to) {
            Some(_) => to.clone(),
            None => look::carry(name, to),
        })
    }

    /// Shows them on faces; counts those that changed.
    pub(crate) fn paint<'a>(&self, faces: impl IntoIterator<Item = &'a mut Surface>) -> usize {
        if self.is_empty() {
            return 0;
        }
        let mut painted = 0;
        for face in faces {
            if let Some(to) = self.of(&face.material) {
                face.material = to;
                painted += 1;
            }
        }
        painted
    }

    /// Shows them on a whole map, on the decals it is still to get too, and has its brushes sound
    /// like them.
    pub(crate) fn dress(&self, world: &mut World) -> usize {
        if self.is_empty() {
            return 0;
        }
        for side in world.brush_side_materials.iter_mut().flatten() {
            if let Some(to) = self.of(side) {
                *side = to;
            }
        }
        let decals = world
            .entities
            .iter_mut()
            .filter(|e| e.class() == "infodecal");
        let shown = decals.flat_map(|e| &mut e.properties);
        for (_, name) in shown.filter(|(key, _)| key == "texture") {
            if let Some(to) = self.of(&name.replace('\\', "/")) {
                *name = to;
            }
        }
        let models = world.brush_models.iter_mut().flat_map(|m| &mut m.surfaces);
        let faces = world.surfaces.iter_mut().chain(&mut world.overlays);
        self.paint(faces.chain(models))
    }
}

/// The material that a map's compiled variant was made from: `maps/<map>/<path>_<x>_<y>_<z>` for
/// the sample at a place, `maps/<map>/<path>_wvt_patch` for ground of two materials on a flat
/// face, or both.
pub(crate) fn plain<'a>(name: &'a str, map: &str) -> &'a str {
    let own = name.strip_prefix("maps/");
    let own = own.and_then(|n| n.strip_prefix(map)?.strip_prefix('/'));
    let Some(own) = own else {
        return name;
    };
    let mut rest = own;
    for _ in 0..3 {
        rest = match rest.rsplit_once('_') {
            Some((head, number)) if number.parse::<i32>().is_ok() => head,
            _ => {
                rest = own;
                break;
            }
        };
    }
    rest.strip_suffix("_wvt_patch").unwrap_or(rest)
}
