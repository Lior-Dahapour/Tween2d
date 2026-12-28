//! Pictures of skeletons, drawn by a real GPU and read back.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use core::f32::consts::FRAC_PI_2;
use std::{thread, time::Duration};

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    core_pipeline::tonemapping::Tonemapping,
    mesh::{Mesh, Mesh2d},
    prelude::Rectangle,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
        view::Msaa,
    },
    sprite::Sprite,
    sprite_render::{ColorMaterial, MeshMaterial2d},
    window::{ExitCondition, WindowPlugin},
};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle},
};
use bevy_asset::{AssetServer, Assets, Handle, RenderAssetUsages};
use bevy_camera::{Camera2d, ClearColor, RenderTarget};
use bevy_color::{Color, LinearRgba};
use bevy_ecs::{entity::Entity, observer::On, query::With, resource::Resource, system::ResMut};
use bevy_image::Image;
use bevy_math::{UVec2, Vec2, Vec3};
use bevy_transform::components::Transform;
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BoneId, DrawableMesh, MeshVertex, SkeletonBones, SkeletonCurve, SkeletonInitial,
    SkeletonTemplate, SkinTemplate,
};

/// The picture's side: one pixel per unit, the origin in the middle. 64 RGBA8 pixels are 256 bytes,
/// so the GPU's copy has no gaps between rows.
const SIDE: u32 = 64;

/// Frames to wait for the GPU to start and the shader to compile.
const FRAMES: usize = 1000;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// The last picture read back.
#[derive(Resource, Default)]
struct Picture(Vec<u8>);

impl Picture {
    /// The pixel `x` to the right of the middle and `y` up from it.
    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let half = SIDE as i32 / 2;
        let (column, row) = ((half + x) as usize, (half - 1 - y) as usize);
        let start = (row * SIDE as usize + column) * 4;
        self.0[start..start + 4].try_into().expect("four bytes")
    }
}

/// An app whose only camera draws on a black [`Picture`].
fn app_with_picture() -> App {
    app_with_tonemapping(Tonemapping::None)
}

fn app_with_tonemapping(tonemapping: Tonemapping) -> App {
    let mut app = App::new();
    // no window: the camera draws on an image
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
    ))
    // for the whole app: Bevy clears with it before the camera's own passes are ready
    .insert_resource(ClearColor(Color::BLACK))
    .init_resource::<Picture>();
    app.finish();
    app.cleanup();

    let mut target = Image::new_target_texture(SIDE, SIDE, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    // not through the server: the camera needs it in this frame
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    app.world_mut().spawn((
        Camera2d,
        tonemapping,
        RenderTarget::Image(target.clone().into()),
        // hard edges, so a pixel is one color or the other
        Msaa::Off,
    ));
    app.world_mut().spawn(Readback::texture(target)).observe(
        |read: On<ReadbackComplete>, mut picture: ResMut<Picture>| {
            picture.0.clone_from(&read.event().data);
        },
    );
    app
}

/// Runs frames until every pixel of `expected`, an (x, y, color), is as it says, give or take the
/// GPU's rounding.
#[track_caller]
fn wait_for(app: &mut App, expected: &[(i32, i32, [u8; 4])]) {
    let mut wrong = Vec::new();
    for _ in 0..FRAMES {
        app.update();
        let picture = app.world().resource::<Picture>();
        if !picture.0.is_empty() {
            wrong.clear();
            for &(x, y, color) in expected {
                let drawn = picture.at(x, y);
                if drawn.iter().zip(color).any(|(a, b)| a.abs_diff(b) > 1) {
                    wrong.push(format!("at {x}, {y}: {drawn:?}, not {color:?}"));
                }
            }
            if wrong.is_empty() {
                return;
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
    panic!("the picture stayed wrong: {wrong:#?}");
}

/// A `size` image, each pixel colored by its column and row from the top left.
fn image(app: &App, size: UVec2, color: impl Fn(u32, u32) -> [u8; 4]) -> Handle<Image> {
    let pixels = (0..size.y).flat_map(|row| (0..size.x).map(move |column| (column, row)));
    let pixels = pixels.flat_map(|(column, row)| color(column, row));
    app.world().resource::<AssetServer>().add(Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    ))
}

/// Spawns a skeleton of `rig` that wears `skin`.
fn spawn(app: &mut App, rig: SkeletonTemplate, skin: SkinTemplate, place: Transform) -> Entity {
    let skins = vec![app.world().resource::<AssetServer>().add(skin)];
    let mut rigs = app.world_mut().resource_mut::<Assets<SkeletonTemplate>>();
    let rig = rigs.add(rig);
    let skeleton = (SkeletonInitial { rig, skins }, place);
    app.world_mut().spawn(skeleton).id()
}

/// A one-bone skeleton that is a 20 x 20 square of `color`.
fn spawn_square(app: &mut App, color: [u8; 4], place: Transform) -> Entity {
    let rig = SkeletonTemplate::builder("square")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let square = image(app, UVec2::splat(20), |_, _| color);
    let skin = SkinTemplate::builder("square", &rig)
        .add_image("body", square, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    spawn(app, rig, skin, place)
}

fn set_bone(app: &mut App, skeleton: Entity, bone: BoneId, local: Transform2d) {
    let mut bones = app.world_mut().get_mut::<SkeletonBones>(skeleton);
    let bone = bones.as_mut().and_then(|bones| bones.local_mut(bone));
    *bone.expect("in the rig") = local;
}

fn place(app: &mut App, entity: Entity, place: Transform) {
    let mut transform = app.world_mut().get_mut::<Transform>(entity);
    **transform.as_mut().expect("spawned with one") = place;
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn an_image_is_drawn_centered_on_its_bone_at_its_own_size() {
    let mut app = app_with_picture();
    let rig = SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    // wider than tall, so a swap shows
    let shirt = image(&app, UVec2::new(20, 10), |_, _| WHITE);
    let shirt = SkinTemplate::builder("shirt", &rig)
        .add_image("body", shirt, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    spawn(&mut app, rig, shirt, Transform::IDENTITY);

    let half = SIDE as i32 / 2;
    let pixels = (-half..half).flat_map(|y| (-half..half).map(move |x| (x, y)));
    let expected = pixels.map(|(x, y)| {
        let inside = (-10..10).contains(&x) && (-5..5).contains(&y);
        (x, y, if inside { WHITE } else { BLACK })
    });
    wait_for(&mut app, &expected.collect::<Vec<_>>());
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn an_image_is_upright_and_follows_its_bone() {
    let mut app = app_with_picture();
    let arm = Transform2d::from_translation(Vec2::new(10.0, 0.0));
    let rig = SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add("arm", Some("hip"), arm)
        .add_slot("arm", "arm", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let arm = rig.find_bone("arm").expect("in the rig");
    // red and green on top, blue and white below
    let colors = image(&app, UVec2::splat(20), |column, row| {
        match (column < 10, row < 10) {
            (true, true) => RED,
            (false, true) => GREEN,
            (true, false) => BLUE,
            (false, false) => WHITE,
        }
    });
    let skin = SkinTemplate::builder("skin", &rig)
        .add_image("arm", colors, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    let hero = spawn(&mut app, rig, skin, Transform::IDENTITY);
    #[rustfmt::skip]
    wait_for(&mut app, &[
        (5, 5, RED), (15, 5, GREEN),
        (5, -5, BLUE), (15, -5, WHITE),
        (-5, 5, BLACK),
    ]);

    // to the other side, a quarter turn to the left
    let turned = Transform2d::from_translation(Vec2::new(-10.0, 0.0)).with_rotation(FRAC_PI_2);
    set_bone(&mut app, hero, arm, turned);
    #[rustfmt::skip]
    wait_for(&mut app, &[
        (-15, 5, GREEN), (-5, 5, WHITE),
        (-15, -5, RED), (-5, -5, BLUE),
        (5, 5, BLACK),
    ]);

    // The hero herself: 10 up, and facing the other way
    let mirrored = Transform::from_xyz(0.0, 10.0, 0.0).with_scale(Vec3::new(-1.0, 1.0, 1.0));
    place(&mut app, hero, mirrored);
    #[rustfmt::skip]
    wait_for(&mut app, &[
        (5, 15, WHITE), (15, 15, GREEN),
        (5, 5, BLUE), (15, 5, RED),
        (-5, 5, BLACK),
    ]);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_vertex_goes_between_the_bones_that_pull_it() {
    let mut app = app_with_picture();
    let rig = SkeletonTemplate::builder("rig")
        .add("still", None, Transform2d::IDENTITY)
        .add("moved", None, Transform2d::IDENTITY)
        .add_slot("cape", "still", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let [still, moved] = ["still", "moved"].map(|bone| rig.find_bone(bone).expect("in the rig"));
    // 20 wide, 10 tall; its right side is pulled by both bones, half and half in four parts
    let vertex = |x, y, weights| MeshVertex {
        position: Vec2::new(x, y),
        uv: Vec2::splat(0.5),
        bones: [still, moved, still, moved],
        weights,
    };
    let (left, right) = ([1.0, 0.0, 0.0, 0.0], [0.25; 4]);
    let mesh = DrawableMesh {
        vertices: vec![
            vertex(-10.0, -5.0, left),
            vertex(-10.0, 5.0, left),
            vertex(10.0, -5.0, right),
            vertex(10.0, 5.0, right),
        ],
        triangles: vec![[0, 1, 2], [1, 2, 3]],
    };
    let white = image(&app, UVec2::splat(4), |_, _| WHITE);
    let cape = SkinTemplate::builder("cape", &rig)
        .add_mesh("cape", white, mesh)
        .build()
        .expect("the skin is valid");
    let hero = spawn(&mut app, rig, cape, Transform::IDENTITY);
    wait_for(&mut app, &[(-10, 0, WHITE), (8, 0, WHITE), (8, 10, BLACK)]);

    // 20 up, so the right side goes 10 up
    let up = Transform2d::from_translation(Vec2::new(0.0, 20.0));
    set_bone(&mut app, hero, moved, up);
    wait_for(
        &mut app,
        &[
            (-10, 0, WHITE),
            (8, 10, WHITE),
            (8, 0, BLACK),
            (8, 20, BLACK),
        ],
    );
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn each_slot_has_its_own_tint() {
    let mut app = app_with_picture();
    let left = Transform2d::from_translation(Vec2::new(-15.0, 0.0));
    let right = Transform2d::from_translation(Vec2::new(15.0, 0.0));
    let rig = SkeletonTemplate::builder("rig")
        .add("left", None, left)
        .add("right", None, right)
        .add_slot("left", "left", LinearRgba::new(1.0, 0.0, 0.5, 1.0))
        .add_slot("right", "right", LinearRgba::new(1.0, 1.0, 1.0, 0.5))
        .build()
        .expect("the rig is valid");
    let white = image(&app, UVec2::splat(20), |_, _| WHITE);
    let skin = SkinTemplate::builder("skin", &rig)
        .add_image("left", white.clone(), Transform2d::IDENTITY)
        .add_image("right", white, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    spawn(&mut app, rig, skin, Transform::IDENTITY);
    // half the light is 188 in sRGB, by its standard
    wait_for(
        &mut app,
        &[(-15, 0, [255, 0, 188, 255]), (15, 0, [188, 188, 188, 255])],
    );
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn skeletons_and_sprites_are_drawn_by_their_z() {
    let mut app = app_with_picture();
    // each overlaps the next: the hero -20 to 0, a tree -10 to 10, a guard 0 to 20
    let hero = spawn_square(&mut app, RED, Transform::from_xyz(-10.0, 0.0, 0.0));
    let tree = Sprite::from_color(Color::srgb_u8(0, 255, 0), Vec2::splat(20.0));
    let tree = (tree, Transform::from_xyz(0.0, 0.0, 1.0));
    app.world_mut().spawn(tree);
    let guard = spawn_square(&mut app, BLUE, Transform::from_xyz(10.0, 0.0, 2.0));
    wait_for(
        &mut app,
        &[(-15, 0, RED), (-5, 0, GREEN), (5, 0, BLUE), (15, 0, BLUE)],
    );

    // The hero in front of the tree: she and the guard are neighbors, drawn in one call
    place(&mut app, hero, Transform::from_xyz(-10.0, 0.0, 3.0));
    wait_for(
        &mut app,
        &[(-15, 0, RED), (-5, 0, RED), (5, 0, BLUE), (15, 0, BLUE)],
    );

    // The hero over the guard, then the guard over the hero
    place(&mut app, hero, Transform::from_xyz(0.0, 0.0, 3.0));
    wait_for(&mut app, &[(-5, 0, RED), (5, 0, RED), (15, 0, BLUE)]);
    place(&mut app, guard, Transform::from_xyz(10.0, 0.0, 4.0));
    wait_for(&mut app, &[(-5, 0, RED), (5, 0, BLUE), (15, 0, BLUE)]);
}

/// Spawns a 20 x 20 square of Bevy's: opaque, so it writes its depth before skeletons are drawn.
fn spawn_opaque_mesh(app: &mut App, color: Color, place: Transform) {
    let world = app.world_mut();
    let square = Rectangle::new(20.0, 20.0);
    let square = world.resource_mut::<Assets<Mesh>>().add(square);
    let color = ColorMaterial::from(color);
    let color = world.resource_mut::<Assets<ColorMaterial>>().add(color);
    world.spawn((Mesh2d(square), MeshMaterial2d(color), place));
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_skeleton_is_in_front_of_or_behind_an_opaque_mesh_by_its_z() {
    let mut app = app_with_picture();
    // two pairs that half overlap: the left skeleton in front of its mesh, the right one behind
    let green = Color::srgb_u8(0, 255, 0);
    spawn_opaque_mesh(&mut app, green, Transform::from_xyz(-10.0, 0.0, 1.0));
    spawn_square(&mut app, RED, Transform::from_xyz(-20.0, 0.0, 2.0));
    spawn_opaque_mesh(&mut app, green, Transform::from_xyz(20.0, 0.0, -1.0));
    spawn_square(&mut app, BLUE, Transform::from_xyz(10.0, 0.0, -2.0));
    wait_for(
        &mut app,
        &[
            (-25, 0, RED),
            (-15, 0, RED),
            (-5, 0, GREEN),
            (5, 0, BLUE),
            (15, 0, GREEN),
            (25, 0, GREEN),
        ],
    );
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_skeleton_far_from_z_0_is_drawn_by_a_camera_near_it() {
    let mut app = app_with_picture();
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera2d>>();
    // it sees from z 500 to 2500
    for mut camera in cameras.iter_mut(world) {
        camera.translation.z = 1500.0;
    }
    spawn_square(&mut app, RED, Transform::from_xyz(0.0, 0.0, 1000.0));
    wait_for(&mut app, &[(0, 0, RED)]);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_skeleton_has_the_color_of_a_sprite_when_the_camera_changes_colors() {
    let mut app = app_with_tonemapping(Tonemapping::Reinhard);
    let plain @ [red, green, blue, _] = [200, 120, 40, 255];
    spawn_square(&mut app, plain, Transform::from_xyz(-15.0, 0.0, 0.0));
    let sprite = Sprite::from_color(Color::srgb_u8(red, green, blue), Vec2::splat(20.0));
    let sprite = (sprite, Transform::from_xyz(15.0, 0.0, 0.0));
    app.world_mut().spawn(sprite);

    let mut last = (BLACK, BLACK);
    let same = (0..FRAMES).any(|_| {
        app.update();
        thread::sleep(Duration::from_millis(2));
        let picture = app.world().resource::<Picture>();
        if picture.0.is_empty() {
            return false;
        }
        last = (picture.at(-15, 0), picture.at(15, 0));
        let (skeleton, sprite) = last;
        // drawn, and the camera did change the color
        sprite != BLACK
            && sprite[0].abs_diff(red) > 10
            && skeleton.iter().zip(sprite).all(|(a, b)| a.abs_diff(b) <= 1)
    });
    assert!(same, "the skeleton and the sprite are {last:?}");
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_crowd_that_joins_a_skeleton_already_drawn_is_drawn_too() {
    let mut app = app_with_picture();
    spawn_square(&mut app, RED, Transform::from_xyz(-20.0, 0.0, 0.0));
    wait_for(&mut app, &[(-20, 0, RED), (20, 0, BLACK)]);
    // many more than the buffers have room for now, all but the last behind each other
    for z in 0..300 {
        spawn_square(&mut app, GREEN, Transform::from_xyz(0.0, 0.0, z as f32));
    }
    spawn_square(&mut app, BLUE, Transform::from_xyz(20.0, 0.0, 0.0));
    wait_for(&mut app, &[(-20, 0, RED), (0, 0, GREEN), (20, 0, BLUE)]);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn a_clip_swaps_the_sheathed_sword_for_the_one_in_the_hand() {
    let mut app = app_with_picture();
    let [side, hand] = [-15.0, 15.0].map(|x| Transform2d::from_translation(Vec2::new(x, 0.0)));
    let rig = SkeletonTemplate::builder("rig")
        .add("side", None, side)
        .add("hand", None, hand)
        .add_slot("sheathed", "side", LinearRgba::WHITE)
        .add_slot("drawn", "hand", LinearRgba::WHITE)
        .hidden()
        .build()
        .expect("the rig is valid");
    let [red, blue] = [RED, BLUE].map(|color| image(&app, UVec2::splat(20), |_, _| color));
    let sword = SkinTemplate::builder("sword", &rig)
        .add_image("sheathed", red, Transform2d::IDENTITY)
        .add_image("drawn", blue, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    let attack = SkeletonCurve::builder(&rig)
        .show("sheathed", [(0.0, false)])
        .show("drawn", [(0.0, true)])
        .build()
        .expect("the clip is valid");
    let walk = SkeletonCurve::builder(&rig)
        .build()
        .expect("the clip is valid");
    let hero = spawn(&mut app, rig, sword, Transform::IDENTITY);
    wait_for(&mut app, &[(-15, 0, RED), (15, 0, BLACK)]);

    let mut clips = app.world_mut().resource_mut::<Assets<AnimationClip>>();
    let (graph, nodes) = AnimationGraph::from_clips([clips.add(attack), clips.add(walk)]);
    let graph = app
        .world_mut()
        .resource_mut::<Assets<AnimationGraph>>()
        .add(graph);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]);
    let playing = (AnimationGraphHandle(graph), player);
    app.world_mut().entity_mut(hero).insert(playing);
    wait_for(&mut app, &[(-15, 0, BLACK), (15, 0, BLUE)]);

    // the walk has no keys for them
    let mut player = app.world_mut().get_mut::<AnimationPlayer>(hero);
    player
        .as_mut()
        .expect("just added")
        .stop_all()
        .play(nodes[1]);
    wait_for(&mut app, &[(-15, 0, RED), (15, 0, BLACK)]);
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_bevy -- --ignored"]
fn each_skeleton_hides_its_own_slots() {
    let mut app = app_with_picture();
    // one with more slots than two numbers of 32 bits hold, above one with two; each has a red
    // square on its first slot and a blue one on its last, and hides another of them
    for (slots, hidden, y) in [(66, 65, 15.0), (2, 0, -15.0)] {
        let [left, right] = [-15.0, 15.0].map(|x| Transform2d::from_translation(Vec2::new(x, 0.0)));
        let rig = SkeletonTemplate::builder("rig").add("hip", None, Transform2d::IDENTITY);
        let rig = (0..slots).fold(rig, |rig, slot| {
            let rig = rig.add_slot(&format!("slot {slot}"), "hip", LinearRgba::WHITE);
            if slot == hidden { rig.hidden() } else { rig }
        });
        let rig = rig.build().expect("the rig is valid");
        let [red, blue] = [RED, BLUE].map(|color| image(&app, UVec2::splat(20), |_, _| color));
        let skin = SkinTemplate::builder("squares", &rig)
            .add_image("slot 0", red, left)
            .add_image(&format!("slot {}", slots - 1), blue, right)
            .build()
            .expect("the skin is valid");
        spawn(&mut app, rig, skin, Transform::from_xyz(0.0, y, 0.0));
    }
    wait_for(
        &mut app,
        &[
            (-15, 15, RED),
            (15, 15, BLACK),
            (-15, -15, BLACK),
            (15, -15, BLUE),
        ],
    );
}
