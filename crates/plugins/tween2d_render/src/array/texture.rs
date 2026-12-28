//! [`GpuTextureArray`]: the texture array itself, in the render world.

use bevy_ecs::resource::Resource;
use bevy_render::{
    render_resource::{Texture, TextureView, TextureViewDescriptor, TextureViewDimension},
    renderer::RenderDevice,
    settings::WgpuLimits,
};
use thiserror::Error;
use wgpu_types::Backend;

use super::{
    ImageArraySettings,
    descriptor::{array_descriptor, layers_to_create},
};

/// Texture array error for [`GpuTextureArray::new`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArrayError {
    /// A layer is wider than this GPU allows.
    #[error("a {layer_size} texel layer is over this GPU's limit of {max}")]
    LayerTooLarge {
        /// The requested layer size.
        layer_size: u32,
        /// This GPU's widest 2D texture.
        max: u32,
    },
    /// More layers than this GPU allows.
    #[error("{layers} layers are over this GPU's limit of {max}")]
    TooManyLayers {
        /// The requested layer count.
        layers: u32,
        /// This GPU's most layers in one texture.
        max: u32,
    },
}

/// The render world's texture array, and its view for shaders.
#[derive(Resource, Debug)]
pub struct GpuTextureArray {
    texture: Texture,
    view: TextureView,
}

impl GpuTextureArray {
    /// Creates the array `settings` describe on `device`, which runs on `backend`.
    ///
    /// On GL it may hold one layer more than asked, which no image is placed in.
    ///
    /// # Errors
    ///
    /// [`ArrayError`] if this GPU cannot hold layers that big or that many.
    ///
    /// # Panics
    ///
    /// If `layers` is below 2.
    pub fn new(
        device: &RenderDevice,
        backend: Backend,
        settings: ImageArraySettings,
    ) -> Result<Self, ArrayError> {
        let ImageArraySettings { layer_size, layers } = settings;
        let layers = layers_to_create(backend, layers);
        check_limits(&device.limits(), layer_size, layers)?;
        let texture = device.create_texture(&array_descriptor(layer_size, layers));
        let view = texture.create_view(&TextureViewDescriptor {
            label: Some("tween2d_images"),
            dimension: Some(TextureViewDimension::D2Array),
            ..TextureViewDescriptor::default()
        });
        Ok(Self { texture, view })
    }

    /// The texture, for uploads and copies.
    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    /// Its view as a 2D array, for shaders.
    pub fn view(&self) -> &TextureView {
        &self.view
    }
}

/// Whether a GPU with `limits` can hold the array.
fn check_limits(limits: &WgpuLimits, layer_size: u32, layers: u32) -> Result<(), ArrayError> {
    if layer_size > limits.max_texture_dimension_2d {
        return Err(ArrayError::LayerTooLarge {
            layer_size,
            max: limits.max_texture_dimension_2d,
        });
    }
    if layers > limits.max_texture_array_layers {
        return Err(ArrayError::TooManyLayers {
            layers,
            max: limits.max_texture_array_layers,
        });
    }
    Ok(())
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::array::descriptor::MIN_LAYERS;

    /// wgpu's WebGL2 minimums: 2048 texel textures, 256 layers.
    const WEBGL2: WgpuLimits = WgpuLimits::downlevel_webgl2_defaults();

    #[test]
    fn the_default_settings_fit_every_gpu() {
        let ImageArraySettings { layer_size, layers } = ImageArraySettings::default();
        assert_eq!(check_limits(&WEBGL2, layer_size, layers), Ok(()));
        assert!(layers >= MIN_LAYERS);
    }

    #[test]
    fn the_planned_layers_fit_everywhere() {
        assert_eq!(check_limits(&WEBGL2, 2048, 256), Ok(()));
    }

    #[test]
    fn layers_wider_than_the_gpu_allows_are_refused() {
        assert_eq!(
            check_limits(&WEBGL2, 4096, 4),
            Err(ArrayError::LayerTooLarge {
                layer_size: 4096,
                max: 2048
            })
        );
    }

    #[test]
    fn more_layers_than_the_gpu_allows_are_refused() {
        assert_eq!(
            check_limits(&WEBGL2, 2048, 257),
            Err(ArrayError::TooManyLayers {
                layers: 257,
                max: 256
            })
        );
    }
}
