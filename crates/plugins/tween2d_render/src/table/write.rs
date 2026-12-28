//! [`write_row`]: writes one slot's placement into the table.

use bevy_render::{
    render_resource::{
        Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    },
    renderer::RenderQueue,
};

use super::{GpuPlacementTable, PlacementRow, row_texel};
use crate::{GpuImageRect, GpuImageSlot};

/// Writes `rect` as `slot`'s row: one texel at the slot's place in the table.
pub(crate) fn write_row(
    queue: &RenderQueue,
    table: &GpuPlacementTable,
    slot: GpuImageSlot,
    rect: GpuImageRect,
) {
    let texel = row_texel(slot.index());
    let row = PlacementRow::from(rect);
    queue.write_texture(
        TexelCopyTextureInfo {
            texture: table.texture(),
            mip_level: 0,
            origin: Origin3d {
                x: texel.x,
                y: texel.y,
                z: 0,
            },
            aspect: TextureAspect::All,
        },
        bytemuck::bytes_of(&row),
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size_of::<PlacementRow>() as u32),
            rows_per_image: Some(1),
        },
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
}
