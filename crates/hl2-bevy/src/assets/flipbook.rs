//! `$basetexture` flipbooks of the generic shaders: the AnimatedTexture proxy (Source SDK
//! `materialsystem` CBaseAnimatedTextureProxy) steps the base texture's frames on the scene clock.
//! Frames are decoded once on a load worker in the format frame 0 has (block-compressed when
//! allowed) and uploaded beside it; drawing swaps the material's base on a frame change.
use super::{
    Definition, MAX_DECODED_BYTES, MAX_TEXTURE_BYTES, MAX_TEXTURE_DIMENSION, MaterialData,
};
use source_assets::{animated_texture::AnimatedTexture, vpk::Vfs, vtf::GpuImage};
use std::{collections::BTreeMap, sync::Arc};

/// A material's base flipbook: its rate, frame count and, until uploaded, frames 1.. (frame 0
/// is the material's base).
#[derive(Clone, Debug, Default)]
pub struct Flipbook {
    pub rate: f32,
    /// Frames of the base texture; 0 until decoded (and when the texture has one frame).
    pub count: usize,
    pub frames: Option<Arc<Vec<Arc<GpuImage>>>>,
    /// No clock runs it: a `material_modify_control` chooses the frame.
    pub modified: bool,
}

impl Flipbook {
    /// The GPU texture key of frame `frame` (1..count) of the base at `path`.
    pub(crate) fn key(path: &str, frame: usize) -> String {
        format!("{path}#flipbook{frame}")
    }

    /// Takes the decoded frames 1.. with their GPU keys, for upload.
    pub(crate) fn take_frames(material: &mut MaterialData) -> Vec<(String, Arc<GpuImage>)> {
        let (Some((base_key, _)), Some(flipbook)) = (material.base_key(), &mut material.flipbook)
        else {
            return Vec::new();
        };
        let Some(frames) = flipbook.frames.take() else {
            return Vec::new();
        };
        frames
            .iter()
            .enumerate()
            .map(|(i, frame)| (Self::key(&base_key, i + 1), Arc::clone(frame)))
            .collect()
    }
}

/// Shaders whose base flipbook this module animates, with the texture and frame variables
/// their AnimatedTexture drives: `$basetexture` / `$frame` on the generic shaders, and the
/// `$normalmap` / `$bumpframe` that is Refract's base (refract_dx9_helper.cpp binds the normal
/// map at `$bumpframe`). UnlitTwoTexture has its own (`material_proxies`), Water animates its
/// normal map in an array texture.
const SHADERS: [(&str, &str, &str); 5] = [
    ("lightmappedgeneric", "$basetexture", "$frame"),
    ("unlitgeneric", "$basetexture", "$frame"),
    ("vertexlitgeneric", "$basetexture", "$frame"),
    ("modulate", "$basetexture", "$frame"),
    ("refract", "$normalmap", "$bumpframe"),
];

/// Whether a `material_modify_control` may set what the material shows.
pub(super) fn is_modified(definition: &Definition) -> bool {
    let mut proxies = definition.proxies.iter();
    proxies.any(|p| p.key.eq_ignore_ascii_case("MaterialModify"))
}

/// The flipbook a material asks for: an AnimatedTexture on its base writing the frame variable
/// its shader reads.
/// A MaterialModify proxy has a control entity set `$frame`: all frames are loaded for it.
/// MaterialModifyAnimated runs its own clock from the entity's spawn time and keeps frame 0.
pub(super) fn candidate(definition: &Definition) -> Option<Flipbook> {
    let (_, target, frame_var) = SHADERS
        .iter()
        .find(|(shader, ..)| definition.shader.eq_ignore_ascii_case(shader))?;
    if is_modified(definition) && *target == "$basetexture" {
        return Some(Flipbook {
            modified: true,
            ..Flipbook::default()
        });
    }
    if definition
        .proxies
        .iter()
        .any(|proxy| proxy.key.to_ascii_lowercase().starts_with("materialmodify"))
    {
        return None;
    }
    // tank_glass001 animates its normal map twice: at `$dudvframe` (DX8) and `$bumpframe`.
    let proxy = definition
        .proxies
        .iter()
        .filter_map(AnimatedTexture::parse)
        .filter_map(Result::ok)
        .find(|proxy| proxy.target == *target && proxy.frame_var == *frame_var)?;
    Some(Flipbook {
        rate: proxy.rate,
        ..Flipbook::default()
    })
}

/// Frames 1.. of a flipbook base, shared by every material over that texture.
type Frames = Arc<Vec<Arc<GpuImage>>>;

/// The decoded-texture budget a flipbook draws on: bytes spent so far and the limit.
pub(super) type Budget<'a> = (&'a mut usize, usize);

/// Decodes the frames of `material`'s flipbook base once per texture (`decoded`), charging frames
/// 1.. to `budget` (frame 0 is the base, already charged). Errors leave the material on frame 0.
pub(super) fn attach(
    vfs: &Vfs,
    material: &mut MaterialData,
    quality: (i32, bool),
    (decoded, budget): (&mut BTreeMap<String, Frames>, Budget),
) -> Result<(), String> {
    let (Some(path), Some(flipbook)) = (material.base_path.clone(), material.flipbook.as_mut())
    else {
        return Ok(());
    };
    let frames = match decoded.get(&path) {
        Some(frames) => frames.clone(),
        None => {
            // Frame 0 is the base, already decoded and charged.
            let first = material.base.as_ref().map_or(0, |base| base.data.len());
            let frames = decode(vfs, (&path, first), quality, budget)
                .map_err(|error| format!("flipbook {path}: {error:#}"))?;
            decoded.insert(path, frames.clone());
            frames
        }
    };
    if !frames.is_empty() {
        flipbook.count = frames.len() + 1;
        flipbook.frames = Some(frames);
    }
    Ok(())
}

fn decode(
    vfs: &Vfs,
    (path, first): (&str, usize),
    (picmip, allow_bc): (i32, bool),
    (spent, limit): Budget,
) -> anyhow::Result<Frames> {
    use anyhow::Context;
    let data = vfs
        .read(path)?
        .with_context(|| format!("VTF absent: {path}"))?;
    if data.len() > MAX_TEXTURE_BYTES {
        anyhow::bail!("encoded texture exceeds the size limit");
    }
    let remaining = limit.saturating_sub(*spent);
    let frames = source_assets::vtf::decode_gpu_frames_picmip(
        &data,
        MAX_TEXTURE_DIMENSION,
        picmip,
        allow_bc,
        remaining.saturating_add(first),
    )?;
    let frames: Vec<_> = frames.into_iter().skip(1).map(Arc::new).collect();
    let bytes = frames.iter().map(|frame| frame.data.len()).sum::<usize>();
    if bytes > remaining {
        anyhow::bail!("map decoded texture budget exceeded");
    }
    *spent += bytes;
    Ok(Arc::new(frames))
}

/// Applies a late-loaded material's base (or records its error), then decodes its flipbook.
pub(super) fn apply_base(
    vfs: &Vfs,
    (name, material): (&str, &mut MaterialData),
    image: anyhow::Result<(String, Arc<GpuImage>)>,
    quality: (i32, bool),
    (decoded_bytes, errors): (&mut usize, &mut Vec<String>),
) {
    match image {
        Ok((path, image)) => super::refract::apply_base(material, path, image),
        Err(error) => errors.push(format!("{name}: {error:#}")),
    }
    let budget = (decoded_bytes, MAX_DECODED_BYTES);
    if let Err(error) = attach(vfs, material, quality, (&mut BTreeMap::new(), budget)) {
        errors.push(format!("{name}: {error}"));
    }
}

/// Decodes every flipbook among a map's materials, sharing frames between materials of one base.
pub(super) fn attach_all(
    vfs: &Vfs,
    materials: &mut BTreeMap<String, MaterialData>,
    quality: (i32, bool),
    (spent, limit): Budget,
    errors: &mut Vec<String>,
) {
    let mut decoded = BTreeMap::new();
    for (name, material) in materials.iter_mut() {
        let budget = (&mut *spent, limit);
        if let Err(error) = attach(vfs, material, quality, (&mut decoded, budget)) {
            errors.push(format!("{name}: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(shader: &str, proxies: &str) -> Definition {
        Definition {
            shader: shader.into(),
            properties: BTreeMap::new(),
            proxies: source_assets::keyvalues::parse(proxies).unwrap(),
        }
    }

    #[test]
    fn generic_base_flipbooks_skip_other_shaders_and_targets() {
        let animated = r#"AnimatedTexture { animatedtexturevar "$basetexture"
            animatedtextureframenumvar "$frame" animatedtextureframerate 6 }"#;
        let flipbook = candidate(&definition("VertexLitGeneric", animated)).expect("flipbook");
        assert_eq!((flipbook.rate, flipbook.count), (6., 0));
        assert!(candidate(&definition("UnlitTwoTexture", animated)).is_none());
        assert!(candidate(&definition("Water", animated)).is_none());
        let modified = format!("{animated} MaterialModify {{ }}");
        let chosen = candidate(&definition("UnlitGeneric", &modified)).expect("a display");
        assert!(chosen.modified && chosen.rate == 0., "the map turns it");
        let own_clock = format!("{animated} MaterialModifyAnimated {{ }}");
        assert!(candidate(&definition("UnlitGeneric", &own_clock)).is_none());
        let bump = r#"AnimatedTexture { animatedtexturevar "$bumpmap"
            animatedtextureframenumvar "$bumpframe" }"#;
        assert!(candidate(&definition("LightmappedGeneric", bump)).is_none());
        let refract = r#"AnimatedTexture { animatedtexturevar "$NormalMap"
            animatedtextureframenumvar "$BumpFrame" animatedtextureframerate 29 }"#;
        let flipbook = candidate(&definition("Refract", refract)).expect("refract flipbook");
        assert_eq!(flipbook.rate, 29.);
        let tint = r#"AnimatedTexture { animatedtexturevar "$refracttinttexture"
            animatedtextureframenumvar "$refracttinttextureframe" }"#;
        assert!(
            candidate(&definition("Refract", tint)).is_none(),
            "tint slot not animated"
        );
        let dudv = r#"AnimatedTexture { animatedtexturevar "$normalmap"
            animatedtextureframenumvar "$dudvframe" }"#;
        assert!(
            candidate(&definition("Refract", dudv)).is_none(),
            "DX8 dudv frame"
        );
        let both = format!("{dudv} {refract}");
        assert_eq!(
            candidate(&definition("Refract", &both)).map(|f| f.rate),
            Some(29.)
        );
    }

    #[test]
    fn taken_frames_are_keyed_after_frame_zero() {
        let frame = |v: u8| {
            GpuImage::from(source_assets::vtf::Image {
                width: 1,
                height: 1,
                rgba: vec![v; 4],
                format: 0,
                translucent: false,
                mips: Vec::new(),
            })
        };
        let mut material = MaterialData {
            base_path: Some("materials/a.vtf".into()),
            flipbook: Some(Flipbook {
                rate: 10.,
                modified: false,
                count: 3,
                frames: Some(Arc::new(vec![Arc::new(frame(1)), Arc::new(frame(2))])),
            }),
            ..MaterialData::default()
        };
        let taken = Flipbook::take_frames(&mut material);
        let keys: Vec<_> = taken.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "materials/a.vtf#srgb#flipbook1",
                "materials/a.vtf#srgb#flipbook2"
            ]
        );
        assert!(
            Flipbook::take_frames(&mut material).is_empty(),
            "frames upload once"
        );
        assert_eq!(material.flipbook.map(|f| f.count), Some(3));

        let mut linear = MaterialData {
            base_path: Some("materials/a.vtf".into()),
            modulate: crate::assets::Modulate::Mod2x,
            flipbook: Some(Flipbook {
                rate: 10.,
                modified: false,
                count: 2,
                frames: Some(Arc::new(vec![Arc::new(frame(1))])),
            }),
            ..MaterialData::default()
        };
        let linear_keys: Vec<_> = Flipbook::take_frames(&mut linear)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(linear_keys, ["materials/a.vtf#flipbook1"]);
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_displays_that_the_map_turns_have_all_their_pictures() {
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        let (mut cache, mut frames, mut bytes) = (BTreeMap::new(), BTreeMap::new(), 0);
        let mut errors = Vec::new();
        let quality = (0, true, true);
        // Only the scanner lays a second picture over the first.
        for (name, count, two) in [
            ("eyescanner_disp", 4, true),
            ("miniteleport_disp", 2, false),
        ] {
            let name = format!("models/props_lab/{name}");
            let (cache, frames, bytes) = (&mut cache, &mut frames, &mut bytes);
            let load = super::super::load_material;
            let material = load(&vfs, &name, cache, frames, bytes, &mut errors, quality);
            let pictures = material.two_texture.as_ref().map(|t| t.base_frames.len());
            assert_eq!(pictures.is_some(), two, "{name}");
            let single = material.flipbook.as_ref().filter(|f| f.modified);
            let pictures = pictures.or(single.map(|f| f.count));
            assert_eq!(pictures, Some(count), "{name}");
        }
        assert!(errors.is_empty(), "{errors:?}");
    }
}
