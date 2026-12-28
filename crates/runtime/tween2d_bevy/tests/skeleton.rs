//! Whole frames with [`SkeletonPlugin`]: no wiring by hand, no frame of delay.
//!
//! AI-generated tests.

use core::f32::consts::FRAC_PI_2;

use bevy::time::TimePlugin;
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{AssetPlugin, Assets};
use bevy_math::Vec2;
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{SkeletonBones, SkeletonInitial, SkeletonTemplate};

/// A hip turned a quarter turn, and an arm 10 along the hip's x axis.
fn arm() -> SkeletonTemplate {
    SkeletonTemplate::builder("arm")
        .add("hip", None, Transform2d::IDENTITY.with_rotation(FRAC_PI_2))
        .add(
            "arm",
            Some("hip"),
            Transform2d::from_translation(Vec2::new(10.0, 0.0)),
        )
        .build()
        .expect("the arm template is valid")
}

#[test]
fn a_template_loaded_after_its_skeleton_fills_it_the_same_frame() {
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        AssetPlugin::default(),
        SkeletonPlugin,
    ));
    let handle = app
        .world()
        .resource::<Assets<SkeletonTemplate>>()
        .reserve_handle();
    let skeleton = app
        .world_mut()
        .spawn(SkeletonInitial {
            rig: handle.clone(),
            skins: Vec::new(),
        })
        .id();
    app.update();

    app.world_mut()
        .resource_mut::<Assets<SkeletonTemplate>>()
        .insert(&handle, arm())
        .expect("the handle was reserved here");
    app.update();

    let arm = arm().find_bone("arm").expect("the template has an arm");
    let world = app
        .world()
        .get::<SkeletonBones>(skeleton)
        .expect("the rig is loaded")
        .world(arm)
        .expect("the bones are filled");
    // the quarter turn sends the arm's x offset up the y axis
    assert!(world.translation.abs_diff_eq(Vec2::new(0.0, 10.0), 1e-5));
}
