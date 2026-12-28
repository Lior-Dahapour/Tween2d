//! [`init_gpu_images`]: creates everything the GPU needs for images when the renderer starts.

use bevy_ecs::{
    error::Result,
    system::{Commands, InMut, Res},
};
use bevy_render::renderer::{RenderAdapterInfo, RenderDevice};

use crate::{GpuPlacementTable, GpuTextureArray, ImageArraySettings};

/// Creates the [`GpuTextureArray`] and the [`GpuPlacementTable`]; run it `.with_input(settings)`.
///
/// # Errors
///
/// [`ArrayError`](crate::ArrayError) if this GPU cannot hold the array; Bevy's error handler gets it.
pub fn init_gpu_images(
    InMut(settings): InMut<ImageArraySettings>,
    mut commands: Commands,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapterInfo>,
) -> Result {
    commands.insert_resource(GpuTextureArray::new(&device, adapter.backend, *settings)?);
    commands.insert_resource(GpuPlacementTable::new(&device));
    Ok(())
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_ecs::system::{IntoSystem, assert_is_system};

    use super::*;

    #[test]
    fn it_runs_with_its_settings_as_input() {
        let system = IntoSystem::<InMut<ImageArraySettings>, Result, _>::with_input(
            init_gpu_images,
            ImageArraySettings::default(),
        );
        assert_is_system(system);
    }
}
