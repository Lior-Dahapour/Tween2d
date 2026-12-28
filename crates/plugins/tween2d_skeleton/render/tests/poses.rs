//! Frames of [`SkeletonPoses`]: traded between the worlds and sent to the GPU.
//!
//! AI-generated tests.

use bevy_ecs::{
    entity::Entity,
    schedule::{IntoScheduleConfigs, Schedule},
    world::World,
};
use bevy_render::MainWorld;
use tween2d_skeleton_render::{
    BoneMatrix, SkeletonAllocator, SkeletonPose, SkeletonPoses, extract_skeleton_poses,
    write_skeleton_poses,
};
use tween2d_test_gpu::Gpu;

#[test]
fn the_matrices_and_visible_bits_are_sent_without_a_new_buffer_each_frame() {
    let gpu = Gpu::fake();
    let mut main = MainWorld::default();
    main.init_resource::<SkeletonPoses>();
    let mut render = World::new();
    render.insert_resource(main);
    render.insert_resource(gpu.device.clone());
    render.insert_resource(gpu.queue.clone());
    render.init_resource::<SkeletonPoses>();
    render.insert_resource(SkeletonAllocator::new(&gpu.device));
    let mut frame = Schedule::default();
    frame.add_systems((extract_skeleton_poses, write_skeleton_poses).chain());

    let mut buffers = Vec::new();
    for shift in 0..4 {
        let matrix = BoneMatrix([[1.0, 0.0], [0.0, 1.0], [shift as f32, 0.0]]);
        let pose = SkeletonPose {
            entity: Entity::from_raw_u32(1).expect("a small index"),
            first_bone: 0,
            first_visible: 0,
            z: 0.0,
        };
        let mut poses = render.resource_mut::<MainWorld>();
        let mut poses = poses.resource_mut::<SkeletonPoses>();
        poses.skeletons.clear();
        poses.matrices.clear();
        poses.visible.clear();
        poses.skeletons.push(pose);
        poses.matrices.values_mut().extend([matrix; 29]);
        poses.visible.values_mut().extend([shift, 7]);
        frame.run(&mut render);

        let gpu = render.resource::<SkeletonPoses>();
        assert_eq!(gpu.skeletons, [pose]);
        assert_eq!(gpu.matrices.values()[..], [matrix; 29]);
        assert_eq!(gpu.visible.values()[..], [shift, 7]);
        let sent = [gpu.matrices.buffer(), gpu.visible.buffer()];
        buffers.push(sent.map(|buffer| buffer.expect("it was sent").id()));
    }
    // each world's poses have their own
    assert_eq!(buffers[2..], buffers[..2]);

    // an empty screen sends nothing
    let mut poses = render.resource_mut::<MainWorld>();
    *poses.resource_mut::<SkeletonPoses>() = SkeletonPoses::default();
    frame.run(&mut render);
    assert!(render.resource::<SkeletonPoses>().matrices.is_empty());
}
