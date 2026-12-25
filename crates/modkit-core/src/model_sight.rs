//! What looks and shots make of a studio model.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSight {
    /// The studio header's contents are CONTENTS_GRATE (chain-link fences, railings): looks and
    /// bullets pass, bodies do not.
    pub grate: bool,
    /// As a prop entity it is no cover from looks: too thin or too small
    /// (CBaseProp::CalculateBlockLOS), unless its prop_data has "blocklos".
    pub looked_past: bool,
}
