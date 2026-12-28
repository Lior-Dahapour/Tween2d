//! [`add_draw_commands`]: played back as Bevy does, everyone is drawn in order and in few calls.
//!
//! AI-generated tests.

use bevy_asset::Handle;
use bevy_color::LinearRgba;
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::{entity::Entity, world::World};
use bevy_math::{FloatOrd, Vec2};
use bevy_render::{
    render_phase::{
        DrawFunctionId, DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommandState,
        SetItemPipeline, SortedRenderPhase,
    },
    render_resource::{CachedRenderPipelineId, DrawIndexedIndirectArgs},
    sync_world::MainEntity,
};
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BONES_PER_VERTEX, Drawable, DrawableMesh, MeshVertex, SkeletonTemplate, SkinDrawable,
};
use tween2d_skeleton_render::{
    SkeletonAllocator, SkeletonTicket, SkeletonUploads, SlotRow, add_draw_commands,
};
use tween2d_test_gpu::Gpu;

/// Two ids to tell skeletons from Bevy's sprites; what they draw doesn't matter here.
fn draw_functions() -> [DrawFunctionId; 2] {
    let mut world = World::new();
    let functions = DrawFunctions::<Transparent2d>::default();
    let mut functions = functions.write();
    [(); 2].map(|()| {
        let function = RenderCommandState::<Transparent2d, SetItemPipeline>::new(&mut world);
        functions.add(function)
    })
}

fn entity(index: u32) -> Entity {
    Entity::from_raw_u32(index).expect("a small index")
}

/// Puts skeletons on the GPU, each with a mesh of this many vertices and triangles.
fn insert(gpu: &Gpu, allocator: &mut SkeletonAllocator, skeletons: &[(Entity, usize, usize)]) {
    let template = SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid");
    let vertex = MeshVertex {
        position: Vec2::ZERO,
        uv: Vec2::ZERO,
        bones: [template.find_bone("hip").expect("in the rig"); BONES_PER_VERTEX],
        weights: [1.0, 0.0, 0.0, 0.0],
    };
    let mut uploads = SkeletonUploads::default();
    for &(entity, vertices, triangles) in skeletons {
        let shown = SkinDrawable {
            slot: template.find_slot("body").expect("in the rig"),
            drawable: Drawable::Mesh {
                image: Handle::default(),
                mesh: DrawableMesh {
                    vertices: vec![vertex; vertices],
                    triangles: vec![[0, 1, 2]; triangles],
                },
            },
        };
        let row = SlotRow {
            ticket: SkeletonTicket::UNSET,
            image: 0,
            slot: 0,
            tint: [1.0; 4],
        };
        uploads.add(entity, &template, [(&shown, Vec2::ZERO, row)].into_iter());
    }
    allocator.insert(&mut uploads, &gpu.device, &gpu.queue);
}

/// A camera's sorted items, back to front.
fn phase(
    items: &[(Entity, DrawFunctionId)],
    sprite: DrawFunctionId,
) -> SortedRenderPhase<Transparent2d> {
    let mut phase = SortedRenderPhase::default();
    for (z, &(entity, draw_function)) in items.iter().enumerate() {
        phase.add_transient(Transparent2d {
            sort_key: FloatOrd(z as f32),
            entity: (Entity::PLACEHOLDER, MainEntity::from(entity)),
            pipeline: CachedRenderPipelineId::INVALID,
            draw_function,
            // a sprite has its own; ours is what the test fills
            batch_range: 0..u32::from(draw_function == sprite),
            extracted_index: 0,
            extra_index: PhaseItemExtraIndex::None,
            indexed: true,
        });
    }
    phase
}

/// The draw calls Bevy makes, as in its `SortedRenderPhase::render_range`: each with who it draws.
fn play_back(
    phase: &SortedRenderPhase<Transparent2d>,
    sprite: DrawFunctionId,
    allocator: &SkeletonAllocator,
    commands: &[DrawIndexedIndirectArgs],
) -> Vec<Vec<Entity>> {
    let items: Vec<_> = phase.items.values().collect();
    let who = |command: &DrawIndexedIndirectArgs| {
        let mut entities = items.iter().map(|item| item.main_entity().id());
        let drawn = entities.find(|entity| {
            allocator.ranges(*entity).is_some_and(|ranges| {
                command.base_vertex == ranges.first_vertex as i32
                    && command.first_index == ranges.first_triangle * 3
                    && command.index_count == ranges.triangle_count * 3
                    && (command.instance_count, command.first_instance) == (1, 0)
            })
        });
        drawn.expect("a command draws all of one skeleton")
    };
    let mut calls = Vec::new();
    let mut index = 0;
    while index < items.len() {
        let batch = items[index].batch_range();
        if batch.is_empty() {
            index += 1;
            continue;
        }
        calls.push(if items[index].draw_function == sprite {
            vec![items[index].main_entity().id()]
        } else {
            let batch = batch.start as usize..batch.end as usize;
            commands[batch].iter().map(who).collect()
        });
        index += batch.len();
    }
    calls
}

#[test]
fn neighbors_are_drawn_together_and_a_sprite_stays_between() {
    let gpu = Gpu::fake();
    let mut allocator = SkeletonAllocator::new(&gpu.device);
    let [hero, guard, bear, tree] = [1, 2, 3, 4].map(entity);
    let skeletons = [(hero, 54, 7), (guard, 30, 4), (bear, 90, 11)];
    insert(&gpu, &mut allocator, &skeletons);
    let [skeleton, sprite] = draw_functions();

    let mut commands = Vec::new();
    let order = [
        (guard, skeleton),
        (hero, skeleton),
        (tree, sprite),
        (bear, skeleton),
    ];
    let mut first = phase(&order, sprite);
    add_draw_commands(&mut first, skeleton, &allocator, &mut commands);
    // another camera, after it in the same list
    let order = [(tree, sprite), (bear, skeleton), (hero, skeleton)];
    let mut second = phase(&order, sprite);
    add_draw_commands(&mut second, skeleton, &allocator, &mut commands);

    let calls = play_back(&first, sprite, &allocator, &commands);
    assert_eq!(calls, [vec![guard, hero], vec![tree], vec![bear]]);
    let calls = play_back(&second, sprite, &allocator, &commands);
    assert_eq!(calls, [vec![tree], vec![bear, hero]]);
}

#[test]
fn one_that_draws_nothing_has_no_command() {
    let gpu = Gpu::fake();
    let mut allocator = SkeletonAllocator::new(&gpu.device);
    let [hero, bare, bear] = [1, 2, 3].map(entity);
    insert(&gpu, &mut allocator, &[(hero, 54, 7), (bear, 90, 11)]);
    let [skeleton, sprite] = draw_functions();
    let mut commands = Vec::new();
    let mut phase = phase(&[hero, bare, bear].map(|who| (who, skeleton)), sprite);
    add_draw_commands(&mut phase, skeleton, &allocator, &mut commands);
    let calls = play_back(&phase, sprite, &allocator, &commands);
    assert_eq!(calls, [vec![hero], vec![bear]]);
}

#[test]
fn skeletons_with_different_pipelines_are_not_drawn_together() {
    let gpu = Gpu::fake();
    let mut allocator = SkeletonAllocator::new(&gpu.device);
    let [hero, guard, bear] = [1, 2, 3].map(entity);
    let skeletons = [(hero, 54, 7), (guard, 30, 4), (bear, 90, 11)];
    insert(&gpu, &mut allocator, &skeletons);
    let [skeleton, sprite] = draw_functions();
    let mut commands = Vec::new();
    let mut phase = phase(&[hero, guard, bear].map(|who| (who, skeleton)), sprite);
    phase.items[0].pipeline = CachedRenderPipelineId::new(7);
    add_draw_commands(&mut phase, skeleton, &allocator, &mut commands);
    let calls = play_back(&phase, sprite, &allocator, &commands);
    assert_eq!(calls, [vec![hero], vec![guard, bear]]);
}

#[test]
fn skeletons_in_different_buffers_are_not_drawn_together() {
    // 2 MiB: room for 58,254 vertices of 36 bytes, so not for all four
    let gpu = Gpu::fake_with_max_buffer(2 << 20);
    let mut allocator = SkeletonAllocator::new(&gpu.device);
    let crowd = [1, 2, 3, 4].map(entity);
    insert(&gpu, &mut allocator, &crowd.map(|who| (who, 16_000, 2)));
    let buffer = |who: Entity| allocator.buffers(who).expect("it draws").vertices.id();
    assert!(crowd.iter().any(|who| buffer(*who) != buffer(crowd[0])));

    let [skeleton, sprite] = draw_functions();
    let mut commands = Vec::new();
    let mut phase = phase(&crowd.map(|who| (who, skeleton)), sprite);
    add_draw_commands(&mut phase, skeleton, &allocator, &mut commands);
    let mut index = 0;
    while index < crowd.len() {
        let batch = phase.items[index].batch_range().len();
        assert!(batch > 0, "everyone is drawn");
        let group = &crowd[index..index + batch];
        assert!(group.iter().all(|who| buffer(*who) == buffer(group[0])));
        index += batch;
    }
    assert_eq!(commands.len(), crowd.len());
}
