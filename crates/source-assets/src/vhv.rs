//! BSP pakfile VHV v2 baked static-prop vertex colors.
//! The color-only layout matches Source SDK `public/materialsystem/hardwareverts.h`.
use crate::{bytes, i32le, u32le};
use anyhow::{bail, Context, Result};

const HEADER_SIZE: usize = 40;
const MESH_SIZE: usize = 28;
const COLOR_FLAG: u32 = 4;
const COLOR_SIZE: usize = 4;

#[derive(Debug)]
pub struct VertexLighting<'a> {
    /// Checksum of the studio model used at bake time.
    pub checksum: u32,
    /// Meshes in file order. Association with VTX vertices also needs the model's LOD.
    pub meshes: Vec<MeshLighting<'a>>,
}

#[derive(Debug)]
pub struct MeshLighting<'a> {
    pub lod: u32,
    bgra: &'a [u8],
}

impl MeshLighting<'_> {
    /// RGB bytes in strip-group vertex order. The fourth byte is unused.
    pub fn colors(&self) -> impl ExactSizeIterator<Item = [u8; 3]> + '_ {
        self.bgra
            .as_chunks::<COLOR_SIZE>()
            .0
            .iter()
            .map(|color| [color[2], color[1], color[0]])
    }
}

/// Read color-only VHV v2 lighting, borrowing its color data from the original file.
pub fn parse(data: &[u8]) -> Result<VertexLighting<'_>> {
    let header = bytes(data, 0, HEADER_SIZE)?;
    let version = u32le(header, 0)?;
    if version != 2 {
        bail!("unsupported VHV version {version}");
    }
    let flags = u32le(header, 8)?;
    let stride = u32le(header, 12)?;
    if flags != COLOR_FLAG || stride as usize != COLOR_SIZE {
        bail!("unsupported VHV color layout: flags {flags:#x}, stride {stride}");
    }
    let declared_vertices = u32le(header, 16)? as usize;
    let mesh_count = usize::try_from(i32le(header, 20)?).context("negative VHV mesh count")?;
    let table_size = mesh_count
        .checked_mul(MESH_SIZE)
        .context("VHV mesh table overflow")?;
    let table = bytes(data, HEADER_SIZE, table_size)?;
    let table_end = HEADER_SIZE + table.len();
    let mut meshes = Vec::with_capacity(mesh_count);
    let mut total = 0usize;
    for (index, record) in table.as_chunks::<MESH_SIZE>().0.iter().enumerate() {
        let count = u32le(record, 4)? as usize;
        let offset = u32le(record, 8)? as usize;
        let bgra = if count == 0 {
            &[]
        } else {
            if offset < table_end {
                bail!("VHV mesh {index} overlaps the header");
            }
            let size = count
                .checked_mul(COLOR_SIZE)
                .context("VHV color span overflow")?;
            bytes(data, offset, size).with_context(|| format!("VHV mesh {index} color span"))?
        };
        total = total
            .checked_add(count)
            .context("VHV vertex count overflow")?;
        meshes.push(MeshLighting {
            lod: u32le(record, 0)?,
            bgra,
        });
    }
    if total != declared_vertices {
        bail!("VHV vertex count mismatch: header {declared_vertices}, meshes {total}");
    }
    Ok(VertexLighting {
        checksum: u32le(header, 4)?,
        meshes,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{parse, HEADER_SIZE, MESH_SIZE};

    pub(crate) fn synthetic_file() -> Vec<u8> {
        let start = (HEADER_SIZE + 3 * MESH_SIZE) as u32;
        let words = [
            2,
            0x1234abcd,
            4,
            4,
            3,
            3,
            0,
            0,
            0,
            0,
            1,
            1,
            start,
            0,
            0,
            0,
            0,
            0,
            2,
            start + 4,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        let mut data: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        data.extend([1, 2, 3, 0, 4, 5, 6, 255, 7, 8, 9, 128]);
        data
    }

    #[test]
    fn reads_bgra_in_file_mesh_and_lod_order() {
        let data = synthetic_file();
        let lighting = parse(&data).unwrap();
        assert_eq!(lighting.checksum, 0x1234abcd);
        assert_eq!(lighting.meshes[0].lod, 1);
        assert_eq!(lighting.meshes[0].colors().collect::<Vec<_>>(), [[3, 2, 1]]);
        assert_eq!(lighting.meshes[1].lod, 0);
        assert_eq!(
            lighting.meshes[1].colors().collect::<Vec<_>>(),
            [[6, 5, 4], [9, 8, 7]]
        );
        assert_eq!(lighting.meshes[2].colors().len(), 0);
    }

    #[test]
    fn rejects_truncation_and_invalid_headers_and_spans() {
        let data = synthetic_file();
        for end in [0, HEADER_SIZE - 1, HEADER_SIZE + MESH_SIZE, data.len() - 1] {
            assert!(parse(&data[..end]).is_err());
        }
        for (offset, invalid) in [
            (0, 1u32),
            (8, 7),
            (12, 12),
            (16, 4),
            (20, u32::MAX),
            (HEADER_SIZE + 4, u32::MAX),
            (HEADER_SIZE + 8, HEADER_SIZE as u32),
            (HEADER_SIZE + 8, u32::MAX),
        ] {
            let mut bad = data.clone();
            bad[offset..offset + 4].copy_from_slice(&invalid.to_le_bytes());
            assert!(parse(&bad).is_err(), "accepted {invalid} at {offset}");
        }
    }

    #[test]
    #[ignore = "requires owned Half-Life 2 installation"]
    fn owned_background_static_prop_vertex_lighting() {
        let install = crate::install::discover().unwrap();
        let mut vfs = crate::vpk::Vfs::mount_game(&install, "episodic").unwrap();
        let map = vfs.read("maps/ep1_background01.bsp").unwrap().unwrap();
        let bsp = crate::bsp::Bsp::parse(&map).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();
        assert_eq!(bsp.static_props.len(), 35);
        for (index, prop) in bsp.static_props.iter().enumerate() {
            let name = format!("sp_{index}.vhv");
            let data = vfs.read(&name).unwrap().unwrap();
            let lighting = parse(&data).unwrap_or_else(|e| panic!("{name}: {e:#}"));
            let model = vfs.read_prefix(&prop.model, 12).unwrap().unwrap();
            let checksum = crate::phy::studio_checksum(&model).unwrap();
            assert_eq!(lighting.checksum, checksum, "{name}: {}", prop.model);
            assert!(lighting
                .meshes
                .iter()
                .any(|mesh| mesh.lod == 0 && mesh.colors().len() > 0));
        }
    }
}
