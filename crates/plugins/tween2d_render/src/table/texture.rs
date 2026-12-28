//! [`GpuPlacementTable`]: the placement table itself, in the render world.

use bevy_ecs::resource::Resource;
use bevy_render::{
    render_resource::{Texture, TextureView, TextureViewDescriptor},
    renderer::RenderDevice,
};

use super::{TABLE_HEIGHT, table_descriptor};

/// The render world's placement table, and its view for shaders.
#[derive(Resource, Debug)]
pub struct GpuPlacementTable {
    texture: Texture,
    view: TextureView,
}

impl GpuPlacementTable {
    /// Creates the table on `device`, at its starting height.
    pub fn new(device: &RenderDevice) -> Self {
        let texture = device.create_texture(&table_descriptor(TABLE_HEIGHT));
        let view = texture.create_view(&TextureViewDescriptor {
            label: Some("tween2d_placements"),
            ..TextureViewDescriptor::default()
        });
        Self { texture, view }
    }

    /// The table texture, for copies into it.
    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    /// The table as shaders read it: a 2D texture of `u32` texels.
    pub fn view(&self) -> &TextureView {
        &self.view
    }
}
