//! [`Tween2dRenderPlugin`]: the texture array every Tween2d renderer draws from.

use bevy_app::{App, Plugin, PostUpdate};
use bevy_asset::{AssetEvent, AssetEventSystems};
use bevy_ecs::{schedule::IntoScheduleConfigs, system::IntoSystem};
use bevy_image::Image;
use bevy_render::{ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use tween2d_render::{
    GpuImages, ImageArraySettings, ImageUploads, extract_image_uploads, free_removed_images,
    init_gpu_images, write_image_uploads,
};

/// Adds the texture array and its uploads; add it after Bevy's `RenderPlugin`, without which it adds nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tween2dRenderPlugin {
    /// Each layer's side, in texels.
    pub layer_size: u32,
    /// Layers at startup; at least 2.
    pub layers: u32,
}

impl Default for Tween2dRenderPlugin {
    fn default() -> Self {
        let ImageArraySettings { layer_size, layers } = ImageArraySettings::default();
        Self { layer_size, layers }
    }
}

impl Plugin for Tween2dRenderPlugin {
    fn build(&self, app: &mut App) {
        let settings = ImageArraySettings {
            layer_size: self.layer_size,
            layers: self.layers,
        };
        // no renderer, no images: uploads would pile up with nothing to write them
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<ImageUploads>()
            .add_systems(RenderStartup, init_gpu_images.with_input(settings))
            .add_systems(ExtractSchedule, extract_image_uploads)
            .add_systems(
                Render,
                write_image_uploads.in_set(RenderSystems::PrepareResources),
            );
        app.insert_resource(GpuImages::new(settings))
            .add_message::<AssetEvent<Image>>()
            .add_systems(PostUpdate, free_removed_images.after(AssetEventSystems));
    }
}
