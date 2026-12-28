//! [`write_image_uploads`]: writes queued images into the texture array, and their rows into the table.

use bevy_ecs::system::{Local, Res, ResMut};
use bevy_render::{
    render_resource::{
        Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    },
    renderer::RenderQueue,
};

use super::{BYTES_PER_TEXEL, GpuTextureArray, pad::pad_into};
use crate::{GpuImageRect, GpuPlacementTable, ImageUploads, pool::PADDING, table::write_row};

/// Pads each queued image into its place in the array, writes its table row, then empties the queue.
pub fn write_image_uploads(
    mut uploads: ResMut<ImageUploads>,
    array: Res<GpuTextureArray>,
    table: Res<GpuPlacementTable>,
    queue: Res<RenderQueue>,
    mut padded: Local<Vec<u8>>,
) {
    if uploads.0.is_empty() {
        return;
    }
    for upload in uploads.0.drain(..) {
        pad_into(&upload.pixels, upload.rect.size, &mut padded);
        let (origin, size) = padded_region(upload.rect);
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: array.texture(),
                mip_level: 0,
                origin,
                aspect: TextureAspect::All,
            },
            &padded,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * BYTES_PER_TEXEL as u32),
                rows_per_image: Some(size.height),
            },
            size,
        );
        // update the gpu placement "texture"
        write_row(&queue, &table, upload.slot, upload.rect);
    }
}

/// Where an image's padded block goes: its corner and size in the array.
fn padded_region(rect: GpuImageRect) -> (Origin3d, Extent3d) {
    let corner = rect.min - PADDING;
    let size = rect.size + 2 * PADDING;
    (
        Origin3d {
            x: corner.x,
            y: corner.y,
            z: rect.layer,
        },
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
    )
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_math::UVec2;

    use super::*;
    use crate::GpuTexturePool;

    #[test]
    fn the_padded_block_lands_on_the_room_the_pool_kept() {
        assert_eq!(PADDING, 2, "the numbers below are for 2 texels of padding");
        let rect = GpuImageRect {
            layer: 3,
            min: UVec2::new(10, 20),
            size: UVec2::new(5, 4),
        };
        let (origin, size) = padded_region(rect);

        assert_eq!(origin, Origin3d { x: 8, y: 18, z: 3 });
        assert_eq!(
            size,
            Extent3d {
                width: 9,
                height: 8,
                depth_or_array_layers: 1
            }
        );
    }

    #[test]
    fn a_layer_full_of_padded_blocks_stays_inside_it() {
        // one image exactly as big as a layer allows
        let mut pool = GpuTexturePool::new(64, 2);
        let slot = pool.alloc(UVec2::splat(64 - 2 * PADDING)).unwrap();
        let (origin, size) = padded_region(pool.placement(slot).unwrap());

        assert_eq!((origin.x, origin.y), (0, 0));
        assert_eq!((size.width, size.height), (64, 64));
    }
}
