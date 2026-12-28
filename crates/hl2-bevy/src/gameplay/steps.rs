//! The player's tick around his own move, as `CHL2_Player::PreThink` has it: the speed keys, his
//! air, what his feet are on, and how his steps and strokes sound.
use super::Gameplay;
use glam::Vec3;
use hl2_simulation::entities::charging::Suit;
use hl2_simulation::physics::Physics;
use hl2_simulation::suit_power::{Device, Stride};
use modkit_core::movement::{CollisionWorld, HULL_MAXS, HULL_MINS, Input, Player, TICK, water};

/// What the player's body keeps from tick to tick beside his place.
#[derive(Default)]
pub(crate) struct Body {
    footsteps: hl2_simulation::footsteps::Footsteps,
    pub wet: hl2_simulation::swimming::Wet,
    /// How fast his keys and the suit let him go.
    pace: hl2_simulation::suit_power::Pace,
    /// He holds a mounted gun and has put his weapon away.
    pub at_gun: bool,
}

impl Body {
    /// What a level change keeps: all that the game saves with him, his pace and the keys he held
    /// among it (`m_fIsSprinting`, `m_afButtonLast`). A sprint goes on over there and ends with
    /// the key, whenever that comes up.
    pub fn carried(self) -> Self {
        Self {
            wet: self.wet.carried(),
            ..self
        }
    }
}

impl Gameplay {
    /// `keys`: a person's keys ask for a speed and the suit decides; a movement script sets it.
    pub(crate) fn before_move(
        &mut self,
        mut input: Input,
        player: &Player,
        physics: &Physics,
        keys: bool,
    ) -> Input {
        let now = self.scene.time;
        input.no_steps = !self.scene.player_steps_up();
        self.body.wet.before_move(player, &mut self.scene.sounds);
        let no_sprint = self.scene.globals.is_on("suit_no_sprint");
        let Some(power) = self.scene.flashlight.power() else {
            return input;
        };
        let suit = self.inventory.suit;
        power.set(
            Device::Breather,
            self.body.wet.under && suit && !player.dead,
            now,
        );
        let air = !self.body.wet.under || power.power > 0.;
        if keys {
            let stride = Stride {
                sprint_key: input.sprint,
                walk_key: input.slow,
                crouch_key: input.crouch,
                suit,
                enabled: input.max_speed.is_none() && !player.dead,
                may_sprint: player.water != water::EYES && !no_sprint,
                crouched: player.crouched && player.grounded,
                moving: player.velocity.truncate().length_squared() > 1e-4,
            };
            let room = || {
                let at = player.feet;
                !physics.trace_hull(at, at, HULL_MINS, HULL_MAXS).start_solid
            };
            let sound = self.body.pace.step(stride, power, now, room);
            self.scene.sounds.extend(sound.map(Into::into));
            (input.sprint, input.slow) = (self.body.pace.sprinting, self.body.pace.walking);
        }
        let hit = self.player_damage.breathe(&self.inventory, now, air);
        self.scene.player_damage.extend(hit);
        self.scene.charge_suits(
            &self.world,
            Suit {
                feet: player.feet,
                crouched: player.crouched,
                inventory: &mut self.inventory,
            },
            TICK,
        );
        input
    }

    /// After his own move: what the water makes of it. `depth` and `velocity` are those before it.
    pub(crate) fn after_move(&mut self, depth: u8, velocity: Vec3, player: &Player) {
        let sounds = &mut self.scene.sounds;
        self.body.wet.after_move(depth, player, sounds);
        if (depth == 0) != (player.water == 0) && !player.dead {
            let fell = velocity
                .truncate()
                .length()
                .hypot(player.landed.unwrap_or(0.));
            let speed = velocity.length().max(player.velocity.length()).max(fell);
            self.scene.player_splash(player.feet, speed);
        }
    }

    /// He flies through walls or sits in a vehicle: no sprint, no breather and dry ears.
    pub(crate) fn body_rests(&mut self, player: &Player) {
        let now = self.scene.time;
        if let Some(power) = self.scene.flashlight.power() {
            self.body.pace.stop(power, now);
            power.set(Device::Breather, false, now);
        }
        self.body.wet.before_move(player, &mut self.scene.sounds);
    }

    /// CategorizeGroundSurface for the next movement step: the surfaceprop of the
    /// face under the feet (the same lookup as the footsteps), or the defaults when
    /// nothing is found or the surface table is not loaded.
    pub fn ground_surface(
        &self,
        physics: &Physics,
        feet: Vec3,
    ) -> modkit_core::movement::GroundSurface {
        self.impacts
            .ground_property(&self.world, physics, &self.scene, feet, 4.)
            .and_then(|prop| self.world.surface_materials.get(&prop.to_lowercase()))
            .map(|m| modkit_core::movement::GroundSurface {
                friction: m.friction,
                max_speed_factor: m.max_speed_factor,
                jump_factor: m.jump_factor,
            })
            .unwrap_or_default()
    }
    /// SDK step sounds for one movement tick: UpdateStepSound with the state before the move,
    /// then the jump or landing step the move produced.
    pub fn step_sounds(
        &mut self,
        physics: &Physics,
        before: hl2_simulation::footsteps::State,
        feet: Vec3,
        player: &modkit_core::movement::Player,
    ) {
        let world = self.world.clone();
        let surface_at = |game: &Self, at: Vec3| {
            // GetLadderSurface: no ladder of the campaign names another surface.
            (before.on_ladder.then(|| "ladder".to_owned()))
                .or_else(|| (game.impacts).ground_property(&world, physics, &game.scene, at, 4.))
                .map(|prop| game.impacts.step_surface(&prop))
        };
        if self.scene.watches_ground(&world) {
            let ground = || surface_at(self, player.feet).map(|s| s.material);
            let ground = player.grounded.then(ground).flatten();
            self.scene.player_stands_on(&world, ground);
        }
        let mut steps = Vec::new();
        let mut footsteps = std::mem::take(&mut self.body.footsteps);
        let walked = || match before.water_surface().filter(|_| !before.on_ladder) {
            Some(water) => Some(self.impacts.step_surface(water)),
            None => surface_at(self, feet),
        };
        steps.extend(footsteps.update(before, TICK, walked));
        if player.jumped {
            steps.extend(footsteps.jump(surface_at(self, feet)));
        }
        if let Some(fall) = player.landed {
            let wet = player.water > 0;
            steps.extend(footsteps.land(fall, wet, || surface_at(self, player.feet)));
        }
        self.body.footsteps = footsteps;
        for step in steps {
            self.scene
                .sounds
                .push(hl2_simulation::sounds::SoundRequest {
                    volume: Some(step.volume),
                    ..step.sound.into()
                });
        }
    }
}
