//! Light through doors in play: how far each door is open is how much its layers of light count.

use crate::circuits;
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};

/// How far a leaf is open, from 0 to 1, or that it is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Leaf {
    Open(f32),
    Gone,
}

/// The share a style is worth of the second one.
type Share = (u16, u16, f32);

/// An entity, and whether it was gone when last seen.
type Seen = (usize, bool);

/// The light that comes through some doors.
struct Layer {
    style: u16,
    /// The style of its lamps.
    of: u16,
    doors: Vec<usize>,
    marker: Seen,
}

#[derive(Default)]
pub(crate) struct DoorLight {
    /// The leaves of each door.
    doors: Vec<Vec<Seen>>,
    open: Vec<f32>,
    layers: Vec<Layer>,
    shares: Vec<Share>,
}

impl DoorLight {
    /// The doors and layers of a map just loaded or, with those there were `before`, changed. A
    /// leaf that the change took out or replaced is no door left open; one broken in play and not
    /// replaced still is.
    pub(crate) fn of(world: &World, before: Option<&Self>, leaf: impl Fn(usize) -> Leaf) -> Self {
        let gone = |id: usize| leaf(id) == Leaf::Gone;
        let mut own = Self::default();
        let mut names = Vec::<&str>::new();
        for (id, doors, of, style) in markers(world, before, &gone) {
            let mut number = |name| {
                let known = names.iter().position(|n| *n == name);
                known.unwrap_or_else(|| {
                    names.push(name);
                    names.len() - 1
                })
            };
            own.layers.push(Layer {
                style,
                of,
                doors: doors.into_iter().map(&mut number).collect(),
                marker: (id, gone(id)),
            });
        }
        if names.is_empty() {
            return own;
        }
        let mut leaves = BTreeMap::<&str, Vec<Seen>>::new();
        for (id, e) in world.entities.iter().enumerate() {
            if let Some(name) = circuits::door(e) {
                leaves.entry(name).or_default().push((id, gone(id)));
            }
        }
        let was = |id: usize| {
            let mut leaves = before.into_iter().flat_map(|b| b.doors.iter().flatten());
            leaves.find(|(leaf, _)| *leaf == id).map(|(_, gone)| *gone)
        };
        own.doors = (names.into_iter())
            .map(|name| {
                let mut leaves = leaves.remove(name).unwrap_or_default();
                let replaced =
                    before.is_some() && leaves.iter().any(|(id, gone)| !gone && was(*id).is_none());
                let broken = |id| before.is_none() || !replaced && was(id) == Some(true);
                leaves.retain(|(id, gone)| !gone || broken(*id));
                leaves
            })
            .collect();
        own.open.resize(own.doors.len(), 0.);
        own.shares.reserve(own.layers.len());
        own
    }

    /// The shares of the layers as the doors stand now, if there are any layers. No door that
    /// stands still costs more than a look at it.
    pub(crate) fn shares(&mut self, leaf: impl Fn(usize) -> Leaf) -> Option<&[Share]> {
        if self.layers.is_empty() {
            return None;
        }
        let open = |leaves: &mut Vec<Seen>| {
            let count = leaves.len().max(1) as f32;
            let each = leaves.iter_mut().map(|(id, gone)| {
                let state = leaf(*id);
                *gone = state == Leaf::Gone;
                match state {
                    Leaf::Open(share) => share,
                    Leaf::Gone => 1.,
                }
            });
            each.sum::<f32>() / count
        };
        let mut changed = self.shares.is_empty();
        for (last, now) in self.open.iter_mut().zip(self.doors.iter_mut().map(open)) {
            changed |= *last != now;
            *last = now;
        }
        for layer in &mut self.layers {
            layer.marker.1 = leaf(layer.marker.0) == Leaf::Gone;
        }
        if !changed {
            return Some(&self.shares);
        }
        self.shares.clear();
        for layer in &self.layers {
            let share = layer.doors.iter().map(|d| self.open[*d]).product();
            self.shares.push((layer.style, layer.of, share));
        }
        Some(&self.shares)
    }
}

/// The entities of the layers there are: their doors, the style of their lamps and their own. One
/// removed in play still has its light on the faces, unless a change gave its style to another.
fn markers<'w>(
    world: &'w World,
    before: Option<&DoorLight>,
    gone: &impl Fn(usize) -> bool,
) -> Vec<(usize, Vec<&'w str>, u16, u16)> {
    let all = world.entities.iter().enumerate();
    let live = all.clone().filter(|(id, _)| !gone(*id));
    let live: BTreeSet<u16> = live.filter_map(|(_, e)| circuits::style(e)).collect();
    let was_gone = |id: usize| {
        let mut layers = before.into_iter().flat_map(|b| &b.layers);
        layers.any(|layer| layer.marker == (id, true))
    };
    all.filter_map(|(id, e)| {
        let ((doors, of), style) = circuits::passage(e).zip(circuits::style(e))?;
        let there = !gone(id) || was_gone(id) && !live.contains(&style);
        there.then_some((id, doors, of, style))
    })
    .collect()
}
