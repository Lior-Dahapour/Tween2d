//! The skeleton shader on a real GPU: it compiles for every kind of 2D camera.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use std::{thread, time::Duration};

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    render::pipelined_rendering::PipelinedRenderingPlugin,
    window::{ExitCondition, WindowPlugin},
};
use bevy_ecs::world::World;
use bevy_render::{
    RenderApp,
    render_resource::{
        CachedPipelineState, PipelineCache, SpecializedRenderPipeline, TextureFormat,
    },
};
use bevy_shader::ShaderCacheError;
use bevy_sprite_render::Mesh2dPipelineKey as Key;
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_skeleton_render::SkeletonPipeline;

/// Frames to wait for the GPU to start and the shader to compile.
const FRAMES: usize = 1000;

fn render_world(app: &App) -> &World {
    app.sub_app(RenderApp).world()
}

/// Runs frames until `done`.
fn run_until(app: &mut App, what: &str, done: impl Fn(&World) -> bool) {
    for _ in 0..FRAMES {
        if done(render_world(app)) {
            return;
        }
        app.update();
        thread::sleep(Duration::from_millis(5));
    }
    panic!("{what} took too long");
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn the_shader_compiles_for_every_kind_of_camera() {
    let mut app = App::new();
    // no window: the test only needs the GPU; not pipelined: it reads the render world
    app.add_plugins((
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..WindowPlugin::default()
            })
            .disable::<PipelinedRenderingPlugin>(),
        SkeletonPlugin,
        Tween2dRenderPlugin::default(),
        SkeletonRenderPlugin,
    ));
    app.finish();
    app.cleanup();
    run_until(&mut app, "the pipeline", |world| {
        world.contains_resource::<SkeletonPipeline>()
    });

    let window = Key::from_target_format(TextureFormat::Rgba8UnormSrgb);
    let hdr = Key::from_target_format(TextureFormat::Rgba16Float);
    let msaa = Key::from_msaa_samples(4);
    let tonemapped = window | Key::TONEMAP_IN_SHADER;
    let cameras = [
        window,
        hdr | msaa,
        tonemapped | msaa | Key::TONEMAP_METHOD_LINEAR,
        tonemapped | Key::TONEMAP_METHOD_AGX | Key::DEBAND_DITHER,
        window | Key::SRGB_COMPOSITING,
        window | Key::OKLAB_COMPOSITING,
    ];
    let world = render_world(&app);
    let (pipeline, cache) = (
        world.resource::<SkeletonPipeline>(),
        world.resource::<PipelineCache>(),
    );
    let ids = cameras.map(|key| cache.queue_render_pipeline(pipeline.specialize(key)));

    for (id, key) in ids.into_iter().zip(cameras) {
        run_until(&mut app, "compiling", |world| {
            let cache = world.resource::<PipelineCache>();
            match cache.get_render_pipeline_state(id) {
                CachedPipelineState::Ok(_) => true,
                // Bevy tries again once the shader and its imports are loaded
                CachedPipelineState::Err(
                    ShaderCacheError::ShaderNotLoaded(_)
                    | ShaderCacheError::ShaderImportNotYetAvailable,
                ) => false,
                CachedPipelineState::Err(error) => panic!("{key:?}: {error}"),
                CachedPipelineState::Queued | CachedPipelineState::Creating(_) => false,
            }
        });
    }
}
