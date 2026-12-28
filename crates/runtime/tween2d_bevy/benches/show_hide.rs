//! Whole frames of 1,000 dressed skeletons whose clips show and hide slots, up to the GPU's
//! buffers; needs a GPU.

use std::time::Duration;

use bevy::{
    mesh::MeshPlugin,
    time::{TimePlugin, TimeUpdateStrategy},
};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle},
};
use bevy_app::{App, SubApp, TaskPoolPlugin};
use bevy_asset::{AssetApp, AssetPlugin, AssetServer, Assets, Handle, RenderAssetUsages};
use bevy_camera::{
    Camera, CameraProjection, OrthographicProjection,
    visibility::{VisibilityPlugin, VisibleEntities},
};
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_curve::EaseFunction::Linear;
use bevy_ecs::{schedule::Schedule, world::World};
use bevy_image::Image;
use bevy_math::Vec2;
use bevy_render::{
    RenderApp,
    render_phase::DrawFunctions,
    render_resource::{Extent3d, PollType, TextureDimension, TextureFormat},
};
use bevy_transform::{TransformPlugin, components::GlobalTransform};
use criterion::{Criterion, criterion_group, criterion_main};
use tween2d_bevy::{SkeletonPlugin, SkeletonRenderPlugin, Tween2dRenderPlugin};
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BONES_PER_VERTEX, DrawableMesh, MeshVertex, SkeletonCurve, SkeletonInitial, SkeletonTemplate,
    SkinTemplate,
};
use tween2d_skeleton_render::{
    SkeletonAllocator, SkeletonPoses, SkeletonUploads, write_skeleton_poses,
};
use tween2d_test_gpu::Gpu;

const SKELETONS: usize = 1000;
/// A man in armor: 29 bones, 51 of his 63 slots drawn, about 800 vertices in all.
const BONES: usize = 29;
const SLOTS: usize = 63;
const DRAWN: usize = 51;
/// Vertices on each side of a slot's mesh.
const SIDE: usize = 4;
/// Frames in the clip, each a tenth of a second.
const FRAMES: usize = 20;

fn rig() -> SkeletonTemplate {
    let rig = (0..BONES).fold(SkeletonTemplate::builder("rig"), |rig, bone| {
        rig.add(&format!("bone {bone}"), None, Transform2d::IDENTITY)
    });
    let rig = (0..SLOTS).fold(rig, |rig, slot| {
        let bone = format!("bone {}", slot % BONES);
        rig.add_slot(&format!("slot {slot}"), &bone, LinearRgba::WHITE)
    });
    rig.build().expect("the rig is valid")
}

fn skin(rig: &SkeletonTemplate, image: &Handle<Image>) -> SkinTemplate {
    let skin = (0..DRAWN).fold(SkinTemplate::builder("skin", rig), |skin, slot| {
        let bone = rig.bones()[slot % BONES].name.as_str();
        let vertex = |index: usize| MeshVertex {
            position: Vec2::new((index % SIDE) as f32, (index / SIDE) as f32),
            uv: Vec2::splat(0.5),
            bones: [rig.find_bone(bone).expect("in the rig"); BONES_PER_VERTEX],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let corners = (0..SIDE * (SIDE - 1)).filter(|index| index % SIDE + 1 < SIDE);
        let triangles = corners.flat_map(|corner| {
            let [a, b] = [corner, corner + SIDE].map(|index| index as u16);
            [[a, a + 1, b], [a + 1, b, b + 1]]
        });
        let mesh = DrawableMesh {
            vertices: (0..SIDE * SIDE).map(vertex).collect(),
            triangles: triangles.collect(),
        };
        skin.add_mesh(&format!("slot {slot}"), image.clone(), mesh)
    });
    skin.build().expect("the skin is valid")
}

/// Every bone turns; with `swaps`, one slot appears as another goes, every frame.
fn clip(rig: &SkeletonTemplate, swaps: bool) -> AnimationClip {
    let end = FRAMES as f32 / 10.0;
    let clip = rig
        .bones()
        .iter()
        .fold(SkeletonCurve::builder(rig), |clip, bone| {
            clip.rotate(&bone.name, [(0.0, 0.0, Linear), (end, 1.0, Linear)])
        });
    // between the frames, so each frame is past one more key
    let keys = |shown: bool| {
        let swaps = (0..FRAMES - 1).filter(move |_| swaps);
        let swaps = swaps.map(move |frame| (frame as f32 / 10.0 + 0.05, shown ^ (frame % 2 == 0)));
        [(0.0, shown)].into_iter().chain(swaps)
    };
    let clip = clip.show("slot 0", keys(true)).show("slot 1", keys(false));
    clip.build().expect("the clip is valid").into()
}

/// An app where the first `swapping` skeletons swap a slot every frame.
fn app(swapping: usize) -> App {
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
    .add_plugins((
        MeshPlugin,
        VisibilityPlugin,
        SkeletonPlugin,
        Tween2dRenderPlugin::default(),
        SkeletonRenderPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    let rig = rig();
    let image = Image::new_fill(
        Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    let server = app.world().resource::<AssetServer>();
    let skin = server.add(skin(&rig, &server.add(image)));
    let clips = [clip(&rig, true), clip(&rig, false)];
    let world = app.world_mut();
    let clips = clips.map(|clip| world.resource_mut::<Assets<AnimationClip>>().add(clip));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
    let rig = world.resource_mut::<Assets<SkeletonTemplate>>().add(rig);
    for skeleton in 0..SKELETONS {
        let mut player = AnimationPlayer::default();
        player
            .play(nodes[usize::from(skeleton >= swapping)])
            .repeat();
        let initial = SkeletonInitial {
            rig: rig.clone(),
            skins: vec![skin.clone()],
        };
        world.spawn((initial, player, AnimationGraphHandle(graph.clone())));
    }
    // it sees them all
    let mut projection = OrthographicProjection::default_2d();
    projection.update(200.0, 200.0);
    let frustum = projection.compute_frustum(&GlobalTransform::IDENTITY);
    world.spawn((Camera::default(), VisibleEntities::default(), frustum));
    app
}

/// The app, and what the render world has of it.
struct Scene {
    app: App,
    render: World,
    write_poses: Schedule,
}

impl Scene {
    fn new(gpu: &Gpu, swapping: usize) -> Self {
        let mut render = World::new();
        render.insert_resource(gpu.device.clone());
        render.insert_resource(gpu.queue.clone());
        render.insert_resource(SkeletonAllocator::new(&gpu.device));
        render.init_resource::<SkeletonPoses>();
        let mut write_poses = Schedule::default();
        write_poses.add_systems(write_skeleton_poses);
        Self {
            app: app(swapping),
            render,
            write_poses,
        }
    }

    /// One frame, sent as the render world does; returns how many skeletons it uploaded.
    fn frame(&mut self, gpu: &Gpu) -> usize {
        self.app.update();
        let world = self.app.world_mut();
        let mut uploads = world.resource_mut::<SkeletonUploads>();
        let changed = uploads.changed.len();
        if changed > 0 {
            let mut allocator = self.render.resource_mut::<SkeletonAllocator>();
            allocator.insert(&mut uploads, &gpu.device, &gpu.queue);
            uploads.clear();
        }
        core::mem::swap(
            &mut *world.resource_mut::<SkeletonPoses>(),
            &mut *self.render.resource_mut::<SkeletonPoses>(),
        );
        self.write_poses.run(&mut self.render);
        gpu.queue.submit([]);
        gpu.device
            .poll(PollType::Poll)
            .expect("the GPU still works");
        changed
    }

    /// Every skeleton's visible bits, as last sent.
    fn visible(&self) -> Vec<u32> {
        let poses = self.render.resource::<SkeletonPoses>();
        assert_eq!(poses.skeletons.len(), SKELETONS, "all are on screen");
        poses.visible.values().clone()
    }
}

fn frame(c: &mut Criterion) {
    let gpu = Gpu::real();
    let mut group = c.benchmark_group("a frame of 1000 dressed skeletons");
    for swapping in [0, 10, 100, SKELETONS] {
        let mut scene = Scene::new(&gpu, swapping);
        // the skeletons are made, dressed and playing
        for _ in 0..20 {
            scene.frame(&gpu);
        }
        for _ in 0..FRAMES * 2 {
            let before = scene.visible();
            assert_eq!(scene.frame(&gpu), 0, "a swap uploads nothing");
            let now = scene.visible();
            // both slots are in a skeleton's first 32
            let swapped = before.iter().zip(&now).filter(|(a, b)| a != b).count();
            assert_eq!(swapped, swapping, "each swaps every frame");
        }
        group.bench_function(format!("{swapping} swap a slot"), |b| {
            b.iter(|| scene.frame(&gpu));
        });
    }
    group.finish();
}

criterion_group!(benches, frame);
criterion_main!(benches);
