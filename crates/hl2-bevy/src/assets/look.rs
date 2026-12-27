//! A material's look ([`modkit_core::look`]) put on the material it starts from, once its
//! definition and textures are read.
use super::{
    MaterialData, envmap_select,
    self_illum::{Mode, SelfIllum},
};
use modkit_core::look;

/// Changes `material`, just read under `name`, as the look in its name says. What the material
/// cannot show is an error and left out.
pub(crate) fn apply(name: &str, material: &mut MaterialData, errors: &mut Vec<String>) {
    let Some(own) = look::of(name) else {
        return;
    };
    material.crack_material = crack(name, material);
    let refracts = material.refract.is_some();
    if let Some(tint) = own.tint {
        // A refraction is tinted in linear light, a texture before it is made linear.
        let by = match refracts {
            true => own.linear_tint().to_array(),
            false => tint.map(|c| f32::from(c) / 255.),
        };
        material.tint = std::array::from_fn(|i| material.tint[i] * by[i]);
    }
    if refracts {
        for (key, value) in [("opacity", own.opacity), ("glow", own.glow)] {
            if value.is_some() {
                errors.push(format!("{name}: a refracting material has no {key}"));
            }
        }
    } else {
        if let Some(opacity) = own.opacity {
            material.opacity *= opacity;
        }
        if look::is_see_through(name) {
            // What was drawn solid has no opacity in its texture, but perhaps a mask.
            material.solid_alpha =
                !material.translucent && !material.additive && material.alpha_cutoff.is_none();
            // Holes would be drawn whole or not at all; blending has them as well.
            material.alpha_cutoff = None;
            material.translucent = true;
        }
        if let Some(glow) = own.glow {
            // One that is never lit shines all over: what the look leaves out falls on it.
            material.unlit = false;
            material.self_illum = (glow > 0.).then_some(SelfIllum {
                tint: [glow; 3],
                mode: Mode::Whole,
                fresnel: None,
            });
        }
    }
    if let Some(gloss) = own.gloss {
        envmap_select::set_strength(material, gloss);
    }
}

/// What a material with this name shows when it cracks: with the same look.
pub(crate) fn crack(name: &str, material: &MaterialData) -> Option<String> {
    let crack = material.crack_material.as_ref()?;
    Some(look::carry(name, crack))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(name: &str, mut material: MaterialData) -> (MaterialData, Vec<String>) {
        let mut errors = Vec::new();
        apply(name, &mut material, &mut errors);
        (material, errors)
    }

    #[test]
    fn a_look_changes_what_the_material_has() {
        let door = MaterialData {
            tint: [0.5, 1., 1.],
            opacity: 0.5,
            alpha_cutoff: Some(0.5),
            envmap_tint: [0.5; 3],
            crack_material: Some("a/crack".into()),
            ..Default::default()
        };
        let (plain, _) = with("a/door", door.clone());
        assert_eq!(plain.tint, door.tint);
        assert_eq!(plain.crack_material.as_deref(), Some("a/crack"));
        let name = "a/door?tint=255,51,0&opacity=0.5&gloss=0.2&glow=0.6";
        let (m, errors) = with(name, door.clone());
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!((m.tint, m.opacity), ([0.5, 0.2, 0.], 0.25));
        assert_eq!((m.alpha_cutoff, m.translucent), (None, true));
        assert_eq!((m.envmap_tint, m.model_envmap), ([0.1; 3], true));
        let glow = m.self_illum.unwrap();
        assert_eq!((glow.tint, glow.mode), ([0.6; 3], Mode::Whole));
        let crack = "a/crack?tint=255,51,0&opacity=0.5&gloss=0.2&glow=0.6";
        assert_eq!(m.crack_material.as_deref(), Some(crack));
        assert!(!m.solid_alpha, "its texture has holes");
        // A solid look keeps the holes of its material.
        let (m, _) = with("a/door?tint=1,2,3", door);
        assert_eq!((m.alpha_cutoff, m.translucent), (Some(0.5), false));
    }

    /// The alpha of a solid material's texture masks its reflection or its light: the look
    /// alone says how much is seen through it.
    #[test]
    fn a_solid_material_is_seen_through_evenly() {
        let pipe = MaterialData {
            base_alpha_envmap_mask: true,
            ..Default::default()
        };
        let (m, _) = with("a/pipe?opacity=0.9", pipe.clone());
        assert_eq!((m.solid_alpha, m.translucent, m.opacity), (true, true, 0.9));
        assert!(!with("a/pipe?gloss=1", pipe).0.solid_alpha);
        let glass = MaterialData {
            translucent: true,
            ..Default::default()
        };
        assert!(!with("a/glass?opacity=0.9", glass).0.solid_alpha);
    }

    #[test]
    fn a_lamp_that_is_never_lit_can_be_dimmed() {
        let lamp = MaterialData {
            unlit: true,
            ..Default::default()
        };
        assert!(!with("a/lamp?glow=0.3", lamp.clone()).0.unlit);
        assert!(with("a/lamp?gloss=1", lamp).0.unlit);
    }

    #[test]
    fn a_glow_of_nothing_puts_out_the_light_a_material_has() {
        let lit = MaterialData {
            self_illum: Some(SelfIllum {
                tint: [1.; 3],
                mode: Mode::BaseAlpha,
                fresnel: None,
            }),
            ..Default::default()
        };
        assert_eq!(with("a/sign?glow=0", lit.clone()).0.self_illum, None);
        assert_eq!(
            with("a/sign?gloss=1", lit.clone()).0.self_illum,
            lit.self_illum
        );
    }

    #[test]
    fn a_refracting_material_is_tinted_in_linear_light_and_refuses_the_rest() {
        let glass = MaterialData {
            translucent: true,
            refract: Some(super::super::refract::Refract {
                aftershock: None,
                core: None,
                masked: false,
                amount: 1.,
                blur: true,
                tinted: false,
                write_depth: true,
                scroll: [0.; 2],
                color_modulate: false,
            }),
            ..Default::default()
        };
        let (m, errors) = with("a/frost?tint=255,128,0&opacity=0.5&glow=1", glass);
        let green = (128f32 / 255.).powf(2.2);
        assert_eq!((m.tint, m.opacity), ([1., green, 0.], 1.));
        assert_eq!(m.self_illum, None);
        assert_eq!(errors.len(), 2, "{errors:?}");
    }
}
