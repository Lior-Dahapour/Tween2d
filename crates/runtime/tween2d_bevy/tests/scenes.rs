//! Skeletons in Bevy's scenes: spawned from file paths, and their assets found by reflection.
//!
//! AI-generated tests.

use core::any::TypeId;

use bevy::{
    MinimalPlugins,
    scene::{ScenePlugin, WorldSceneExt, bsn},
};
use bevy_app::App;
use bevy_asset::{AssetPath, AssetPlugin, ReflectAsset};
use bevy_ecs::{
    reflect::{AppTypeRegistry, ReflectComponent},
    template::VecTemplate,
};
use tween2d_bevy::prelude::*;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        ScenePlugin,
        Tween2dPlugins,
    ));
    app
}

#[test]
fn a_scene_spawns_a_skeleton_from_file_paths() {
    let mut app = app();
    let skeleton = app
        .world_mut()
        .spawn_scene(bsn! {
            SkeletonInitial {
                rig: "hero.t2skel",
                skins: {VecTemplate(vec!["body.t2skin".into(), "helmet.t2skin".into()])}
            }
        })
        .expect("it depends on no other scene")
        .id();
    let initial = app
        .world()
        .get::<SkeletonInitial>(skeleton)
        .expect("the scene has one");
    assert_eq!(initial.rig.path(), Some(&AssetPath::from("hero.t2skel")));
    let skins: Vec<_> = initial.skins.iter().map(|skin| skin.path()).collect();
    assert_eq!(
        skins,
        [
            Some(&AssetPath::from("body.t2skin")),
            Some(&AssetPath::from("helmet.t2skin")),
        ]
    );
}

#[test]
fn reflection_finds_the_templates_and_the_component_that_spawns_them() {
    let app = app();
    let registry = app.world().resource::<AppTypeRegistry>().read();
    for template in [
        TypeId::of::<SkeletonTemplate>(),
        TypeId::of::<SkinTemplate>(),
    ] {
        assert!(registry.get_type_data::<ReflectAsset>(template).is_some());
    }
    let initial = TypeId::of::<SkeletonInitial>();
    assert!(
        registry
            .get_type_data::<ReflectComponent>(initial)
            .is_some()
    );
}
