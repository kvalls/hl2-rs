//! Packs each face's primary RGBExp32 baked light samples into GPU atlas pages; faces with
//! switchable light styles keep every style's samples for [`compose_styles`].
use crate::{bytes, i16le, i32le, records};
use anyhow::{bail, Result};
use modkit_core::{Lightmap, StyledLightmap};
const SIZE: usize = 1024;
const ONE: u16 = 0x3c00;
/// 65535 / 4096: the integer HDR lightmap range.
pub const MAX_LIGHT: f32 = 65535. / 4096.;
/// Native HL2 runs the HDR path: use the HDR lighting copies (lightmaps 53 with faces 58,
/// ambient 51/55, world lights 54) when the map has them, otherwise the LDR copies.
pub fn use_hdr(lumps: &[Vec<u8>]) -> bool {
    let lump = |id: usize| lumps.get(id).is_none_or(Vec::is_empty);
    lump(7) || (!lump(53) && !lump(58))
}
/// The lighting copies to read: the HDR ones when `hdr` is wanted and the map has them; an LDR
/// frame (`mat_hdr_level` below 2) reads the LDR ones, unless the map has none.
pub fn choose_hdr(lumps: &[Vec<u8>], hdr: bool) -> bool {
    use_hdr(lumps) && (hdr || lumps.get(7).is_none_or(Vec::is_empty))
}
#[derive(Clone, Copy)]
pub struct FaceLight {
    pub page: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}
impl FaceLight {
    /// Displacement lightmap coordinates follow the rotated base grid `(fx, fy)` across the
    /// face's `(width, height)` luxel block (`CalcLuxelCoords` / `CalcDispSurfCoords`).
    pub fn disp_uv(self, fx: f32, fy: f32) -> glam::Vec2 {
        let x = fx.clamp(0., 1.) * self.width.saturating_sub(1) as f32;
        let y = fy.clamp(0., 1.) * self.height.saturating_sub(1) as f32;
        glam::Vec2::new(
            (self.x as f32 + x + 0.5) / 1024.,
            (self.y as f32 + y + 0.5) / 1024.,
        )
    }
}
#[derive(Clone, Copy)]
struct AtlasCursor {
    page: Option<usize>,
    x: usize,
    y: usize,
    row: usize,
}

impl Default for AtlasCursor {
    fn default() -> Self {
        Self {
            page: None,
            x: 1,
            y: 1,
            row: 0,
        }
    }
}

fn copy_samples_with_border(
    rgba: &mut [u16],
    size: usize,
    (x, y, width, height): (usize, usize, usize, usize),
    samples: &[u8],
) {
    for dy in 0..height {
        for dx in 0..width {
            let s = &samples[(dy * width + dx) * 4..][..4];
            let scale = 2f32.powi(s[3] as i8 as i32);
            let target = ((y + dy) * size + x + dx) * 4;
            // Linear ColorRGBExp32. Integer HDR lightmaps (retail materialsystem 10062ae0:
            // min(65535, L * 4096) in 16 bits) cap baked light at 16.
            for (i, &channel) in s.iter().take(3).enumerate() {
                rgba[target + i] =
                    half::f16::from_f32((channel as f32 * scale / 255.).min(MAX_LIGHT)).to_bits();
            }
            rgba[target + 3] = ONE;
        }
    }
    border(rgba, size, (x, y, width, height));
}

fn face_is_bumped(face: &[u8], texinfo: &[&[u8]]) -> Result<bool> {
    Ok(usize::try_from(i16le(face, 10)?)
        .ok()
        .and_then(|i| texinfo.get(i))
        .map(|t| i32le(t, 64))
        .transpose()?
        .is_some_and(|flags| flags & 0x800 != 0))
}

pub fn build(lumps: &[Vec<u8>], hdr: bool) -> Result<(Vec<Lightmap>, Vec<Option<FaceLight>>)> {
    let hdr = choose_hdr(lumps, hdr);
    let data = &lumps[if hdr { 53 } else { 8 }];
    let texinfo: Vec<&[u8]> = records(&lumps[6], 72)?.collect();
    let faces = records(&lumps[if hdr { 58 } else { 7 }], 56)?;
    let mut pages = Vec::<Lightmap>::new();
    let mut refs = Vec::new();
    let mut cursors = [AtlasCursor::default(); 2];
    for face in faces {
        let offset = i32le(face, 20)?;
        if offset < 0 || data.is_empty() {
            refs.push(None);
            continue;
        }
        let width = usize::try_from(i32le(face, 36)?.max(0))? + 1;
        let height = usize::try_from(i32le(face, 40)?.max(0))? + 1;
        if width + 2 > SIZE || height + 2 > SIZE {
            refs.push(None);
            continue;
        }
        let bumped = face_is_bumped(face, &texinfo)?;
        let texels = width * height;
        let samples = bytes(data, offset as usize, texels * 4)?;
        let bump_samples = if bumped {
            Some([
                bytes(data, offset as usize + texels * 4, texels * 4)?,
                bytes(data, offset as usize + texels * 8, texels * 4)?,
                bytes(data, offset as usize + texels * 12, texels * 4)?,
            ])
        } else {
            None
        };
        let cursor = &mut cursors[usize::from(bumped)];
        if cursor.x + width + 1 > SIZE {
            cursor.x = 1;
            cursor.y += cursor.row + 2;
            cursor.row = 0;
        }
        if cursor.page.is_none() || cursor.y + height + 1 > SIZE {
            if pages.len() >= 64 {
                bail!("lightmap atlas exceeds 64 pages");
            }
            pages.push(Lightmap {
                width: SIZE as u16,
                height: SIZE as u16,
                rgba: vec![ONE; SIZE * SIZE * 4],
                bump: bumped.then(|| {
                    Box::new([
                        vec![ONE; SIZE * SIZE * 4],
                        vec![ONE; SIZE * SIZE * 4],
                        vec![ONE; SIZE * SIZE * 4],
                    ])
                }),
            });
            cursor.page = Some(pages.len() - 1);
            cursor.x = 1;
            cursor.y = 1;
            cursor.row = 0;
        }
        let page = cursor.page.unwrap();
        let (x, y) = (cursor.x, cursor.y);
        let atlas = &mut pages[page];
        copy_samples_with_border(&mut atlas.rgba, SIZE, (x, y, width, height), samples);
        if let (Some(bump_pages), Some(bump_src)) = (atlas.bump.as_deref_mut(), bump_samples) {
            let face = (x, y, width, height);
            for (dst, light) in bump_pages.iter_mut().zip(balanced(samples, bump_src)) {
                write_styles(dst, SIZE, face, &[(0, light)], &|_| 1.);
                border(dst, SIZE, face);
            }
        }
        refs.push(Some(FaceLight {
            page,
            x,
            y,
            width,
            height,
        }));
        cursor.x += width + 2;
        cursor.row = cursor.row.max(height);
    }
    Ok((pages, refs))
}
/// Duplicates a face rectangle's edge texels into its one-texel border so filtering does not
/// leak into neighboring faces.
fn border(rgba: &mut [u16], size: usize, (x, y, width, height): (usize, usize, usize, usize)) {
    for dy in 0..height {
        for (source, dest) in [(x, x - 1), (x + width - 1, x + width)] {
            let row = (y + dy) * size;
            rgba.copy_within((row + source) * 4..(row + source) * 4 + 4, (row + dest) * 4);
        }
    }
    for dx in 0..width + 2 {
        for (source, dest) in [(y, y - 1), (y + height - 1, y + height)] {
            let from = (source * size + x - 1 + dx) * 4;
            rgba.copy_within(from..from + 4, (dest * size + x - 1 + dx) * 4);
        }
    }
}

/// Linear light of one ColorRGBExp32 sample, capped like the baked atlas.
pub(crate) fn decode(sample: &[u8; 4]) -> [f32; 3] {
    let scale = 2f32.powi(sample[3] as i8 as i32);
    [0, 1, 2].map(|i| sample[i] as f32 * scale / 255.)
}

/// The three directional light maps of a face, each texel's colours scaled so that their mean
/// is the flat map's (Source SDK `utils/vrad/lightmap.cpp` LinearToBumpedLightmap): the compiler
/// stores what falls on the three tilted directions, which for light from the front is only
/// 1/sqrt(3) of what the surface gets.
fn balanced(flat: &[u8], bumps: [&[u8]; 3]) -> [Vec<[f32; 3]>; 3] {
    let read = |samples: &[u8]| -> Vec<[f32; 3]> {
        samples.as_chunks::<4>().0.iter().map(decode).collect()
    };
    let mut bumps = bumps.map(read);
    for (i, goal) in read(flat).iter().enumerate() {
        for (c, goal) in goal.iter().enumerate() {
            let mean = bumps.iter().map(|b| b[i][c]).sum::<f32>() / 3.;
            let scale = if mean > 0. { goal / mean } else { 0. };
            for bump in &mut bumps {
                bump[i][c] *= scale;
            }
        }
    }
    bumps
}

/// Faces lit by a style other than 0 with every style's samples (`refs` from [`build`]).
pub fn styled_faces(
    lumps: &[Vec<u8>],
    hdr: bool,
    refs: &[Option<FaceLight>],
) -> Result<Vec<StyledLightmap>> {
    let hdr = choose_hdr(lumps, hdr);
    let data = &lumps[if hdr { 53 } else { 8 }];
    let texinfo: Vec<&[u8]> = records(&lumps[6], 72)?.collect();
    let mut faces = Vec::new();
    for (face, light) in records(&lumps[if hdr { 58 } else { 7 }], 56)?.zip(refs) {
        let (Some(light), styles) = (light, bytes(face, 16, 4)?) else {
            continue;
        };
        if styles.iter().all(|&s| s == 0 || s == 255) {
            continue;
        }
        // SURF_BUMPLIGHT faces store four lightmaps a style.
        let bumped = face_is_bumped(face, &texinfo)?;
        let texels = light.width * light.height;
        let block = texels * 4 * if bumped { 4 } else { 1 };
        let offset = usize::try_from(i32le(face, 20)?)?;
        let mut layers = Vec::new();
        let mut bump_layers = [Vec::new(), Vec::new(), Vec::new()];
        for (k, &style) in styles.iter().take_while(|&&s| s != 255).enumerate() {
            let base = offset + k * block;
            let samples = bytes(data, base, texels * 4)?;
            layers.push((
                u16::from(style),
                samples.as_chunks::<4>().0.iter().map(decode).collect(),
            ));
            if bumped {
                let map = |n: usize| bytes(data, base + n * texels * 4, texels * 4);
                let maps = balanced(samples, [map(1)?, map(2)?, map(3)?]);
                for (bump, light) in bump_layers.iter_mut().zip(maps) {
                    bump.push((u16::from(style), light));
                }
            }
        }
        faces.push(StyledLightmap {
            page: light.page,
            x: light.x,
            y: light.y,
            width: light.width,
            height: light.height,
            styles: layers,
            bump_styles: bumped.then_some(bump_layers),
        });
    }
    Ok(faces)
}

/// Recomposes page `page`'s styled faces: each texel sums its styles' samples times the
/// style's value (`value`; the engine's lightstyle scale, 1 for 'm').
pub fn compose_styles(
    lightmap: &mut Lightmap,
    page: usize,
    faces: &[StyledLightmap],
    value: impl Fn(u16) -> f32,
) {
    let size = usize::from(lightmap.width);
    for face in faces.iter().filter(|f| f.page == page) {
        let rect = (face.x, face.y, face.width, face.height);
        write_styles(&mut lightmap.rgba, size, rect, &face.styles, &value);
        border(&mut lightmap.rgba, size, rect);
        if let (Some(bump_pages), Some(bump_styles)) =
            (lightmap.bump.as_deref_mut(), face.bump_styles.as_ref())
        {
            for (dst, styles) in bump_pages.iter_mut().zip(bump_styles) {
                write_styles(dst, size, rect, styles, &value);
                border(dst, size, rect);
            }
        }
    }
}

fn compose_rect(
    width: usize,
    height: usize,
    styles: &[(u16, Vec<[f32; 3]>)],
    value: &impl Fn(u16) -> f32,
) -> Vec<u16> {
    let size = width + 2;
    let mut rgba = vec![ONE; size * (height + 2) * 4];
    write_styles(&mut rgba, size, (1, 1, width, height), styles, value);
    border(&mut rgba, size, (1, 1, width, height));
    rgba
}

/// One styled face composed as [`compose_styles`] would, with its one-texel border: rows of
/// `width + 2` RGBA16F texels that belong at (`x - 1`, `y - 1`) of its page.
pub fn compose_face(face: &StyledLightmap, value: impl Fn(u16) -> f32) -> Vec<u16> {
    compose_rect(face.width, face.height, &face.styles, &value)
}

/// Directional sub-page `layer` (`0..3`, representing BSP sub-pages `1..=3`) of `face`.
pub fn compose_face_bump(
    face: &StyledLightmap,
    layer: usize,
    value: impl Fn(u16) -> f32,
) -> Option<Vec<u16>> {
    let styles = face.bump_styles.as_ref()?.get(layer)?;
    Some(compose_rect(face.width, face.height, styles, &value))
}

/// Writes `styles` texels at (`x`, `y`) of an RGBA16F image `size` texels wide.
fn write_styles(
    rgba: &mut [u16],
    size: usize,
    (x, y, width, height): (usize, usize, usize, usize),
    styles: &[(u16, Vec<[f32; 3]>)],
    value: &impl Fn(u16) -> f32,
) {
    let values: Vec<f32> = styles.iter().map(|(s, _)| value(*s)).collect();
    for dy in 0..height {
        for dx in 0..width {
            let i = dy * width + dx;
            let mut rgb = [0f32; 3];
            for ((_, samples), v) in styles.iter().zip(&values) {
                for (c, sum) in rgb.iter_mut().enumerate() {
                    *sum += samples[i][c] * v;
                }
            }
            let target = ((y + dy) * size + x + dx) * 4;
            for (c, light) in rgb.iter().enumerate() {
                rgba[target + c] = half::f16::from_f32(light.clamp(0., MAX_LIGHT)).to_bits();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_layers_clamp_only_after_composition() {
        let mut rgba = [ONE; 4];
        let layers = [
            (0, vec![[1.; 3]]),
            (1, vec![[-2.; 3]]),
            (2, vec![[3., 0., 2.]]),
        ];
        write_styles(&mut rgba, 1, (0, 0, 1, 1), &layers, &|s| {
            if s == 2 {
                0.5
            } else {
                1.
            }
        });
        assert_eq!(
            rgba.map(|v| half::f16::from_bits(v).to_f32()),
            [0.5, 0., 0., 1.]
        );
    }

    #[test]
    fn a_composed_face_matches_its_rectangle_of_the_recomposed_page() {
        let face = StyledLightmap {
            page: 0,
            x: 2,
            y: 3,
            width: 2,
            height: 2,
            styles: vec![
                (0, vec![[1., 0.5, 0.25]; 4]),
                (
                    33,
                    vec![[0., 1., 0.], [0., 2., 0.], [0., 3., 0.], [0., 4., 0.]],
                ),
            ],
            bump_styles: None,
        };
        let mut page = Lightmap {
            width: 8,
            height: 8,
            rgba: vec![ONE; 8 * 8 * 4],
            bump: None,
        };
        let value = |s: u16| if s == 33 { 0.5 } else { 1. };
        compose_styles(&mut page, 0, std::slice::from_ref(&face), value);
        let rect = compose_face(&face, value);
        assert_eq!(rect.len(), 4 * 4 * 4);
        for row in 0..4 {
            let start = ((face.y - 1 + row) * 8 + face.x - 1) * 4;
            assert_eq!(page.rgba[start..start + 16], rect[row * 16..row * 16 + 16]);
        }
        // The last texel: 1 + 0, 0.5 + 4 x 0.5, 0.25.
        let texel = |i: usize| half::f16::from_bits(rect[(2 * 4 + 2) * 4 + i]).to_f32();
        assert_eq!([texel(0), texel(1), texel(2)], [1., 2.5, 0.25]);
    }
    #[test]
    fn an_ldr_frame_reads_the_ldr_copies_when_the_map_has_them() {
        let mut lumps = vec![vec![]; 64];
        assert!(
            choose_hdr(&lumps, false),
            "no LDR faces: HDR is all there is"
        );
        lumps[7] = vec![0; 56];
        lumps[8] = vec![0; 4];
        lumps[53] = vec![0; 4];
        lumps[58] = vec![0; 56];
        assert!(choose_hdr(&lumps, true));
        assert!(!choose_hdr(&lumps, false));
    }

    #[test]
    fn rgbexp_and_border() {
        let mut lumps = vec![vec![]; 64];
        let mut face = vec![0u8; 56];
        face[36..40].copy_from_slice(&1i32.to_le_bytes());
        lumps[7] = face;
        // Linear 2.0 (255 * 2^1) and 1.0 are both kept; the border copies the edge texel.
        lumps[8] = vec![255, 0, 0, 1, 0, 255, 0, 0];
        let (pages, refs) = build(&lumps, true).unwrap();
        let r = refs[0].unwrap();
        let p = &pages[r.page];
        let texel = |x: usize| -> [f32; 4] {
            std::array::from_fn(|i| half::f16::from_bits(p.rgba[(r.y * SIZE + x) * 4 + i]).to_f32())
        };
        assert_eq!(texel(r.x), [2., 0., 0., 1.]);
        assert_eq!(texel(r.x - 1), [2., 0., 0., 1.]);
        assert_eq!(texel(r.x + 1), [0., 1., 0., 1.]);
    }

    #[test]
    fn disp_uv_follows_rotated_grid() {
        let light = FaceLight {
            page: 0,
            x: 10,
            y: 20,
            width: 66,
            height: 34,
        };
        assert_eq!(
            light.disp_uv(0., 0.),
            glam::Vec2::new(10.5 / 1024., 20.5 / 1024.)
        );
        assert_eq!(
            light.disp_uv(1., 0.),
            glam::Vec2::new(75.5 / 1024., 20.5 / 1024.)
        );
        assert_eq!(
            light.disp_uv(0., 1.),
            glam::Vec2::new(10.5 / 1024., 53.5 / 1024.)
        );
        assert_eq!(
            light.disp_uv(1., 1.),
            glam::Vec2::new(75.5 / 1024., 53.5 / 1024.)
        );
        assert_eq!(
            light.disp_uv(0.5, 0.5),
            glam::Vec2::new(43. / 1024., 37. / 1024.)
        );
    }

    #[test]
    fn directional_light_maps_are_as_bright_together_as_the_flat_one() {
        // Light from the front: each direction gets 1/sqrt(3) of it; from the side: one gets all.
        let flat = [200, 100, 0, 0, 90, 90, 90, 1];
        let front = [115, 58, 0, 0, 0, 90, 0, 0];
        let side = [115, 58, 0, 0, 0, 0, 0, 0];
        let maps = balanced(&flat, [&front, &front, &side]);
        for (texel, goal) in flat.as_chunks::<4>().0.iter().map(decode).enumerate() {
            for (c, goal) in goal.into_iter().enumerate() {
                let mean = maps.iter().map(|m| m[texel][c]).sum::<f32>() / 3.;
                let lit = maps.iter().any(|m| m[texel][c] > 0.);
                assert!(if lit {
                    (mean - goal).abs() < 1e-4
                } else {
                    mean == 0.
                });
            }
        }
        assert!((maps[0][0][0] - 200. / 255.).abs() < 1e-4 && maps[2][1][1] == 0.);
        assert!((maps[0][1][1] - 1.5 * 180. / 255.).abs() < 1e-4);
    }

    #[test]
    fn surf_bumplight_separates_pages_and_packs_four_directional_subpages() {
        let mut lumps = vec![vec![]; 64];
        let mut texinfo_flat = vec![0u8; 72];
        texinfo_flat[64..68].copy_from_slice(&0i32.to_le_bytes());
        let mut texinfo_bump = vec![0u8; 72];
        texinfo_bump[64..68].copy_from_slice(&0x800i32.to_le_bytes());
        lumps[6] = [texinfo_flat, texinfo_bump].concat();

        let mut f0 = vec![0u8; 56];
        f0[10..12].copy_from_slice(&0i16.to_le_bytes());
        f0[16..20].copy_from_slice(&[0, 255, 255, 255]);
        f0[20..24].copy_from_slice(&0i32.to_le_bytes());
        let mut f1 = vec![0u8; 56];
        f1[10..12].copy_from_slice(&1i16.to_le_bytes());
        f1[16..20].copy_from_slice(&[0, 33, 255, 255]);
        f1[20..24].copy_from_slice(&4i32.to_le_bytes());
        lumps[7] = [f0, f1].concat();

        // 1 flat sample + 4 subpages * 2 styles for f1.
        lumps[8] = vec![
            128, 128, 128, 0, // f0 flat
            85, 170, 85, 0, // f1 style 0 sub0 (flat, the mean of the three below)
            0, 255, 0, 0, // f1 style 0 sub1 (b0)
            0, 0, 255, 0, // f1 style 0 sub2 (b1)
            255, 255, 0, 0, // f1 style 0 sub3 (b2)
            21, 42, 21, 0, // f1 style 33 sub0
            0, 63, 0, 0, // f1 style 33 sub1
            0, 0, 63, 0, // f1 style 33 sub2
            63, 63, 0, 0, // f1 style 33 sub3
        ];

        let (mut pages, refs) = build(&lumps, true).unwrap();
        assert_eq!(pages.len(), 2);
        let r0 = refs[0].unwrap();
        let r1 = refs[1].unwrap();
        assert_ne!(r0.page, r1.page);
        assert!(pages[r0.page].bump.is_none());
        let bump = pages[r1.page].bump.as_ref().expect("bumped page");
        let channel = |slice: &[u16], i: usize| {
            half::f16::from_bits(slice[(r1.y * SIZE + r1.x) * 4 + i]).to_f32()
        };
        assert!((channel(&bump[0], 1) - 1.0).abs() < 1e-2);
        assert!((channel(&bump[1], 2) - 1.0).abs() < 1e-2);
        assert!((channel(&bump[2], 0) - 1.0).abs() < 1e-2);

        let styled = styled_faces(&lumps, true, &refs).unwrap();
        assert_eq!(styled.len(), 1);
        assert!(styled[0].bump_styles.is_some());
        let value = |s: u16| if s == 33 { 0.5 } else { 1. };
        compose_styles(&mut pages[r1.page], r1.page, &styled, value);
        let rect0 = compose_face_bump(&styled[0], 0, value).unwrap();
        let bumped_g = half::f16::from_bits(rect0[(3 + 1) * 4 + 1]).to_f32();
        assert!((bumped_g - (1.0 + 31.5 / 255.0)).abs() < 1e-2);
    }
}
