//! The `brush_*` commands in the game: commands resolved from the player's eye
//! on the world on screen, and edits checked against the installed materials.

use super::Live;
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::{Gameplay, WorldChange};
use hl2_bevy::simulation::Simulation;
use hl2_map_edit::command::{Outcome, View};
use hl2_map_edit::edit::{Bounds, Edit};
use modkit_core::{World, look};
use source_assets::vpk::Vfs;
use std::collections::BTreeSet;

/// Why a brush of the style in use stays as it is.
const OF_STYLE: &str = "brush: this brush is of the style in use; change it in the map file";

/// Most materials `brush_materials` lists.
const MATERIALS_LIMIT: usize = 40;

/// What a brush command came to.
pub(super) enum Done {
    /// Lines to print; nothing to reload.
    Report(Vec<String>),
    /// The set changed: print this line and make the running map match.
    Edited(String),
}

impl Live {
    /// Runs a brush command on the map on screen.
    pub(super) fn brush(
        &mut self,
        context: &mut Context<'_>,
        words: &[String],
    ) -> Result<Done, String> {
        let game = editable(context.simulation, context.gameplay.as_deref())
            .map_err(|why| format!("brush: {why}"))?;
        let command = hl2_map_edit::command::parse(words)?;
        let view = View {
            origin: context.simulation.eye(),
            direction: context.simulation.forward(),
            grid: self.grid,
        };
        let map = game.world.name.clone();
        let looks = words.iter().any(|w| matches!(w.as_str(), "look" | "@look"));
        if let Some(sky) = looks.then(|| skyward(&game.world, view)).flatten() {
            return self.brush_sky(&map, &command, (&sky, view));
        }
        let outcome = hl2_map_edit::command::resolve(&command, &game.world, view)
            .map_err(|e| format!("brush: {e}"))?;
        match outcome {
            Outcome::Spawn(spec) => {
                self.check_entity_material(Some(&spec.material))?;
                self.spawn_placed(context, (&map, &spec)).map(Done::Report)
            }
            Outcome::Lift(brush) if self.is_of_style(&game.world, brush) => Err(OF_STYLE.into()),
            Outcome::Lift(brush) => self.lift(context, (&map, brush)).map(Done::Edited),
            Outcome::List => Ok(Done::Report(self.list_placed())),
            Outcome::Kill(id) => self.kill_brush(context, (&map, id)).map(Done::Report),
            Outcome::Place(pose) => self.pose_brush(context, (&map, pose)).map(Done::Report),
            Outcome::Size(size) => self.size_placed(context, (&map, size)).map(Done::Report),
            Outcome::PaintEntity(painting) => {
                self.check_entity_material(painting.material.as_deref())?;
                self.paint_placed(context, (&map, &painting))
                    .map(Done::Report)
            }
            Outcome::Report(lines) => Ok(Done::Report(lines)),
            Outcome::Grid(units) => {
                self.grid = units;
                Ok(Done::Report(vec![format!("brush: grid {units}")]))
            }
            Outcome::Edit(edit) => {
                let named = edit.brush();
                if named.is_some_and(|brush| self.is_of_style(&game.world, brush)) {
                    return Err(OF_STYLE.into());
                }
                self.check_materials(&edit)?;
                // What a style shows in place of the material is known once the map is built.
                let live = match self.extensions.shown_materials().is_empty() {
                    true => live_edit(context, &edit, self.vfs.as_deref()),
                    false => None,
                };
                match live {
                    Some(change) => change.and_then(|lines| {
                        let stored = self.extensions.brush_edit_live(&map, &edit)?;
                        Ok(Done::Report([lines, vec![stored]].concat()))
                    }),
                    None => self.extensions.brush_edit(&map, &edit).map(Done::Edited),
                }
            }
        }
    }

    /// Runs a command aimed at the 3D skybox, on its copy as seen from the map.
    fn brush_sky(
        &mut self,
        map: &str,
        command: &hl2_map_edit::command::Command,
        (sky, view): (&World, View),
    ) -> Result<Done, String> {
        const HERE: &str = "brush: in the 3D skybox, coordinates as seen from the map";
        let outcome = hl2_map_edit::command::resolve(command, sky, view)
            .map_err(|e| format!("brush: in the 3D skybox: {e}"))?;
        match outcome {
            Outcome::Report(lines) => Ok(Done::Report([vec![HERE.to_owned()], lines].concat())),
            Outcome::Edit(edit) => {
                self.check_materials(&edit)?;
                self.extensions.brush_edit_sky(map, &edit).map(Done::Edited)
            }
            _ => Err("brush: nothing in the 3D skybox can be moved or spawned".into()),
        }
    }

    /// Whether the style in use added a brush of the map: the `edits` file, made before it, has
    /// none by these bounds.
    fn is_of_style(&self, world: &World, brush: Bounds) -> bool {
        let index = hl2_map_edit::edit::named(world, brush);
        index.is_ok_and(|index| self.extensions.is_of_style(index))
    }

    /// Refuses an edit naming a material the installation does not have.
    fn check_materials(&self, edit: &Edit) -> Result<(), String> {
        edit.materials()
            .into_iter()
            .try_for_each(|material| self.check_material(material))
    }

    fn check_material(&self, material: &str) -> Result<(), String> {
        match &self.vfs {
            Some(vfs) if !installed(vfs, material) => Err(format!(
                "brush: no material {material}; brush_materials <part of a name> lists them"
            )),
            Some(vfs) => check_look(vfs, material).map_err(|e| format!("brush: {e}")),
            None => Ok(()),
        }
    }

    /// Refuses a material a placed brush cannot show.
    pub(super) fn check_entity_material(&self, material: Option<&str>) -> Result<(), String> {
        let Some(material) = material else {
            return Ok(());
        };
        self.check_material(material)?;
        match &self.vfs {
            Some(vfs) if built_at_load(vfs, material) => Err(format!(
                "brush: {material} is water or a moving two-layer effect, which only the map's own brushes show"
            )),
            _ => Ok(()),
        }
    }

    /// Installed materials whose name contains `pattern`.
    pub(super) fn materials(&self, pattern: &str) -> Vec<String> {
        let Some(vfs) = &self.vfs else {
            return vec!["brush_materials: no map is mounted yet".into()];
        };
        let pattern = pattern.to_ascii_lowercase();
        let found: Vec<String> = vfs
            .list_files("materials/", ".vmt")
            .into_iter()
            .filter_map(|path| {
                let name = path.strip_prefix("materials/")?.strip_suffix(".vmt")?;
                name.contains(&pattern).then(|| name.to_owned())
            })
            .collect();
        let mut lines: Vec<String> = found.iter().take(MATERIALS_LIMIT).cloned().collect();
        match found.len() {
            0 => lines.push(format!("brush_materials: none contain {pattern}")),
            n if n > MATERIALS_LIMIT => lines.push(format!("... {} more", n - MATERIALS_LIMIT)),
            _ => {}
        }
        lines
    }
}

/// The copy of the 3D skybox, when the crosshair is on the sky and so on what is seen there.
fn skyward(world: &World, view: View) -> Option<World> {
    let ray = (view.origin, view.direction);
    let range = hl2_map_edit::command::LOOK_RANGE;
    let hit = hl2_map_edit::brush::hit(world, ray, range, hl2_map_edit::brush::VISIBLE);
    let on_sky = hit.is_none_or(|hit| {
        let sides = world.brush_side_materials.get(hit.brush);
        sides.is_some_and(|m| m.iter().any(|m| hl2_map_edit::sky::is_sky(m)))
    });
    on_sky
        .then(|| crate::miniature::copy(world))
        .flatten()
        .map(|c| c.world)
}

/// Refuses a material that a style cannot name.
pub(super) fn check_swatch(vfs: &Vfs, material: &str) -> Result<(), String> {
    if !installed(vfs, material) {
        return Err(format!(
            "no material {material}; brush_materials <part of a name> lists them"
        ));
    }
    if built_at_load(vfs, material) {
        return Err(format!(
            "{material} is water or a moving two-layer effect, which styles leave as they are"
        ));
    }
    check_look(vfs, material)
}

fn installed(vfs: &Vfs, material: &str) -> bool {
    let path = format!(
        "materials/{}.vmt",
        look::base(material).to_ascii_lowercase()
    );
    matches!(vfs.read_prefix(&path, 1), Ok(Some(_)))
}

/// Whether the host draws a material only through what it builds with the map: water surfaces
/// and `UnlitTwoTexture`. A map face painted with one shows after a load.
fn built_at_load(vfs: &Vfs, material: &str) -> bool {
    shader_of(vfs, material).is_some_and(|s| s.starts_with("water") || s == "unlittwotexture")
}

/// Refuses a look whose material cannot show it.
fn check_look(vfs: &Vfs, material: &str) -> Result<(), String> {
    let Some(own) = look::of(material) else {
        return Ok(());
    };
    if built_at_load(vfs, material) {
        return Err(format!(
            "{material}: water and moving two-layer effects take no look"
        ));
    }
    let refused = [("opacity", own.opacity), ("glow", own.glow)];
    let refused = refused.iter().find(|(_, value)| value.is_some());
    match refused {
        Some((key, _)) if shader_of(vfs, material).as_deref() == Some("refract") => Err(format!(
            "{material}: this glass bends what is behind it and takes no {key}, only tint and gloss"
        )),
        _ => Ok(()),
    }
}

/// What the looks of the map's files ask of materials that cannot show it.
pub(super) fn refused_looks(world: &World, vfs: &Vfs) -> Vec<String> {
    let models = world.brush_models.iter().flat_map(|m| &m.surfaces);
    let shown = world.surfaces.iter().chain(models).map(|s| &s.material);
    let looks: BTreeSet<&String> = shown.filter(|m| look::of(m).is_some()).collect();
    let refused = looks.into_iter().filter_map(|m| check_look(vfs, m).err());
    refused.map(|e| format!("map_ext: {e}")).collect()
}

/// The shader of a material, in lower case.
fn shader_of(vfs: &Vfs, material: &str) -> Option<String> {
    let shader = |path: &str| {
        let data = vfs.read(path).ok()??;
        let text = String::from_utf8_lossy(&data).into_owned();
        let definition = source_assets::keyvalues::parse(&text).ok()?;
        Some((definition.first()?.key.to_ascii_lowercase(), text))
    };
    let mut path = format!(
        "materials/{}.vmt",
        look::base(material).to_ascii_lowercase()
    );
    // A map's own variant of a material patches another, which may be one too.
    for _ in 0..8 {
        let (name, text) = shader(&path)?;
        if name != "patch" {
            return Some(name);
        }
        let include = source_assets::keyvalues::value(&text, "include");
        let include = include.ok().flatten()?;
        path = include.to_ascii_lowercase().replace('\\', "/");
    }
    None
}

/// The gameplay map brush commands read and edit, or why there is none now.
fn editable<'a>(
    sim: &Simulation,
    game: Option<&'a Gameplay>,
) -> Result<&'a Gameplay, &'static str> {
    match game {
        _ if sim.background_level => Err("the menu background map is not editable"),
        None => Err("no gameplay map"),
        Some(game) => Ok(game),
    }
}

/// Applies an edit the live map takes at once (`hl2_map_edit::edit::apply_live`), the same way
/// a load will from the stored file; `None` for edits the map is built again for.
fn live_edit(
    context: &mut Context<'_>,
    edit: &Edit,
    vfs: Option<&Vfs>,
) -> Option<Result<Vec<String>, String>> {
    let reloads = |m: &&str| vfs.is_some_and(|vfs| built_at_load(vfs, m));
    let game = context.gameplay.as_deref_mut()?;
    let live = hl2_map_edit::edit::takes_live(&game.world, edit);
    if !live || edit.materials().iter().any(reloads) {
        return None;
    }
    let physics = &mut context.simulation.physics;
    let applied = game.edit_world(physics, |world| {
        // As the load does for every side material: what friction follows from.
        for material in edit.materials().into_iter().map(str::to_ascii_lowercase) {
            let prop = vfs.and_then(|v| v.material_value(&material, "$surfaceprop").ok()?);
            if let Some(prop) = prop {
                let prop = prop.trim().to_lowercase();
                world.material_surfaceprops.insert(material, prop);
            }
        }
        let change = hl2_map_edit::edit::apply_live(world, edit);
        let change = change.unwrap_or_else(|| Err("not a live edit".into()))?;
        Ok::<_, String>(WorldChange {
            painted_brushes: change.painted,
            surfaces: change.surfaces,
            ..Default::default()
        })
    });
    let report = |change: WorldChange| {
        let surfaces = change.surfaces.len();
        let painted = change.painted_brushes.iter();
        painted
            .map(|brush| format!("brush: painted brush {brush} live ({surfaces} surfaces changed)"))
            .collect()
    };
    Some(applied.map(report).map_err(|e| format!("brush: {e}")))
}
