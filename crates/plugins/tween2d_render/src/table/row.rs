//! [`PlacementRow`]: one slot's placement, as the shaders read it.

use bevy_math::UVec2;
use bevy_render::render_resource::TextureFormat;
use bytemuck::{Pod, Zeroable};

use crate::GpuImageRect;

/// The table's texel format: one row is one texel of four `u32`s.
pub(crate) const TABLE_FORMAT: TextureFormat = TextureFormat::Rgba32Uint;

/// One slot's placement, packed into one texel of [`TABLE_FORMAT`].
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub(crate) struct PlacementRow {
    /// Top-left corner: x in the low 16 bits, y in the high 16.
    min: u32,
    /// Size: width in the low 16 bits, height in the high 16.
    size: u32,
    /// Layer in the texture array.
    layer: u32,
    /// Unused for now; keeps the row one whole texel.
    spare: u32,
}

impl From<GpuImageRect> for PlacementRow {
    fn from(rect: GpuImageRect) -> Self {
        Self {
            min: pack(rect.min),
            size: pack(rect.size),
            layer: rect.layer,
            spare: 0,
        }
    }
}

/// Two texel coordinates in one `u32`: x low, y high.
fn pack(value: UVec2) -> u32 {
    let half = |v: u32| u32::from(u16::try_from(v).expect("a layer is at most 65535 texels wide"));
    half(value.x) | half(value.y) << 16
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// What the shader does: the inverse of [`pack`].
    fn unpack(word: u32) -> UVec2 {
        UVec2::new(word & 0xFFFF, word >> 16)
    }

    #[test]
    fn a_row_is_one_texel_of_the_table() {
        let texel = TABLE_FORMAT
            .block_copy_size(None)
            .expect("an uncompressed format");
        assert_eq!(size_of::<PlacementRow>(), texel as usize);
    }

    #[test]
    fn coordinates_pack_low_x_high_y() {
        // 96 * 65536 + 512, worked out by hand
        assert_eq!(pack(UVec2::new(512, 96)), 6_291_968);
    }

    #[test]
    fn a_row_unpacks_to_its_rect() {
        let max = u32::from(u16::MAX);
        for rect in [
            GpuImageRect {
                layer: 0,
                min: UVec2::ZERO,
                size: UVec2::ZERO,
            },
            GpuImageRect {
                layer: 3,
                min: UVec2::new(512, 96),
                size: UVec2::new(100, 40),
            },
            GpuImageRect {
                layer: 65534,
                min: UVec2::splat(max),
                size: UVec2::splat(max),
            },
        ] {
            let row = PlacementRow::from(rect);
            let back = GpuImageRect {
                layer: row.layer,
                min: unpack(row.min),
                size: unpack(row.size),
            };
            assert_eq!(back, rect);
        }
    }

    #[test]
    fn rows_cast_to_bytes_field_by_field() {
        let row = PlacementRow::from(GpuImageRect {
            layer: 2,
            min: UVec2::new(1, 0),
            size: UVec2::new(0, 1),
        });
        let rows = [row];
        let bytes: &[u8] = bytemuck::cast_slice(&rows);
        let words: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_ne_bytes(*b))
            .collect();
        assert_eq!(words, [1, 1 << 16, 2, 0]);
    }

    #[test]
    #[should_panic(expected = "65535 texels")]
    fn a_coordinate_past_16_bits_panics() {
        pack(UVec2::new(65536, 0));
    }
}
