//! Whole frames: skeletons fill from their template and compute world transforms.
//!
//! AI-generated tests.

use core::f32::consts::FRAC_PI_2;

use bevy_app::{App, TaskPoolPlugin, Update};
use bevy_asset::{AssetApp, AssetPlugin, Assets, Handle};
use bevy_ecs::prelude::*;
use bevy_math::Vec2;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    Skeleton, SkeletonBones, SkeletonInitial, SkeletonTemplate, SkinChange, init_skeletons,
    update_world_transforms,
};
use uuid::Uuid;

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

/// Changes seen after the world pass.
#[derive(Resource, Default)]
struct Changes(usize);

fn count_changes(changed: Query<(), Changed<SkeletonBones>>, mut changes: ResMut<Changes>) {
    changes.0 += changed.iter().count();
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
        .init_asset::<SkeletonTemplate>()
        .init_resource::<Changes>()
        .add_message::<SkinChange>()
        .add_systems(
            Update,
            (init_skeletons, update_world_transforms, count_changes).chain(),
        );
    app
}

fn templates(app: &mut App) -> Mut<'_, Assets<SkeletonTemplate>> {
    app.world_mut().resource_mut::<Assets<SkeletonTemplate>>()
}

fn spawn(app: &mut App, template: Handle<SkeletonTemplate>) -> Entity {
    app.world_mut()
        .spawn(SkeletonInitial {
            rig: template,
            skins: Vec::new(),
        })
        .id()
}

fn load(app: &mut App, handle: &Handle<SkeletonTemplate>) {
    templates(app)
        .insert(handle, arm())
        .expect("the handle was reserved here");
}

fn is_skeleton(app: &App, entity: Entity) -> bool {
    app.world().get::<Skeleton>(entity).is_some()
}

fn bones(app: &App, skeleton: Entity) -> &SkeletonBones {
    app.world()
        .get::<SkeletonBones>(skeleton)
        .expect("the rig is loaded")
}

fn arm_origin(app: &App, skeleton: Entity) -> Vec2 {
    let arm = arm().find_bone("arm").expect("the template has an arm");
    bones(app, skeleton)
        .world(arm)
        .expect("the bones are filled")
        .translation
}

#[test]
fn a_skeleton_spawned_after_its_rig_is_ready_the_same_frame() {
    let mut app = app();
    let handle = templates(&mut app).add(arm());
    let skeleton = spawn(&mut app, handle);
    app.update();
    assert!(app.world().get::<SkeletonInitial>(skeleton).is_none());
    assert_eq!(bones(&app, skeleton).bones().len(), 2);
    // the quarter turn sends the arm's x offset up the y axis
    assert!(arm_origin(&app, skeleton).abs_diff_eq(Vec2::new(0.0, 10.0), 1e-5));
}

#[test]
fn skeletons_waiting_on_one_rig_are_all_ready_when_it_loads() {
    let mut app = app();
    let handle = templates(&mut app).reserve_handle();
    let skeletons = [
        spawn(&mut app, handle.clone()),
        spawn(&mut app, handle.clone()),
    ];
    app.update();
    assert!(skeletons.iter().all(|&entity| !is_skeleton(&app, entity)));

    load(&mut app, &handle);
    app.update();
    for skeleton in skeletons {
        assert!(arm_origin(&app, skeleton).abs_diff_eq(Vec2::new(0.0, 10.0), 1e-5));
    }
}

#[test]
fn a_skeleton_despawned_while_waiting_leaves_the_others_waiting() {
    let mut app = app();
    let handle = templates(&mut app).reserve_handle();
    let gone = spawn(&mut app, handle.clone());
    let kept = spawn(&mut app, handle.clone());
    app.update();
    app.world_mut().despawn(gone);

    load(&mut app, &handle);
    app.update();
    assert!(app.world().get_entity(gone).is_err());
    assert!(is_skeleton(&app, kept));
}

#[test]
fn a_rig_swapped_while_waiting_is_the_one_used() {
    let mut app = app();
    let first = templates(&mut app).reserve_handle();
    let second = templates(&mut app).reserve_handle();
    let skeleton = spawn(&mut app, first.clone());
    app.update();
    app.world_mut()
        .get_mut::<SkeletonInitial>(skeleton)
        .expect("the rig is still loading")
        .rig = second.clone();
    app.update();

    load(&mut app, &first);
    app.update();
    assert!(!is_skeleton(&app, skeleton));

    load(&mut app, &second);
    app.update();
    let used = app.world().get::<Skeleton>(skeleton);
    assert_eq!(used.map(Skeleton::template), Some(&second));
}

#[test]
fn starting_skins_are_equipped_once_in_order() {
    let mut app = app();
    let rig = templates(&mut app).add(arm());
    let skins = [1, 2].map(|n| Handle::from(Uuid::from_u128(n)));
    let hero = app
        .world_mut()
        .spawn(SkeletonInitial {
            rig,
            skins: skins.to_vec(),
        })
        .id();
    app.update();
    app.update();

    let equipped: Vec<_> = app
        .world_mut()
        .resource_mut::<Messages<SkinChange>>()
        .drain()
        .map(|change| match change {
            SkinChange::Equip { entity, skin } => (entity, skin),
            SkinChange::Unequip { .. } => panic!("nothing was unequipped"),
        })
        .collect();
    let [bottom, top] = skins;
    assert_eq!(equipped, [(hero, bottom), (hero, top)]);
}

#[test]
fn moving_a_bone_moves_its_children() {
    let mut app = app();
    let handle = templates(&mut app).add(arm());
    let skeleton = spawn(&mut app, handle);
    app.update();

    let hip = arm().find_bone("hip").expect("the template has a hip");
    let mut bones = app
        .world_mut()
        .get_mut::<SkeletonBones>(skeleton)
        .expect("every skeleton has bones");
    bones.local_mut(hip).expect("the bones are filled").rotation = 0.0;
    app.update();
    assert!(arm_origin(&app, skeleton).abs_diff_eq(Vec2::new(10.0, 0.0), 1e-5));
}

#[test]
fn quiet_frames_mark_nothing_changed() {
    let mut app = app();
    let handle = templates(&mut app).add(arm());
    spawn(&mut app, handle);
    app.update();
    app.world_mut().resource_mut::<Changes>().0 = 0;

    app.update();
    assert_eq!(app.world().resource::<Changes>().0, 0);
}
