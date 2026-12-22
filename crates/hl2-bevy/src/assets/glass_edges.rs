//! Four end conditions in columns and three variants in rows. Keep all masks
//! in one texture so the cracked surface stays a single draw.
use super::{MAX_TEXTURE_BYTES, MAX_TEXTURE_DIMENSION, MaterialData, asset_path, definition};
use anyhow::{Context, Result, ensure};
use source_assets::{
    vpk::Vfs,
    vtf::{self, GpuFormat, GpuImage},
};
use std::sync::Arc;

pub(crate) const ATLAS: &str = "__glass_edge_masks";

pub(super) fn load(vfs: &Vfs, hdr: bool, picmip: i32) -> Result<MaterialData> {
    let mut data = Vec::new();
    let mut size = 0;
    for row in 0..3 {
        for (col, kind) in ['a', 'b', 'c', 'd'].into_iter().enumerate() {
            let name = format!("models/brokenglass/glassbroken_0{}{kind}", 3 - row);
            let def = definition(vfs, &name, 0, hdr)?;
            let path = asset_path(
                def.properties
                    .get("$basetexture")
                    .context("glass mask has no base")?,
                ".vtf",
            )?;
            let bytes = vfs
                .read(&path)?
                .with_context(|| format!("missing {path}"))?;
            ensure!(bytes.len() <= MAX_TEXTURE_BYTES, "oversized {path}");
            let tile = vtf::decode_picmip(&bytes, MAX_TEXTURE_DIMENSION / 4, picmip)?;
            if size == 0 {
                size = usize::from(tile.width);
                data.resize(size * size * 12 * 4, 0);
            }
            ensure!(
                usize::from(tile.width) == size && tile.width == tile.height,
                "unexpected glass mask size in {path}"
            );
            for (y, line) in tile.rgba.chunks_exact(size * 4).enumerate() {
                let offset = ((row * size + y) * 4 + col) * size * 4;
                data[offset..offset + line.len()].copy_from_slice(line);
            }
        }
    }
    Ok(MaterialData {
        base: Some(Arc::new(GpuImage {
            width: (size * 4) as u16,
            height: (size * 3) as u16,
            data,
            pixel_format: GpuFormat::Rgba8,
            vtf_format: 0,
            translucent: true,
        })),
        base_path: Some(ATLAS.into()),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires the installed game"]
    fn glass_edges_have_cutouts_in_all_twelve_masks() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let image = super::load(&vfs, true, 0).unwrap().base.unwrap();
        let n = usize::from(image.width) / 4;
        for i in 0..12 {
            let alpha = (0..n * n)
                .map(|j| image.data[4 * ((i / 4 * n + j / n) * 4 * n + i % 4 * n + j % n) + 3]);
            assert!(
                alpha.clone().min().unwrap() < 32 && alpha.max().unwrap() > 220,
                "mask {i}"
            );
        }
    }
}
