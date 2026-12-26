//! The graph of a model's transitions: its sequences begin and end on named nodes, poses such as
//! "standing_pistol", and some of them lead from one node to another.

use super::{Rig, Sequence};

impl Rig {
    /// The number of the node `name`, from 1 (0 is no node). The nodes of included models are one
    /// where their names are (virtualmodel_t::AppendTransitions).
    pub fn node(&mut self, name: &str) -> u16 {
        let known = |node: &String| node.eq_ignore_ascii_case(name);
        let at = self.nodes.iter().position(known).unwrap_or_else(|| {
            self.nodes.push(name.to_owned());
            self.nodes.len() - 1
        });
        u16::try_from(at + 1).unwrap_or(0)
    }

    /// The sequence that leads from where `from` ends to where `to` begins (FindTransitionSequence
    /// in the Source SDK's `animation.cpp`, forwards). `None`: `to` follows at once, because either
    /// of them is on no node, both are on the same one or no sequence links the two.
    pub fn transition(&self, from: &str, to: &str) -> Option<&str> {
        let nodes = |name: &str| {
            let named = |s: &&Sequence| s.name.eq_ignore_ascii_case(name);
            self.sequences.iter().find(named).map(|s| s.nodes)
        };
        let ((begins, ends), (goal, _)) = (nodes(from)?, nodes(to)?);
        if begins == 0 || goal == 0 || ends == goal {
            return None;
        }
        let links = self.sequences.iter().filter(|s| s.nodes == (ends, goal));
        links.min_by_key(|s| s.order).map(|s| s.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_on_another_node_is_reached_through_the_one_that_links_them() {
        let mut rig = Rig::default();
        let (standing, shooting) = (rig.node("standing_pistol"), rig.node("shooting_pistol"));
        assert_eq!((standing, shooting, rig.node("Standing_Pistol")), (1, 2, 1));
        let crouching = rig.node("crouching_pistol");
        let on = |name: &str, order, nodes| Sequence {
            nodes,
            ..Sequence::new(name, "", 1, order)
        };
        rig.sequences = vec![
            on("later", 9, (standing, shooting)),
            on("standtoshootpistol", 4, (standing, shooting)),
            on("run_hold_pistol", 1, (standing, standing)),
            on("pistolangryidle2", 2, (shooting, shooting)),
            on("crouch_idle_pistol", 3, (crouching, crouching)),
            on("run_aiming_pistol_all", 5, (0, 0)),
        ];
        let way = |from, to| rig.transition(from, to);
        assert_eq!(
            way("run_hold_pistol", "PistolAngryIdle2"),
            Some("standtoshootpistol")
        );
        assert_eq!(way("standtoshootpistol", "pistolangryidle2"), None);
        assert_eq!(way("run_aiming_pistol_all", "pistolangryidle2"), None);
        assert_eq!(way("pistolangryidle2", "run_hold_pistol"), None);
        assert_eq!(way("crouch_idle_pistol", "run_hold_pistol"), None);
        assert_eq!(way("unknown", "pistolangryidle2"), None);
    }
}
