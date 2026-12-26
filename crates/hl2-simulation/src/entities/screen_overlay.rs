//! `env_screenoverlay` (Source SDK `game/server/env_screenoverlay.cpp`, C_EnvScreenOverlay): up to
//! ten materials, one after the other over the player's whole view. Kleiner's teleporter shows
//! where it throws the player with them.

use super::inputs::Delivery;
use super::Scene;
use modkit_core::Entity;

/// MAX_SCREEN_OVERLAYS.
const MOST: usize = 10;

/// The view's overlay: whose it is, from which of its materials on, and since when.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    entity: usize,
    first: usize,
    since: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ScreenOverlays {
    /// The overlay that was started last and not stopped since (m_bIsActive).
    active: Option<usize>,
    shown: Option<Shown>,
}

fn material(entity: &Entity, index: usize) -> Option<&str> {
    let name = entity.get(&format!("OverlayName{}", index + 1))?.trim();
    (index < MOST && !name.is_empty()).then_some(name)
}

/// The materials that an overlay can show.
pub fn materials(entity: &Entity) -> impl Iterator<Item = &str> {
    let own = entity.class() == "env_screenoverlay";
    (0..if own { MOST } else { 0 }).map_while(|index| material(entity, index))
}

impl ScreenOverlays {
    /// StartOverlays, StopOverlays, SwitchOverlay.
    fn input(&mut self, id: usize, entity: &Entity, input: &str, value: &str, now: f64) -> bool {
        let show = |first: usize| {
            material(entity, first).map(|_| Shown {
                entity: id,
                first,
                since: now,
            })
        };
        match input {
            "startoverlays" => {
                if let Some(first) = show(0) {
                    self.active = Some(id);
                    // The client leaves the material that is on the view until it is stopped.
                    self.shown.get_or_insert(first);
                }
            }
            "stopoverlays" => {
                if self.active == Some(id) {
                    (self.active, self.shown) = (None, None);
                }
            }
            "switchoverlay" => {
                let number: i32 = value.trim().parse().unwrap_or(0);
                if let Some(next) = show((number - 1).unsigned_abs() as usize) {
                    self.shown = Some(next);
                }
            }
            _ => return false,
        }
        true
    }

    /// The material over the view at `now`. Each has its time, -1 for ever, and the last one
    /// stays until StopOverlays.
    pub fn material<'a>(&self, entities: &'a [Entity], now: f64) -> Option<&'a str> {
        let Shown {
            entity,
            first,
            since,
        } = self.shown.as_ref()?;
        let entity = entities.get(*entity)?;
        let (mut index, mut until) = (*first, *since);
        loop {
            let time = entity.get(&format!("OverlayTime{}", index + 1));
            let time = time.and_then(|t| t.trim().parse::<f64>().ok());
            // The keys' default, when the map gives no time, is none at all.
            let time = time.unwrap_or(0.);
            until += time;
            if time == -1. || until >= now || material(entity, index + 1).is_none() {
                return material(entity, index);
            }
            index += 1;
        }
    }
}

pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    let (now, value) = (scene.time, d.pending.parameter.as_str());
    let overlays = &mut scene.parts.overlays;
    overlays.input(d.id, d.entity, d.input, value, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay(pairs: &[(&str, &str)]) -> Entity {
        let class = [("classname", "env_screenoverlay")];
        let pairs = class.iter().chain(pairs);
        Entity {
            properties: pairs.map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    #[test]
    fn overlays_follow_each_other_until_they_are_stopped() {
        let entities = [
            overlay(&[("OverlayName1", "kleiner"), ("OverlayTime1", "-1")]),
            overlay(&[
                ("OverlayName1", "a"),
                ("OverlayTime1", "2"),
                ("OverlayName2", "b"),
                ("OverlayTime2", "1"),
            ]),
        ];
        assert_eq!(materials(&entities[1]).collect::<Vec<_>>(), ["a", "b"]);
        let mut overlays = ScreenOverlays::default();
        let mut send = |id: usize, input: &str, at: f64, look: f64| {
            assert!(overlays.input(id, &entities[id], input, "2", at));
            overlays.material(&entities, look).map(str::to_owned)
        };
        assert_eq!(
            send(0, "startoverlays", 1., 90.).as_deref(),
            Some("kleiner")
        );
        assert_eq!(send(1, "stopoverlays", 2., 2.).as_deref(), Some("kleiner"));
        assert_eq!(send(0, "stopoverlays", 3., 3.), None);
        assert_eq!(send(1, "startoverlays", 4., 5.9).as_deref(), Some("a"));
        assert_eq!(send(1, "startoverlays", 5., 6.1).as_deref(), Some("b"));
        assert_eq!(send(1, "startoverlays", 5., 60.).as_deref(), Some("b"));
        assert_eq!(send(1, "stopoverlays", 61., 61.), None);
        assert_eq!(send(1, "switchoverlay", 62., 62.).as_deref(), Some("b"));
    }
}
