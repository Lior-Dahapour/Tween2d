//! [`array_descriptor`]: what the GPU is told the texture array is.

use bevy_render::render_resource::{Extent3d, TextureDescriptor, TextureDimension, TextureUsages};
use wgpu_types::Backend;

use super::FORMAT;

/// The fewest layers: GL and WebGL2 turn a one-layer texture into a plain 2D one, unusable as an array.
pub(crate) const MIN_LAYERS: u32 = 2;

/// A cube map's faces: GL makes a square texture with a multiple of this many layers a cube map.
const CUBE_FACES: u32 = 6;

/// The layers to create for `layers` asked: one more on GL when it would become a cube map.
pub(crate) fn layers_to_create(backend: Backend, layers: u32) -> u32 {
    if backend == Backend::Gl && layers.is_multiple_of(CUBE_FACES) {
        layers + 1
    } else {
        layers
    }
}

/// The texture array: `layers` square layers of `layer_size` texels, one mip level.
///
/// # Panics
///
/// If `layers` is below [`MIN_LAYERS`].
pub(crate) fn array_descriptor(layer_size: u32, layers: u32) -> TextureDescriptor<'static> {
    assert!(
        layers >= MIN_LAYERS,
        "a texture array has at least {MIN_LAYERS} layers"
    );
    TextureDescriptor {
        label: Some("tween2d_images"),
        size: Extent3d {
            width: layer_size,
            height: layer_size,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
        view_formats: &[],
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_square_and_stacked() {
        let descriptor = array_descriptor(2048, 4);
        assert_eq!(
            descriptor.size,
            Extent3d {
                width: 2048,
                height: 2048,
                depth_or_array_layers: 4
            }
        );
        assert_eq!(descriptor.dimension, TextureDimension::D2);
        assert_eq!(descriptor.format, FORMAT);
    }

    #[test]
    fn it_can_be_written_sampled_and_copied_out() {
        let usage = array_descriptor(2048, 4).usage;
        assert!(
            usage.contains(TextureUsages::COPY_DST),
            "uploads write into it"
        );
        assert!(
            usage.contains(TextureUsages::TEXTURE_BINDING),
            "shaders sample it"
        );
        assert!(
            usage.contains(TextureUsages::COPY_SRC),
            "growing copies out of it"
        );
    }

    #[test]
    #[should_panic(expected = "at least 2 layers")]
    fn one_layer_is_refused() {
        array_descriptor(2048, 1);
    }

    #[test]
    fn on_gl_a_cube_map_layer_count_gets_one_more() {
        assert_eq!(layers_to_create(Backend::Gl, 6), 7);
        assert_eq!(layers_to_create(Backend::Gl, 12), 13);
    }

    #[test]
    fn on_gl_other_layer_counts_stay() {
        for layers in [2, 4, 5, 7, 13] {
            assert_eq!(layers_to_create(Backend::Gl, layers), layers);
        }
    }

    #[test]
    fn other_backends_get_what_they_ask() {
        for backend in [
            Backend::Vulkan,
            Backend::Metal,
            Backend::Dx12,
            Backend::BrowserWebGpu,
        ] {
            assert_eq!(layers_to_create(backend, 6), 6);
        }
    }
}
