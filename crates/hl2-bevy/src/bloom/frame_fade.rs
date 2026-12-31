//! The screen fade over the 3D view (the engine's ViewDrawFade). The client draws it after the
//! viewmodel and before the post-processing (Source SDK `game/client/viewrender.cpp`,
//! `CViewRender::RenderView`), so bloom and automatic exposure see it: a scanner's flash, 60 %
//! white by itself, blooms to a white screen.
use bevy::{
    color::ColorToComponents,
    math::{Vec3, Vec4},
    prelude::{Color, Resource},
    render::extract_resource::ExtractResource,
};

/// This frame's fade. Without one its pass does not run.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub struct FrameFade(pub(super) Option<Fade>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fade {
    /// The color and its weight, or the factors of a modulating fade.
    pub value: Vec4,
    pub modulate: bool,
}

impl FrameFade {
    /// `fade` as GetFadeParams returns it: the sRGB color with its alpha, and whether it
    /// modulates. The ordinary material (UnlitGeneric) blends in linear light and takes the
    /// tonemap `scale`, which the 8-bit frame clamps. The modulating one
    /// (`modulate_ps2x.fxc`) takes no scale and writes no sRGB: it multiplies in gamma space
    /// by its color, blended from white by the alpha.
    pub fn new(fade: Option<([u8; 4], bool)>, scale: f32) -> Self {
        let visible = fade.filter(|(color, _)| color[3] != 0);
        Self(visible.map(|([r, g, b, a], modulate)| {
            let alpha = f32::from(a) / 255.;
            let color = Color::srgb_u8(r, g, b);
            let value = if modulate {
                (Vec3::ONE.lerp(color.to_srgba().to_vec3(), alpha)).extend(1.)
            } else {
                let lit = color.to_linear().to_vec3() * scale;
                lit.min(Vec3::ONE).extend(alpha)
            };
            Fade { value, modulate }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_takes_the_exposure_and_a_modulating_one_does_not() {
        assert_eq!(FrameFade::new(None, 1.), FrameFade(None));
        assert_eq!(
            FrameFade::new(Some(([255; 4], false)), 2.).0.unwrap().value,
            Vec4::ONE
        );
        // Nothing shows at alpha 0, whatever the color.
        assert_eq!(
            FrameFade::new(Some(([255, 0, 0, 0], true)), 1.),
            FrameFade(None)
        );
        let dim = FrameFade::new(Some(([255, 0, 0, 51], false)), 0.8)
            .0
            .unwrap();
        assert!((dim.value - Vec4::new(0.8, 0., 0., 0.2)).length() < 1e-6);
        let half = FrameFade::new(Some(([0, 255, 0, 51], true)), 0.5)
            .0
            .unwrap();
        assert!((half.value - Vec4::new(0.8, 1., 0.8, 1.)).length() < 1e-6 && half.modulate);
    }
}
