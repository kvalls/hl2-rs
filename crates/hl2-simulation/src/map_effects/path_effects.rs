//! `env_particlescript` (Source SDK env_particlescript.cpp, c_env_particlescript.cpp): a model that
//! nobody sees carries sprites along the paths of its attachments: the flocks round the citadel.
//! Its sequences' events put a sprite on an attachment and take all of them off again.
use super::View;
use crate::entities::Scene;
use crate::projectile_visuals::{Quad, Sprite};
use glam::Vec3;
use modkit_core::animation::{Clip, Rig};
use modkit_core::World;
use source_assets::vpk::Vfs;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const CLASS: &str = "env_particlescript";
/// The other class that plays such sequences ([`super::scripted_effects`]).
pub(super) const SCRIPTED: &str = "env_effectscript";
/// CL_EVENT_SPRITEGROUP_CREATE ("attachment material") and CL_EVENT_SPRITEGROUP_DESTROY.
const CREATE: i32 = 6002;
const DESTROY: i32 = 6003;

/// The sequence that each of them plays, and since when. The first of a model is empty.
#[derive(Clone, Debug, Default)]
pub struct PathEffects {
    playing: BTreeMap<usize, (String, f64)>,
}

pub(super) fn rig(world: &World, id: usize) -> Option<&Rig> {
    let model = world.entities.get(id)?.get("model")?;
    world.rigs.get(&rig_key(model))
}

fn rig_key(model: &str) -> String {
    format!("{}#0", model.to_lowercase())
}

/// Loads the models of the map's scripts with the sequences that its logic asks for.
pub fn append_rigs(world: &mut World, vfs: &Vfs) -> Vec<String> {
    let scripts = (world.entities.iter()).filter(|e| [CLASS, SCRIPTED].contains(&e.class()));
    let models: BTreeSet<String> = scripts
        .filter_map(|e| Some(e.get("model")?.to_lowercase()))
        .collect();
    if models.is_empty() {
        return Vec::new();
    }
    let outputs = world.entities.iter().flat_map(|e| &e.properties);
    let sequences: BTreeSet<String> = outputs
        .filter_map(|(_, output)| {
            let mut parts = output.split([',', '\u{1b}']).skip(1);
            let asks = parts.next()?.eq_ignore_ascii_case("SetSequence");
            asks.then(|| parts.next()).flatten().map(str::to_lowercase)
        })
        .collect();
    let mut failed = Vec::new();
    for model in models {
        match source_assets::animation::load(vfs, &model, &sequences) {
            Ok(rig) => {
                world.rigs.insert(rig_key(&model), rig);
            }
            Err(error) => failed.push(format!("{model}: {error:#}")),
        }
    }
    failed
}

/// The materials that the loaded models' events name.
pub fn materials(world: &World) -> BTreeSet<String> {
    let scripts = world.entities.iter().enumerate();
    let scripts = scripts.filter(|(_, e)| e.class() == CLASS);
    let clips = scripts
        .filter_map(|(id, _)| rig(world, id))
        .flat_map(|rig| rig.clips.values());
    clips
        .flat_map(|clip| &clip.events)
        .filter_map(|e| sprite_of(e.id, &e.options))
        .map(|(_, material)| material.to_lowercase())
        .collect()
}

fn sprite_of(event: i32, options: &str) -> Option<(&str, &str)> {
    let mut words = options.split_whitespace();
    let sprite = (words.next()?, words.next()?);
    (event == CREATE).then_some(sprite)
}

/// The attachments and materials that show `elapsed` seconds into a sequence.
fn shown(clip: &Clip, elapsed: f32) -> impl Iterator<Item = (&str, &str)> {
    let loops = elapsed / clip.duration().max(1e-3);
    let again = clip.looping && loops >= 1.;
    let cycle = if again { loops.fract() } else { loops };
    // How many cycles ago an event was last, if it has been at all.
    let age = move |at: f32| match cycle - at {
        since if since >= 0. => Some(since),
        since => again.then_some(since + 1.),
    };
    clip.events.iter().filter_map(move |event| {
        let (attachment, material) = sprite_of(event.id, &event.options)?;
        let made = age(event.cycle)?;
        let gone = clip.events.iter().any(|e| {
            e.id == DESTROY
                && (e.options.trim()).eq_ignore_ascii_case(attachment)
                && age(e.cycle).is_some_and(|age| age < made)
        });
        (!gone).then_some((attachment, material))
    })
}

impl PathEffects {
    /// SetSequence; a name that the model does not have changes nothing.
    pub(crate) fn set_sequence(&mut self, world: &World, id: usize, name: &str, now: f64) {
        let name = name.trim().to_lowercase();
        if rig(world, id).is_some_and(|rig| rig.clips.contains_key(&name)) {
            self.playing.insert(id, (name, now));
        }
    }

    /// The sequence that a script plays, and since when.
    pub(super) fn playing(&self, id: usize) -> Option<(&str, f64)> {
        let (sequence, since) = self.playing.get(&id)?;
        Some((sequence, *since))
    }

    /// This frame's sprites of the scripts in the world, or of those in its miniature sky, whose
    /// paths are as much larger as the sky is smaller.
    pub fn quads(
        &self,
        (scene, world): (&Scene, &World),
        view: View,
        sky: bool,
        sprites: &HashMap<String, Sprite>,
        out: &mut Vec<Quad>,
    ) {
        for (id, (sequence, since)) in &self.playing {
            let state = &scene.states[*id];
            if world.background_entities.contains(id) != sky || state.killed || !state.visible {
                continue;
            }
            let Some((rig, clip)) = rig(world, *id).and_then(|r| Some((r, r.clips.get(sequence)?)))
            else {
                continue;
            };
            let elapsed = (view.time - since).max(0.) as f32;
            let scale = match &world.background_camera {
                Some(camera) if sky && camera.scale != 0. => camera.scale,
                _ => 1.,
            };
            let matrices = rig.matrices(sequence, elapsed);
            for (attachment, material) in shown(clip, elapsed) {
                let place = (rig.attachment(attachment))
                    .and_then(|a| rig.attachment_matrix(&matrices, a))
                    .map(|m| m.w_axis.truncate());
                let (Some(place), Some(sprite)) = (place, sprites.get(&material.to_lowercase()))
                else {
                    continue;
                };
                let position = state.origin + state.rotation * place * scale;
                out.push(sprite_quad(
                    sprite.look.frame(material, view.time),
                    position,
                    sprite,
                    view,
                ));
            }
        }
    }
}

/// RenderParticle_ColorSize: `$spritesize` is half the width.
fn sprite_quad(material: String, position: Vec3, sprite: &Sprite, view: View) -> Quad {
    let (right, up) = (view.right * sprite.look.size, view.up * sprite.look.size);
    Quad {
        material,
        positions: [
            position - right - up,
            position - right + up,
            position + right + up,
            position + right - up,
        ],
        color: [255; 4],
        uv: [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::ClipEvent;

    fn event(cycle: f32, id: i32, options: &str) -> ClipEvent {
        ClipEvent {
            cycle,
            id,
            flags: 0,
            name: String::new(),
            options: options.into(),
        }
    }

    #[test]
    fn a_sprite_shows_from_its_event_until_its_attachment_is_cleared() {
        let clip = Clip {
            events: vec![
                event(0.1, CREATE, "a sprites/one"),
                event(0.2, CREATE, "b sprites/two"),
                event(0.8, DESTROY, "A"),
                event(0.5, 5001, "b"),
            ],
            fps: 10.,
            looping: true,
            frames: vec![vec![]; 11],
            layer: Default::default(),
        };
        let at = |elapsed: f32| shown(&clip, elapsed).map(|s| s.0).collect::<String>();
        let duration = clip.duration();
        let ats = [0.05, 0.15, 0.5, 0.9, 1.05, 1.15].map(|cycle| at(cycle * duration));
        // Nothing clears b: it stays into the next round.
        assert_eq!(ats, ["", "a", "ab", "b", "b", "ab"]);
    }

    /// The flocks of the first canals map: each sequence has nine sprites on their way.
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_flocks_circle_the_citadel() {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount_game(&game, "hl2").unwrap();
        for (map, sky, least) in [("d1_canals_01", true, 54), ("d1_eli_02", false, 60)] {
            let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
            let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
            let mut world = bsp.world(map).unwrap();
            assert_eq!(append_rigs(&mut world, &vfs), [""; 0]);
            let mut scene = Scene::new(&world);
            let mut visuals = crate::projectile_visuals::ProjectileVisuals::new(&vfs);
            for name in materials(&world) {
                visuals.add_animated_sprite(&vfs, &name);
                let sprite = &visuals.sprites[&name];
                println!("{name}: {:?} kind {}", sprite.look, sprite.kind);
            }
            let scripts = world.entities.iter().enumerate();
            let scripts: Vec<_> = scripts.filter(|(_, e)| e.class() == CLASS).collect();
            assert_eq!(scripts.len(), 6);
            let mut effects = PathEffects::default();
            for (id, _) in &scripts {
                // The scrapyard's swarms fly in the map, the flocks in its miniature sky.
                assert_eq!(world.background_entities.contains(id), sky);
                let mut names = rig(&world, *id).unwrap().clips.keys();
                let name = names.next().unwrap().clone();
                effects.set_sequence(&world, *id, &name, 0.);
            }
            let mut quads = Vec::new();
            for time in [1., 2., 30.] {
                scene.time = time;
                quads.clear();
                let view = View {
                    eye: Vec3::ZERO,
                    right: Vec3::Y,
                    up: Vec3::Z,
                    time,
                };
                effects.quads((&scene, &world), view, sky, &visuals.sprites, &mut quads);
                let center = |q: &Quad| q.positions.iter().sum::<Vec3>() / 4.;
                println!(
                    "{map} at {time}: {} quads, {} to {}",
                    quads.len(),
                    quads.iter().map(center).fold(Vec3::MAX, Vec3::min),
                    quads.iter().map(center).fold(Vec3::MIN, Vec3::max)
                );
            }
            assert!(quads.len() >= least, "{map}: {}", quads.len());
        }
    }
}
