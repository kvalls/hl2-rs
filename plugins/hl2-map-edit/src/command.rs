//! The grammar of the brush commands, shared by every console that offers them: words in, a
//! query or an [`Edit`] out. A brush is named by its bounds (six numbers) or `look`, the brush under the
//! player's crosshair; `look` as a side is the side the crosshair is on. A box is six numbers or
//! `@look <sx sy sz>`: a box of that size (world axes) centred on the crosshair point, standing
//! out of the surface for `add` and `reshape`, sunk into it for `cut`; the point snaps to the
//! grid along the surface. A material is its path, or a look of it:
//! `wood/wooddoor015a?tint=160,60,50&opacity=0.5&gloss=0.2&glow=0`, of which each may be left out.
//!
//! ```text
//! find <x y z> [radius]                   brushes near a point
//! info <brush>                            bounds, contents, side materials and texture
//! look                                    info for the brush under the crosshair, and the point
//! grid <units>                            snap for @look boxes (0: none)
//! add <box> <material> [repeat]
//! remove <brush>
//! reshape <brush> <box>
//! move <brush> <dx dy dz>
//! cut <brush> <box> <material>
//! paint <brush> <side|look|all> <material|-> [repeat [offset u v]]
//! spawn <box> <material> [repeat]         a box brush entity, live (no reload); prints its id
//! lift <brush>                            turns a map brush into a placed one, live
//! list                                    the placed brush entities
//! kill <entity>                           removes a brush entity, spawned or the map's, live
//! move <entity> <x y z>                   puts a brush entity's origin there, live
//! rotate <entity> <pitch yaw roll>        turns a brush entity to these angles, live
//! size <entity> <box>                     gives a placed brush entity these local bounds, live
//! paint <entity> <side|all> <material|-> [repeat [offset u v]]
//!                                         paints a placed brush entity, in its own frame, live
//! ```

use crate::brush;
use crate::edit::{Bounds, Edit, TextureSpec};
use crate::entity::{Painting, Pose, Size};
use crate::geometry::{Aabb, Facing};
use glam::Vec3;
use modkit_core::World;

/// How far `look` reaches.
pub const LOOK_RANGE: f32 = 8192.;
/// Most brushes `find` lists.
const FIND_LIMIT: usize = 24;

/// The error for words that are missing: whoever offers the command prints its help.
pub const MISSING: &str = "";

/// A brush by bounds or the one under the crosshair.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Bounds(Bounds),
    Look,
}

/// A box given outright or by size at the crosshair.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Bounds(Bounds),
    AtLook([f32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Find {
        at: [f32; 3],
        radius: f32,
    },
    Info(Target),
    Grid(f32),
    Add {
        bounds: Place,
        material: String,
        texture: TextureSpec,
    },
    Remove(Target),
    Reshape {
        brush: Target,
        to: Place,
    },
    Move {
        brush: Target,
        by: [f32; 3],
    },
    Cut {
        brush: Target,
        hole: Place,
        material: String,
    },
    Paint {
        brush: Target,
        /// `None`: the side under the crosshair.
        side: Option<String>,
        material: Option<String>,
        texture: Option<TextureSpec>,
    },
    Spawn {
        bounds: Place,
        material: String,
        texture: TextureSpec,
    },
    Lift(Target),
    List,
    Kill(usize),
    Place(Pose),
    Size(Size),
    PaintEntity(Painting),
}

/// Where the player looks from and toward, and the snap for `@look` boxes (0: none).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub origin: Vec3,
    pub direction: Vec3,
    pub grid: f32,
}

/// What a command comes to once the world is at hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Lines to print; the world does not change.
    Report(Vec<String>),
    Edit(Edit),
    /// The new snap for `@look` boxes, for the caller to keep.
    Grid(f32),
    /// A brush entity to create now.
    Spawn(crate::entity::BrushEntity),
    /// The map brush with these bounds to become a placed one ([`crate::lift::lift`]).
    Lift(Bounds),
    /// The placed brush entities are asked for.
    List,
    /// A brush entity to remove now.
    Kill(usize),
    /// A brush entity to move or turn now.
    Place(Pose),
    /// A placed brush entity to resize now.
    Size(Size),
    /// A placed brush entity to paint now.
    PaintEntity(Painting),
}

impl Command {
    /// Whether it comes to a single [`Edit`] of the map's own brushes.
    pub fn edits(&self) -> bool {
        !matches!(
            self,
            Command::Find { .. }
                | Command::Info(_)
                | Command::Grid(_)
                | Command::Spawn { .. }
                | Command::Lift(_)
                | Command::List
                | Command::Kill(_)
                | Command::Place(_)
                | Command::Size(_)
                | Command::PaintEntity(_)
        )
    }
}

/// Parses a command: its name below, then its words.
pub fn parse(words: &[String]) -> Result<Command, String> {
    let (op, rest) = words.split_first().ok_or(MISSING)?;
    let mut args = Args { words: rest };
    let command = match op.to_ascii_lowercase().as_str() {
        "find" => {
            let at = args.point()?;
            let radius = args.optional_number()?.unwrap_or(64.);
            Command::Find { at, radius }
        }
        "info" => Command::Info(args.target()?),
        "look" => Command::Info(Target::Look),
        "grid" => {
            let units = args.number()?;
            if units < 0. {
                return Err(format!("{units}: 0 or more"));
            }
            Command::Grid(units)
        }
        "add" => Command::Add {
            bounds: args.place()?,
            material: args.material()?,
            texture: TextureSpec {
                repeat: args.optional_number()?.unwrap_or(128.),
                offset: [0.; 2],
                angle: 0.,
            },
        },
        "remove" => Command::Remove(args.target()?),
        "spawn" => Command::Spawn {
            bounds: args.place()?,
            material: args.material()?,
            texture: TextureSpec {
                repeat: args.optional_number()?.unwrap_or(128.),
                offset: [0.; 2],
                angle: 0.,
            },
        },
        "lift" => Command::Lift(args.target()?),
        "list" => Command::List,
        "kill" => Command::Kill(args.entity()?),
        // Four words: an entity id and a point; a map brush takes its bounds or `look`.
        "move" if rest.len() == 4 && rest[0].parse::<usize>().is_ok() => Command::Place(Pose {
            entity: args.entity()?,
            origin: Some(args.point()?),
            angles: None,
        }),
        "rotate" => Command::Place(Pose {
            entity: args.entity()?,
            origin: None,
            angles: Some(args.point()?),
        }),
        "size" => {
            let entity = args.entity()?;
            let [min, max] = args.bounds()?;
            Command::Size(Size { entity, min, max })
        }
        "reshape" => Command::Reshape {
            brush: args.target()?,
            to: args.place()?,
        },
        "move" => Command::Move {
            brush: args.target()?,
            by: args.point()?,
        },
        "cut" => Command::Cut {
            brush: args.target()?,
            hole: args.place()?,
            material: args.material()?,
        },
        "paint" => args.paint()?,
        _ => return Err(format!("no brush command {op}")),
    };
    if !args.words.is_empty() {
        return Err(format!("unexpected {}", args.words.join(" ")));
    }
    Ok(command)
}

/// Turns a command into a report or an edit against the current world.
pub fn resolve(command: &Command, world: &World, view: View) -> Result<Outcome, String> {
    let look = || look(world, view);
    let place = |p: &Place, out: bool| place(world, view, p, out);
    let target = |t: &Target| -> Result<Bounds, String> {
        let index = index(world, t, view)?;
        brush::bounds(world, index)
            .map(bounds_of)
            .ok_or_else(|| format!("brush {index}: not an axial brush"))
    };
    Ok(match command {
        Command::Find { at, radius } => Outcome::Report(find(world, *at, *radius)),
        Command::Grid(units) => Outcome::Grid(*units),
        Command::Info(t) => {
            let hit = matches!(t, Target::Look).then(|| look().ok()).flatten();
            let hit = hit.map(|hit| (hit, "under the crosshair"));
            Outcome::Report(info(world, index(world, t, view)?, hit))
        }
        Command::Add {
            bounds,
            material,
            texture,
        } => {
            let [min, max] = place(bounds, true)?;
            Outcome::Edit(Edit::plain_box([min, max], material, *texture))
        }
        Command::Remove(t) => Outcome::Edit(Edit::Remove { brush: target(t)? }),
        Command::Spawn {
            bounds,
            material,
            texture,
        } => {
            let [min, max] = place(bounds, true)?;
            Outcome::Spawn(crate::entity::BrushEntity {
                min,
                max,
                material: material.clone(),
                texture: *texture,
            })
        }
        Command::Lift(t) => Outcome::Lift(target(t)?),
        Command::List => Outcome::List,
        Command::Kill(id) => Outcome::Kill(*id),
        Command::Place(pose) => Outcome::Place(*pose),
        Command::Size(size) => Outcome::Size(*size),
        Command::PaintEntity(painting) => Outcome::PaintEntity(painting.clone()),
        Command::Reshape { brush, to } => {
            let brush = target(brush)?;
            let [min, max] = place(to, true)?;
            Outcome::Edit(Edit::Reshape {
                brush,
                min,
                max,
                texture: None,
            })
        }
        Command::Move { brush, by } => {
            let b = target(brush)?;
            let by = Vec3::from_array(*by);
            Outcome::Edit(Edit::Reshape {
                brush: b,
                min: (Vec3::from_array(b[0]) + by).to_array(),
                max: (Vec3::from_array(b[1]) + by).to_array(),
                texture: None,
            })
        }
        Command::Cut {
            brush,
            hole,
            material,
        } => Outcome::Edit(Edit::Cut {
            brush: target(brush)?,
            hole: place(hole, false)?,
            material: material.clone(),
            texture: TextureSpec::default(),
        }),
        Command::Paint {
            brush,
            side,
            material,
            texture,
        } => {
            let side = match side {
                Some(side) => side.clone(),
                None => side_name(facing_of(look()?.normal)),
            };
            Outcome::Edit(Edit::Paint {
                brush: target(brush)?,
                side,
                material: material.clone(),
                texture: *texture,
            })
        }
    })
}

/// The visible brush under the crosshair.
fn look(world: &World, ray: View) -> Result<brush::Hit, String> {
    brush::hit(
        world,
        (ray.origin, ray.direction),
        LOOK_RANGE,
        brush::VISIBLE,
    )
    .ok_or_else(|| "no brush under the crosshair".to_owned())
}

/// The box a place names. At the crosshair: centred on the hit point along the surface
/// (snapped to the grid there), and from the brush side outward (`out`) or inward.
fn place(world: &World, view: View, place: &Place, out: bool) -> Result<Bounds, String> {
    let size = match place {
        Place::Bounds(b) => return Ok(*b),
        Place::AtLook(size) => Vec3::from_array(*size),
    };
    let hit = look(world, view)?;
    let facing = facing_of(hit.normal);
    let surface = brush::bounds(world, hit.brush)
        .map_or(hit.point[facing.axis], |b| brush::side_at(b, facing));
    let snap = |v: f32| match view.grid {
        g if g > 0. => (v / g).round() * g,
        _ => v,
    };
    let mut min = hit.point.map(snap) - size / 2.;
    let mut max = min + size;
    let axis = facing.axis;
    // Out of the surface by the size; a hole from a unit outside it (so it opens the face) to
    // the size deep.
    let (start, end) = if out {
        (surface, surface + facing.sign * size[axis])
    } else {
        (surface + facing.sign, surface - facing.sign * size[axis])
    };
    (min[axis], max[axis]) = (start.min(end), start.max(end));
    Ok([min.to_array(), max.to_array()])
}

/// The brush a target names.
fn index(world: &World, target: &Target, ray: View) -> Result<usize, String> {
    match target {
        Target::Look => look(world, ray).map(|hit| hit.brush),
        Target::Bounds(b) => brush::by_bounds(world, Aabb::from_bounds(*b))
            .ok_or_else(|| format!("no brush with bounds {}", show(*b))),
    }
}

/// Summaries of the brushes within `radius` of `at`, at most [`FIND_LIMIT`].
fn find(world: &World, at: [f32; 3], radius: f32) -> Vec<String> {
    let at = Vec3::from_array(at);
    let region = Aabb {
        min: at - Vec3::splat(radius),
        max: at + Vec3::splat(radius),
    };
    let found = brush::find(world, region);
    let mut lines: Vec<String> = found
        .iter()
        .take(FIND_LIMIT)
        .map(|&i| summary(world, i))
        .collect();
    if found.len() > FIND_LIMIT {
        lines.push(format!("... {} more", found.len() - FIND_LIMIT));
    }
    if lines.is_empty() {
        lines.push("no brush there".into());
    }
    lines
}

/// One line: index, size along x, y and z, bounds (as the commands take them) and contents.
pub fn summary(world: &World, index: usize) -> String {
    let b = brush::bounds(world, index).map(bounds_of);
    let contents = world.brushes.get(index).map_or(0, |b| b.contents);
    match b {
        Some(b) => {
            let [x, y, z] = [0, 1, 2].map(|a| tenth(b[1][a] - b[0][a]));
            let box_of = box_of(b, contents);
            format!("brush {index}  size {x} x {y} x {z}  {box_of}")
        }
        None => format!("brush {index}: not an axial brush  contents {contents:#x}"),
    }
}

/// What the brush commands name a brush by, and its contents.
fn box_of(b: Bounds, contents: u32) -> String {
    format!("bounds {}  contents {contents:#x}", show(b))
}

/// The summary, then one line per side; with a hit, the brush's size as seen from there and
/// where the hit is first (`at` names how it was aimed: "under the crosshair", "at that pixel").
pub fn info(world: &World, index: usize, hit: Option<(brush::Hit, &str)>) -> Vec<String> {
    let mut lines = match hit {
        Some((hit, at)) => seen(world, hit, at),
        None => vec![summary(world, index)],
    };
    lines.splice(1..1, made_by(world, index, hit.map(|(h, _)| h.point)));
    for side in brush::sides(world, index).unwrap_or_default() {
        let face = match side.face {
            Some((material, repeat)) if material != side.material => {
                format!("; face {material}, repeat {repeat:.1}")
            }
            Some((_, repeat)) => format!("; repeat {repeat:.1}"),
            None => "; no face".into(),
        };
        let material = if side.material.is_empty() {
            "(none)"
        } else {
            side.material.as_str()
        };
        lines.push(format!("  {} {material}{face}", side_name(side.facing)));
    }
    let own = brush::bounds(world, index).filter(|_| hit.is_some());
    lines.extend(own.map(|b| {
        let box_of = box_of(bounds_of(b), world.brushes[index].contents);
        format!("  {box_of}")
    }));
    lines
}

/// A brush as someone looking at it measures it: its size, the point aimed at in the world, and
/// the same point on the side it is on ([`Aabb::on_side`], as map files place things on a wall).
fn seen(world: &World, hit: brush::Hit, at: &str) -> Vec<String> {
    let brush = world.brushes.get(hit.brush);
    let index = hit.brush;
    let [x, y, z] = hit.point.to_array().map(tenth);
    let point = format!("  {at}: {x} {y} {z}, {:.0} units away", hit.distance);
    let Some(b) = brush.and_then(Aabb::enclosing) else {
        return vec![format!("brush {index}: no size"), point];
    };
    let size = (b.max - b.min).to_array().map(tenth);
    let side = facing_of(hit.normal);
    let [along, deep] = [size[1 - side.axis.min(1)], size[side.axis]];
    let high = size[2];
    // A sloped side has no corner to measure from: the box around the brush has.
    if brush.and_then(Aabb::of_brush).is_none() || hit.normal[side.axis].abs() < 0.999 {
        let [w, d, h] = size;
        let [x, y, z] = (hit.point - b.min).to_array().map(tenth);
        return vec![
            format!("brush {index}  not a box; around it {w} x {d} x {h} (x, y, z)"),
            point,
            format!("  from its lowest corner: {x} {y} {z}"),
        ];
    }
    let [right, up] = b.on_side(side, hit.point).to_array().map(tenth);
    let name = side_name(side);
    let (size, local) = match side.axis {
        2 => (
            format!("{} along x, {} along y, {high} thick", size[0], size[1]),
            format!("  on its {name} side: {right} along x, {up} along y from its lowest corner"),
        ),
        _ => (
            format!("{along} wide, {high} high, {deep} deep"),
            format!("  on its {name} side: {right} right, {up} up from its bottom left corner"),
        ),
    };
    vec![format!("brush {index}  {size}"), point, local]
}

/// To a tenth of a unit, and never `-0`.
pub fn tenth(v: f32) -> f32 {
    (v * 10.).round() / 10. + 0.
}

/// The part of a generator that made a brush (`World::provenance`), and where `point` lies in
/// that part's own frame: for a map extension's wall, along it from its low end and up from the
/// floor, the numbers its file uses.
pub fn made_by(world: &World, index: usize, point: Option<Vec3>) -> Option<String> {
    let part = modkit_core::Provenance::of(&world.provenance, index)?;
    let mut line = format!("  made by {}", part.path);
    if let (Some(frame), Some(point)) = (part.frame, point) {
        let [a, b] = frame.local(point);
        line += &format!(", the point at [{a:.0}, {b:.0}] in its frame");
    }
    Some(line)
}

/// The axis-aligned side a normal points along.
pub fn facing_of(normal: Vec3) -> Facing {
    let axis = (0..3)
        .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
        .unwrap_or(2);
    Facing {
        axis,
        sign: normal[axis].signum(),
    }
}

pub fn side_name(facing: Facing) -> String {
    format!(
        "{}{}",
        if facing.sign > 0. { '+' } else { '-' },
        ['x', 'y', 'z'][facing.axis]
    )
}

fn bounds_of(b: Aabb) -> Bounds {
    [b.min.to_array(), b.max.to_array()]
}

/// Bounds as the six numbers the commands take.
pub fn show(b: Bounds) -> String {
    let n: Vec<String> = b.iter().flatten().map(|v| format!("{}", v + 0.)).collect();
    n.join(" ")
}

struct Args<'a> {
    words: &'a [String],
}

impl Args<'_> {
    fn word(&mut self) -> Result<String, String> {
        let (first, rest) = self.words.split_first().ok_or(MISSING)?;
        self.words = rest;
        Ok(first.clone())
    }
    /// A path, or one with a look: `a/b?tint=160,60,50&opacity=1&gloss=0.2&glow=0`.
    fn material(&mut self) -> Result<String, String> {
        crate::material::named(&self.word()?)
    }
    fn entity(&mut self) -> Result<usize, String> {
        let id = self.word()?;
        id.parse().map_err(|_| format!("{id}: not an entity id"))
    }
    fn number(&mut self) -> Result<f32, String> {
        let word = self.word()?;
        word.parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{word}: not a number"))
    }
    fn optional_number(&mut self) -> Result<Option<f32>, String> {
        if self.words.is_empty() {
            return Ok(None);
        }
        self.number().map(Some)
    }
    fn point(&mut self) -> Result<[f32; 3], String> {
        Ok([self.number()?, self.number()?, self.number()?])
    }
    fn bounds(&mut self) -> Result<Bounds, String> {
        Ok([self.point()?, self.point()?])
    }
    /// A map brush (six numbers or `look`) or an entity (an id, then a side) with its paint.
    fn paint(&mut self) -> Result<Command, String> {
        let number = |word: Option<&String>| word.is_some_and(|w| w.parse::<f32>().is_ok());
        let entity = number(self.words.first()) && !number(self.words.get(1));
        let entity = entity.then(|| self.entity()).transpose()?;
        let brush = match entity {
            None => Some(self.target()?),
            Some(_) => None,
        };
        let side = self.word()?;
        let kept = self.words.first().is_some_and(|w| w == "-");
        let material = self.material()?;
        let material = (!kept).then_some(material);
        let texture = match self.optional_number()? {
            None => None,
            Some(repeat) => Some(TextureSpec {
                repeat,
                offset: [
                    self.optional_number()?.unwrap_or(0.),
                    self.optional_number()?.unwrap_or(0.),
                ],
                angle: 0.,
            }),
        };
        let look = side.eq_ignore_ascii_case("look");
        Ok(match (entity, brush) {
            (Some(entity), _) => {
                crate::edit::facings(&side)?;
                Command::PaintEntity(Painting {
                    entity,
                    side,
                    material,
                    texture,
                })
            }
            (None, brush) => Command::Paint {
                brush: brush.unwrap_or(Target::Look),
                side: (!look).then_some(side),
                material,
                texture,
            },
        })
    }
    fn place(&mut self) -> Result<Place, String> {
        if self
            .words
            .first()
            .is_some_and(|w| w.eq_ignore_ascii_case("@look"))
        {
            self.words = &self.words[1..];
            let size = self.point()?;
            if size.iter().any(|&s| s <= 0.) {
                return Err("@look: sizes above 0".into());
            }
            return Ok(Place::AtLook(size));
        }
        self.bounds().map(Place::Bounds)
    }
    fn target(&mut self) -> Result<Target, String> {
        if self
            .words
            .first()
            .is_some_and(|w| w.eq_ignore_ascii_case("look"))
        {
            self.words = &self.words[1..];
            return Ok(Target::Look);
        }
        self.bounds().map(Target::Bounds)
    }
}
