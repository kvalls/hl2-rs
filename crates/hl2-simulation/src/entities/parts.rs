//! What some NPCs move beside their animation: the parts of machines, over their models' pose
//! parameters, and a vortigaunt's charges; and what the triggers the player looks from know.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct MovingParts {
    /// Scanners' faceplates, tails, dynamos and flaps.
    pub scanners: BTreeMap<usize, crate::ai::scanner::pose::Pose>,
    /// Where Combine cameras' lenses are turned.
    pub cameras: BTreeMap<usize, crate::ai::combine_camera::Aim>,
    /// The helicopters, whose rudders turn with them.
    pub helicopters: crate::ai::attack_helicopter::fleet::Fleet,
    /// The APCs' weapons and gunners.
    pub apcs: crate::apc::yard::Yard,
    /// Models whose gun a func_tank turns.
    pub guns: BTreeMap<usize, crate::func_tank::GunPose>,
    /// Each manhack's panels, in degrees (`ai::manhack::PANELS`).
    pub manhack_panels: BTreeMap<usize, [f32; 4]>,
    /// Vehicles' gauges and steering.
    pub vehicles: BTreeMap<usize, crate::vehicles::airboat::looks::Looks>,
    /// Cars' wheels, steering and guns.
    pub cars: BTreeMap<usize, crate::vehicles::driven::CarLooks>,
    /// The trigger_looks the player stands in, and his view.
    pub looks: super::look_triggers::Looks,
    /// The vortigaunts that charge a suit.
    pub(super) charging: super::charging::Charging,
}
