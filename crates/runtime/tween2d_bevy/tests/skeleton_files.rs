//! Whole frames with [`SkeletonPlugin`]: a skeleton, its skin and a clip, spawned from their files.
//!
//! AI-generated tests.
#![cfg(feature = "assets")]

use std::{path::Path, thread, time::Duration};

use bevy::time::TimePlugin;
use bevy_animation::AnimationClip;
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{
    AssetApp, AssetPlugin, AssetServer,
    io::{
        AssetSourceBuilder, AssetSourceId,
        memory::{Dir, MemoryAssetReader},
    },
};
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    SkeletonBones, SkeletonCurve, SkeletonInitial, SkeletonTemplate, SkinTemplate,
};
use tween2d_skeleton_asset::{save_clip, save_skeleton, save_skin};

/// Frames to wait for the files.
const FRAMES: usize = 1000;

#[test]
fn a_skeleton_spawned_from_its_files_is_ready_once_they_load() {
    let rig = SkeletonTemplate::builder("human")
        .add("hip", None, Transform2d::IDENTITY)
        .build()
        .expect("the rig is valid");
    // no images: they need a renderer
    let skin = SkinTemplate::builder("bare", &rig).build().expect("valid");
    let skin = save_skin(&skin, &rig, &"human.t2skel".into(), |_| None).expect("it has no images");
    let root = Dir::default();
    root.insert_asset(Path::new("human.t2skel"), save_skeleton(&rig));
    root.insert_asset(Path::new("bare.t2skin"), skin);
    let still = SkeletonCurve::builder(&rig).build().expect("valid");
    let still = save_clip(&still, &rig, &"human.t2skel".into()).expect("its own skeleton");
    root.insert_asset(Path::new("still.t2clip"), still);

    let mut app = App::new();
    let files = AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() }));
    app.register_asset_source(AssetSourceId::Default, files)
        .add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            AssetPlugin::default(),
            SkeletonPlugin,
        ));
    let server = app.world().resource::<AssetServer>().clone();
    let skin = server.load("bare.t2skin");
    let clip = server.load::<AnimationClip>("still.t2clip");
    let initial = SkeletonInitial {
        rig: server.load("human.t2skel"),
        skins: vec![skin.clone()],
    };
    let skeleton = app.world_mut().spawn(initial).id();

    for _ in 0..FRAMES {
        app.update();
        if app.world().get::<SkeletonBones>(skeleton).is_some()
            && server.is_loaded_with_dependencies(&skin)
            && server.is_loaded_with_dependencies(&clip)
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("the files never loaded");
}
