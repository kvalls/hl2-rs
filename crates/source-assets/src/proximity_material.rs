//! Bounded SDK frame proxies for brush materials: PlayerProximity/Subtract/Clamp, and
//! AnimatedTexture (CBaseAnimatedTextureProxy: frame trunc(rate · curtime) mod frames).
//! Variable names resolve once at parse time, so a frame sample allocates nothing.
use crate::keyvalues::Entry;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// Proxies a material may list (more fail the parse), and so the most results a sample holds.
const MAX_PROXIES: usize = 128;

/// Where a proxy input comes from: a material variable's value, or an earlier proxy's result.
#[derive(Clone, Copy, Debug)]
enum Source {
    Value(f32),
    Result(usize),
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Distance {
        scale: f32,
    },
    Subtract {
        a: Source,
        b: Source,
    },
    Clamp {
        source: Source,
        min: f32,
        max: f32,
    },
    /// AnimatedTexture: `animatedtextureframerate` frames a second.
    Animated {
        rate: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Frames {
    ops: Vec<Op>,
    /// What `$frame` and `$frame2` hold after the last proxy.
    out: [Source; 2],
}

impl Default for Frames {
    fn default() -> Self {
        Self {
            ops: Vec::new(),
            out: [Source::Value(0.); 2],
        }
    }
}

impl Frames {
    pub fn parse(entries: &[Entry], properties: &BTreeMap<String, String>) -> Result<Self> {
        if entries.len() > MAX_PROXIES {
            bail!("material proxy count exceeds {MAX_PROXIES}");
        }
        let mut vars = BTreeMap::<String, Source>::new();
        for (key, value) in properties {
            if let Ok(value) = value.parse::<f32>() {
                if !value.is_finite() {
                    bail!("nonfinite material variable {key}");
                }
                vars.insert(key.to_ascii_lowercase(), Source::Value(value));
            }
        }
        let text = |e: &Entry, name: &str| -> Result<String> {
            Ok(e.get(name)
                .and_then(Entry::text)
                .context("proxy variable absent")?
                .to_ascii_lowercase())
        };
        let number = |e: &Entry, name: &str, default: f32| -> Result<f32> {
            let value = e
                .get(name)
                .and_then(Entry::text)
                .map_or(Ok(default), str::parse::<f32>)?;
            if !value.is_finite() {
                bail!("nonfinite proxy {name}");
            }
            Ok(value)
        };
        let mut out = Self::default();
        for e in entries {
            let read = |vars: &BTreeMap<String, Source>, name: &str| -> Result<Source> {
                Ok(vars
                    .get(&text(e, name)?)
                    .copied()
                    .unwrap_or(Source::Value(0.)))
            };
            let (result, op) = match e.key.to_ascii_lowercase().as_str() {
                "playerproximity" => (
                    text(e, "resultVar")?,
                    Op::Distance {
                        scale: number(e, "scale", 0.002)?,
                    },
                ),
                "subtract" => (
                    text(e, "resultVar")?,
                    Op::Subtract {
                        a: read(&vars, "srcVar1")?,
                        b: read(&vars, "srcVar2")?,
                    },
                ),
                "clamp" => {
                    let min = number(e, "min", 0.)?;
                    let max = number(e, "max", 1.)?;
                    if min > max {
                        bail!("proxy clamp range reversed");
                    }
                    let source = read(&vars, "srcVar1")?;
                    (text(e, "resultVar")?, Op::Clamp { source, min, max })
                }
                "animatedtexture" => {
                    let proxy = crate::animated_texture::AnimatedTexture::parse(e)
                        .context("AnimatedTexture proxy")??;
                    (proxy.frame_var, Op::Animated { rate: proxy.rate })
                }
                _ => continue, // Other outputs do not participate in the frame expression.
            };
            vars.insert(result, Source::Result(out.ops.len()));
            out.ops.push(op);
        }
        out.out = ["$frame", "$frame2"].map(|k| vars.get(k).copied().unwrap_or(Source::Value(0.)));
        Ok(out)
    }
    pub fn active(&self) -> bool {
        !self.ops.is_empty()
    }
    /// SDK proximity is between the bound entity and local player's world-space centers;
    /// `time` is the game clock in seconds (AnimatedTexture starts at 0).
    /// Texture frame vars are integers; conversion truncates before texture frame wrap.
    pub fn sample(&self, distance: f32, time: f32, counts: [usize; 2]) -> [usize; 2] {
        let mut results = [0f32; MAX_PROXIES];
        let get = |results: &[f32], source: Source| match source {
            Source::Value(value) => value,
            Source::Result(i) => results[i],
        };
        for (i, op) in self.ops.iter().enumerate() {
            results[i] = match *op {
                Op::Distance { scale } => distance.max(0.) * scale,
                Op::Subtract { a, b } => get(&results, a) - get(&results, b),
                Op::Clamp { source, min, max } => get(&results, source).clamp(min, max),
                Op::Animated { rate } => (rate * time).max(0.).trunc(),
            };
        }
        std::array::from_fn(|i| (get(&results, self.out[i]).max(0.) as usize) % counts[i].max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_distance_frames_have_near_transition_and_far_black_frame() {
        let entries = crate::keyvalues::parse(
            r#"PlayerProximity { resultVar "$distance" scale .2 }
            Subtract { srcVar1 "$distance" srcVar2 "$near" resultVar "$delta" }
            Clamp { srcVar1 "$delta" min 0 max 30 resultVar "$frame" }
            Clamp { srcVar1 "$delta" min 0 max 30 resultVar "$frame2" }"#,
        )
        .unwrap();
        let f = Frames::parse(&entries, &BTreeMap::from([("$near".into(), "24".into())])).unwrap();
        assert_eq!(f.sample(119., 0., [31, 31]), [0, 0]);
        assert_eq!(f.sample(125., 0., [31, 31]), [1, 1]);
        assert_eq!(f.sample(200., 0., [31, 31]), [16, 16]);
        assert_eq!(f.sample(270., 0., [31, 31]), [30, 30]);
        assert_eq!(f.sample(900., 0., [31, 31]), [30, 30]);
        let second =
            Frames::parse(&entries, &BTreeMap::from([("$near".into(), "22".into())])).unwrap();
        assert_eq!(second.sample(125., 0., [31, 31]), [3, 3]);
        assert_eq!(f.sample(125., 0., [31, 31]), [1, 1]); // Per-entity sampling is independent.
    }
    #[test]
    fn animated_textures_step_their_frame_variable_with_time() {
        let entries = crate::keyvalues::parse(
            r#"AnimatedTexture { animatedtexturevar "$basetexture"
                animatedtextureframenumvar "$frame" animatedtextureframerate 10 }
            AnimatedTexture { animatedtexturevar "$texture2" animatedtextureframenumvar "$frame2" }"#,
        )
        .unwrap();
        let f = Frames::parse(&entries, &BTreeMap::new()).unwrap();
        assert!(f.active());
        assert_eq!(f.sample(0., 0.05, [4, 100]), [0, 0]);
        assert_eq!(
            f.sample(0., 0.15, [4, 100]),
            [1, 2],
            "rate 10, and the default 15"
        );
        assert_eq!(
            f.sample(0., 0.45, [4, 100]),
            [0, 6],
            "the base wraps after four frames"
        );
        let missing =
            crate::keyvalues::parse(r#"AnimatedTexture { animatedtexturevar "$basetexture" }"#)
                .unwrap();
        assert!(
            Frames::parse(&missing, &BTreeMap::new()).is_err(),
            "the SDK needs a frame variable"
        );
    }

    #[test]
    fn invalid_proxy_numbers_and_ranges_are_rejected() {
        for text in [
            r#"PlayerProximity { resultVar "$frame" scale NaN }"#,
            r#"Clamp { srcVar1 "$x" resultVar "$frame" min 2 max 1 }"#,
        ] {
            assert!(
                Frames::parse(&crate::keyvalues::parse(text).unwrap(), &BTreeMap::new()).is_err()
            );
        }
    }
}
