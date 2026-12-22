//! A scene MOVETO's style (SDK baseflex.cpp DetermineExpressionMoveActivity).
use super::{GoalBlockReason, MoveStyle};
use std::hash::{DefaultHasher, Hash, Hasher};

impl MoveStyle {
    /// Parameter 2's activity word: Walk or Run (empty walks), else the name of a sequence
    /// (alyx_greet04.vcd's "Walk_all_moderate"); a distance style may follow after a space
    /// (luggage_shove.vcd's "Walk Close_Distance_Once"). CrouchWalk and other activities are
    /// not modeled; no campaign scene uses them.
    pub fn parse(value: &str) -> Result<Self, GoalBlockReason> {
        let word = value.split_whitespace().next().unwrap_or("");
        match word.to_ascii_lowercase().as_str() {
            "" | "walk" | "act_walk" => Ok(Self::Walk),
            "run" | "act_run" => Ok(Self::Run),
            other if other == "crouchwalk" || other.starts_with("act_") => {
                Err(GoalBlockReason::UnsupportedStyle(value.to_owned()))
            }
            sequence => Ok(Self::custom(sequence)),
        }
    }
    /// The move with a named sequence. Every goal carries its style, so the name's hash
    /// stands for it; an actor's tracks are kept under the same style.
    pub fn custom(sequence: &str) -> Self {
        let mut hash = DefaultHasher::new();
        sequence.trim().to_lowercase().hash(&mut hash);
        Self::Custom(hash.finish())
    }
}
