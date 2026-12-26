//! `func_smokevolume` (Source SDK func_smokevolume.cpp, c_func_smokevolume.cpp): smoke that fills
//! a brush. A lattice of large puffs, each lit where it hangs and thinner near what is solid;
//! neighbours keep changing places, which makes the smoke drift.
use super::{between, light_at, unit, Corner};
use crate::entities::{number, Scene};
use crate::fog::parse_color_bytes;
use crate::physics::Physics;
use glam::{IVec3, Vec3};
use modkit_core::{Brush, Entity, World};
use std::collections::BTreeMap;

const CLASS: &str = "func_smokevolume";
const EMISSIVE: u32 = 1;
const CONTENTS_SOLID: u32 = 1;
const MASK_SOLID_BRUSHONLY: u32 = 0x400b;
/// How far each puff looks for what is solid.
const NEAR: f32 = 100.;
/// Puffs that are placed in one frame: six traces each.
const PLACED_AT_ONCE: usize = 16;
/// GetAlphaDistanceFade: nothing nearer than the first, all of it beyond the second.
const FADE: [f32; 2] = [10., 30.];

/// What the map's logic sets.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Settings {
    density: f32,
    rotation: f32,
    movement: f32,
}

/// The entities' side: the settings of every volume.
#[derive(Clone, Debug, Default)]
pub struct Controls {
    volumes: BTreeMap<usize, Settings>,
}

impl Controls {
    pub(super) fn spawn(&mut self, world: &World) {
        self.volumes = volumes(world)
            .map(|(id, e)| {
                let settings = Settings {
                    density: number(e, "density", 1.),
                    rotation: number(e, "rotationspeed", 0.),
                    movement: number(e, "movementspeed", 0.),
                };
                (id, settings)
            })
            .collect();
    }

    /// SetDensity, SetRotationSpeed and SetMovementSpeed.
    pub(crate) fn input(&mut self, id: usize, input: &str, value: f32) -> bool {
        let Some(volume) = self.volumes.get_mut(&id) else {
            return false;
        };
        match input {
            "setdensity" => volume.density = value,
            "setrotationspeed" => volume.rotation = value,
            "setmovementspeed" => volume.movement = value,
            _ => return false,
        }
        true
    }
}

fn volumes(world: &World) -> impl Iterator<Item = (usize, &Entity)> {
    let entities = world.entities.iter().enumerate();
    entities.filter(|(_, e)| e.class() == CLASS)
}

/// The materials of the map's volumes.
pub fn materials(world: &World) -> std::collections::BTreeSet<String> {
    volumes(world)
        .filter_map(|(_, e)| Some(e.get("material")?.to_ascii_lowercase()))
        .collect()
}

#[derive(Clone, Debug)]
struct Puff {
    position: Vec3,
    /// Between the volume's two colours.
    tint: f32,
    /// Its share of the rotation speed, and its angle.
    spin: f32,
    angle: f32,
    fade: f32,
    light: Vec3,
}

/// A place of the lattice, with the puff that is there or on its way from there.
#[derive(Clone, Debug)]
struct Place {
    puff: Puff,
    fade: f32,
    light: Vec3,
    /// The place it changes puffs with, since when and for how long.
    trade: Option<(usize, f32, f32)>,
}

#[derive(Clone, Debug)]
struct Volume {
    id: usize,
    material: String,
    colors: [Vec3; 2],
    emissive: bool,
    /// Half the width a puff is drawn with.
    radius: f32,
    spacing: f32,
    ramp: f32,
    density: f32,
    mins: Vec3,
    count: IVec3,
    /// The world's solid brushes that reach into it.
    solid: Vec<usize>,
    /// The lattice, x first; as many as are placed yet. Nothing hangs in the solid.
    places: Vec<Option<Place>>,
}

/// One puff as it is drawn: a square that faces the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub positions: [Vec3; 4],
    pub color: [u8; 4],
}
impl Sheet {
    pub fn corners(&self) -> [Corner; 4] {
        const UV: [[f32; 2]; 4] = [[0., 1.], [0., 0.], [1., 0.], [1., 1.]];
        std::array::from_fn(|i| Corner {
            position: self.positions[i],
            uv: UV[i],
            color: self.color,
        })
    }
}

/// The view's place and axes.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub position: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// The client's side: every volume's puffs.
#[derive(Clone, Debug, Default)]
pub struct SmokeVolumes {
    volumes: Vec<Volume>,
    seed: u64,
    last: f64,
}

impl SmokeVolumes {
    pub fn new(scene: &Scene, world: &World) -> Self {
        let volume = |(id, e)| Volume::new(id, e, scene, world);
        Self {
            volumes: volumes(world).filter_map(volume).collect(),
            seed: 1,
            last: scene.time,
        }
    }

    /// Places puffs that are not placed yet and moves the others on to `scene`'s time.
    pub fn update(&mut self, scene: &Scene, world: &World, physics: &Physics) {
        let step = (scene.time - self.last).max(0.) as f32;
        self.last = scene.time;
        let mut left = PLACED_AT_ONCE;
        for volume in &mut self.volumes {
            let Some(set) = scene.map_effects.smoke.volumes.get(&volume.id) else {
                continue;
            };
            if volume.places.len() < volume.total() {
                while left > 0 && volume.places.len() < volume.total() {
                    let place = volume.place(world, physics, set.rotation, &mut self.seed);
                    volume.places.push(place);
                    left -= 1;
                }
            } else {
                volume.advance(*set, step, &mut self.seed);
            }
        }
    }

    /// Each volume that shows, with its puffs in front of the eye.
    pub fn draws<'a>(
        &'a self,
        scene: &'a Scene,
        eye: Eye,
    ) -> impl Iterator<Item = (usize, &'a str, Vec<Sheet>)> + 'a {
        let shown = |v: &&Volume| {
            v.density != 0.
                && scene
                    .states
                    .get(v.id)
                    .is_some_and(|s| !s.killed && s.visible)
        };
        let volumes = self.volumes.iter().filter(shown);
        volumes.map(move |v| (v.id, v.material.as_str(), v.sheets(eye).collect()))
    }
}

/// How much of a puff `radius` wide a surface `distance` away leaves.
fn thinned(distance: f32, radius: f32) -> f32 {
    if distance < radius {
        (distance.max(0.) / radius).powi(3)
    } else {
        1.
    }
}

/// The solid brushes that no plane of theirs keeps out of a box.
fn reaching(brushes: &[Brush], mins: Vec3, maxs: Vec3) -> Vec<usize> {
    let near = |b: &Brush| {
        let ahead = |n: Vec3| Vec3::select(n.cmpge(Vec3::ZERO), mins, maxs);
        let mut planes = b.planes.iter();
        planes.all(|p| p.normal.dot(ahead(p.normal)) <= p.distance)
    };
    let solid = |b: &Brush| b.contents & CONTENTS_SOLID != 0;
    let all = brushes.iter().enumerate();
    all.filter(|(_, b)| solid(b) && near(b))
        .map(|(index, _)| index)
        .collect()
}

impl Volume {
    fn new(id: usize, e: &Entity, scene: &Scene, world: &World) -> Option<Self> {
        let model: usize = e.get("model")?.strip_prefix('*')?.parse().ok()?;
        let model = world.brush_models.iter().find(|m| m.id == model)?;
        let origin = scene.states.get(id)?.origin;
        let spacing = number(e, "particlespacingdistance", 0.);
        let count = (model.maxs - model.mins) / spacing + 0.5;
        if !count.is_finite() || count.max_element() > 1000. {
            return None;
        }
        let count = count.as_ivec3().max(IVec3::ZERO);
        let color = |key| {
            let bytes = parse_color_bytes(e.get(key).unwrap_or(""), [0; 3]);
            Vec3::from(bytes.map(f32::from)) / 255.
        };
        let (mins, maxs) = (model.mins + origin, model.maxs + origin);
        Some(Self {
            id,
            material: e.get("material")?.to_ascii_lowercase(),
            colors: [color("color1"), color("color2")],
            emissive: number(e, "spawnflags", 0.) as u32 & EMISSIVE != 0,
            radius: number(e, "particledrawwidth", 0.) / 2.,
            spacing,
            ramp: number(e, "densityrampspeed", 0.),
            density: number(e, "density", 1.),
            mins,
            count,
            solid: reaching(&world.brushes, mins, maxs),
            places: Vec::new(),
        })
    }

    fn total(&self) -> usize {
        self.count.element_product() as usize
    }

    fn cell(&self, index: usize) -> IVec3 {
        let (index, count) = (index as i32, self.count);
        IVec3::new(
            index % count.x,
            index / count.x % count.y,
            index / (count.x * count.y),
        )
    }

    fn index(&self, cell: IVec3) -> Option<usize> {
        let inside = cell.cmpge(IVec3::ZERO).all() && cell.cmplt(self.count).all();
        inside.then(|| (cell.x + self.count.x * (cell.y + self.count.y * cell.z)) as usize)
    }

    fn center(&self, index: usize) -> Vec3 {
        self.mins + (self.cell(index).as_vec3() + 0.5) * self.spacing
    }

    /// FillVolume for the next place.
    fn place(
        &self,
        world: &World,
        physics: &Physics,
        rotation: f32,
        seed: &mut u64,
    ) -> Option<Place> {
        let position = self.center(self.places.len());
        let within = |b: &Brush| {
            let mut planes = b.planes.iter();
            planes.all(|p| p.normal.dot(position) <= p.distance)
        };
        if self.solid.iter().any(|b| within(&world.brushes[*b])) {
            return None;
        }
        let mut fade = 1.;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for end in [position + axis * NEAR, position - axis * NEAR] {
                let hit = physics.masked_ray(position, end, MASK_SOLID_BRUSHONLY, &|_| true);
                if let Some(hit) = hit {
                    fade *= thinned((position - hit.position).dot(hit.normal), self.radius);
                }
            }
        }
        // LinearToTexture.
        let light = light_at(world, position).powf(1. / 2.2);
        Some(Place {
            puff: Puff {
                position,
                tint: unit(seed),
                spin: between(seed, -1., 1.),
                angle: between(seed, -rotation, rotation),
                fade,
                light,
            },
            fade,
            light,
            trade: None,
        })
    }

    /// Update and SimulateParticles, `step` seconds on.
    fn advance(&mut self, set: Settings, step: f32, seed: &mut u64) {
        let ramp = self.ramp * step;
        self.density += (set.density - self.density).clamp(-ramp, ramp);
        if self.density == 0. || step == 0. {
            return;
        }
        let longest = self.spacing / (set.movement + 0.1);
        for index in 0..self.places.len() {
            let Some(place) = &mut self.places[index] else {
                continue;
            };
            place.puff.angle += place.puff.spin * set.rotation.to_radians() * step;
            match place.trade {
                None => {
                    (place.puff.fade, place.puff.light) = (place.fade, place.light);
                    let Some(other) = self.partner(index, seed) else {
                        continue;
                    };
                    let time = between(seed, longest * 0.5, longest);
                    for (one, with) in [(index, other), (other, index)] {
                        let place = self.places[one].as_mut().expect("partner");
                        place.trade = Some((with, 0., time));
                    }
                }
                // The first of the two moves both.
                Some((other, clock, time)) if index < other => {
                    self.change_places([index, other], clock + step, time);
                }
                Some(_) => {}
            }
        }
    }

    /// A neighbour that is free to change places, from a random one on.
    fn partner(&self, index: usize, seed: &mut u64) -> Option<usize> {
        let cell = self.cell(index);
        let start = IVec3::from_array(std::array::from_fn(|_| (unit(seed) * 3.) as i32));
        (0..27).find_map(|n| {
            let step = (IVec3::new(n / 9, n / 3 % 3, n % 3) + start) % 3 - 1;
            let other = self.index(cell + step).filter(|o| *o != index)?;
            let place = self.places[other].as_ref()?;
            place.trade.is_none().then_some(other)
        })
    }

    /// Two puffs on their way to each other's place, `clock` of `time` seconds on.
    fn change_places(&mut self, pair: [usize; 2], clock: f32, time: f32) {
        let centers = pair.map(|i| self.center(i));
        let Ok([Some(a), Some(b)]) = self.places.get_disjoint_mut(pair) else {
            return;
        };
        if clock >= time {
            (a.trade, b.trade) = (None, None);
            (a.puff.position, b.puff.position) = (centers[1], centers[0]);
            std::mem::swap(&mut a.puff, &mut b.puff);
            return;
        }
        (a.trade, b.trade) = (Some((pair[1], clock, time)), Some((pair[0], clock, time)));
        let gone = 0.5 - 0.5 * (clock * std::f32::consts::PI / time).cos();
        let ends = [(a.fade, a.light), (b.fade, b.light)];
        for (puff, gone) in [(&mut a.puff, gone), (&mut b.puff, 1. - gone)] {
            puff.position = centers[0].lerp(centers[1], gone);
            puff.fade = ends[0].0 + (ends[1].0 - ends[0].0) * gone;
            puff.light = ends[0].1.lerp(ends[1].1, gone);
        }
    }

    /// RenderParticles.
    fn sheets(&self, eye: Eye) -> impl Iterator<Item = Sheet> + '_ {
        let puffs = self.places.iter().flatten().map(|place| &place.puff);
        puffs.filter_map(move |puff| {
            let depth = (puff.position - eye.position).dot(eye.forward);
            let seen = ((depth - FADE[0]) / (FADE[1] - FADE[0])).clamp(0., 1.);
            let alpha = self.density * puff.fade * seen;
            if alpha < 0.001 {
                return None;
            }
            let color = self.colors[0].lerp(self.colors[1], puff.tint);
            let color = if self.emissive {
                (color + puff.light).min(Vec3::ONE)
            } else {
                color * puff.light
            };
            let (sin, cos) = puff.angle.sin_cos();
            let corner =
                |x: f32, y: f32| puff.position + (eye.right * x + eye.up * y) * self.radius;
            Some(Sheet {
                positions: [
                    corner(sin - cos, -sin - cos),
                    corner(-cos - sin, cos - sin),
                    corner(cos - sin, sin + cos),
                    corner(cos + sin, sin - cos),
                ],
                color: color
                    .extend(alpha.min(1.))
                    .to_array()
                    .map(|c| (c * 254.9).round() as u8),
            })
        })
    }
}

#[cfg(test)]
mod tests;
