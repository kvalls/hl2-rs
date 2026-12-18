//! The `brush` command grammar, shared by every console that offers it: words in, a query or an
//! [`Edit`] out. A brush is named by its bounds (six numbers) or `look`, the brush under the
//! player's crosshair; `look` as a side is the side the crosshair is on.
//!
//! ```text
//! brush find <x y z> [radius]               brushes near a point
//! brush info <brush>                        bounds, contents, side materials and texture
//! brush look                                info for the brush under the crosshair
//! brush add <x0 y0 z0 x1 y1 z1> <material> [repeat]
//! brush remove <brush>
//! brush reshape <brush> <x0 y0 z0 x1 y1 z1>
//! brush move <brush> <dx dy dz>
//! brush cut <brush> <x0 y0 z0 x1 y1 z1> <material>
//! brush paint <brush> <side|look> <material|-> [repeat [offset u v]]
//! ```

use crate::brush;
use crate::edit::{Bounds, Edit, TextureSpec};
use crate::geometry::{Aabb, Facing};
use glam::Vec3;
use modkit_core::World;

/// How far `look` reaches.
pub const LOOK_RANGE: f32 = 8192.;
/// Most brushes `find` lists.
const FIND_LIMIT: usize = 24;

pub const USAGE: &str = "brush find <x y z> [radius] | info <brush> | look | add <box> <material> [repeat] | remove <brush> | reshape <brush> <box> | move <brush> <dx dy dz> | cut <brush> <box> <material> | paint <brush> <side|look> <material|-> [repeat [u v]]; <brush> is a box (6 numbers) or look";

/// A brush by bounds or the one under the crosshair.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Bounds(Bounds),
    Look,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Find {
        at: [f32; 3],
        radius: f32,
    },
    Info(Target),
    Add {
        bounds: Bounds,
        material: String,
        texture: TextureSpec,
    },
    Remove(Target),
    Reshape {
        brush: Target,
        to: Bounds,
    },
    Move {
        brush: Target,
        by: [f32; 3],
    },
    Cut {
        brush: Target,
        hole: Bounds,
        material: String,
    },
    Paint {
        brush: Target,
        /// `None`: the side under the crosshair.
        side: Option<String>,
        material: Option<String>,
        texture: Option<TextureSpec>,
    },
}

/// Where the player looks from and toward.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

/// What a command comes to once the world is at hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Lines to print; the world does not change.
    Report(Vec<String>),
    Edit(Edit),
}

impl Command {
    /// Whether it changes the map (and so is stored and reloads it).
    pub fn edits(&self) -> bool {
        !matches!(self, Command::Find { .. } | Command::Info(_))
    }
}

/// Parses the words after `brush`.
pub fn parse(words: &[String]) -> Result<Command, String> {
    let (op, rest) = words.split_first().ok_or(USAGE)?;
    let mut args = Args { words: rest };
    let command = match op.to_ascii_lowercase().as_str() {
        "find" => {
            let at = args.point()?;
            let radius = args.optional_number()?.unwrap_or(64.);
            Command::Find { at, radius }
        }
        "info" => Command::Info(args.target()?),
        "look" => Command::Info(Target::Look),
        "add" => Command::Add {
            bounds: args.bounds()?,
            material: args.word()?,
            texture: TextureSpec {
                repeat: args.optional_number()?.unwrap_or(128.),
                offset: [0.; 2],
            },
        },
        "remove" | "delete" => Command::Remove(args.target()?),
        "reshape" | "resize" => Command::Reshape {
            brush: args.target()?,
            to: args.bounds()?,
        },
        "move" => Command::Move {
            brush: args.target()?,
            by: args.point()?,
        },
        "cut" => Command::Cut {
            brush: args.target()?,
            hole: args.bounds()?,
            material: args.word()?,
        },
        "paint" => {
            let brush = args.target()?;
            let side = args.word()?;
            let material = args.word()?;
            let texture = match args.optional_number()? {
                None => None,
                Some(repeat) => {
                    let u = args.optional_number()?.unwrap_or(0.);
                    let v = args.optional_number()?.unwrap_or(0.);
                    Some(TextureSpec {
                        repeat,
                        offset: [u, v],
                    })
                }
            };
            Command::Paint {
                brush,
                side: (!side.eq_ignore_ascii_case("look")).then_some(side),
                material: (material != "-").then_some(material),
                texture,
            }
        }
        _ => return Err(USAGE.into()),
    };
    if !args.words.is_empty() {
        return Err(format!("brush {op}: unexpected {}", args.words.join(" ")));
    }
    Ok(command)
}

/// Turns a command into a report or an edit against the current world.
pub fn resolve(command: &Command, world: &World, ray: Ray) -> Result<Outcome, String> {
    let look = || look(world, ray);
    let target = |t: &Target| -> Result<Bounds, String> {
        let index = index(world, t, ray)?;
        brush::bounds(world, index)
            .map(bounds_of)
            .ok_or_else(|| format!("brush {index}: not an axial brush"))
    };
    Ok(match command {
        Command::Find { at, radius } => Outcome::Report(find(world, *at, *radius)),
        Command::Info(t) => {
            let hit = matches!(t, Target::Look).then(|| look().ok()).flatten();
            Outcome::Report(info(world, index(world, t, ray)?, hit))
        }
        Command::Add {
            bounds,
            material,
            texture,
        } => Outcome::Edit(Edit::Add {
            min: bounds[0],
            max: bounds[1],
            material: material.clone(),
            sides: Default::default(),
            texture: *texture,
        }),
        Command::Remove(t) => Outcome::Edit(Edit::Remove { brush: target(t)? }),
        Command::Reshape { brush, to } => Outcome::Edit(Edit::Reshape {
            brush: target(brush)?,
            min: to[0],
            max: to[1],
            texture: None,
        }),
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
            hole: *hole,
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
fn look(world: &World, ray: Ray) -> Result<brush::Hit, String> {
    brush::hit(
        world,
        (ray.origin, ray.direction),
        LOOK_RANGE,
        brush::VISIBLE,
    )
    .ok_or_else(|| "no brush under the crosshair".to_owned())
}

/// The brush a target names.
fn index(world: &World, target: &Target, ray: Ray) -> Result<usize, String> {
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

/// One line: index, bounds and contents.
pub fn summary(world: &World, index: usize) -> String {
    let b = brush::bounds(world, index).map(bounds_of);
    let contents = world.brushes.get(index).map_or(0, |b| b.contents);
    match b {
        Some(b) => format!("brush {index} {} contents {contents:#x}", show(b)),
        None => format!("brush {index}: not an axial brush"),
    }
}

/// The summary, then one line per side; with a hit, where it was.
pub fn info(world: &World, index: usize, hit: Option<brush::Hit>) -> Vec<String> {
    let mut lines = vec![summary(world, index)];
    if let Some(hit) = hit {
        lines.push(format!(
            "  under the crosshair: side {}, {:.0} units away",
            side_name(facing_of(hit.normal)),
            hit.distance
        ));
    }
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
    lines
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
    let n: Vec<String> = b.iter().flatten().map(|v| format!("{v}")).collect();
    n.join(" ")
}

struct Args<'a> {
    words: &'a [String],
}

impl Args<'_> {
    fn word(&mut self) -> Result<String, String> {
        let (first, rest) = self.words.split_first().ok_or(USAGE)?;
        self.words = rest;
        Ok(first.clone())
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
