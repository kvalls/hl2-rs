//! What some NPCs move beside their animation: the parts of machines, over their models' pose
//! parameters, and a vortigaunt's charges; what the triggers the player looks from know, and what
//! the map shows over his view and on its models.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct MovingParts {
    /// Scanners' faceplates, tails, dynamos and flaps.
    pub scanners: BTreeMap<usize, crate::ai::scanner::pose::Pose>,
    /// Where Combine cameras' lenses are turned.
    pub cameras: BTreeMap<usize, crate::ai::combine_camera::Aim>,
    /// The helicopters, whose rudders turn with them.
    pub helicopters: crate::ai::attack_helicopter::fleet::Fleet,
    /// The gunships, whose fins move with their flight.
    pub gunships: crate::ai::gunship::Wing,
    /// The striders, whose bodies hang lower or higher on their legs.
    pub striders: crate::ai::strider::pack::Pack,
    /// The dropships and their containers.
    pub dropships: crate::ai::dropship::squadron::Squadron,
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
    /// What lies over the player's whole view.
    pub overlays: super::screen_overlay::ScreenOverlays,
    /// Pictures on models that the map turns to another frame.
    pub material_frames: super::material_control::MaterialFrames,
    /// What the triggers of the ground know of it.
    pub(super) grounds: super::ground_triggers::Grounds,
    pub(super) hurt_points: super::hurt_points::HurtPoints,
    /// The trigger_playermovements that keep him from climbing steps.
    pub(super) no_steps: std::collections::BTreeSet<usize>,
    pub(super) litter: super::litter::Litter,
    /// The vortigaunts that charge a suit.
    pub(super) charging: super::charging::Charging,
}

impl MovingParts {
    /// The hits that hurt what they are meant for: nothing hurts a gunship yet, and a dropship
    /// passes them on.
    pub fn passed_on(
        &self,
        hits: Vec<crate::projectiles::Damage>,
    ) -> Vec<crate::projectiles::Damage> {
        self.dropships.passed_on(self.gunships.others(hits))
    }
}
