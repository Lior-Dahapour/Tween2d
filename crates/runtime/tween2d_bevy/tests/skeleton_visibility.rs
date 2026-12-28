//! Bevy's own culling on skeletons: seen by a camera while any part of them is on screen, and only
//! then are their bones sent.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use core::{any::TypeId, f32::consts::FRAC_PI_2};

use bevy::time::TimePlugin;
use bevy::{
    mesh::MeshPlugin,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_app::{App, Last, SubApp, TaskPoolPlugin};
use bevy_asset::{AssetApp, AssetPlugin, AssetServer, Assets, RenderAssetUsages};
use bevy_camera::{
    Camera, CameraProjection, OrthographicProjection,
    primitives::Aabb,
    visibility::{VisibilityPlugin, VisibleEntities},
};
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::{
    entity::Entity,
    query::Changed,
    resource::Resource,
    system::{Query, ResMut},
};
use bevy_image::Image;
use bevy_math::{UVec2, Vec2};
use bevy_render::{RenderApp, render_phase::DrawFunctions};
use bevy_transform::{
    TransformPlugin,
    components::{GlobalTransform, Transform},
};
use tween2d_bevy::Tween2dPlugins;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BoneId, Skeleton, SkeletonBones, SkeletonInitial, SkeletonTemplate, SkinTemplate,
};
use tween2d_skeleton_render::SkeletonPoses;

/// The camera sees from -100 to 100 both ways.
const VIEW: f32 = 200.0;

/// How many boxes changed in the last frame.
#[derive(Resource, Default)]
struct ChangedBoxes(usize);

/// The hero, with a sword 60 long that her hand holds straight up.
struct Scene {
    app: App,
    camera: Entity,
    hero: Entity,
    hand: BoneId,
}

impl Scene {
    fn new() -> Self {
        let mut app = App::new();
        // what Bevy's 2D renderer adds
        let mut render = SubApp::new();
        render.init_resource::<DrawFunctions<Transparent2d>>();
        app.insert_sub_app(RenderApp, render);
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            AssetPlugin::default(),
            TransformPlugin,
        ))
        .init_asset::<Image>()
        .add_plugins((MeshPlugin, VisibilityPlugin, Tween2dPlugins))
        .init_resource::<ChangedBoxes>()
        .add_systems(
            Last,
            |boxes: Query<(), Changed<Aabb>>, mut changed: ResMut<ChangedBoxes>| {
                changed.0 = boxes.iter().count();
            },
        );
        let rig = SkeletonTemplate::builder("rig")
            .add("hand", None, Transform2d::IDENTITY)
            .add_slot("hand", "hand", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let hand = rig.find_bone("hand").expect("in the rig");
        let server = app.world().resource::<AssetServer>().clone();
        let size = UVec2::new(10, 60);
        let image = server.add(Image::new_fill(
            Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255; 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD,
        ));
        let up = Transform2d::from_translation(Vec2::new(0.0, 30.0));
        let sword = SkinTemplate::builder("sword", &rig)
            .add_image("hand", image, up)
            .build()
            .expect("the skin is valid");
        let skins = vec![server.add(sword)];
        let mut rigs = app.world_mut().resource_mut::<Assets<SkeletonTemplate>>();
        let rig = rigs.add(rig);
        let hero = app.world_mut().spawn(SkeletonInitial { rig, skins }).id();

        let mut projection = OrthographicProjection::default_2d();
        projection.update(VIEW, VIEW);
        let frustum = projection.compute_frustum(&GlobalTransform::IDENTITY);
        let camera = (Camera::default(), VisibleEntities::default(), frustum);
        let camera = app.world_mut().spawn(camera).id();
        app.update();
        Self {
            app,
            camera,
            hero,
            hand,
        }
    }

    fn stand_at(&mut self, x: f32) {
        let mut transform = self.app.world_mut().get_mut::<Transform>(self.hero);
        transform
            .as_mut()
            .expect("the plugin adds it")
            .translation
            .x = x;
    }

    fn turn_hand(&mut self, angle: f32) {
        let mut bones = self.app.world_mut().get_mut::<SkeletonBones>(self.hero);
        let hand = bones.as_mut().and_then(|bones| bones.local_mut(self.hand));
        hand.expect("in the rig").rotation = angle;
    }

    /// Whether the camera sees the hero after another frame.
    fn is_seen(&mut self) -> bool {
        self.app.update();
        let visible = self.app.world().get::<VisibleEntities>(self.camera);
        let skeletons = visible
            .expect("on the camera")
            .get(TypeId::of::<Skeleton>());
        skeletons.contains(&self.hero)
    }
}

#[test]
fn a_skeleton_is_seen_only_while_on_screen() {
    let mut scene = Scene::new();
    assert!(scene.is_seen());
    scene.stand_at(1000.0);
    assert!(!scene.is_seen());
    scene.stand_at(0.0);
    assert!(scene.is_seen());
}

#[test]
fn a_sword_reaching_into_the_screen_is_enough() {
    let mut scene = Scene::new();
    // 40 past the edge, the sword up
    scene.stand_at(140.0);
    assert!(!scene.is_seen());
    // turned to the left it reaches 60, into the screen
    scene.turn_hand(FRAC_PI_2);
    assert!(scene.is_seen());
    scene.turn_hand(-FRAC_PI_2);
    assert!(!scene.is_seen());
}

#[test]
fn a_box_changes_only_when_the_bones_move() {
    let mut scene = Scene::new();
    scene.app.update();
    assert_eq!(scene.app.world().resource::<ChangedBoxes>().0, 0);
    // walking is not in the box: it is in the skeleton's space
    scene.stand_at(10.0);
    scene.app.update();
    assert_eq!(scene.app.world().resource::<ChangedBoxes>().0, 0);
    scene.turn_hand(1.0);
    scene.app.update();
    assert_eq!(scene.app.world().resource::<ChangedBoxes>().0, 1);
}

#[test]
fn only_skeletons_on_screen_have_matrices() {
    let mut scene = Scene::new();
    let rig = scene.app.world().get::<Skeleton>(scene.hero);
    let rig = rig.expect("its rig is loaded").template().clone();
    let skins = Vec::new();
    let guard = scene.app.world_mut().spawn(SkeletonInitial { rig, skins });
    let guard = guard.id();
    // a second camera that sees the same: nobody is there twice
    let mut projection = OrthographicProjection::default_2d();
    projection.update(VIEW, VIEW);
    let frustum = projection.compute_frustum(&GlobalTransform::IDENTITY);
    let camera = (Camera::default(), VisibleEntities::default(), frustum);
    scene.app.world_mut().spawn(camera);

    let seen = |scene: &mut Scene| {
        scene.app.update();
        let poses = scene.app.world().resource::<SkeletonPoses>();
        // one bone each
        assert_eq!(poses.matrices.len(), poses.skeletons.len());
        let starts = poses.skeletons.iter().map(|pose| pose.first_bone as usize);
        assert!(starts.eq(0..poses.skeletons.len()));
        let mut seen: Vec<_> = poses.skeletons.iter().map(|pose| pose.entity).collect();
        seen.sort_unstable();
        seen
    };
    let mut both = [scene.hero, guard];
    both.sort_unstable();
    assert_eq!(seen(&mut scene), both);
    scene.stand_at(1000.0);
    assert_eq!(seen(&mut scene), [guard]);
    scene.stand_at(50.0);
    let mut transform = scene.app.world_mut().get_mut::<Transform>(scene.hero);
    transform
        .as_mut()
        .expect("the plugin adds it")
        .translation
        .z = 3.0;
    assert_eq!(seen(&mut scene), both);

    let poses = scene.app.world().resource::<SkeletonPoses>();
    let hero = poses
        .skeletons
        .iter()
        .find(|pose| pose.entity == scene.hero);
    let hero = hero.expect("on screen");
    assert_eq!(hero.z, 3.0);
    let matrix = poses.matrices.values()[hero.first_bone as usize];
    assert_eq!(matrix.0[2], [50.0, 0.0], "where she stands this frame");
}

#[test]
fn each_skeleton_has_the_visible_bits_of_all_its_slots() {
    let mut scene = Scene::new();
    // more slots than one block of bits has, a few, and more again: each starts where it should
    let rigs = [(70, [1, 65]), (3, [0, 2]), (40, [31, 32])].map(|(slots, hidden)| {
        let rig = SkeletonTemplate::builder("rig").add("hip", None, Transform2d::IDENTITY);
        let rig = (0..slots).fold(rig, |rig, slot| {
            let rig = rig.add_slot(&format!("slot {slot}"), "hip", LinearRgba::WHITE);
            if hidden.contains(&slot) {
                rig.hidden()
            } else {
                rig
            }
        });
        let rig = rig.build().expect("the rig is valid");
        let world = scene.app.world_mut();
        let rig = world.resource_mut::<Assets<SkeletonTemplate>>().add(rig);
        let skins = Vec::new();
        let skeleton = world.spawn(SkeletonInitial { rig, skins }).id();
        (skeleton, slots, hidden)
    });
    scene.app.update();

    let poses = scene.app.world().resource::<SkeletonPoses>();
    for (skeleton, slots, hidden) in rigs {
        let pose = poses.skeletons.iter().find(|pose| pose.entity == skeleton);
        let first = pose.expect("on screen").first_visible as usize;
        for slot in 0..slots {
            // as the shader reads it
            let bits = poses.visible.values()[first + slot / 32];
            let visible = bits >> (slot % 32) & 1 == 1;
            assert_eq!(visible, !hidden.contains(&slot), "slot {slot} of {slots}");
        }
    }
}
