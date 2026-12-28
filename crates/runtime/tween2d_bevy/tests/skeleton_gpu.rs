//! A whole app on a real GPU: a skeleton's equipment reaches it, and leaves with the skeleton.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use std::{thread, time::Duration};

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    render::{
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
    window::{ExitCondition, WindowPlugin},
};
use bevy_asset::{AssetServer, Assets, RenderAssetUsages};
use bevy_camera::{Camera2d, RenderTarget};
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::entity::Entity;
use bevy_image::Image;
use bevy_math::UVec2;
use bevy_render::{RenderApp, render_phase::ViewSortedRenderPhases};
use bevy_transform::components::Transform;
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_core::Transform2d;
use tween2d_skeleton::{SkeletonInitial, SkeletonTemplate, SkinTemplate};
use tween2d_skeleton_render::{
    SkeletonAllocator, SkeletonBindGroups, SkeletonPoses, SkeletonRanges,
};

/// Frames to wait for the GPU to start and the skin to load.
const FRAMES: usize = 500;

fn ranges(app: &App, skeleton: Entity) -> Option<SkeletonRanges> {
    let render = app.sub_app(RenderApp).world();
    render.get_resource::<SkeletonAllocator>()?.ranges(skeleton)
}

/// An app with the hero, once she is on the GPU.
fn app_with_hero() -> (App, Entity) {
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

    let rig = SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let server = app.world().resource::<AssetServer>().clone();
    let image = server.add(Image::new_fill(
        Extent3d::default(),
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    ));
    let shirt = SkinTemplate::builder("shirt", &rig)
        .add_image("body", image, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    let skins = vec![server.add(shirt)];
    let mut rigs = app.world_mut().resource_mut::<Assets<SkeletonTemplate>>();
    let rig = rigs.add(rig);
    let hero = app.world_mut().spawn(SkeletonInitial { rig, skins }).id();

    let mut frames = 0;
    while ranges(&app, hero).is_none() {
        app.update();
        thread::sleep(Duration::from_millis(1));
        frames += 1;
        assert!(frames < FRAMES, "Hero never reached the GPU");
    }
    (app, hero)
}

/// Whether the shader can read the hero's rows this frame.
fn has_bind_group(app: &App, hero: Entity) -> bool {
    let render = app.sub_app(RenderApp).world();
    let buffers = render.resource::<SkeletonAllocator>().buffers(hero);
    let rows = buffers.expect("Hero is on the GPU").rows;
    render.resource::<SkeletonBindGroups>().get(rows).is_some()
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_skeleton_is_on_the_gpu_while_it_exists() {
    let (mut app, hero) = app_with_hero();
    let placed = ranges(&app, hero);
    assert_eq!(placed.map(|ranges| ranges.triangle_count), Some(2));
    app.update();
    assert_eq!(ranges(&app, hero), placed);

    app.world_mut().despawn(hero);
    app.update();
    assert_eq!(ranges(&app, hero), None);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn the_shader_has_what_it_reads_while_a_camera_sees_someone() {
    let (mut app, hero) = app_with_hero();
    assert!(!has_bind_group(&app, hero), "no camera yet");

    let size = UVec2::splat(100);
    app.world_mut()
        .spawn((Camera2d, RenderTarget::None { size }));
    app.update();
    app.update();
    assert!(has_bind_group(&app, hero));

    let mut transform = app.world_mut().get_mut::<Transform>(hero);
    let transform = transform.as_mut().expect("the plugin adds it");
    transform.translation.x = 1000.0;
    app.update();
    assert!(!has_bind_group(&app, hero), "she left the screen");
}

/// A camera at `x` that sees 50 to each side.
fn add_camera(app: &mut App, x: f32) {
    let size = UVec2::splat(100);
    let camera = (
        Camera2d,
        RenderTarget::None { size },
        Transform::from_xyz(x, 0.0, 0.0),
    );
    app.world_mut().spawn(camera);
}

/// How many skeletons each camera has in line, fewest first, and how many commands were sent.
fn in_line(app: &App) -> (Vec<usize>, usize) {
    let render = app.sub_app(RenderApp).world();
    let phases = render.resource::<ViewSortedRenderPhases<Transparent2d>>();
    let mut lines: Vec<_> = phases.values().map(|phase| phase.items.len()).collect();
    lines.sort_unstable();
    (lines, render.resource::<SkeletonPoses>().commands.len())
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_skeleton_is_in_line_only_for_the_cameras_that_see_it() {
    let (mut app, hero) = app_with_hero();
    add_camera(&mut app, 0.0);
    add_camera(&mut app, 1000.0);
    // a few frames: last frame's must not pile up
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(in_line(&app), (vec![0, 1], 1));

    add_camera(&mut app, 10.0);
    app.update();
    app.update();
    assert_eq!(in_line(&app), (vec![0, 1, 1], 2), "a command per camera");

    app.world_mut().despawn(hero);
    app.update();
    assert_eq!(in_line(&app), (vec![0, 0, 0], 0));
}
