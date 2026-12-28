//! Whole frames of [`SkeletonRenderPlugin`]'s uploads: built only for skeletons that show something new.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::time::Duration;

use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle},
};
use bevy_app::{App, SubApp, TaskPoolPlugin};
use bevy_asset::{AssetApp, AssetPlugin, AssetServer, Assets, Handle, RenderAssetUsages};
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::entity::Entity;
use bevy_image::Image;
use bevy_math::{UVec2, Vec2};
use bevy_render::{RenderApp, render_phase::DrawFunctions};
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_core::Transform2d;
use tween2d_render::GpuImages;
use tween2d_skeleton::{
    BONES_PER_VERTEX, DrawableMesh, MeshVertex, SkeletonBones, SkeletonCurve, SkeletonInitial,
    SkeletonTemplate, SkinCommands, SkinTemplate,
};
use tween2d_skeleton_render::{BoneBounds, SkeletonUpload, SkeletonUploads};

const SHIRT_SIZE: UVec2 = UVec2::new(8, 4);
const SWORD_SIZE: UVec2 = UVec2::new(2, 6);
const BODY_TINT: LinearRgba = LinearRgba::new(1.0, 0.5, 0.25, 1.0);

/// Two skeletons wearing nothing, of a rig with a body slot at the hip and a hand slot 10 right
/// of it. Its uploads are taken after each frame, as the render world does.
struct Scene {
    app: App,
    rig: SkeletonTemplate,
    hero: Entity,
    guard: Entity,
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
        ))
        .init_asset::<Image>()
        .add_plugins((
            SkeletonPlugin,
            Tween2dRenderPlugin::default(),
            SkeletonRenderPlugin,
        ));
        let arm = Transform2d::from_translation(Vec2::new(10.0, 0.0));
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add("arm", Some("hip"), arm)
            .add_slot("body", "hip", BODY_TINT)
            .add_slot("hand", "arm", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let handle = app
            .world_mut()
            .resource_mut::<Assets<SkeletonTemplate>>()
            .add(rig.clone());
        let [hero, guard] = [(); 2].map(|()| {
            let (rig, skins) = (handle.clone(), Vec::new());
            app.world_mut().spawn(SkeletonInitial { rig, skins }).id()
        });
        let mut scene = Self {
            app,
            rig,
            hero,
            guard,
        };
        scene.frame();
        scene
    }

    fn server(&self) -> &AssetServer {
        self.app.world().resource()
    }

    /// An image and a skin that shows it on `slot`.
    fn skin(
        &self,
        slot: &str,
        size: UVec2,
        format: TextureFormat,
    ) -> (Handle<Image>, Handle<SkinTemplate>) {
        let extent = Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        };
        let usage = RenderAssetUsages::MAIN_WORLD;
        let image = Image::new_fill(extent, TextureDimension::D2, &[255; 4], format, usage);
        let image = self.server().add(image);
        let skin = SkinTemplate::builder("skin", &self.rig)
            .add_image(slot, image.clone(), Transform2d::IDENTITY)
            .build()
            .expect("the skin is valid");
        (image, self.server().add(skin))
    }

    fn equip(&mut self, skeleton: Entity, skin: &Handle<SkinTemplate>) {
        let world = self.app.world_mut();
        world.commands().entity(skeleton).equip_skin(skin.clone());
        world.flush();
    }

    /// Runs a frame and takes its uploads.
    fn frame(&mut self) -> SkeletonUploads {
        self.app.update();
        core::mem::take(&mut *self.app.world_mut().resource_mut::<SkeletonUploads>())
    }

    /// Dresses the hero in a shirt and a sword, and gives her a player for `graph`.
    fn dress_and_play(&mut self, graph: AnimationGraph, player: AnimationPlayer) {
        let (_, shirt) = self.skin("body", SHIRT_SIZE, srgb());
        let (_, sword) = self.skin("hand", SWORD_SIZE, srgb());
        self.equip(self.hero, &shirt);
        self.equip(self.hero, &sword);
        let mut graphs = self
            .app
            .world_mut()
            .resource_mut::<Assets<AnimationGraph>>();
        let graph = AnimationGraphHandle(graphs.add(graph));
        // each frame is an eighth of a second; Bevy plays a new graph from the next one on
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                125,
            )));
        for _ in 0..3 {
            self.frame();
        }
        self.app
            .world_mut()
            .entity_mut(self.hero)
            .insert((graph, player));
    }

    /// A clip that shows the hand's slot at these times.
    fn hand_clip(&mut self, keys: &[(f32, bool)]) -> Handle<AnimationClip> {
        let mut curve = SkeletonCurve::builder(&self.rig);
        if !keys.is_empty() {
            curve = curve.show("hand", keys.iter().copied());
        }
        let curve = curve.build().expect("the clip is valid");
        let mut clips = self.app.world_mut().resource_mut::<Assets<AnimationClip>>();
        clips.add(curve)
    }

    /// How many of the hero's two slots are visible.
    fn shown(&self) -> usize {
        let bones = self.app.world().get::<SkeletonBones>(self.hero);
        let bones = bones.expect("her rig is loaded");
        let slots = ["body", "hand"].map(|slot| self.rig.find_slot(slot).expect("in the rig"));
        slots.iter().filter(|slot| bones.is_visible(**slot)).count()
    }

    /// Row number of `image` in the placement table.
    fn placed(&self, image: &Handle<Image>) -> u32 {
        let slot = self.app.world().resource::<GpuImages>().slot(image.id());
        slot.expect("uploaded").index() as u32
    }
}

fn srgb() -> TextureFormat {
    TextureFormat::Rgba8UnormSrgb
}

/// The box around the vertices that point at `row`: center and size.
fn bounds(uploads: &SkeletonUploads, upload: &SkeletonUpload, row: u32) -> (Vec2, Vec2) {
    let vertices = uploads.geometry.vertices()[upload.vertices.clone()].iter();
    let points = vertices
        .filter(|vertex| vertex.row == row)
        .map(|vertex| Vec2::from(vertex.position));
    let start = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    let (min, max) = points.fold(start, |(min, max), p| (min.min(p), max.max(p)));
    ((min + max) / 2.0, max - min)
}

#[test]
fn an_upload_has_every_shown_slot_in_its_place() {
    let mut scene = Scene::new();
    let (sword_image, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    let (shirt_image, shirt) = scene.skin("body", SHIRT_SIZE, srgb());
    scene.equip(scene.hero, &sword);
    scene.equip(scene.hero, &shirt);

    let uploads = scene.frame();
    assert!(uploads.removed.is_empty());
    let [upload] = &uploads.changed[..] else {
        panic!("only Hero changed: {uploads:?}");
    };
    assert_eq!(upload.entity, scene.hero);
    // in slot order, not equip order: the hand draws over the body
    let images: Vec<_> = uploads.rows.iter().map(|row| row.image).collect();
    assert_eq!(
        images,
        [scene.placed(&shirt_image), scene.placed(&sword_image)]
    );
    assert_eq!(uploads.rows[0].tint, [1.0, 0.5, 0.25, 1.0]);
    assert_eq!(uploads.rows[1].tint, [1.0; 4]);
    let (center, size) = bounds(&uploads, upload, 0);
    assert!(center.abs_diff_eq(Vec2::ZERO, 1e-4), "{center}");
    assert!(size.abs_diff_eq(SHIRT_SIZE.as_vec2(), 1e-4), "{size}");
    let (center, size) = bounds(&uploads, upload, 1);
    assert!(center.abs_diff_eq(Vec2::new(10.0, 0.0), 1e-4), "{center}");
    assert!(size.abs_diff_eq(SWORD_SIZE.as_vec2(), 1e-4), "{size}");
}

#[test]
fn a_bone_s_box_follows_the_equipment() {
    let mut scene = Scene::new();
    let (_, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    scene.equip(scene.hero, &sword);
    scene.frame();
    let bounds = |scene: &Scene| {
        let bounds = scene.app.world().get::<BoneBounds>(scene.hero);
        bounds.expect("the plugin adds it").bounds().to_vec()
    };
    let [None, Some(arm)] = bounds(&scene)[..] else {
        panic!("only the arm moves something: {:?}", bounds(&scene));
    };
    // the sword is centered on the arm
    assert!(
        arm.max.abs_diff_eq(SWORD_SIZE.as_vec2() / 2.0, 1e-4),
        "{arm:?}"
    );
    assert!(
        arm.min.abs_diff_eq(SWORD_SIZE.as_vec2() / -2.0, 1e-4),
        "{arm:?}"
    );

    let world = scene.app.world_mut();
    world.commands().entity(scene.hero).unequip_skin(sword.id());
    world.flush();
    scene.frame();
    assert!(bounds(&scene).iter().all(Option::is_none));
}

#[test]
fn only_who_changed_is_built_and_quiet_frames_build_nobody() {
    let mut scene = Scene::new();
    let (_, shirt) = scene.skin("body", SHIRT_SIZE, srgb());
    scene.equip(scene.hero, &shirt);
    scene.equip(scene.guard, &shirt);
    assert_eq!(scene.frame().changed.len(), 2);
    let quiet = scene.frame();
    assert!(quiet.changed.is_empty() && quiet.removed.is_empty());

    let (_, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    scene.equip(scene.guard, &sword);
    let changed = scene.frame().changed;
    let entities: Vec<_> = changed.iter().map(|upload| upload.entity).collect();
    assert_eq!(entities, [scene.guard]);
    assert_eq!(changed[0].rows.len(), 2, "all it shows, not only the sword");
}

#[test]
fn a_skeleton_that_takes_everything_off_gets_an_empty_upload() {
    let mut scene = Scene::new();
    let (_, shirt) = scene.skin("body", SHIRT_SIZE, srgb());
    scene.equip(scene.hero, &shirt);
    scene.frame();

    let world = scene.app.world_mut();
    world.commands().entity(scene.hero).unequip_skin(shirt.id());
    world.flush();
    let changed = scene.frame().changed;
    assert_eq!(changed.len(), 1);
    assert!(changed[0].triangles.is_empty());
    assert!(changed[0].rows.is_empty());
}

#[test]
fn a_despawned_skeleton_is_only_removed() {
    let mut scene = Scene::new();
    let (_, shirt) = scene.skin("body", SHIRT_SIZE, srgb());
    scene.equip(scene.guard, &shirt);
    scene.frame();

    // in the same frame it would have changed
    let (_, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    scene.equip(scene.guard, &sword);
    scene.app.world_mut().despawn(scene.guard);
    let uploads = scene.frame();
    assert_eq!(uploads.removed, [scene.guard]);
    assert!(uploads.changed.is_empty());
    assert!(scene.frame().removed.is_empty());
}

#[test]
fn a_refused_image_leaves_the_other_slots_and_their_rows() {
    let mut scene = Scene::new();
    // not sRGB: refused
    let (_, shirt) = scene.skin("body", SHIRT_SIZE, TextureFormat::Rgba8Unorm);
    let (sword_image, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    scene.equip(scene.hero, &shirt);
    scene.equip(scene.hero, &sword);
    let uploads = scene.frame();
    assert_eq!(uploads.changed.len(), 1);
    let rows: Vec<_> = uploads.rows.iter().map(|row| row.image).collect();
    assert_eq!(rows, [scene.placed(&sword_image)]);
    assert_eq!(
        bounds(&uploads, &uploads.changed[0], 0).1,
        SWORD_SIZE.as_vec2()
    );
}

#[test]
fn a_mesh_on_a_bone_the_rig_lost_is_skipped() {
    let mut scene = Scene::new();
    // the rig as it was when the cape was made
    let old_rig = SkeletonTemplate::builder("rig")
        .with_id(scene.rig.id())
        .add("hip", None, Transform2d::IDENTITY)
        .add("arm", Some("hip"), Transform2d::IDENTITY)
        .add("cape", Some("hip"), Transform2d::IDENTITY)
        .add_slot("body", "hip", BODY_TINT)
        .build()
        .expect("the rig is valid");
    let vertex = MeshVertex {
        position: Vec2::ZERO,
        uv: Vec2::ZERO,
        bones: [old_rig.find_bone("cape").expect("in the rig"); BONES_PER_VERTEX],
        weights: [1.0, 0.0, 0.0, 0.0],
    };
    let mesh = DrawableMesh {
        vertices: vec![vertex; 3],
        triangles: vec![[0, 1, 2]],
    };
    let (image, _) = scene.skin("body", SHIRT_SIZE, srgb());
    let cape = SkinTemplate::builder("cape", &old_rig)
        .add_mesh("body", image, mesh)
        .build()
        .expect("the skin is valid");
    let cape = scene.server().add(cape);
    let (sword_image, sword) = scene.skin("hand", SWORD_SIZE, srgb());
    scene.equip(scene.hero, &cape);
    scene.equip(scene.hero, &sword);

    let uploads = scene.frame();
    let images: Vec<_> = uploads.rows.iter().map(|row| row.image).collect();
    assert_eq!(images, [scene.placed(&sword_image)]);
    // the first row, but the second slot
    let hand = scene.rig.find_slot("hand").expect("in the rig");
    assert_eq!(uploads.rows[0].slot as usize, hand.index());
}

#[test]
fn a_clip_shows_and_hides_a_slot_in_the_same_frame_without_an_upload() {
    let mut scene = Scene::new();
    let clip = scene.hand_clip(&[(0.0, false), (0.5, true)]);
    let (graph, node) = AnimationGraph::from_clip(clip);
    let mut player = AnimationPlayer::default();
    player.play(node);
    scene.dress_and_play(graph, player);
    assert_eq!(scene.shown(), 2);
    // hidden from the first frame, back at half a second, the fourth
    for expected in [1, 1, 1, 2, 2, 2] {
        assert!(scene.frame().is_empty());
        assert_eq!(scene.shown(), expected);
    }
}

#[test]
fn the_heavier_clip_decides_and_a_slot_without_keys_is_as_in_the_setup() {
    // the weights of a clip that hides the hand and of one without keys, and what is shown
    for (hides, walks, shown) in [(0.6, 0.4, 1), (0.4, 0.6, 2), (0.5, 0.5, 1)] {
        let mut scene = Scene::new();
        let clips = [scene.hand_clip(&[(0.0, false)]), scene.hand_clip(&[])];
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        let mut player = AnimationPlayer::default();
        player.play(nodes[0]).set_weight(hides);
        player.play(nodes[1]).set_weight(walks);
        scene.dress_and_play(graph, player);
        scene.frame();
        assert_eq!(scene.shown(), shown, "{hides} against {walks}");
        // the first clip ends: only the walk is left
        let mut player = scene.app.world_mut().get_mut::<AnimationPlayer>(scene.hero);
        player.as_mut().expect("just added").stop(nodes[0]);
        scene.frame();
        assert_eq!(scene.shown(), 2);
    }
}

#[test]
fn a_mix_inside_a_mix_decides_by_its_own_weight() {
    let mut scene = Scene::new();
    let [hide, walk] = [&[(0.0, false)][..], &[]].map(|keys| scene.hand_clip(keys));
    let mut graph = AnimationGraph::new();
    let inner = graph.add_blend(0.2, graph.root);
    let hide = graph.add_clip(hide, 1.0, inner);
    let walk = graph.add_clip(walk, 0.8, graph.root);
    let mut player = AnimationPlayer::default();
    player.play(hide);
    player.play(walk);
    scene.dress_and_play(graph, player);
    scene.frame();
    // hiding weighs 1 inside, but its mix only 0.2 against 0.8
    assert_eq!(scene.shown(), 2);
}
