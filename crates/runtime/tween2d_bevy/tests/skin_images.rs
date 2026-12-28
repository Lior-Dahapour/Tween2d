//! Whole frames of [`SkeletonRenderPlugin`]'s images: on the texture array while a skin uses them.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::time::TimePlugin;
use bevy_app::{App, SubApp, TaskPoolPlugin};
use bevy_asset::{AssetApp, AssetPlugin, AssetServer, Assets, Handle, RenderAssetUsages};
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_image::Image;
use bevy_math::UVec2;
use bevy_render::{RenderApp, render_phase::DrawFunctions};
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_core::Transform2d;
use tween2d_render::{GpuImageSlot, GpuImages};
use tween2d_skeleton::{SkeletonTemplate, SkinTemplate};

/// Enough frames for a load, or a drop, to go from a skin to its images.
const SETTLE: usize = 4;

/// An app with an empty render world: images are placed, nothing reaches a GPU.
fn app() -> App {
    let mut app = App::new();
    // what Bevy's 2D renderer adds
    let mut render = SubApp::new();
    render.init_resource::<DrawFunctions<Transparent2d>>();
    app.insert_sub_app(RenderApp, render);
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        AssetPlugin::default(),
    ))
    .init_asset::<Image>()
    .add_plugins((
        SkeletonPlugin,
        Tween2dRenderPlugin::default(),
        SkeletonRenderPlugin,
    ));
    app
}

fn settle(app: &mut App) {
    for _ in 0..SETTLE {
        app.update();
    }
}

fn image(size: UVec2, format: TextureFormat, usage: RenderAssetUsages) -> Image {
    let extent = Extent3d {
        width: size.x,
        height: size.y,
        depth_or_array_layers: 1,
    };
    Image::new_fill(extent, TextureDimension::D2, &[255; 4], format, usage)
}

/// Adds a `size` image only the main world uses.
fn add_image(app: &App, size: UVec2) -> Handle<Image> {
    let format = TextureFormat::Rgba8UnormSrgb;
    let image = image(size, format, RenderAssetUsages::MAIN_WORLD);
    app.world().resource::<AssetServer>().add(image)
}

/// A skin that draws `images`, at most two.
fn skin(images: &[&Handle<Image>]) -> SkinTemplate {
    let rig = SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("head", "hip", LinearRgba::WHITE)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let mut builder = SkinTemplate::builder("skin", &rig);
    for (slot, image) in ["head", "body"].into_iter().zip(images) {
        builder = builder.add_image(slot, (*image).clone(), Transform2d::IDENTITY);
    }
    builder.build().expect("the skin is valid")
}

fn add_skin(app: &App, images: &[&Handle<Image>]) -> Handle<SkinTemplate> {
    app.world().resource::<AssetServer>().add(skin(images))
}

fn slot(app: &App, image: &Handle<Image>) -> Option<GpuImageSlot> {
    app.world().resource::<GpuImages>().slot(image.id())
}

fn stored<'a>(app: &'a App, image: &Handle<Image>) -> &'a Image {
    let images = app.world().resource::<Assets<Image>>();
    images.get(image).expect("its handle is held")
}

#[test]
fn a_loaded_skin_s_images_are_placed_and_give_up_their_pixels() {
    let mut app = app();
    let sizes = [UVec2::new(8, 4), UVec2::new(3, 5)];
    let images = sizes.map(|size| add_image(&app, size));
    let unused = add_image(&app, UVec2::ONE);
    let _skin = add_skin(&app, &[&images[0], &images[1]]);
    settle(&mut app);

    for (image, size) in images.iter().zip(sizes) {
        let slot = slot(&app, image).expect("placed");
        let gpu_images = app.world().resource::<GpuImages>();
        assert_eq!(gpu_images.placement(slot).map(|rect| rect.size), Some(size));
        assert_eq!(stored(&app, image).data, None);
        assert_eq!(stored(&app, image).size(), size);
    }
    assert_eq!(slot(&app, &unused), None);
}

#[test]
fn a_skin_waits_for_its_images() {
    let mut app = app();
    let (send, receive) = std::sync::mpsc::channel::<Image>();
    let receive = std::sync::Mutex::new(receive);
    let loading = app.world().resource::<AssetServer>().add_async(async move {
        let receive = receive.lock().expect("used once");
        receive.recv()
    });
    let ready = add_image(&app, UVec2::ONE);
    let _skin = add_skin(&app, &[&ready, &loading]);
    settle(&mut app);
    assert_eq!(slot(&app, &ready), None);

    let format = TextureFormat::Rgba8UnormSrgb;
    let late = image(UVec2::ONE, format, RenderAssetUsages::MAIN_WORLD);
    send.send(late).expect("the load is waiting");
    let mut frames = 0;
    while slot(&app, &loading).is_none() {
        // the load ends on another thread
        std::thread::sleep(core::time::Duration::from_millis(1));
        app.update();
        frames += 1;
        assert!(frames < 5000, "the image never arrived");
    }
    assert!(slot(&app, &ready).is_some());
}

#[test]
fn a_shared_image_is_placed_once_and_freed_with_its_last_skin() {
    let mut app = app();
    let shared = add_image(&app, UVec2::new(8, 8));
    let first = add_skin(&app, &[&shared]);
    settle(&mut app);
    let placed = slot(&app, &shared).expect("placed");

    let second = add_skin(&app, &[&shared]);
    settle(&mut app);
    assert_eq!(slot(&app, &shared), Some(placed));

    let id = shared.id();
    drop((shared, first));
    settle(&mut app);
    assert_eq!(app.world().resource::<GpuImages>().slot(id), Some(placed));

    drop(second);
    settle(&mut app);
    let gpu_images = app.world().resource::<GpuImages>();
    assert_eq!(gpu_images.slot(id), None);
    assert_eq!(gpu_images.placement(placed), None);
}

#[test]
fn an_image_bevy_draws_too_keeps_its_pixels() {
    let mut app = app();
    let format = TextureFormat::Rgba8UnormSrgb;
    let both = image(UVec2::ONE, format, RenderAssetUsages::default());
    let both = app.world().resource::<AssetServer>().add(both);
    let _skin = add_skin(&app, &[&both]);
    settle(&mut app);
    assert!(slot(&app, &both).is_some());
    assert_eq!(stored(&app, &both).data.as_deref(), Some(&[255; 4][..]));
}

#[test]
fn a_refused_image_leaves_the_skin_s_others() {
    let mut app = app();
    let format = TextureFormat::Rgba8Unorm;
    let linear = image(UVec2::ONE, format, RenderAssetUsages::MAIN_WORLD);
    let linear = app.world().resource::<AssetServer>().add(linear);
    let good = add_image(&app, UVec2::ONE);
    let _skin = add_skin(&app, &[&linear, &good]);
    settle(&mut app);
    assert_eq!(slot(&app, &linear), None);
    assert!(slot(&app, &good).is_some());
}

#[test]
fn without_a_renderer_a_skin_loads_and_keeps_its_pixels() {
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        AssetPlugin::default(),
    ))
    .init_asset::<Image>()
    .add_plugins((
        SkeletonPlugin,
        Tween2dRenderPlugin::default(),
        SkeletonRenderPlugin,
    ));
    let image = add_image(&app, UVec2::ONE);
    let _skin = add_skin(&app, &[&image]);
    settle(&mut app);
    assert!(stored(&app, &image).data.is_some());
}
