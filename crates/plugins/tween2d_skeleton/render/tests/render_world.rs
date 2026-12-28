//! Frames of the render world's systems: who changed in the main world is on the GPU.
//!
//! AI-generated tests.

use bevy_asset::Handle;
use bevy_color::LinearRgba;
use bevy_ecs::{
    entity::Entity,
    schedule::{IntoScheduleConfigs, Schedule},
    system::RunSystemOnce,
    world::World,
};
use bevy_math::Vec2;
use bevy_render::MainWorld;
use tween2d_core::Transform2d;
use tween2d_skeleton::{Drawable, SkeletonTemplate, SkinDrawable};
use tween2d_skeleton_render::{
    SkeletonAllocator, SkeletonPose, SkeletonPoses, SkeletonTicket, SkeletonUploads,
    SkeletonVertex, SlotRow, extract_skeleton_poses, extract_skeleton_uploads,
    init_skeleton_allocator, write_skeleton_poses, write_skeleton_uploads,
};
use tween2d_test_gpu::Gpu;

/// A render world on a fake GPU, and the main world it takes from.
struct Scene {
    render: World,
    frame: Schedule,
    gpu: Gpu,
}

impl Scene {
    fn new() -> Self {
        let gpu = Gpu::fake();
        let mut main = MainWorld::default();
        main.init_resource::<SkeletonUploads>();
        let mut render = World::new();
        render.insert_resource(main);
        render.insert_resource(gpu.device.clone());
        render.insert_resource(gpu.queue.clone());
        render.init_resource::<SkeletonUploads>();
        render
            .run_system_once(init_skeleton_allocator)
            .expect("there is a GPU");
        let mut frame = Schedule::default();
        frame.add_systems((extract_skeleton_uploads, write_skeleton_uploads).chain());
        Self { render, frame, gpu }
    }

    fn uploads(&mut self) -> &mut SkeletonUploads {
        let main = self.render.resource_mut::<MainWorld>().into_inner();
        main.resource_mut::<SkeletonUploads>().into_inner()
    }

    /// Queues `skeleton` showing one `size` image, whose number is `image`.
    fn change(&mut self, skeleton: Entity, size: f32, image: u32) {
        let template = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let shown = SkinDrawable {
            slot: template.find_slot("body").expect("in the rig"),
            drawable: Drawable::Image {
                image: Handle::default(),
                placement: Transform2d::IDENTITY,
            },
        };
        let row = SlotRow {
            ticket: SkeletonTicket::UNSET,
            image,
            slot: 0,
            tint: [1.0; 4],
        };
        let drawables = [(&shown, Vec2::splat(size), row)];
        self.uploads()
            .add(skeleton, &template, drawables.into_iter());
    }

    fn run_frame(&mut self) {
        self.frame.run(&mut self.render);
    }

    /// The image number and size `skeleton` has on the GPU; `None` if it isn't there.
    fn on_gpu(&self, skeleton: Entity) -> Option<(u32, f32)> {
        let allocator = self.render.resource::<SkeletonAllocator>();
        let ranges = allocator.ranges(skeleton)?;
        let buffers = allocator.buffers(skeleton)?;
        let corners: Vec<SkeletonVertex> = self.gpu.read(buffers.vertices, ranges.first_vertex, 4);
        let rows: Vec<SlotRow> = self.gpu.read(buffers.rows, corners[0].row, 1);
        assert_eq!(rows[0].ticket, ranges.ticket);
        let xs = corners.iter().map(|corner| corner.position[0]);
        let width = xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min);
        Some((rows[0].image, width))
    }
}

fn entity(index: u32) -> Entity {
    Entity::from_raw_u32(index).expect("a small index")
}

#[test]
fn who_changed_is_on_the_gpu_and_stays_through_other_frames() {
    let mut scene = Scene::new();
    let (hero, guard) = (entity(1), entity(2));
    scene.change(hero, 8.0, 10);
    scene.change(guard, 4.0, 20);
    scene.run_frame();
    assert_eq!(scene.on_gpu(hero), Some((10, 8.0)));
    assert_eq!(scene.on_gpu(guard), Some((20, 4.0)));

    // quiet, then only the guard changes, twice: both sets of lists are used again
    scene.run_frame();
    for size in [16.0, 32.0] {
        scene.change(guard, size, 21);
        scene.run_frame();
        assert_eq!(scene.on_gpu(guard), Some((21, size)));
        assert_eq!(scene.on_gpu(hero), Some((10, 8.0)));
    }
}

#[test]
fn who_is_gone_leaves_the_gpu() {
    let mut scene = Scene::new();
    let (hero, bear) = (entity(1), entity(2));
    scene.change(hero, 8.0, 10);
    scene.change(bear, 4.0, 20);
    scene.run_frame();

    scene.uploads().removed.push(bear);
    scene.run_frame();
    assert_eq!(scene.on_gpu(bear), None);
    assert_eq!(scene.on_gpu(hero), Some((10, 8.0)));
}

#[test]
fn who_is_gone_and_back_in_one_frame_is_there() {
    let mut scene = Scene::new();
    let hero = entity(1);
    scene.change(hero, 8.0, 10);
    scene.run_frame();

    scene.uploads().removed.push(hero);
    scene.change(hero, 4.0, 11);
    scene.run_frame();
    assert_eq!(scene.on_gpu(hero), Some((11, 4.0)));
}

#[test]
fn a_ticket_leads_to_its_skeleton_s_bones() {
    let mut scene = Scene::new();
    let mut main = scene.render.resource_mut::<MainWorld>();
    main.init_resource::<SkeletonPoses>();
    scene.render.init_resource::<SkeletonPoses>();
    let systems = (extract_skeleton_poses, write_skeleton_poses).chain();
    scene
        .frame
        .add_systems(systems.after(write_skeleton_uploads));
    let (hero, bear, guard, bare) = (entity(1), entity(2), entity(3), entity(4));
    for skeleton in [hero, bear, guard] {
        scene.change(skeleton, 8.0, 10);
    }

    // who is on screen, in order, each with 29 bones and 63 slots; `bare` draws nothing and has no ticket
    let check = |scene: &mut Scene, seen: &[Entity]| {
        let poses = (0..).zip(seen);
        let poses: Vec<_> = poses
            .map(|(index, &entity)| SkeletonPose {
                entity,
                first_bone: index * 29,
                first_visible: index * 2,
                z: 0.0,
            })
            .collect();
        let mut main = scene.render.resource_mut::<MainWorld>();
        main.resource_mut::<SkeletonPoses>()
            .skeletons
            .clone_from(&poses);
        scene.run_frame();
        let allocator = scene.render.resource::<SkeletonAllocator>();
        let rows = scene.render.resource::<SkeletonPoses>().rows.values();
        assert_eq!(rows.len(), allocator.ticket_count());
        for pose in poses.iter().filter(|pose| pose.entity != bare) {
            let ranges = allocator.ranges(pose.entity).expect("it draws");
            let row = rows[ranges.ticket.index()];
            assert_eq!(
                (row.first_bone, row.first_visible, row.z),
                (pose.first_bone, pose.first_visible, pose.z)
            );
        }
    };
    check(&mut scene, &[bare, guard, hero, bear]);
    // the guard walks off screen, so the others' bones move up
    check(&mut scene, &[bear, hero]);
    // the bear leaves, a player gets his ticket
    let player = entity(5);
    scene.uploads().removed.push(bear);
    scene.change(player, 8.0, 10);
    check(&mut scene, &[hero, player, guard]);
    let allocator = scene.render.resource::<SkeletonAllocator>();
    assert_eq!(allocator.ticket_count(), 3, "tickets are used again");
}

#[test]
fn the_main_world_gets_empty_lists_back() {
    let mut scene = Scene::new();
    for _ in 0..3 {
        scene.change(entity(1), 8.0, 10);
        scene.run_frame();
        let uploads = scene.uploads();
        assert!(uploads.is_empty() && uploads.rows.is_empty());
        assert!(uploads.geometry.vertices().is_empty());
    }
}
