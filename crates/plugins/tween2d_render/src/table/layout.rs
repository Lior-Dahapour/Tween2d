//! The table's layout: one texel per slot, in texel rows of [`TABLE_WIDTH`] slots.

use bevy_math::UVec2;
use bevy_render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureUsages};

use super::TABLE_FORMAT;

/// Slots per texel row: wgpu's WebGL2 minimum texture width, so every GPU takes it.
pub(crate) const TABLE_WIDTH: u32 = 2048;

/// Texel rows: one for now, until the table can grow.
pub(crate) const TABLE_HEIGHT: u32 = 1;

/// Slots the table holds.
pub(crate) const TABLE_SLOTS: usize = (TABLE_WIDTH * TABLE_HEIGHT) as usize;

/// The texel holding slot `index`'s row.
///
/// # Panics
///
/// If `index` does not fit in a `u32`.
pub(crate) fn row_texel(index: usize) -> UVec2 {
    let index = u32::try_from(index).expect("the pool keeps slot indexes in a u32");
    UVec2::new(index % TABLE_WIDTH, index / TABLE_WIDTH)
}

/// The table texture: `height` texel rows of [`TABLE_WIDTH`] slots, one mip level.
///
/// # Panics
///
/// If `height` is 0.
pub(crate) fn table_descriptor(height: u32) -> TextureDescriptor<'static> {
    assert!(height > 0, "the table has at least one texel row");
    TextureDescriptor {
        label: Some("tween2d_placements"),
        size: Extent3d {
            width: TABLE_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TABLE_FORMAT,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
        view_formats: &[],
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_fill_a_texel_row_then_wrap() {
        assert_eq!(row_texel(0), UVec2::new(0, 0));
        assert_eq!(row_texel(2047), UVec2::new(2047, 0));
        assert_eq!(row_texel(2048), UVec2::new(0, 1));
        // 5000 = 2 * 2048 + 904
        assert_eq!(row_texel(5000), UVec2::new(904, 2));
    }

    #[test]
    fn every_slot_has_its_own_texel_inside_the_table() {
        let (slots, height) = (3 * TABLE_WIDTH as usize, 3);
        let mut seen = bevy_platform::collections::HashSet::new();
        for index in 0..slots {
            let texel = row_texel(index);
            assert!(
                texel.x < TABLE_WIDTH && texel.y < height,
                "slot {index} is outside"
            );
            assert!(seen.insert(texel), "slot {index} shares a texel");
        }
    }

    #[test]
    fn the_table_is_one_2d_texture_of_rows() {
        let descriptor = table_descriptor(3);
        assert_eq!(
            descriptor.size,
            Extent3d {
                width: TABLE_WIDTH,
                height: 3,
                depth_or_array_layers: 1
            }
        );
        assert_eq!(descriptor.dimension, TextureDimension::D2);
        assert_eq!(descriptor.format, TABLE_FORMAT);
    }

    #[test]
    fn it_can_be_written_read_and_copied_out() {
        let usage = table_descriptor(1).usage;
        assert!(
            usage.contains(TextureUsages::COPY_DST),
            "the writer writes rows"
        );
        assert!(
            usage.contains(TextureUsages::TEXTURE_BINDING),
            "shaders read rows"
        );
        assert!(
            usage.contains(TextureUsages::COPY_SRC),
            "growing copies rows out"
        );
    }

    #[test]
    #[should_panic(expected = "at least one texel row")]
    fn zero_height_is_refused() {
        table_descriptor(0);
    }
}
