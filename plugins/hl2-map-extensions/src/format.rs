//! Data formats: reusable building-block descriptors (`entities/`) and per-map extension
//! files (`maps/<map>_ext.jsonc`). Descriptors name installed materials and sizes only, never assets.

use crate::geometry::{self, Aabb, Facing, Rect};
pub use crate::window::{Pane, WindowKit};
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::Texture;
use modkit_core::Surface;
use serde::Deserialize;
use std::collections::BTreeMap;

/// A reusable building block, composed into rooms by id.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Descriptor {
    /// A flat slab: wall, floor or ceiling.
    Panel(Panel),
    /// A room made of panels.
    Room(RoomKit),
    /// A rectangular opening placed by size: a doorway, an arch.
    Opening(Opening),
    /// An entity placed with an opening, such as a door: class, keys and where it sits.
    Entity(EntityKit),
    /// A window: its shape, frame, panes, glass and motion.
    Window(WindowKit),
    /// The glass of a pane, which breaks; alone it fills an opening.
    Glass(GlassKit),
    /// A moving leaf filling an opening: a sliding or hinged door.
    Leaf(LeafKit),
    /// A fitting placed on a room surface: entities (a lamp model) and the light it gives.
    Fixture(Fixture),
    /// Stairs between storeys, with the stairwell they cut.
    Stairs(StairsKit),
    /// A ladder between storeys, with the hatch it cuts.
    Ladder(LadderKit),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub id: String,
    /// Installed material path without `materials/` and `.vmt`, or a look of it.
    #[serde(with = "hl2_map_edit::material")]
    pub material: String,
    /// Collision slab thickness behind the visible face, in units (0: visible face only).
    pub thickness: f32,
    /// World units per texture repeat.
    pub repeat: f32,
    /// How far the texture is shifted along the face, in units: to the face's lower coordinate
    /// and up.
    #[serde(default)]
    pub offset: [f32; 2],
}

impl Panel {
    pub fn texture(&self) -> Texture {
        Texture {
            repeat: self.repeat,
            offset: self.offset.into(),
            angle: 0.,
        }
    }

    /// A face of this panel in the plane `facing.axis = at`.
    pub fn quad(&self, facing: Facing, at: f32, rect: Rect) -> Surface {
        let mut face = geometry::quad(&self.material, facing, at, rect, self.repeat);
        if self.offset != [0.; 2] {
            for v in &mut face.vertices {
                v.uv = self.texture().uv(v.position, facing);
            }
        }
        face
    }

    /// A convex face of this panel. Square to the axes it shows the panel as the side of a box
    /// does, any other along `grain`.
    pub fn face(&self, corners: &[Vec3], normal: Vec3, grain: Vec3) -> Option<Surface> {
        let mut face = crate::arch::face(corners, normal, grain, self)?;
        let normal = normal.normalize();
        let axis = normal.abs().max_position();
        if normal[axis].abs() > 0.999_999 {
            let sign = normal[axis].signum();
            for v in &mut face.vertices {
                v.uv = self.texture().uv(v.position, Facing { axis, sign });
            }
        }
        Some(face)
    }

    /// The side of a box as a face of this panel.
    pub fn box_face(&self, facing: Facing, at: f32, b: Aabb) -> Surface {
        let (x, y) = facing.tangents();
        let rect = Rect {
            min: Vec2::new(b.min[x], b.min[y]),
            max: Vec2::new(b.max[x], b.max[y]),
        };
        self.quad(facing, at, rect)
    }
}

/// A placed opening's size, in units.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    pub handle: Option<crate::handles::Handle>,
    pub id: String,
    pub width: f32,
    pub height: f32,
    /// Entity descriptors placed in the opening (a door; a window frame).
    #[serde(default)]
    pub entities: Vec<String>,
    /// Glass descriptor filling the opening as a breakable pane.
    #[serde(default)]
    pub glass: Option<String>,
    /// Leaf descriptor filling the opening as a moving brush.
    #[serde(default)]
    pub leaf: Option<String>,
}

/// A moving leaf: a brush model `thickness` deep, the size of its opening, spawned as
/// `classname` with `keyvalues` and those of its `motion`. Its faces show `picture`, or the `edge`
/// panel as its edges do, around its `windows`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeafKit {
    pub handle: Option<crate::handles::Handle>,
    pub id: String,
    /// Split a solid door and its picture down the middle, with hinges at both jambs.
    #[serde(default)]
    pub paired: bool,
    /// `func_door` for a slide, `func_door_rotating` for a turn.
    pub classname: String,
    pub thickness: f32,
    pub edge: String,
    #[serde(default)]
    pub picture: Option<Picture>,
    /// The panes in it, unless a map file lists others.
    #[serde(default)]
    pub windows: Vec<Pane>,
    /// The fixed frame a window that turns sits in; it fills what that leaves of the opening.
    #[serde(skip)]
    pub casing: Option<Casing>,
    pub motion: Motion,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
}

/// Part of a texture, stretched over a face: `face_px` is `[x0, y0, x1, y1]` (y down) in a
/// texture of `texture_px`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    #[serde(with = "hl2_map_edit::material")]
    pub material: String,
    pub texture_px: [f32; 2],
    pub face_px: [f32; 4],
    /// The side its handle is painted on: a leaf that turns shows it mirrored where its hinges
    /// are there.
    #[serde(default)]
    pub painted_handle: Option<Hand>,
}

impl Picture {
    /// The top left and bottom right corner of the part, in texture coordinates.
    pub fn shown(&self) -> [Vec2; 2] {
        let [x0, y0, x1, y1] = self.face_px;
        let size = Vec2::from(self.texture_px);
        [Vec2::new(x0, y0) / size, Vec2::new(x1, y1) / size]
    }
    /// Refuses a texture without a size, and a part of it without one.
    pub fn check(&self) -> Result<(), String> {
        if !self.texture_px.iter().all(|px| px.is_finite() && *px > 0.) {
            return Err(format!("picture: texture_px {:?}", self.texture_px));
        }
        let [from, to] = self.shown();
        let size = to - from;
        match size.is_finite() && size.x != 0. && size.y != 0. {
            true => Ok(()),
            false => Err(format!("picture: face_px {:?} is empty", self.face_px)),
        }
    }
}

/// A fixed frame lining an opening, `width` wide and `depth` deep, with a `stop` standing that
/// far in front of the leaf's edges on the side it does not open to.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Casing {
    pub panel: String,
    pub width: f32,
    pub depth: f32,
    pub stop: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Into the wall, its own size away.
    Slide(Slide),
    /// About one of its edges, the opposite one coming into the room.
    Turn(Turn),
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub hinge: Hinge,
    pub degrees: f32,
    #[serde(default)]
    pub opens: Opens,
}

/// The edge a leaf turns about, as seen from where the opening is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hinge {
    Left,
    Right,
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    #[default]
    Left,
    Right,
}

/// Which way a turning leaf opens: into the room that lists its opening, out of it, or away
/// from whoever opens it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    #[default]
    In,
    Out,
    Both,
}

/// Which way a leaf slides, left and right as seen from inside the room that lists its opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slide {
    Up,
    Down,
    Left,
    Right,
}

/// A breakable pane: a thin brush model of `material` spanning its opening, spawned as
/// `classname` (`func_breakable`) with `keyvalues` (Source `material` 0 is glass).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassKit {
    pub id: String,
    pub classname: String,
    #[serde(with = "hl2_map_edit::material")]
    pub material: String,
    pub thickness: f32,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
    /// A tiled mapping in place of the material once across each pane, in the wall's own
    /// coordinates, so that panes share one picture.
    #[serde(default)]
    pub texture: Option<hl2_map_edit::edit::TextureSpec>,
}

pub(crate) const MODEL_DOOR: &str = "prop_door_rotating";

/// An entity template. `offset` places its origin in the opening's frame: along the opening
/// from its first edge, up from the sill, and along the outward normal from the middle of the
/// cut depth. The template's local +y runs along the opening, as a door leaf from its hinge.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityKit {
    pub id: String,
    pub classname: String,
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
    #[serde(default)]
    pub offset: [f32; 3],
    /// Degrees added to the yaw that turns the template's local +y along the opening.
    #[serde(default)]
    pub yaw: f32,
    /// Optional local bounds of a model door in its closed pose, used only to block baked light.
    #[serde(default)]
    pub closed_bounds: Option<[[f32; 3]; 2]>,
    /// The glass and cutouts of that panel, which let light through: each two corners, along
    /// the panel's width and up.
    #[serde(default)]
    pub closed_windows: Vec<[[f32; 2]; 2]>,
    /// What its model's materials show changed.
    #[serde(default)]
    pub look: crate::looks::ModelLook,
}

impl EntityKit {
    pub(crate) fn has_model(&self) -> bool {
        crate::looks::has_model(self.keyvalues.iter())
    }

    pub(crate) fn check_look(&self) -> Result<(), String> {
        match self.look.is_none() || self.has_model() {
            true => Ok(()),
            false => Err("look needs a model".into()),
        }
    }

    pub(crate) fn check_closed_bounds(&self) -> Result<(), String> {
        let Some(bounds) = self.closed_bounds else {
            return match self.closed_windows.is_empty() {
                true => Ok(()),
                false => Err("closed_windows needs closed_bounds".into()),
            };
        };
        let holed = |[min, max]: &[[f32; 2]; 2]| (0..2).all(|i| min[i] < max[i]);
        if !self.closed_windows.iter().all(holed) {
            return Err("closed_windows need min below max on each axis".into());
        }
        if self.classname != MODEL_DOOR
            || self
                .keyvalues
                .get("model")
                .is_none_or(|m| m.trim().is_empty())
        {
            return Err(format!("closed_bounds needs a {MODEL_DOOR} with a model"));
        }
        let bounds = Aabb::from_bounds(bounds);
        if !bounds.min.is_finite() || !bounds.max.is_finite() || bounds.is_empty() {
            return Err(
                "closed_bounds needs finite corners with min below max on each axis".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomKit {
    pub id: String,
    pub floor: String,
    pub ceiling: String,
    pub walls: String,
    /// Panel for the sides of openings cut through existing walls.
    pub reveal: String,
    /// Thickness of the slabs between storeys.
    #[serde(default = "default_slab")]
    pub slab: f32,
}

fn default_slab() -> f32 {
    8.
}

/// A reusable fitting. Its offsets are to the right, up and out of the room surface it is placed
/// on, as seen from in front of it (up is +y on a floor or ceiling); the local +x of its entities
/// faces into the room from a wall.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub id: String,
    #[serde(default)]
    pub entities: Vec<String>,
    /// Boxes it is made of as brushes, in the same frame: a thermometer, a screen, benches.
    #[serde(default)]
    pub parts: Vec<FixturePart>,
    /// Where characters sit on it (`seats`).
    #[serde(default)]
    pub seats: Vec<crate::seats::Seat>,
    #[serde(default)]
    pub light: Option<LampLight>,
    /// The circuit of the map file that switches its light, unless the placed one names another.
    #[serde(default)]
    pub circuit: Option<String>,
    /// What the first `prop_dynamic` of its entities shows instead while its circuit is off, and
    /// when it is broken.
    #[serde(default)]
    pub off: Option<String>,
    /// What the first `prop_dynamic` of its entities looks like while its circuit is off, and
    /// when it is broken, over its `look`.
    #[serde(default)]
    pub off_look: crate::looks::ModelLook,
    /// The damage that breaks this lamp; without it, or with 0, none does.
    #[serde(default)]
    pub health: Option<u32>,
    /// What else its light has: a shaft, a glow, a flicker.
    #[serde(default)]
    pub effects: crate::effects::Effects,
    /// Makes it a switch, and the circuits of the map file that it is for.
    #[serde(default)]
    pub switch: Option<crate::switches::Switch>,
    #[serde(default)]
    pub controls: Option<Vec<String>>,
    /// Over that of each of its models.
    #[serde(default)]
    pub look: crate::looks::ModelLook,
}

impl Fixture {
    /// The place among its entities of the lamp's own model.
    pub(crate) fn lamp(&self, catalog: &crate::Catalog) -> Option<usize> {
        let mut kits = self.entities.iter().map(|id| catalog.entity(id));
        kits.position(|kit| {
            kit.is_some_and(|kit| {
                matches!(
                    kit.classname.as_str(),
                    "prop_dynamic" | "prop_dynamic_override"
                )
            })
        })
    }

    /// Refuses a look on a fixture without a model.
    pub(crate) fn check_look(
        &self,
        look: crate::looks::ModelLook,
        catalog: &crate::Catalog,
    ) -> Result<(), String> {
        let mut kits = self.entities.iter().filter_map(|id| catalog.entity(id));
        match look.is_none() || kits.any(EntityKit::has_model) {
            true => Ok(()),
            false => Err(format!("look: fixture {} has no model", self.id)),
        }
    }

    /// Refuses a `circuit`, an `off` model and a `health` that it has nothing for.
    pub(crate) fn check_lamp(
        &self,
        (circuit, off, health): (Option<&String>, Option<&String>, Option<u32>),
        dimmed: bool,
        catalog: &crate::Catalog,
    ) -> Result<(), String> {
        let health = health.filter(|health| *health > 0);
        // Without a light, a circuit still darkens what glows.
        let glows = self.parts.iter().any(FixturePart::glows);
        let dark = self.light.is_none() && !glows && !dimmed;
        if let Some(circuit) = circuit.filter(|_| dark) {
            return Err(format!(
                "circuit {circuit}: fixture {} has no light",
                self.id
            ));
        }
        if let Some(health) = health.filter(|_| self.light.is_none()) {
            return Err(format!("health {health}: fixture {} has no light", self.id));
        }
        let health = health.map(|health| format!("health {health}"));
        let off = off.map(|off| format!("off {off}"));
        let off = off.or(dimmed.then(|| "off_look".to_owned()));
        match off.or(health) {
            Some(key) if self.lamp(catalog).is_none() => Err(format!(
                "{key}: fixture {} has no prop_dynamic among its entities",
                self.id
            )),
            _ => Ok(()),
        }
    }
}

/// A box of a fixture, in its frame, with the look a map brush edit gives.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixturePart {
    pub min: [f32; 3],
    pub max: [f32; 3],
    #[serde(with = "hl2_map_edit::material")]
    pub material: String,
    /// Sides of the box in its own axes, `-x` to `+z` (z out of the surface), each with another
    /// material.
    #[serde(default, with = "hl2_map_edit::material::sides")]
    pub sides: BTreeMap<String, String>,
    /// What its front (`+z`) shows, upright and stretched over it wherever the fixture hangs.
    #[serde(default)]
    pub picture: Option<Picture>,
    #[serde(default)]
    pub texture: hl2_map_edit::edit::TextureSpec,
}

impl FixturePart {
    pub(crate) fn glows(&self) -> bool {
        let picture = self.picture.as_ref().map(|p| &p.material);
        let mut shown = std::iter::once(&self.material)
            .chain(self.sides.values())
            .chain(picture);
        shown
            .any(|m| modkit_core::look::of(m).is_some_and(|l| l.glow.is_some_and(|glow| glow > 0.)))
    }
}

impl FixturePart {
    /// The side a picture is on.
    const FRONT: &str = "+z";

    /// Refuses a box a brush edit could not make, and a picture that cannot be shown on it.
    pub fn check(&self) -> Result<(), String> {
        hl2_map_edit::edit::check(&hl2_map_edit::edit::Edit::Add {
            min: self.min,
            max: self.max,
            material: self.material.clone(),
            sides: self.sides.clone(),
            texture: self.texture,
        })?;
        let Some(picture) = &self.picture else {
            return Ok(());
        };
        if picture.painted_handle.is_some() {
            return Err("picture: only that of a door or window has a handle".to_owned());
        }
        if self.sides.contains_key(Self::FRONT) {
            return Err(format!(
                "its picture and sides {} cover the same side",
                Self::FRONT
            ));
        }
        picture.check()
    }
}

/// A lamp's light, in Source `light` terms: colour 0..255, brightness, and the distances at
/// which it falls to half and to nothing. It is baked into the room's lightmap and also lights
/// models through a `light_dynamic`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LampLight {
    pub color: [f32; 3],
    pub brightness: f32,
    pub fifty_percent: f32,
    pub zero_percent: f32,
    /// Where the light sits, in the fixture's frame.
    #[serde(default)]
    pub offset: [f32; 3],
}

impl Descriptor {
    pub fn id(&self) -> &str {
        match self {
            Self::Panel(p) => &p.id,
            Self::Room(r) => &r.id,
            Self::Opening(o) => &o.id,
            Self::Entity(e) => &e.id,
            Self::Window(w) => &w.id,
            Self::Glass(g) => &g.id,
            Self::Leaf(l) => &l.id,
            Self::Fixture(f) => &f.id,
            Self::Stairs(s) => &s.id,
            Self::Ladder(l) => &l.id,
        }
    }
}

/// Axis-aligned box as `[min, max]`, in map units.
/// Edits for one map. A map may have several files, identified by `(game, map, name)`; the
/// `edits` file (named [`EDITS`]) is the one the `brush` commands write, applied after the others.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapExtension {
    /// Definitions private to this file, expanded when the library loads.
    #[serde(default)]
    pub descriptors: Vec<serde_json::Value>,
    #[serde(skip)]
    pub(crate) local: Option<Box<crate::Catalog>>,
    pub game: String,
    pub map: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub buildings: Vec<crate::layout::Building>,
    /// Brush edits, applied in order after this file's buildings.
    #[serde(default)]
    pub brushes: crate::placing::Brushes,
    /// Models standing by themselves.
    #[serde(default)]
    pub models: Vec<crate::placing::Model>,
    /// The map's own entities removed or changed, by Hammer ID.
    #[serde(default)]
    pub entities: Vec<crate::entities::EntityEdit>,
    /// Static props of the map taken out (`map_ext props` lists those nearby).
    #[serde(default)]
    pub remove_static_props: Vec<StaticProp>,
    /// Static props of the map shown with another look.
    #[serde(default)]
    pub look_static_props: Vec<LookedProp>,
    /// Existing brush doors to replace, by Hammer ID. Entity indices stay fixed.
    #[serde(default)]
    pub remove_brush_doors: Vec<u32>,
    /// Brush entities placed from the console, spawned once the map is in. Only the `edits`
    /// file has them.
    #[serde(default)]
    pub placed: Vec<hl2_map_edit::entity::Placed>,
    /// Named reflection strengths this file sets on the world, each applied as an edit.
    #[serde(default)]
    pub reflections: BTreeMap<String, f32>,
    /// Lamps that are switched together, by name.
    #[serde(default)]
    pub circuits: BTreeMap<String, Circuit>,
    /// Materials shown in place of others all over the map.
    #[serde(default)]
    pub(crate) materials: BTreeMap<String, crate::styles::Shown>,
    /// What is seen outside (`outdoors`).
    #[serde(default)]
    pub(crate) skybox: serde_json::Value,
    #[serde(default)]
    pub(crate) sun: serde_json::Value,
    #[serde(default)]
    pub(crate) fog: serde_json::Value,
    /// Other looks of the map, by name.
    #[serde(default)]
    pub(crate) styles: Vec<serde_json::Map<String, serde_json::Value>>,
    /// Those read.
    #[serde(skip)]
    pub(crate) looks: Vec<crate::styles::Style>,
}

/// A circuit: whether its lamps are lit when the map starts.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Circuit {
    #[serde(default = "lit")]
    pub on: bool,
}

fn lit() -> bool {
    true
}

/// One of the map's static props, by its model and where it stands.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticProp {
    #[serde(default, rename = "in")]
    pub(crate) space: crate::miniature::Space,
    pub model: String,
    pub origin: [f32; 3],
}

/// A static prop of the map with another look.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookedProp {
    #[serde(default, rename = "in")]
    pub(crate) space: crate::miniature::Space,
    pub model: String,
    pub origin: [f32; 3],
    pub look: crate::looks::ModelLook,
}

/// The name of the map file the `brush` commands write.
pub const EDITS: &str = "edits";

impl MapExtension {
    /// What it says of the outdoors at its top level.
    pub(crate) fn outdoors(&self) -> crate::outdoors::Keys {
        let values = [&self.skybox, &self.sun, &self.fog];
        let own = std::iter::zip(crate::outdoors::KEYS, values);
        let own = own.filter(|(_, value)| !value.is_null());
        own.map(|(key, value)| (key.to_owned(), value.clone()))
            .collect()
    }
    /// The (empty) `edits` file of a map.
    pub fn edits_for(game: &str, map: &str) -> Self {
        Self {
            game: game.to_owned(),
            map: map.to_owned(),
            name: EDITS.to_owned(),
            descriptors: Vec::new(),
            local: None,
            buildings: Vec::new(),
            brushes: Default::default(),
            models: Vec::new(),
            entities: Vec::new(),
            remove_static_props: Vec::new(),
            look_static_props: Vec::new(),
            remove_brush_doors: Vec::new(),
            placed: Vec::new(),
            reflections: BTreeMap::new(),
            circuits: BTreeMap::new(),
            materials: BTreeMap::new(),
            skybox: Default::default(),
            sun: Default::default(),
            fog: Default::default(),
            styles: Vec::new(),
            looks: Vec::new(),
        }
    }
    /// Refuses malformed brush edits, placed brushes outside the `edits` file, ones that cannot
    /// be built, ids that do not name one record and malformed reflections.
    pub fn check_edits(&self) -> Result<(), String> {
        for (i, edit) in self.brushes.iter().chain(&self.brushes.sky).enumerate() {
            hl2_map_edit::edit::check(edit)
                .map_err(|e| format!("{} brush edit {}: {e}", self.stem(), i + 1))?;
        }
        let error = |e: String| Err(format!("{} placed brush {e}", self.stem()));
        if !self.placed.is_empty() && !self.name.eq_ignore_ascii_case(EDITS) {
            return error(format!("only the {EDITS} file has them"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for placed in &self.placed {
            if placed.id == 0 || !ids.insert(placed.id) {
                return error(format!("{}: ids are from 1, each used once", placed.id));
            }
            if let Err(e) = placed.check() {
                return error(format!("{}: {e}", placed.id));
            }
        }
        let mut strengths = self.reflections.iter();
        let checked = strengths.try_for_each(|(name, value)| check_reflection(name, *value));
        checked.map_err(|e| format!("{}: {e}", self.stem()))
    }
    pub fn is_for(&self, game: &str, map: &str) -> bool {
        self.game.eq_ignore_ascii_case(game) && self.map.eq_ignore_ascii_case(map)
    }
    /// The same file: same game, map and name.
    pub fn same_file(&self, other: &Self) -> bool {
        self.is_for(&other.game, &other.map) && self.name.eq_ignore_ascii_case(&other.name)
    }
    /// The file's name without its extension: `<map>_ext`, or `<map>_<name>`.
    pub fn stem(&self) -> String {
        let name = match self.name.is_empty() {
            true => "ext",
            false => &self.name,
        };
        format!("{}_{name}", self.map).to_ascii_lowercase()
    }
}

/// Refuses a reflection key that is not a plain lowercase material name, and a value that is
/// negative or not finite.
pub(crate) fn check_reflection(name: &str, value: f32) -> Result<(), String> {
    if name.trim().is_empty() || name.trim() != name {
        return Err(format!("reflection {name:?} is blank or padded"));
    }
    if name != name.to_ascii_lowercase() {
        return Err(format!("reflection {name} is not lowercase"));
    }
    if value < 0. || !value.is_finite() {
        return Err(format!(
            "reflection {name} is {value}, not zero or positive"
        ));
    }
    Ok(())
}

/// A flight of solid steps from one storey to the next. The step count follows from the
/// height to climb (no riser above `max_rise`, which stays under the player's 18-unit step).
/// Its cutout opens the slab above every step where a player stepping up onto it (`headroom`
/// above the tread: 72 tall, lifted 18 by the step-up, and a margin) would hit it, back by
/// the player's width, through to the top step.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StairsKit {
    pub id: String,
    pub max_rise: f32,
    pub tread: f32,
    pub width: f32,
    #[serde(default = "default_headroom")]
    pub headroom: f32,
    /// Panels for treads, risers and sides.
    pub treads: String,
    pub risers: String,
    pub sides: String,
    /// Of the planks that carry hollow steps; that of the sides if unset.
    pub beams: Option<String>,
}

fn default_headroom() -> f32 {
    96.
}

/// A ladder against a wall up to the next storey: model segments stacked to its height, a
/// `func_useableladder` line `standoff` out from the wall, dismount points, and the hatch it
/// cuts in the slab it climbs through. Offsets are `[forward, left, up]` from its foot at the
/// wall, forward pointing away from the wall; top dismounts are measured from the top floor.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LadderKit {
    pub id: String,
    #[serde(default)]
    pub entities: Vec<String>,
    /// Height of one model segment.
    pub segment: f32,
    pub standoff: f32,
    /// Hatch size: across the wall, and out from it.
    pub hatch: [f32; 2],
    #[serde(default)]
    pub bottom_dismounts: Vec<[f32; 3]>,
    #[serde(default)]
    pub top_dismounts: Vec<[f32; 3]>,
}
