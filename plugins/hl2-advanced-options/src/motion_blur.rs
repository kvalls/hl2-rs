//! Advanced tier selection from backwards-compatible settings.
use hl2_ui::config::AdvancedVideoSettings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionBlurMode {
    Disabled,
    Enabled,
    Advanced,
}
impl MotionBlurMode {
    pub fn viewmodel(self) -> bool {
        self == Self::Advanced
    }
    pub fn retail_camera(self) -> bool {
        matches!(self, Self::Enabled | Self::Advanced)
    }
}
pub fn mode(enabled: bool, viewmodel: bool) -> MotionBlurMode {
    if !enabled {
        MotionBlurMode::Disabled
    } else if viewmodel {
        MotionBlurMode::Advanced
    } else {
        MotionBlurMode::Enabled
    }
}
pub fn selected(video: &AdvancedVideoSettings) -> MotionBlurMode {
    mode(
        video.motion_blur,
        crate::settings::blur_viewmodel(video) || crate::settings::legacy_blur_world(video),
    )
}
