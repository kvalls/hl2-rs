//! What a message saves. The frame copies a [`Snapshot`]; [`Snapshot::survey`] does the slow part
//! elsewhere.
use crate::geometry::{Aim, Camera, Item, Survey, dump, line, list, tenth, tenths};
use glam::{Quat, Vec3};
use modkit_core::World;
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

/// An entity as it was at that moment.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub origin: Option<Vec3>,
    /// Where it shows; `None` while it is hidden, gone or worn.
    pub pose: Option<(Vec3, Quat)>,
    pub visible: bool,
    pub killed: bool,
    pub animation: String,
    /// Health, or what the entity counts.
    pub value: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    pub feet: Vec3,
    pub eye: Vec3,
    /// Degrees as `setang` takes them.
    pub pitch: f32,
    pub yaw: f32,
}

/// Everything of one frame that a message saves, apart from the pictures.
#[derive(Default)]
pub struct Snapshot {
    pub text: String,
    /// Seconds since 1970.
    pub unix: f64,
    pub game: Option<String>,
    pub map: Option<String>,
    /// The map runs behind the main menu.
    pub background: bool,
    pub paused: bool,
    /// The map's clock, seconds.
    pub map_time: f64,
    pub player: Player,
    /// The camera that drew the picture.
    pub camera: Option<Camera>,
    /// Shared with the game: a map edit has to copy it for as long as this is held.
    pub world: Option<Arc<World>>,
    /// By entity number.
    pub entities: Vec<Seen>,
    /// The NPC on the crosshair's ray, with the point and the distance.
    pub npc: Option<(usize, Vec3, f32)>,
    pub npcs: Value,
    pub ui: Value,
}

/// One line of `entities.json`.
#[derive(Serialize)]
struct EntityLine<'a> {
    id: usize,
    class: &'a str,
    name: Option<&'a str>,
    distance: Option<f32>,
    origin: Option<[f32; 3]>,
    visible: bool,
    killed: bool,
    animation: &'a str,
    value: f32,
    /// Pairs, because a key such as an output can be there more than once.
    keys: &'a [(String, String)],
}

/// The slow part of a snapshot, worked out from its world.
#[derive(Debug, Default)]
pub struct Surveyed {
    pub aim: Option<Aim>,
    pub geometry: Option<String>,
    pub entities: Option<String>,
}

impl Snapshot {
    /// Looks at the world and lets go of it.
    pub fn survey(&mut self) -> Surveyed {
        let Some(world) = self.world.take() else {
            return Surveyed::default();
        };
        let entities = Some(self.entities_text(&world));
        let Some(camera) = &self.camera else {
            return Surveyed {
                entities,
                ..Default::default()
            };
        };
        let pose = |id: usize| self.entities.get(id)?.pose;
        let mut survey = Survey::default();
        let mut geometry = dump(&world, camera, self.player.feet);
        geometry.image = Some(super::store::VIEW.into());
        geometry.nearby = survey.nearby(&world, self.player.eye, &pose);
        let aim = survey.aim(&world, camera, &pose);
        Surveyed {
            aim: self.npc_aim(&world, aim.as_ref()).or(aim),
            geometry: Some(geometry.to_text()),
            entities,
        }
    }

    /// The NPC under the crosshair, when it is in front of everything else there.
    fn npc_aim(&self, world: &World, behind: Option<&Aim>) -> Option<Aim> {
        let (id, point, distance) = self.npc?;
        if id >= world.entities.len() || behind.is_some_and(|b| b.item.distance < tenth(distance)) {
            return None;
        }
        let mut item = Item::entity(world, "npc", id, distance);
        let seen = self.entities.get(id);
        item.origin = seen.and_then(|s| s.origin).map(tenths);
        Some(Aim {
            item,
            point: tenths(point),
            side: None,
            details: Vec::new(),
        })
    }

    /// Every entity with its keys and its state, nearest first, one on each line.
    fn entities_text(&self, world: &World) -> String {
        let eye = self.player.eye;
        let distance = |id: usize| {
            let origin = self.entities.get(id)?.origin?;
            Some(origin.distance(eye))
        };
        let mut order: Vec<(f32, usize)> = (0..world.entities.len())
            .map(|id| (distance(id).unwrap_or(f32::INFINITY), id))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let lines: Vec<EntityLine> = order
            .into_iter()
            .map(|(distance, id)| {
                let entity = &world.entities[id];
                let seen = self.entities.get(id);
                EntityLine {
                    id,
                    class: entity.class(),
                    name: entity.get("targetname"),
                    distance: distance.is_finite().then(|| tenth(distance)),
                    origin: seen.and_then(|s| s.origin).map(tenths),
                    visible: seen.is_some_and(|s| s.visible),
                    killed: seen.is_some_and(|s| s.killed),
                    animation: seen.map_or("", |s| &s.animation),
                    value: seen.map_or(0., |s| s.value),
                    keys: &entity.properties,
                }
            })
            .collect();
        format!("{{\n  \"entities\": {}\n}}\n", list(&lines))
    }

    /// `summary.json`: small, because it is always read. `files` are the others beside it.
    pub fn summary(&self, number: u32, aim: Option<&Aim>, files: &[&str]) -> String {
        let Player {
            feet,
            eye,
            pitch,
            yaw,
        } = self.player;
        let fields = [
            ("number", line(&number)),
            ("text", line(&self.text)),
            ("unix_time", line(&self.unix)),
            ("game", line(&self.game)),
            ("map", line(&self.map)),
            ("menu_background", line(&self.background)),
            ("map_time", line(&tenth(self.map_time as f32))),
            ("paused", line(&self.paused)),
            ("feet", line(&tenths(feet))),
            ("eye", line(&tenths(eye))),
            ("pitch", line(&tenth(pitch))),
            ("yaw", line(&tenth(yaw))),
            (
                "go_there",
                line(&hl2_ui::console::getpos_text(feet.to_array(), pitch, yaw)),
            ),
            ("crosshair", line(&aim)),
            ("files", line(&files)),
        ];
        let fields = fields.map(|(name, value)| format!("  \"{name}\": {value}"));
        format!("{{\n{}\n}}\n", fields.join(",\n"))
    }

    /// The map in a message's line.
    pub fn map_name(&self) -> &str {
        self.map.as_deref().unwrap_or("no map")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Brush, BrushModel, Entity};
    use serde_json::json;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        let pair = |(k, v): &(&str, &str)| ((*k).to_owned(), (*v).to_owned());
        Entity {
            properties: pairs.iter().map(pair).collect(),
        }
    }

    /// A door 100 units in front of the player, and a wall behind it.
    fn snapshot() -> Snapshot {
        let cube = |min: [f32; 3], max: [f32; 3]| -> Brush {
            let b = hl2_map_edit::geometry::Aabb::from_bounds([min, max]);
            b.brush(1)
        };
        let mut door = hl2_map_edit::geometry::quad(
            "doors/door01",
            hl2_map_edit::geometry::Facing { axis: 0, sign: -1. },
            0.,
            hl2_map_edit::geometry::Rect {
                min: glam::Vec2::splat(-32.),
                max: glam::Vec2::splat(32.),
            },
            1.,
        );
        door.material = "doors/door01".into();
        let world = World {
            name: "test_map".into(),
            entities: vec![
                entity(&[("classname", "worldspawn")]),
                entity(&[
                    ("classname", "func_door"),
                    ("targetname", "gate"),
                    ("model", "*1"),
                    ("OnOpen", "a,Use"),
                    ("OnOpen", "b,Use"),
                ]),
                entity(&[("classname", "npc_citizen")]),
            ],
            brushes: vec![cube([300., -64., -64.], [310., 64., 64.])],
            brush_models: vec![BrushModel {
                id: 1,
                mins: Vec3::new(0., -32., -32.),
                maxs: Vec3::new(4., 32., 32.),
                brushes: vec![cube([0., -32., -32.], [4., 32., 32.])],
                surfaces: vec![door],
            }],
            ..Default::default()
        };
        let at = |x: f32| Seen {
            origin: Some(Vec3::new(x, 0., 0.)),
            pose: Some((Vec3::new(x, 0., 0.), Quat::IDENTITY)),
            visible: true,
            ..Default::default()
        };
        Snapshot {
            text: r#"make "this"; wider"#.into(),
            map: Some("test_map".into()),
            camera: Some(Camera {
                origin: Vec3::ZERO,
                forward: Vec3::X,
                right: Vec3::NEG_Y,
                up: Vec3::Z,
                vertical_fov: 1.,
                size: [1280, 720],
            }),
            world: Some(Arc::new(world)),
            entities: vec![Seen::default(), at(100.), at(60.)],
            ..Default::default()
        }
    }

    #[test]
    fn the_door_under_the_crosshair_is_in_the_summary() {
        let mut snapshot = snapshot();
        let found = snapshot.survey();
        assert!(snapshot.world.is_none(), "the world is let go of");
        let aim = found.aim.as_ref().unwrap();
        assert_eq!(aim.item.label(), "func_door 1");
        let summary = snapshot.summary(4, found.aim.as_ref(), &["view.png"]);
        let summary: Value = serde_json::from_str(&summary).unwrap();
        assert_eq!(summary["number"], 4);
        assert_eq!(summary["text"], r#"make "this"; wider"#);
        let crosshair = &summary["crosshair"];
        assert_eq!(crosshair["kind"], "entity");
        assert_eq!(crosshair["name"], "gate");
        assert_eq!(crosshair["materials"], json!(["doors/door01"]));
        assert_eq!(crosshair["size"], json!([4., 64., 64.]));
        assert_eq!(
            crosshair["bounds"],
            json!([[100., -32., -32.], [104., 32., 32.]])
        );
        assert_eq!(crosshair["point"], json!([100., 0., 0.]));
        let geometry: Value = serde_json::from_str(&found.geometry.unwrap()).unwrap();
        assert_eq!(geometry["nearby"][0]["id"], 1);
        assert_eq!(geometry["brushes"][0]["index"], 0);
    }

    #[test]
    fn an_npc_in_front_of_it_is_what_the_player_means() {
        let mut snapshot = snapshot();
        snapshot.npc = Some((2, Vec3::new(50., 0., 0.), 50.));
        let aim = snapshot.survey().aim.unwrap();
        assert_eq!(
            (aim.item.kind, aim.item.label()),
            ("npc", "npc_citizen 2".into())
        );
    }

    #[test]
    fn entities_are_listed_nearest_first_with_every_key() {
        let found = snapshot().survey();
        let list: Value = serde_json::from_str(&found.entities.unwrap()).unwrap();
        let ids: Vec<_> = (0..3).map(|i| list["entities"][i]["id"].clone()).collect();
        assert_eq!(ids, [2, 1, 0]);
        assert_eq!(list["entities"][2]["distance"], Value::Null);
        assert_eq!(list["entities"][1]["keys"][4], json!(["OnOpen", "b,Use"]));
    }

    #[test]
    fn without_a_map_the_message_is_still_saved() {
        let mut snapshot = Snapshot::default();
        let found = snapshot.survey();
        assert!(found.aim.is_none() && found.geometry.is_none());
        let summary: Value = serde_json::from_str(&snapshot.summary(1, None, &[])).unwrap();
        assert_eq!(summary["crosshair"], Value::Null);
        assert_eq!(snapshot.map_name(), "no map");
    }
}
