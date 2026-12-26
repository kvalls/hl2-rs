//! What loading the textures of a map's materials needs: where they come from, which are decoded
//! already and how much they hold together.
use super::{
    Definition, Image, MAX_DECODED_BYTES, MAX_TEXTURE_BYTES, MAX_TEXTURE_DIMENSION, OVER_BUDGET,
    TextureFrames, asset_path, cached_texture,
};
use anyhow::{Context, Result, bail};
use source_assets::{vpk::Vfs, vtf};
use std::{collections::BTreeMap, sync::Arc};

pub(super) struct Textures<'a> {
    pub vfs: &'a Vfs,
    pub cache: &'a mut BTreeMap<String, Arc<Image>>,
    pub frames: &'a mut BTreeMap<String, TextureFrames>,
    pub decoded_bytes: &'a mut usize,
    pub picmip: i32,
}

/// The path of the texture a material names under `key`.
fn path_of(definition: &Definition, key: &str) -> Result<String> {
    let name = definition.properties.get(key);
    asset_path(name.with_context(|| format!("VMT without {key}"))?, ".vtf")
}

impl Textures<'_> {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        (self.vfs.read(path)?).with_context(|| format!("VTF absent: {path}"))
    }

    /// The texture under `key`, its first frame.
    pub fn single(&mut self, definition: &Definition, key: &str) -> Result<(String, Arc<Image>)> {
        let path = path_of(definition, key)?;
        if let Some(image) = self.cache.get(&path) {
            return Ok((path, Arc::clone(image)));
        }
        let data = self.read(&path)?;
        let image = cached_texture(self.cache, self.decoded_bytes, &path, self.picmip, || {
            Ok(data)
        })?;
        Ok((path, image))
    }

    /// Every frame of the texture under `key`, or only the first, with their authored mips: Source
    /// samples those with distance (the shield frames' smaller mips are part of their far look).
    pub fn frames(
        &mut self,
        definition: &Definition,
        key: &str,
        every: bool,
    ) -> Result<(String, TextureFrames)> {
        let path = path_of(definition, key)?;
        let cache_key = format!("{path}#{}", if every { "frames" } else { "single" });
        if let Some(images) = self.frames.get(&cache_key) {
            return Ok((path, images.clone()));
        }
        let data = self.read(&path)?;
        if data.len() > MAX_TEXTURE_BYTES {
            bail!("encoded VTF exceeds 64 MiB");
        }
        let left = MAX_DECODED_BYTES.saturating_sub(*self.decoded_bytes);
        let mut images =
            vtf::decode_frame_mips_picmip(&data, MAX_TEXTURE_DIMENSION, self.picmip, left)?;
        if !every {
            images.truncate(1);
        }
        let bytes = images.iter().flatten().map(|i| i.rgba.len()).sum::<usize>();
        if bytes > left {
            bail!(OVER_BUDGET);
        }
        *self.decoded_bytes += bytes;
        let images = Arc::new(images.into_iter().map(Arc::new).collect::<Vec<_>>());
        self.frames.insert(cache_key, images.clone());
        Ok((path, images))
    }
}
