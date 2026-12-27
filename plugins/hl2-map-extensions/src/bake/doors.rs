//! Light through doors. A map file's door stands closed in the plain light. What comes more with it
//! open is a layer of its own, and another for each circuit whose lamps shine through it. Light
//! adds up, so such parts give any state of the doors: for two in a row, what comes through both
//! is a part more. Only pairs are followed: a third door stays closed.

use super::layers::{Key, Parts};
use super::page::{Normals, Texel};
use super::{Gather, Handed, LOOKS, Lit, SETTLED, Weights, add, in_parallel, level};
use crate::circuits;
use glam::Vec3;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// Light through two doors that is nowhere more than this is left out.
const PAIR_SHOWS: f32 = 0.02;
/// Less than this is none at all.
const NONE: f32 = 1e-4;
/// How often it may pass between new faces.
const BOUNCES: usize = 16;

/// The doors that are open, all others being closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Open([Option<u16>; 2]);

impl Open {
    pub(super) const NO: Self = Self([None; 2]);

    /// With one more, if that is not too many.
    pub(super) fn with(self, door: u16) -> Option<Self> {
        match self.0 {
            [None, _] => Some(Self([Some(door), None])),
            [Some(a), None] => Some(Self([Some(a.min(door)), Some(a.max(door))])),
            _ => None,
        }
    }
    pub(super) fn has(self, door: u16) -> bool {
        self.0.contains(&Some(door))
    }
    pub(super) fn doors(self) -> impl Iterator<Item = u16> {
        self.0.into_iter().flatten()
    }
    fn within(self, other: Self) -> bool {
        self.doors().all(|door| other.has(door))
    }
    fn count(self) -> usize {
        self.doors().count()
    }
}

/// The names of the doors that let no light through when closed, by number. The leaves of a
/// double door share theirs.
#[derive(Default)]
pub(super) struct Doors(Vec<String>);

impl Doors {
    pub(super) fn of(entities: &[Entity]) -> Self {
        let mut names = Vec::<String>::new();
        for name in entities.iter().filter_map(circuits::door) {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
        }
        Self(names)
    }
    pub(super) fn number(&self, entity: &Entity) -> Option<u16> {
        let name = circuits::door(entity)?;
        let place = self.0.iter().position(|n| n == name);
        place.map(|n| n as u16)
    }
    pub(super) fn count(&self) -> usize {
        self.0.len()
    }
    fn named(&self, name: &str) -> Option<u16> {
        self.0.iter().position(|n| n == name).map(|n| n as u16)
    }
}

/// The styles of the layers.
pub(super) struct Numbers {
    known: BTreeMap<Key, u16>,
    /// The first that the world has no entity for, and the next to give.
    first: u16,
    next: u16,
    doors: Doors,
}

impl Numbers {
    pub(super) fn of(world: &World) -> Self {
        let doors = Doors::of(&world.entities);
        let known = world.entities.iter().filter_map(|e| {
            let (names, of) = circuits::passage(e)?;
            let mut open = Open::NO;
            for name in names {
                open = open.with(doors.named(name)?)?;
            }
            Some((Key { of, open }, circuits::style(e)?))
        });
        let first = circuits::next_style(&world.entities);
        Self {
            known: known.collect(),
            first,
            next: first,
            doors,
        }
    }

    pub(super) fn style(&mut self, key: Key) -> u16 {
        if key.open == Open::NO {
            return key.of;
        }
        *self.known.entry(key).or_insert_with(|| {
            self.next += 1;
            self.next - 1
        })
    }

    /// The layers of steady light the world has.
    pub(super) fn steady(&self) -> BTreeMap<u16, Open> {
        let steady = self.known.iter().filter(|(key, _)| key.of == 0);
        steady.map(|(key, style)| (*style, key.open)).collect()
    }

    /// How bright a layer must be somewhere to be kept, of one through two doors.
    pub(super) fn enough(&self, style: u16) -> Option<f32> {
        let mut pairs = self.known.iter().filter(|(key, _)| key.open.count() == 2);
        pairs.any(|(_, s)| *s == style).then_some(PAIR_SHOWS)
    }

    /// How many pairs of doors let through only what is too little to see, of those that had no
    /// layer before.
    pub(super) fn faint(&self, steady: &[Open], used: impl Fn(u16) -> bool) -> usize {
        let pairs = self.known.iter().filter(|(key, _)| key.open.count() == 2);
        let mut seen: BTreeMap<Open, bool> = steady.iter().map(|o| (*o, false)).collect();
        for (key, style) in pairs {
            *seen.entry(key.open).or_default() |= *style < self.first || used(*style);
        }
        seen.values().filter(|used| !**used).count()
    }

    /// The entities for the styles in use that have none.
    pub(super) fn passages(&self, used: impl Fn(u16) -> bool) -> Vec<Entity> {
        let new = self.known.iter();
        let new = new.filter(|(_, style)| **style >= self.first && used(**style));
        new.map(|(key, style)| {
            let names = key
                .open
                .doors()
                .map(|d| self.doors.0[usize::from(d)].as_str());
            circuits::passes(&names.collect::<Vec<_>>(), key.of, *style)
        })
        .collect()
    }
}

impl Lit {
    /// Door paths that can contribute even when there are no new faces. A look
    /// crossing two doors also sees the first door open with the second shut.
    fn paths(&self) -> Vec<Open> {
        let mut paths = Vec::new();
        let mut note = |open: Open| {
            if !paths.contains(&open) {
                paths.push(open);
            }
        };
        self.through.iter().for_each(|(open, _)| note(*open));
        for crossing in &self.crossings {
            let past = crossing.doors.into_iter().flatten();
            let past = past.fold(Open::NO, |all, door| {
                let path = all.with(door).unwrap_or(all);
                note(path);
                path
            });
            for (known, _) in crossing.hits.iter().flat_map(|hit| &hit.known) {
                note(*known);
                for (a, b) in past
                    .doors()
                    .flat_map(|a| known.doors().map(move |b| (a, b)))
                {
                    let both = Open::NO.with(a).and_then(|open| open.with(b));
                    both.filter(|_| a != b).into_iter().for_each(&mut note);
                }
            }
        }
        paths
    }
}

/// A look that ends at a closed door: what comes from there, and what then with that door open,
/// and with the next one open too if it ends at one again.
pub(super) struct Crossing {
    look: u16,
    doors: [Option<u16>; 2],
    hits: Vec<Handed>,
}

impl Crossing {
    pub(super) fn new(
        look: usize,
        shut: Handed,
        door: u16,
        open: impl Fn(Open) -> (Handed, Option<u16>),
    ) -> Self {
        let first = Open([Some(door), None]);
        let (one, next) = open(first);
        let mut hits = vec![shut, one];
        if let Some(both) = next.and_then(|next| first.with(next)) {
            hits.push(open(both).0);
        }
        Self {
            look: look as u16,
            doors: [Some(door), next],
            hits,
        }
    }

    /// What the look ends at with these open.
    fn hit(&self, open: Open) -> &Handed {
        let passed = self.doors.iter().map_while(|d| d.filter(|d| open.has(*d)));
        &self.hits[passed.count().min(self.hits.len() - 1)]
    }
}

/// The settled light of the new faces: with every door closed, and what more there is with some
/// open than with fewer of these.
pub(super) struct Solved {
    pub(super) shut: Vec<Vec3>,
    /// None for a pair whose light on new faces is too little to follow.
    pub(super) open: Vec<(Open, Vec<Vec3>)>,
    /// The pairs of doors that let too little through to see.
    pub(super) faint: Vec<Open>,
}

impl Solved {
    /// The same doors where there are no new faces.
    pub(super) fn without_new(&self) -> Self {
        let open = self.open.iter().map(|(open, _)| (*open, Vec::new()));
        Self {
            shut: Vec::new(),
            open: open.collect(),
            faint: Vec::new(),
        }
    }

    /// The parts of the light there is with these open.
    fn parts(&self, open: Open) -> Vec<(Open, &[Vec3])> {
        let own = self.open.iter();
        let own = own.filter(|(o, light)| o.within(open) && !light.is_empty());
        let own = own.map(|(o, light)| (*o, &light[..]));
        [(Open::NO, &self.shut[..])]
            .into_iter()
            .chain(own)
            .collect()
    }
}

impl Gather<'_> {
    pub(super) fn solved(&self, lit: &[Lit], shines: &[Option<f32>], shut: Vec<Vec3>) -> Solved {
        let count = self.scene.doors() as u16;
        let mut solved = Solved {
            shut,
            open: Vec::new(),
            faint: Vec::new(),
        };
        for door in 0..count {
            let open = Open([Some(door), None]);
            let (light, _) = self.more_everywhere(lit, shines, (&solved, open), NONE);
            solved.open.push((open, light));
        }
        for a in 0..count {
            for b in a + 1..count {
                let open = Open([Some(a), Some(b)]);
                let (light, most) = self.more_everywhere(lit, shines, (&solved, open), PAIR_SHOWS);
                let follow = most > PAIR_SHOWS;
                if !follow && most > NONE {
                    solved.faint.push(open);
                }
                // The map's own faces may still have more of it.
                let light = if follow { light } else { Vec::new() };
                solved.open.push((open, light));
            }
        }
        solved
    }

    /// What more light new faces have with these doors open than with fewer of them, and the most
    /// of it before it is passed on. No more than `enough` is not followed.
    fn more_everywhere(
        &self,
        lit: &[Lit],
        shines: &[Option<f32>],
        (solved, open): (&Solved, Open),
        enough: f32,
    ) -> (Vec<Vec3>, f32) {
        let parts = solved.parts(open);
        let up = Weights {
            normals: [Vec3::Z; 4],
            scale: [1. / LOOKS as f32; 4],
        };
        let all: Vec<_> = lit.iter().zip(shines).collect();
        let takes = |own: Option<f32>| 1. - own.unwrap_or(0.).min(1.);
        let first = in_parallel(&all, |(lit, own)| {
            self.enters(lit, &up, (&parts, open))[0] * takes(**own)
        });
        let most = first
            .iter()
            .map(|l| l.abs().max_element())
            .fold(0., f32::max);
        if most <= enough {
            return (vec![Vec3::ZERO; lit.len()], most);
        }
        let mut light = first.clone();
        let all: Vec<_> = all.iter().zip(&first).collect();
        for _ in 0..BOUNCES {
            let next = in_parallel(&all, |((lit, own), first)| {
                **first + passed(lit, &light, open) / LOOKS as f32 * takes(**own)
            });
            let change = next.iter().zip(&light);
            let change = change.map(|(a, b)| (*a - *b).abs().max_element());
            let change = change.fold(0., f32::max);
            light = next;
            if change < SETTLED {
                break;
            }
        }
        (light, most)
    }

    /// What more comes to a texel straight through these doors, with the light that all is known
    /// to have.
    fn enters(
        &self,
        lit: &Lit,
        weights: &Weights,
        (parts, open): (&[(Open, &[Vec3])], Open),
    ) -> Texel {
        let straight = lit.through.iter().find(|(o, _)| *o == open);
        let mut sum = straight.map_or_else(Texel::default, |(_, light)| *light);
        for crossing in lit
            .crossings
            .iter()
            .filter(|c| c.doors[0].is_some_and(|d| open.has(d)))
        {
            let with = |state: Open| {
                let hit = crossing.hit(state);
                let known = hit.known.iter().filter(|(o, _)| o.within(state));
                let known = known.map(|(_, light)| *light).sum::<Vec3>();
                let parts = parts.iter().filter(|(o, _)| o.within(state));
                let new = hit.open.map_or(Vec3::ZERO, |(texel, reflects)| {
                    parts.map(|(_, light)| light[texel as usize]).sum::<Vec3>() * reflects
                });
                hit.light + known + new
            };
            // More than with each of them alone, which counts what there is with none twice.
            let fewer = open.doors().map(|door| {
                let others = open.doors().find(|d| *d != door);
                with(Open([others, None]))
            });
            let mut more = with(open) - fewer.sum::<Vec3>();
            if open.count() == 2 {
                more += with(Open::NO);
            }
            // The plain look has this of the closed door already.
            let shut = crossing.hits[0].known.iter().filter(|(o, _)| *o == open);
            more -= shut.map(|(_, light)| *light).sum::<Vec3>();
            add(
                &mut sum,
                more,
                weights,
                self.looks[usize::from(crossing.look)],
            );
        }
        sum
    }

    /// The layers of steady light that a texel has through doors, over its light with all closed.
    pub(super) fn through(
        &self,
        lit: &Lit,
        normals: &Normals,
        solved: &Solved,
        shut: &Texel,
    ) -> Parts {
        if solved.open.is_empty() {
            return Parts::new();
        }
        let weights = self.weights(normals);
        let mut raw = Vec::<(Open, Texel)>::new();
        let paths = lit.paths();
        for (open, own) in &solved.open {
            if own.is_empty() && !paths.contains(open) {
                continue;
            }
            let parts = solved.parts(*open);
            // `own` counts in what is seen through the doors, and in what is seen anyway.
            let mut light = self.enters(lit, &weights, (&parts, *open));
            if !own.is_empty() {
                for (look, handed) in handed_on(lit, own, *open, false) {
                    add(&mut light, handed, &weights, self.looks[usize::from(look)]);
                }
            }
            if light.iter().any(|l| *l != Vec3::ZERO) {
                raw.push((*open, light));
            }
        }
        let whole = |open: Open| {
            let parts = raw.iter().filter(|(o, _)| o.within(open));
            level(parts.fold(*shut, |sum, (_, more)| plus(sum, more, 1.)))
        };
        let layer = |(open, _): &(Open, Texel)| {
            let mut light = whole(*open);
            for door in open.doors() {
                let others = open.doors().find(|d| *d != door);
                light = plus(light, &whole(Open([others, None])), -1.);
            }
            if open.count() == 2 {
                light = plus(light, &whole(Open::NO), 1.);
            }
            (Key { of: 0, open: *open }, light)
        };
        raw.iter().map(layer).collect()
    }
}

fn plus(a: Texel, b: &Texel, by: f32) -> Texel {
    std::array::from_fn(|k| a[k] + b[k] * by)
}

/// What new faces hand to a texel of the light they have more with these doors open: by look.
/// `seen`: through the doors too, else only where `enters` does not count it.
fn handed_on<'a>(
    lit: &'a Lit,
    light: &'a [Vec3],
    open: Open,
    seen: bool,
) -> impl Iterator<Item = (u16, Vec3)> + 'a {
    let plain = lit
        .open
        .iter()
        .map(|&(look, texel, r)| (look, light[texel as usize] * r));
    let crossed = lit.crossings.iter();
    let crossed = crossed.filter(move |c| c.doors[0].is_some_and(|d| open.has(d)));
    let crossed = crossed.map(move |c| {
        let of = |hit: &Handed| hit.open.map_or(Vec3::ZERO, |(t, r)| light[t as usize] * r);
        let beyond = if seen { of(c.hit(open)) } else { Vec3::ZERO };
        (c.look, beyond - of(&c.hits[0]))
    });
    plain.chain(crossed)
}

fn passed(lit: &Lit, light: &[Vec3], open: Open) -> Vec3 {
    handed_on(lit, light, open, true)
        .map(|(_, light)| light)
        .sum()
}
