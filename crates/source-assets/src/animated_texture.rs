//! The AnimatedTexture material proxy (Source SDK `materialsystem` CBaseAnimatedTextureProxy):
//! it writes trunc(rate · curtime) into its frame variable, which selects the frame of the
//! texture its `animatedtexturevar` names (wrapping over that texture's frames).
use crate::keyvalues::Entry;
use anyhow::{bail, Context, Result};

/// One AnimatedTexture proxy: the texture variable it animates, the frame variable it writes and
/// its frames a second.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedTexture {
    /// `animatedtexturevar`, lower case (`$basetexture`, `$normalmap`...).
    pub target: String,
    /// `animatedtextureframenumvar`, lower case (`$frame`, `$bumpframe`...).
    pub frame_var: String,
    /// `animatedtextureframerate`, default 15.
    pub rate: f32,
}

impl AnimatedTexture {
    /// The proxy `entry` describes, `None` for another proxy. A proxy without a frame variable,
    /// or with a rate that is not a finite number, is an error (the SDK proxy fails its Init).
    pub fn parse(entry: &Entry) -> Option<Result<Self>> {
        if !entry.key.eq_ignore_ascii_case("AnimatedTexture") {
            return None;
        }
        let text = |name: &str| entry.get(name).and_then(Entry::text);
        Some((|| {
            let frame_var = text("animatedtextureframenumvar")
                .context("AnimatedTexture without a frame variable")?
                .to_ascii_lowercase();
            let rate = match text("animatedtextureframerate") {
                None => 15.,
                Some(value) => value.trim().parse::<f32>()?,
            };
            if !rate.is_finite() {
                bail!("nonfinite AnimatedTexture rate");
            }
            Ok(Self {
                target: text("animatedtexturevar")
                    .unwrap_or("")
                    .to_ascii_lowercase(),
                frame_var,
                rate,
            })
        })())
    }

    /// The first well-formed AnimatedTexture proxy that animates `target`.
    pub fn find(proxies: &[Entry], target: &str) -> Option<Self> {
        proxies
            .iter()
            .filter_map(Self::parse)
            .filter_map(Result::ok)
            .find(|proxy| proxy.target.eq_ignore_ascii_case(target))
    }

    /// The frame shown at `time` seconds of a texture with `frames` frames.
    pub fn frame(rate: f32, time: f32, frames: usize) -> usize {
        ((rate * time).max(0.) as usize) % frames.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxies(text: &str) -> Vec<Entry> {
        crate::keyvalues::parse(text).unwrap()
    }

    #[test]
    fn parses_target_frame_variable_and_rate_with_the_sdk_default() {
        let list = proxies(
            r#"Sine { resultVar "$alpha" }
            AnimatedTexture { animatedtexturevar "$BaseTexture" animatedtextureframenumvar "$frame"
                animatedtextureframerate 8 }
            AnimatedTexture { animatedtexturevar "$normalmap" animatedtextureframenumvar "$bumpframe" }"#,
        );
        let base = AnimatedTexture::find(&list, "$basetexture").unwrap();
        assert_eq!((base.frame_var.as_str(), base.rate), ("$frame", 8.));
        let normal = AnimatedTexture::find(&list, "$normalmap").unwrap();
        assert_eq!(
            (normal.frame_var.as_str(), normal.rate),
            ("$bumpframe", 15.)
        );
        assert!(AnimatedTexture::find(&list, "$texture2").is_none());
        assert!(AnimatedTexture::parse(&list[0]).is_none());
    }

    #[test]
    fn malformed_proxies_are_errors_and_frames_wrap() {
        for text in [
            r#"AnimatedTexture { animatedtexturevar "$basetexture" }"#,
            r#"AnimatedTexture { animatedtextureframenumvar "$frame" animatedtextureframerate fast }"#,
        ] {
            assert!(AnimatedTexture::parse(&proxies(text)[0]).unwrap().is_err());
        }
        assert_eq!(AnimatedTexture::frame(10., 0.95, 4), 1);
        assert_eq!(AnimatedTexture::frame(10., 0.45, 4), 0);
        assert_eq!(AnimatedTexture::frame(10., -1., 4), 0);
    }
}
