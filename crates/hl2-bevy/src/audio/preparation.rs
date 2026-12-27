//! Immutable audio planning followed by expensive sample preparation off-thread.
mod decoding;
use super::cues;
use super::{Ambient, PreparedAudio, Vox};
use anyhow::Result;
use hl2_simulation::{
    sounds::{Library, dsp::DspPresets, mixers::SoundMixers},
    soundscapes::Definitions,
};
use source_assets::vpk::Vfs;
use std::collections::{BTreeSet, HashMap};

pub(crate) struct AudioPlan {
    library: Library,
    mixers: SoundMixers,
    dsp: DspPresets,
    cues: usize,
    ambient: HashMap<usize, Ambient>,
    paths: BTreeSet<String>,
    looped: BTreeSet<String>,
    soundscapes: Definitions,
}
impl PreparedAudio {
    pub(crate) fn plan(vfs: &Vfs, game: &crate::gameplay::Gameplay) -> AudioPlan {
        let mut library = Library::new(vfs);
        let mixers = SoundMixers::load(vfs);
        let dsp = DspPresets::load(vfs);
        let mut cues = BTreeSet::new();
        let ambient = ambient(game, &mut library, &mut cues);
        cues.extend(
            game.scene
                .required_sound_requests(&game.world)
                .into_iter()
                .map(|r| r.name),
        );
        cues.extend(
            game.impacts
                .required_sound_requests()
                .into_iter()
                .map(|r| r.name),
        );
        collect_movement_cues(game, &mut cues);
        // PhysBreakSound: every surfaceprop's break cue (a prop can break on any map).
        cues.extend(
            game.world
                .surface_materials
                .values()
                .filter_map(|m| m.break_sound.clone()),
        );
        cues.extend(game.scene.breakable_surfs.sound_cues().map(String::from));
        if !game.world.water_brushes.is_empty() {
            cues.insert(hl2_simulation::water_splash::SOUND.into());
        }
        if hl2_simulation::geiger::has_radiation_trigger(&game.world) {
            cues.extend(
                hl2_simulation::geiger::SOUNDS
                    .iter()
                    .copied()
                    .map(str::to_owned),
            );
        }
        collect_weapon_cues(game, &mut cues);
        // Player-ally speech (talker response rules: scene speak sounds, die sounds).
        cues.extend(game.ai.speech_cues());
        // Studio client sound events: viewmodels and NPC sequences (5004 sounds and
        // CL_EVENT_FOOTSTEP names).
        for rig in game.world.rigs.values() {
            cues.extend(hl2_simulation::sounds::animation_sound_names(rig));
        }
        cues.extend(hl2_simulation::sounds::steps::names(&game.world));
        cues.extend(
            cues::FIXED
                .iter()
                .copied()
                .chain(hl2_simulation::ai::combine_camera::SOUNDS.iter().copied())
                .chain(hl2_simulation::fire::SOUNDS.iter().copied())
                .chain(hl2_simulation::impact_damage::SOUNDS.iter().copied())
                .map(str::to_owned),
        );
        cues.extend(game.scene.vehicles.cars.sound_names().map(str::to_owned));
        let cannon = hl2_simulation::func_tank::cannon_sound(&game.world);
        cues.extend(cannon.map(str::to_owned));
        let episodic = game.scene.combine_balls.episodic;
        cues.extend(hl2_simulation::combine_balls::sounds(episodic).map(str::to_owned));
        cues.extend(world_cues(&game.world));
        let mut paths = BTreeSet::new();
        let mut looped: BTreeSet<String> = ambient
            .values()
            .filter(|a| a.looped)
            .filter_map(|a| library.all_alternatives(&a.request.name).ok())
            .flatten()
            .collect();
        for cue in game.impacts.required_scrape_cues() {
            if let Ok(variants) = library.all_alternatives(&cue) {
                looped.extend(variants);
            }
        }
        let soundscapes = collect_soundscapes(vfs, game, &mut library, &mut paths, &mut looped);
        for cue in &cues {
            match library.all_alternatives(cue) {
                Ok(variants) => paths.extend(variants),
                Err(error) => {
                    library.errors.insert(cue.clone(), format!("{error:#}"));
                }
            }
        }
        AudioPlan {
            library,
            mixers,
            dsp,
            cues: cues.len(),
            ambient,
            paths,
            looped,
            soundscapes,
        }
    }
}

fn collect_soundscapes(
    vfs: &Vfs,
    game: &crate::gameplay::Gameplay,
    library: &mut Library,
    paths: &mut BTreeSet<String>,
    looped: &mut BTreeSet<String>,
) -> Definitions {
    // Every wave the map's soundscapes can play; their loops use the looping conversion.
    let soundscapes = Definitions::load(vfs, &game.world.name);
    let names: Vec<&str> = game
        .world
        .entities
        .iter()
        .filter(|e| e.class().starts_with("env_soundscape"))
        .filter_map(|e| e.get("soundscape"))
        .collect();
    let (loops, randoms) = soundscapes.waves_by_kind(names);
    looped.extend(loops.iter().cloned());
    paths.extend(loops);
    paths.extend(randoms);
    for (index, error) in soundscapes.errors.iter().enumerate() {
        library
            .errors
            .insert(format!("soundscapes {index}"), error.clone());
    }
    soundscapes
}

/// The cues of a world's entities and of its models' animations.
pub(crate) fn world_cues(world: &modkit_core::World) -> BTreeSet<String> {
    let mut cues = BTreeSet::new();
    // Studio client sound events: viewmodels and NPC sequences (5004 sounds and
    // CL_EVENT_FOOTSTEP names).
    for rig in world.rigs.values() {
        cues.extend(hl2_simulation::sounds::animation_sound_names(rig));
    }
    collect_entity_cues(world, &mut cues);
    cues
}

/// What climbing a ladder plays.
pub(crate) fn ladder_cues(game: &crate::gameplay::Gameplay) -> BTreeSet<String> {
    let ladder = game.impacts.step_surface("ladder");
    let steps = [ladder.step_left, ladder.step_right].into_iter().flatten();
    let mount = hl2_simulation::player_ladders::MOUNT_SOUND.to_owned();
    steps.chain([mount]).collect()
}

fn collect_entity_cues(world: &modkit_core::World, cues: &mut BTreeSet<String>) {
    for entity in &world.entities {
        if entity.class() == "npc_launcher" {
            cues.extend(
                ["LaunchSound", "FlySound"]
                    .into_iter()
                    .filter_map(|key| entity.get(key))
                    .map(str::trim)
                    .filter(|cue| !cue.is_empty())
                    .map(str::to_owned),
            );
        }
        cues.extend(hl2_simulation::entities::buttons::sound_cues(entity));
        if let Some(name) = hl2_simulation::sounds::message_cue(entity) {
            cues.insert(name.to_owned());
        }
        cues.extend(
            super::late::class_sound_cues(entity.class())
                .into_iter()
                .map(str::to_owned),
        );
    }
}

fn collect_movement_cues(game: &crate::gameplay::Gameplay, cues: &mut BTreeSet<String>) {
    if game.scene.trains.player_ladders.has_ladders() {
        cues.extend(ladder_cues(game));
    }
    if !game.world.water_brushes.is_empty() {
        for property in ["water", "wade"] {
            let surface = game.impacts.step_surface(property);
            cues.extend(
                [surface.step_left, surface.step_right]
                    .into_iter()
                    .flatten(),
            );
        }
        cues.extend(hl2_simulation::swimming::SOUNDS.map(str::to_owned));
    }
    let mut entities = game.world.entities.iter();
    if entities.any(|entity| entity.class() == "npc_vortigaunt") {
        cues.extend(hl2_simulation::entities::charging::SOUNDS.map(str::to_owned));
    }
}

fn collect_weapon_cues(game: &crate::gameplay::Gameplay, cues: &mut BTreeSet<String>) {
    for class in &game.precached_weapons {
        if let Some(weapon) = game.weapons.get(class) {
            cues.extend(weapon.sounds.values().cloned());
        }
        cues.extend(
            hl2_simulation::gameplay::extra_sound_cues(class)
                .iter()
                .copied()
                .map(str::to_owned),
        );
    }
    // The NPCs' own weapons fire and reload with their script's sounds (`single_shot_npc`,
    // `reload_npc`) and shell bounce cues on a map where the player has none of those weapons.
    let npc_weapons =
        hl2_simulation::npc_weapons::required_npc_weapons(&game.world, &BTreeSet::new());
    for class in &npc_weapons {
        if let Some(weapon) = game.weapons.get(class) {
            cues.extend(weapon.sounds.values().cloned());
        }
        cues.extend(
            hl2_simulation::gameplay::extra_sound_cues(class)
                .iter()
                .copied()
                .map(str::to_owned),
        );
    }
    if !game.precached_weapons.contains("weapon_frag")
        && game
            .world
            .entities
            .iter()
            .any(|e| e.class() == "npc_combine_s")
    {
        cues.extend(
            hl2_simulation::gameplay::extra_sound_cues("weapon_frag")
                .iter()
                .copied()
                .map(str::to_owned),
        );
    }
}

impl PreparedAudio {
    /// No sample, VOX, scene or soundscape decoding for the startup placeholder.
    pub fn silent() -> Self {
        Self {
            library: Library::default(),
            mixers: SoundMixers::default(),
            dsp: DspPresets::default(),
            waves: Vec::new(),
            ambient: HashMap::new(),
            soundscapes: Definitions::default(),
            bytes: 0,
            cues: 0,
            sentences: Vec::new(),
            ready: false,
            preparation_ms: 0.,
            vox: Vox::default(),
        }
    }
}
impl AudioPlan {
    pub(crate) fn decode(
        self,
        vfs: &Vfs,
        cancel: &crate::assets::work::Cancellation,
        reuse: &super::reuse::AudioReuse,
    ) -> Result<PreparedAudio> {
        let started = std::time::Instant::now();
        let Self {
            mut library,
            mixers,
            dsp,
            cues,
            ambient,
            paths,
            looped,
            soundscapes,
        } = self;
        let specs: Vec<_> = paths
            .into_iter()
            .map(|path| {
                let looped = looped.contains(&path);
                let distance = library.distance_variant(&path);
                (path, looped, distance)
            })
            .collect();
        let decoding::DecodedAudio {
            waves,
            sentences,
            bytes,
            vox,
        } = decoding::load(vfs, &specs, &mut library, reuse, cancel)?;
        Ok(PreparedAudio {
            ready: true,
            preparation_ms: started.elapsed().as_secs_f64() * 1000.,
            library,
            mixers,
            dsp,
            waves,
            ambient,
            soundscapes,
            bytes,
            cues,
            sentences,
            vox,
        })
    }
}

fn ambient(
    game: &crate::gameplay::Gameplay,
    library: &mut Library,
    cues: &mut BTreeSet<String>,
) -> HashMap<usize, Ambient> {
    let mut ambient = HashMap::new();
    let origin_of = |entity: &modkit_core::Entity| {
        entity
            .get("origin")
            .and_then(modkit_core::parse_vec3)
            .map_or(glam::Vec3::ZERO, |v| glam::Vec3::from_array(v.to_array()))
    };
    for (id, entity) in game.world.entities.iter().enumerate() {
        if entity.class() != "ambient_generic" {
            continue;
        }
        let Some(name) = entity.get("message").filter(|name| !name.is_empty()) else {
            continue;
        };
        cues.insert(name.to_owned());
        let flags = entity
            .get("spawnflags")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let init = hl2_simulation::ambient::initial_params(entity);
        let number = |key: &str| entity.get(key).and_then(|s| s.trim().parse::<f32>().ok());
        let radius = number("radius").unwrap_or(0.);
        // A raw wave's soundlevel comes from its radius (40 dB at 36 units); a sound
        // script keeps its own soundlevel (SDK EmitAmbientSound).
        let soundlevel = if name.to_ascii_lowercase().contains(".wav")
            || name.to_ascii_lowercase().contains(".mp3")
        {
            if radius > 0. && flags & 1 == 0 {
                (40. + 20. * (radius / 36.).log10()).trunc()
            } else {
                0.
            }
        } else {
            library.params(name).soundlevel
        };
        let source_entity = entity
            .get("SourceEntityName")
            .filter(|n| !n.is_empty())
            .and_then(|n| {
                game.world
                    .entities
                    .iter()
                    .position(|e| e.get("targetname") == Some(n))
            });
        let source = source_entity
            .map(|idx| &game.world.entities[idx])
            .unwrap_or(entity);
        ambient.insert(
            id,
            Ambient {
                request: name.into(),
                looped: init.looping,
                fadein: init.fadein,
                // SDK CAmbientGeneric: only looping sounds that do not start silent play at
                // spawn; others wait for PlaySound.
                at_spawn: init.active && (init.volume > 0. || init.fadein),
                volume: init.volume,
                pitch: init.pitch,
                spatial: (origin_of(source), soundlevel),
                source_entity,
            },
        );
    }
    ambient
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    #[test]
    #[ignore = "requires installed sound files"]
    fn message_wave_is_prepared_before_show_message() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let cue = "buttons/button3.wav";
        assert!(vfs.read(&format!("sound/{cue}")).unwrap().is_some());
        let mut world = modkit_core::World::default();
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "env_message".into()),
                ("messagesound".into(), cue.into()),
            ],
        });
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        let plan = super::PreparedAudio::plan(&vfs, &game);
        game.scene.send(0, "ShowMessage", "");
        game.scene.tick(&game.world, glam::Vec3::ZERO, 0.015);
        let request = game.scene.sounds.iter().find(|r| r.name == cue).unwrap();
        assert!(plan.paths.contains(&request.name));
    }

    #[test]
    #[ignore = "requires installed sound files"]
    fn owned_set_piece_cues_are_in_the_map_audio_plan() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let mut world = modkit_core::World::default();
        let waves = ["buttons/button3.wav", "buttons/button4.wav"];
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "npc_launcher".into()),
                ("LaunchSound".into(), waves[0].into()),
                ("FlySound".into(), waves[1].into()),
            ],
        });
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "env_headcrabcanister".into())],
        });
        let game = crate::gameplay::Gameplay::synthetic(world);
        let plan = super::PreparedAudio::plan(&vfs, &game);
        for cue in hl2_simulation::headcrab_canisters::SOUNDS
            .into_iter()
            .chain(waves)
        {
            let variants = plan.library.all_alternatives(cue).unwrap();
            assert!(
                !variants.is_empty() && variants.iter().all(|path| plan.paths.contains(path)),
                "{cue}"
            );
        }
    }

    #[test]
    fn npc_weapon_sounds_load_on_a_map_where_the_player_has_no_weapons() {
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "npc_metropolice".into()),
                    ("additionalequipment".into(), "weapon_pistol".into()),
                ],
            }],
            ..Default::default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        let mut pistol = hl2_simulation::gameplay::Weapon {
            class: "weapon_pistol".into(),
            ..Default::default()
        };
        pistol
            .sounds
            .insert("single_shot_npc".into(), "Weapon_Pistol.NPC_Single".into());
        game.weapons.insert("weapon_pistol".into(), pistol);
        assert!(game.precached_weapons.is_empty());
        let mut cues = BTreeSet::new();
        super::collect_weapon_cues(&game, &mut cues);
        assert!(cues.contains("Weapon_Pistol.NPC_Single"));
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn watery_death_leech_loops_are_prepared_for_d2_coast_01() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let coast = crate::assets::load(&root, "hl2", "d2_coast_01").unwrap();
        let plan = super::PreparedAudio::plan(&vfs, &coast.gameplay);
        for cue in hl2_simulation::entities::WATERY_DEATH_SOUNDS {
            assert!(
                !plan.library.errors.contains_key(cue),
                "unexpected audio error for {cue}: {:?}",
                plan.library.errors.get(cue)
            );
            let waves = plan.library.all_alternatives(cue).expect(cue);
            assert!(
                waves.iter().all(|w| plan.paths.contains(w)),
                "missing preloaded wave for {cue}: {waves:?}"
            );
        }
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn geiger_beep_cues_are_prepared_and_emit_near_radiation_trigger() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let mut canals = crate::assets::load(&root, "hl2", "d1_canals_05").unwrap();
        assert!(hl2_simulation::geiger::has_radiation_trigger(
            &canals.gameplay.world
        ));
        let plan = super::PreparedAudio::plan(&vfs, &canals.gameplay);
        for &cue in hl2_simulation::geiger::SOUNDS {
            assert!(
                !plan.library.errors.contains_key(cue),
                "unexpected audio error for {cue}: {:?}",
                plan.library.errors.get(cue)
            );
            let waves = plan.library.all_alternatives(cue).expect(cue);
            assert!(
                waves.iter().all(|w| plan.paths.contains(w)),
                "missing preloaded wave for {cue}: {waves:?}"
            );
        }
        let rad_id = canals
            .gameplay
            .world
            .entities
            .iter()
            .position(|e| {
                e.class() == "trigger_hurt"
                    && e.get("damagetype")
                        .and_then(|v| v.trim().parse::<f32>().ok())
                        .is_some_and(|v| {
                            (v as u32) & hl2_simulation::player_damage::DMG_RADIATION != 0
                        })
            })
            .expect("radiation trigger");
        let bm_id = canals.gameplay.world.entities[rad_id]
            .get("model")
            .and_then(|s| s.strip_prefix('*'))
            .and_then(|s| s.parse::<usize>().ok())
            .expect("radiation brush model");
        let bm = canals
            .gameplay
            .world
            .brush_models
            .iter()
            .find(|m| m.id == bm_id)
            .unwrap();
        let origin = canals.gameplay.scene.states[rad_id].origin;
        // Stand just above the trigger's maxs.z so CalcDistanceFromPoint * 3 is small positive (< 150).
        let near_feet = origin
            + glam::Vec3::new(
                (bm.mins.x + bm.maxs.x) * 0.5,
                (bm.mins.y + bm.maxs.y) * 0.5,
                bm.maxs.z - 20.,
            );
        let mut physics = hl2_simulation::physics::Physics::new(&canals.gameplay.world);
        let mut player = modkit_core::movement::Player::new(near_feet + glam::Vec3::Z * 64.);
        canals.gameplay.inventory.suit = true;
        for _ in 0..40 {
            canals.gameplay.tick(
                &mut physics,
                &player,
                near_feet + glam::Vec3::Z * 64.,
                glam::Vec3::X,
                false,
            );
            canals.gameplay.player_outcome(&mut player);
        }
        assert!(
            canals.gameplay.scene.geiger.range() > 0 && canals.gameplay.scene.geiger.range() < 200,
            "unexpected geiger range: {}",
            canals.gameplay.scene.geiger.range()
        );
        assert!(canals.gameplay.sound_requests.iter().any(|r| {
            hl2_simulation::geiger::SOUNDS.contains(&r.name.as_str())
                && plan
                    .library
                    .all_alternatives(&r.name)
                    .is_ok_and(|alts| alts.iter().all(|w| plan.paths.contains(w)))
        }));
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn physics_scrape_cues_are_prepared_as_looped_for_canals() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let canals = crate::assets::load(&root, "hl2", "d1_canals_01").unwrap();
        let plan = super::PreparedAudio::plan(&vfs, &canals.gameplay);
        let scrapes: Vec<String> = canals.gameplay.impacts.required_scrape_cues().collect();
        assert!(!scrapes.is_empty(), "expected active vphysics scrape cues");
        for cue in &scrapes {
            assert!(
                !plan.library.errors.contains_key(cue),
                "unexpected scrape audio error for {cue}: {:?}",
                plan.library.errors.get(cue)
            );
            let waves = plan.library.all_alternatives(cue).expect(cue);
            assert!(
                waves
                    .iter()
                    .all(|w| plan.paths.contains(w) && plan.looped.contains(w)),
                "missing preloaded looped wave for {cue}: {waves:?}"
            );
        }
    }
}
