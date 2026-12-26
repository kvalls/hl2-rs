//! `env_effectscript` (Source SDK env_effectsscript.cpp, SpriteTrail.cpp): a model that nobody
//! sees carries the sprites and trails of a script file on its attachments, started and stopped
//! by its sequences' events: what circles Alyx in Kleiner's teleporter.
use super::{path_effects, smoke_volume::Eye, Corner, View};
use crate::entities::Scene;
use crate::env_sprite::material_name;
use crate::projectile_visuals::{Quad, Sprite};
use glam::Vec3;
use modkit_core::World;
use source_assets::{keyvalues, vpk::Vfs};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

const START: &str = "AE_START_SCRIPTED_EFFECT";
const STOP: &str = "AE_STOP_SCRIPTED_EFFECT";
/// MAX_SPRITE_TRAIL_POINTS.
const MOST_POINTS: usize = 64;

/// An `effect` of the script file.
#[derive(Clone, Debug, PartialEq)]
struct Element {
    name: String,
    trail: bool,
    material: String,
    attachment: String,
    color: [u8; 4],
    scale: f32,
    /// How long it takes to fade once it is stopped; a trail's points live as long.
    fade: f32,
    /// `stopfollowonkill`: it stays where it is stopped.
    stays: bool,
    /// Textures per unit of a trail.
    resolution: f32,
}

fn parse(text: &str) -> Vec<Element> {
    let tokens = keyvalues::tokens(text).unwrap_or_default();
    let is_effect = |t: &String| t.eq_ignore_ascii_case("effect");
    let blocks = tokens.split(|t| t == "}");
    blocks
        .filter_map(|block| {
            let [effect, name, open, keys @ ..] = block else {
                return None;
            };
            if !is_effect(effect) || open != "{" {
                return None;
            }
            let get = |key: &str| {
                let mut pairs = keys.as_chunks::<2>().0.iter();
                let pair = pairs.find(|pair| pair[0].eq_ignore_ascii_case(key))?;
                Some(pair[1].as_str())
            };
            let number = |key: &str| get(key).and_then(|v| v.parse::<f32>().ok());
            let mut color = [255, 0, 0, 255];
            let bytes = get("color").unwrap_or("").split_whitespace();
            for (part, value) in color.iter_mut().zip(bytes) {
                *part = value.parse().unwrap_or(*part);
            }
            let scale = number("scale").unwrap_or(1.);
            let resolution = match number("texturescale") {
                Some(scale) if scale > 0. => 1. / scale,
                Some(_) => 0.,
                None => 1. / (16. * scale),
            };
            Some(Element {
                name: name.clone(),
                trail: get("type")?.eq_ignore_ascii_case("trail"),
                material: material_name(get("material")?),
                attachment: get("attachment")?.to_owned(),
                color,
                scale,
                fade: number("fadetime").unwrap_or(1.),
                stays: number("stopfollowonkill").is_some_and(|v| v != 0.),
                resolution,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Point {
    place: Vec3,
    made: f64,
    along: f32,
}

/// An effect from its start event until it has faded.
#[derive(Clone, Debug)]
struct Live {
    element: usize,
    stopped: Option<f64>,
    place: Vec3,
    points: VecDeque<Point>,
}

#[derive(Clone, Debug, Default)]
struct Script {
    elements: Vec<Element>,
    live: Vec<Live>,
    /// The sequence whose events have run, and how far.
    sequence: (String, f64),
    elapsed: f32,
}

/// The client's side of the map's scripts.
#[derive(Clone, Debug, Default)]
pub struct ScriptedEffects {
    scripts: BTreeMap<usize, Script>,
    now: f64,
}

impl ScriptedEffects {
    /// Reads the files of the map's scripts; what is wrong with them goes to `errors`.
    pub fn load(vfs: &Vfs, world: &World, errors: &mut Vec<String>) -> Self {
        let mut scripts = BTreeMap::new();
        for (id, entity) in world.entities.iter().enumerate() {
            if entity.class() != path_effects::SCRIPTED {
                continue;
            }
            let file = entity.get("scriptfile").unwrap_or("");
            match vfs.read(file) {
                Ok(Some(data)) => {
                    let script = Script {
                        elements: parse(&String::from_utf8_lossy(&data)),
                        ..Default::default()
                    };
                    scripts.insert(id, script);
                }
                Ok(None) => errors.push(format!("{file}: missing")),
                Err(error) => errors.push(format!("{file}: {error:#}")),
            }
        }
        Self { scripts, now: 0. }
    }

    pub fn materials(&self) -> BTreeSet<&str> {
        let elements = self.scripts.values().flat_map(|s| &s.elements);
        elements.map(|e| e.material.as_str()).collect()
    }

    /// Runs the events up to `scene`'s time and moves what follows an attachment.
    pub fn update(&mut self, scene: &Scene, world: &World) {
        self.now = scene.time;
        for (id, script) in &mut self.scripts {
            if scene.states.get(*id).is_none_or(|s| s.killed) {
                script.live.clear();
                continue;
            }
            script.update(*id, scene, world);
        }
    }

    /// The sprites, as quads; the trails as ribbons go to [`Self::trails`].
    pub fn sprites(&self, view: View, sprites: &HashMap<String, Sprite>, out: &mut Vec<Quad>) {
        for (element, live) in self.live().filter(|(e, _)| !e.trail) {
            let Some(image) = sprites.get(&element.material).map(|s| &s.image) else {
                continue;
            };
            let half = element.scale * 0.5;
            let right = view.right * f32::from(image.width) * half;
            let up = view.up * f32::from(image.height) * half;
            let [r, g, b, _] = element.color;
            let alpha = f32::from(element.color[3]) * live.brightness(element, self.now);
            out.push(Quad {
                material: element.material.clone(),
                positions: [
                    live.place - right - up,
                    live.place - right + up,
                    live.place + right + up,
                    live.place + right - up,
                ],
                color: [r, g, b, alpha as u8],
                uv: [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
            });
        }
    }

    fn live(&self) -> impl Iterator<Item = (&Element, &Live)> {
        let scripts = self.scripts.values();
        scripts.flat_map(|s| s.live.iter().map(|live| (&s.elements[live.element], live)))
    }

    /// Every script's trails of one material, four corners for each piece.
    pub fn trails(&self, eye: Eye) -> BTreeMap<(usize, &str), Vec<Corner>> {
        let mut trails = BTreeMap::<_, Vec<Corner>>::new();
        for (id, script) in &self.scripts {
            for live in &script.live {
                let element = &script.elements[live.element];
                if element.trail {
                    let corners = trails.entry((*id, element.material.as_str()));
                    live.ribbon(element, eye.position, self.now, corners.or_default());
                }
            }
        }
        trails
    }
}

impl Script {
    fn update(&mut self, id: usize, scene: &Scene, world: &World) {
        let now = scene.time;
        let Some((sequence, since)) = scene.map_effects.paths.playing(id) else {
            return;
        };
        let Some((rig, clip)) =
            path_effects::rig(world, id).and_then(|r| Some((r, r.clips.get(sequence)?)))
        else {
            return;
        };
        if self.sequence.0 != sequence || self.sequence.1 != since {
            self.sequence = (sequence.to_owned(), since);
            self.elapsed = -1.;
        }
        let elapsed = (now - since).max(0.) as f32;
        for event in clip.events_between(self.elapsed, elapsed) {
            let named = |e: &Element| e.name.eq_ignore_ascii_case(event.options.trim());
            let Some(element) = self.elements.iter().position(named) else {
                continue;
            };
            let running = |l: &&mut Live| l.element == element && l.stopped.is_none();
            let running = self.live.iter_mut().find(running);
            match (event.name.as_str(), running) {
                (START, None) => self.live.push(Live {
                    element,
                    stopped: None,
                    place: Vec3::ZERO,
                    points: VecDeque::new(),
                }),
                (STOP, Some(live)) => live.stopped = Some(now),
                _ => {}
            }
        }
        self.elapsed = elapsed;
        let elements = &self.elements;
        self.live.retain(|live| {
            let fade = f64::from(elements[live.element].fade);
            live.stopped.is_none_or(|at| now < at + fade)
        });
        if self.live.is_empty() {
            return;
        }
        let state = &scene.states[id];
        let matrices = rig.matrices(sequence, elapsed);
        for live in &mut self.live {
            let element = &elements[live.element];
            if live.stopped.is_none() || !element.stays {
                let place = (rig.attachment(&element.attachment))
                    .and_then(|a| rig.attachment_matrix(&matrices, a))
                    .map_or(Vec3::ZERO, |m| m.w_axis.truncate());
                live.place = state.origin + state.rotation * place;
            }
            if element.trail {
                live.lengthen(element, now);
            }
        }
    }
}

impl Live {
    /// FadeAndDie: from its stop on it fades to nothing.
    fn brightness(&self, element: &Element, now: f64) -> f32 {
        let gone = self.stopped.map_or(0., |at| (now - at) as f32);
        (1. - gone / element.fade.max(1e-3)).clamp(0., 1.)
    }

    /// UpdateTrail: a point for each two units moved.
    fn lengthen(&mut self, element: &Element, now: f64) {
        let life = f64::from(element.fade);
        while self.points.front().is_some_and(|p| p.made + life <= now) {
            self.points.pop_front();
        }
        let along = match self.points.back() {
            Some(last) => {
                let moved = last.place.distance(self.place);
                if moved <= 2. || now < last.made + life / MOST_POINTS as f64 {
                    return;
                }
                last.along + moved * element.resolution
            }
            None => 0.,
        };
        if self.points.len() >= MOST_POINTS {
            self.points.pop_front();
        }
        self.points.push_back(Point {
            place: self.place,
            made: now,
            along,
        });
    }

    /// DrawModel: a ribbon that faces the eye, from the oldest point to where it is now.
    fn ribbon(&self, element: &Element, eye: Vec3, now: f64, out: &mut Vec<Corner>) {
        let Some(last) = self.points.back() else {
            return;
        };
        let here = Point {
            place: self.place,
            made: now,
            along: last.along + last.place.distance(self.place) * element.resolution,
        };
        let points: Vec<Point> = self.points.iter().copied().chain([here]).collect();
        let across = |pair: &[Point]| {
            let side = (pair[0].place - pair[1].place).cross(pair[0].place - eye);
            side.normalize_or_zero()
        };
        let sides: Vec<Vec3> = points.windows(2).map(across).collect();
        let brightness = self.brightness(element, now);
        let ends = |index: usize| {
            let point = points[index];
            // Between two pieces the ribbon lies between their sides.
            let before = index.checked_sub(1).map(|i| sides[i]);
            let side = match (before, sides.get(index)) {
                (Some(a), Some(b)) => (a + *b).normalize_or(*b),
                (a, b) => a.or(b.copied()).unwrap_or_default(),
            };
            let left = 1. - ((now - point.made) as f32 / element.fade.max(1e-3));
            let [r, g, b, a] = element.color;
            let alpha = f32::from(a) * left.clamp(0., 1.) * brightness;
            [0.5, -0.5].map(|half| Corner {
                position: point.place + side * element.scale * half,
                uv: [0.5 - half, point.along],
                color: [r, g, b, alpha as u8],
            })
        };
        for index in 0..points.len() - 1 {
            let ([a, b], [c, d]) = (ends(index), ends(index + 1));
            out.extend([a, b, d, c]);
        }
    }
}

#[cfg(test)]
mod tests;
