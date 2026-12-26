//! `material_modify_control` (Source SDK `game/server/MaterialModifyControl.cpp`): sets a variable
//! of one of its parent's materials that has the MaterialModify proxy. The campaign's three set the
//! frame of a picture: the eye scanner's and the small teleporter's display in Kleiner's lab.

use super::inputs::Delivery;
use super::Scene;
use modkit_core::World;
use std::collections::BTreeMap;

/// The frame of a material's picture, by the model that wears it and the material's name.
#[derive(Clone, Debug, Default)]
pub struct MaterialFrames(BTreeMap<(usize, String), usize>);

fn plain(material: &str) -> String {
    let name = material.trim().to_ascii_lowercase().replace('\\', "/");
    let name = name.strip_prefix("materials/").unwrap_or(&name);
    name.strip_suffix(".vmt").unwrap_or(name).to_owned()
}

impl MaterialFrames {
    pub fn of(&self, model: usize, material: &str) -> Option<usize> {
        if self.0.is_empty() {
            return None;
        }
        self.0.get(&(model, plain(material))).copied()
    }

    fn set(&mut self, world: &World, control: usize, value: &str) -> bool {
        let entity = &world.entities[control];
        let variable = entity.get("materialVar").unwrap_or("");
        let parent = entity.get("parentname").filter(|name| !name.is_empty());
        let named = |name: &str| {
            let mut entities = world.entities.iter();
            entities.position(|e| {
                e.get("targetname")
                    .is_some_and(|t| t.eq_ignore_ascii_case(name))
            })
        };
        let Some(parent) = parent.and_then(named) else {
            return true;
        };
        if !variable.eq_ignore_ascii_case("$frame") {
            return false;
        }
        let frame = value.trim().parse::<f32>().unwrap_or(0.).max(0.) as usize;
        let material = plain(entity.get("materialName").unwrap_or(""));
        self.0.insert((parent, material), frame);
        true
    }
}

/// SetMaterialVar. The two that run by themselves (StartAnimSequence, StartFloatLerp) are not in:
/// no map sends them.
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    let frames = &mut scene.parts.material_frames;
    d.input == "setmaterialvar" && frames.set(d.world, d.id, &d.pending.parameter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    #[test]
    fn a_control_sets_the_frame_of_its_parents_material() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[("targetname", "scanner")]),
                entity(&[
                    ("parentname", "Scanner"),
                    ("materialVar", "$frame"),
                    ("materialName", "models/Lab/disp"),
                ]),
            ],
            ..Default::default()
        };
        let mut frames = MaterialFrames::default();
        assert_eq!(frames.of(0, "models/lab/disp"), None);
        assert!(frames.set(&world, 1, "3"));
        assert_eq!(frames.of(0, "materials/models/lab/disp.vmt"), Some(3));
        assert_eq!(frames.of(1, "models/lab/disp"), None);
        assert_eq!(frames.of(0, "models/lab/other"), None);
    }
}
