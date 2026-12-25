//! Combine cameras in the world: `ai::combine_camera` decides, this stage tells it whom it senses
//! and where its lens looks, and carries out its commands. Like barnacles they sit beside the
//! schedule actors.

use super::super::combine_camera::{self, Camera, Command, Facts, Target};
use super::super::host::yaw_of;
use super::super::scanner::flash::EyeFlare;
use super::super::senses::{self, SightWorld, Viewer};
use super::{center_z, AiRuntime, Disposition, PhysicsSight, PlayerState, PLAYER};
use crate::entities::Scene;
use crate::physics::Physics;
use crate::projectiles::{Effect, EffectKind};
use crate::sounds::SoundRequest;
use glam::{Mat4, Vec3};
use modkit_core::World;
use std::collections::BTreeMap;

/// SetNextThink(curtime + RandomFloat(0.1, 0.3)) at spawn.
const FIRST_THINK: (f64, f64) = (0.1, 0.3);

/// The map's cameras.
pub(super) fn all(world: &World) -> BTreeMap<usize, Camera> {
    let entities = world.entities.iter().enumerate();
    entities
        .filter_map(|(id, e)| Some((id, Camera::for_entity(e)?)))
        .collect()
}

/// What this stage needs on every camera.
struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: PlayerState,
    precriminal: bool,
}

impl AiRuntime {
    pub(super) fn tick_cameras(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let now = scene.time;
        let stage = Stage {
            world,
            physics,
            player,
            precriminal: scene.globals.is_on("gordon_precriminal"),
        };
        let mut cameras = std::mem::take(&mut self.cameras);
        for (&id, camera) in &mut cameras {
            let state = &scene.states[id];
            if state.killed || !state.visible {
                continue;
            }
            let (enabled, corpse) = (state.enabled, state.corpse);
            let mut commands = Vec::new();
            if corpse {
                commands = camera.die(now);
            } else {
                let (low, high) = FIRST_THINK;
                let first = (camera.next_think == 0.)
                    .then(|| low + (high - low) * f64::from(self.uniform()));
                commands.extend(camera.switch(enabled, now, first));
                if camera.due(now) {
                    let facts = self.camera_facts(id, camera, &stage, scene);
                    camera.think(&facts, &mut commands);
                }
            }
            self.camera_commands(id, commands, world, scene);
            scene.parts.cameras.insert(id, camera.aim_at(now));
        }
        self.cameras = cameras;
    }

    /// SetAngry and SetIdle.
    pub(super) fn camera_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        id: usize,
        input: &str,
    ) {
        let Some(camera) = self.cameras.get_mut(&id) else {
            return;
        };
        let commands = camera.set_angry(input == "setangry", scene.time);
        self.camera_commands(id, commands, world, scene);
    }

    fn camera_facts(&self, id: usize, camera: &Camera, stage: &Stage, scene: &Scene) -> Facts {
        let state = &scene.states[id];
        let eye = state.origin + combine_camera::EYE_OFFSET;
        let frames = scene.attachment_frames(stage.world, id, &[combine_camera::EYES]);
        let body = Mat4::from_rotation_translation(state.rotation, state.origin);
        let lens = frames.first().copied().flatten().unwrap_or(body);
        let facing = lens.x_axis.truncate();
        let target = camera
            .senses()
            .then(|| self.camera_target((id, camera), (eye, facing), stage, scene));
        Facts {
            now: scene.time,
            enabled: state.enabled,
            yaw: yaw_of(scene, id),
            eye,
            lens,
            target: target.flatten(),
            finished: scene.ai_activity_finished(id),
        }
    }

    /// MaintainEnemy: the best of those it dislikes, senses within the outer radius and has in
    /// its view cone, which turns with the lens.
    fn camera_target(
        &self,
        (id, camera): (usize, &Camera),
        (eye, facing): (Vec3, Vec3),
        stage: &Stage,
        scene: &Scene,
    ) -> Option<Target> {
        let Stage { world, player, .. } = *stage;
        let class = self.npc_class(world, id, stage.precriminal);
        let origin = scene.states[id].origin;
        let viewer = Viewer {
            entity: id,
            class,
            eye,
            facing,
            field_of_view: combine_camera::FIELD_OF_VIEW,
            look_distance: camera.outer_radius,
        };
        let sight = PhysicsSight {
            physics: stage.physics,
            world,
        };
        let reached = |feet: Vec3, center: Vec3| {
            feet.distance(origin) < camera.outer_radius && senses::in_view_cone(&viewer, center)
        };
        let mut found: Vec<(i32, Target)> = Vec::new();
        let hates = match self.relationship_overrides.get(&(id, PLAYER)) {
            Some(disposition) => *disposition == Disposition::HT,
            None => self.hates(class, crate::ai::relationships::Class::Player),
        };
        let sensed = !player.noclip && !player.dead;
        if hates && sensed && reached(player.feet, player.center()) {
            let priority = self.priority(class, crate::ai::relationships::Class::Player);
            found.push((
                priority,
                Target {
                    entity: PLAYER,
                    player: true,
                    distance: player.feet.distance(origin),
                    center: player.center(),
                },
            ));
        }
        for (other, e) in world.entities.iter().enumerate() {
            if other == id || !e.class().starts_with("npc_") || camera.accepted.contains(&other) {
                continue;
            }
            let state = &scene.states[other];
            let center = state.origin + Vec3::Z * center_z(world, other);
            if state.dead()
                || !state.visible
                || !reached(state.origin, center)
                || self.npc_disposition(world, id, other, stage.precriminal) != Disposition::HT
            {
                continue;
            }
            let theirs = self.npc_class(world, other, stage.precriminal);
            found.push((
                self.priority(class, theirs),
                Target {
                    entity: other,
                    player: false,
                    distance: state.origin.distance(origin),
                    center,
                },
            ));
        }
        found.sort_by(|(a, x), (b, y)| b.cmp(a).then(x.distance.total_cmp(&y.distance)));
        let seen = |t: &Target| sight.visible(eye, t.center, &[id, t.entity]);
        found.into_iter().map(|(_, target)| target).find(seen)
    }

    fn camera_commands(
        &mut self,
        id: usize,
        commands: Vec<Command>,
        world: &World,
        scene: &mut Scene,
    ) {
        let below = scene.states[id].origin + combine_camera::EYE_OFFSET * 0.5;
        for command in commands {
            match command {
                Command::Sound(name) => scene.sounds.push(SoundRequest {
                    emitter: Some(id as u64),
                    origin: Some(scene.states[id].origin),
                    ..name.into()
                }),
                Command::Play(activity) => {
                    scene.ai_set_activity(world, id, activity);
                }
                Command::Fire(output, whom) => scene.fire(id, output, whom),
                Command::Explode => {
                    scene.fire(id, "OnDamaged", usize::MAX);
                    for kind in [EffectKind::GrenadeExplosion, EffectKind::Sparks] {
                        scene.impact_effects.push(Effect {
                            id: 0,
                            magnitude: 1.,
                            kind,
                            position: below,
                            normal: -Vec3::Z,
                            at: scene.time,
                            radius: 100.,
                        });
                    }
                }
            }
        }
    }

    /// The cameras' lit sprites, placed for this frame.
    pub fn camera_eyes<'a>(
        &'a self,
        world: &'a World,
        scene: &'a Scene,
    ) -> impl Iterator<Item = EyeFlare> + 'a {
        let live = |id: &usize| {
            let state = &scene.states[*id];
            !state.killed && state.visible
        };
        let cameras = self.cameras.iter().filter(move |(id, _)| live(id));
        cameras.flat_map(move |(&id, camera)| {
            let frames = scene.attachment_frames(world, id, &[combine_camera::LIGHT]);
            let frame = frames.first().copied().flatten();
            let sprites = camera.sprites(scene.time);
            sprites.filter_map(move |(sprite, eye)| {
                let frame = frame?;
                Some(EyeFlare {
                    entity: id,
                    at: frame.w_axis.truncate(),
                    forward: None,
                    sprite,
                    eye,
                })
            })
        })
    }
}
