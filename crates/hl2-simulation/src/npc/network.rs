//! The node network as routes use it now, for whoever wants to show or measure it.
use super::{links, Controller, NavRestrictions};
use crate::ai_hull::{HullType, HULL_TYPES};
pub use source_assets::navigation::{Graph, Link, Node, NODE_AIR, NODE_CLIMB, NODE_GROUND};

/// How a link is travelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Ground,
    Jump,
    Climb,
    Fly,
}
impl Way {
    /// How `hull` travels a link: on foot when it can.
    pub fn of(link: &Link, hull: HullType) -> Option<Self> {
        let types = *link.accepted_move_types.get(hull.index())?;
        let ways = [
            (links::MOVE_GROUND, Self::Ground),
            (links::MOVE_CLIMB | links::MOVE_ADDED_CLIMB, Self::Climb),
            (links::MOVE_JUMP, Self::Jump),
            (links::MOVE_FLY, Self::Fly),
        ];
        let way = ways.into_iter().find(|(bits, _)| types & bits != 0);
        way.map(|(_, way)| way)
    }
    /// How the first hull that can travel a link does, a person's before the others.
    pub fn of_any(link: &Link) -> Option<(HullType, Self)> {
        (HULL_TYPES.into_iter()).find_map(|hull| Some((hull, Self::of(link, hull)?)))
    }
}

/// Whether routes take a link now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    Open,
    /// An NPC failed to move along it a moment ago (bits_LINK_STALE_SUGGESTED).
    Stale,
    /// Switched off (bits_LINK_OFF), or not usable at all.
    Off,
}

impl Controller {
    /// The graph routes are searched in: the map's, with what map files added.
    pub fn network(&self) -> Option<&Graph> {
        let extended = self.extension.as_ref().map(|e| &e.graph);
        extended.or(self.graph.as_ref())
    }
    /// The state of a link of `network`.
    pub fn link_state(&self, link: usize) -> LinkState {
        let NavRestrictions {
            unusable_links,
            off_links,
            ..
        } = &self.restrictions;
        if off_links.contains(&link) || unusable_links.contains(&link) {
            return LinkState::Off;
        }
        match self.stale.get(&link) {
            Some(&until) if until > self.clock => LinkState::Stale,
            _ => LinkState::Open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{graph, make_controller};
    use super::*;
    use glam::Vec3;

    #[test]
    fn links_tell_how_they_are_travelled_and_whether_they_are_open() {
        let points = [Vec3::ZERO, Vec3::X * 100., Vec3::X * 200.];
        let mut map = graph(&points, &[(0, 1), (1, 2)]);
        assert_eq!(
            Way::of_any(&map.links[0]),
            Some((HullType::Human, Way::Ground))
        );
        let types = &mut map.links[1].accepted_move_types;
        *types = [0; 10];
        assert_eq!(Way::of_any(&map.links[1]), None);
        for (bits, way) in [
            (1 | 2, Way::Ground),
            (2, Way::Jump),
            (4, Way::Fly),
            (8, Way::Climb),
            (0x80, Way::Climb),
        ] {
            map.links[1].accepted_move_types[HullType::Tiny.index()] = bits;
            let link = &map.links[1];
            assert_eq!(Way::of(link, HullType::Human), None);
            assert_eq!(Way::of_any(link), Some((HullType::Tiny, way)));
        }

        let mut controller = make_controller(Some(map));
        assert_eq!(controller.network().unwrap().links.len(), 2);
        controller.stale.insert(0, 4.);
        controller.restrictions.off_links.insert(1);
        assert_eq!(controller.link_state(0), LinkState::Stale);
        assert_eq!(controller.link_state(1), LinkState::Off);
        controller.clock = 4.;
        assert_eq!(controller.link_state(0), LinkState::Open);
    }
}
