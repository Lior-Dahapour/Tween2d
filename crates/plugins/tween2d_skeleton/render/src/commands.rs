//! [`add_draw_commands`]: one draw command per skeleton, in the order Bevy sorted them.

use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::system::{Res, ResMut};
use bevy_render::{
    render_phase::{
        DrawFunctionId, DrawFunctions, PhaseItem, SortedRenderPhase, ViewSortedRenderPhases,
    },
    render_resource::DrawIndexedIndirectArgs,
    renderer::{RenderDevice, RenderQueue},
};

use crate::{DrawSkeletons, SkeletonAllocator, SkeletonPoses, bone::send};

/// Makes this frame's draw commands for every camera and sends them to the GPU; run it once Bevy
/// has sorted and the changed skeletons are on the GPU.
pub fn write_draw_commands(
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
    draw_functions: Res<DrawFunctions<Transparent2d>>,
    allocator: Res<SkeletonAllocator>,
    mut poses: ResMut<SkeletonPoses>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let draw_skeletons = draw_functions.read().id::<DrawSkeletons>();
    // an older frame's are still there
    poses.commands.clear();
    for phase in phases.values_mut() {
        let commands = poses.commands.values_mut();
        add_draw_commands(phase, draw_skeletons, &allocator, commands);
    }
    send(&mut poses.commands, &device, &queue);
}

/// Adds a command to `commands` for each skeleton in a camera's sorted `phase`: the items drawn by
/// `draw_skeletons`.
///
/// Skeletons with nothing else between them are drawn together: the first one's `batch_range` is
/// their part of `commands`, and Bevy skips the others.
pub fn add_draw_commands(
    phase: &mut SortedRenderPhase<Transparent2d>,
    draw_skeletons: DrawFunctionId,
    allocator: &SkeletonAllocator,
    commands: &mut Vec<DrawIndexedIndirectArgs>,
) {
    // the group being added to: its first item, and what all of it is drawn with
    let mut group = None::<(usize, _)>;
    for index in 0..phase.items.len() {
        let item = &phase.items[index];
        let skeleton = item.main_entity().id();
        let pipeline = item.pipeline;
        let ours = item.draw_function == draw_skeletons;
        let (true, Some(ranges), Some(buffers)) = (
            ours,
            allocator.ranges(skeleton),
            allocator.buffers(skeleton),
        ) else {
            group = None;
            continue;
        };
        commands.push(DrawIndexedIndirectArgs {
            index_count: ranges.triangle_count * 3,
            instance_count: 1,
            first_index: ranges.first_triangle * 3,
            base_vertex: i32::try_from(ranges.first_vertex)
                .expect("a GPU buffer holds fewer vertices than i32::MAX"),
            // others need a GPU feature that not every machine has
            first_instance: 0,
        });
        let end = commands.len() as u32;
        // one draw has one pipeline and one buffer of each kind; a second starts at the GPU's limit
        // TODO: use Bevy's slab id approach
        let buffers = [buffers.vertices, buffers.triangles, buffers.rows].map(|b| b.id());
        let drawn_with = (pipeline, buffers);
        match group {
            Some((first, same)) if same == drawn_with => phase.items[first].batch_range.end = end,
            _ => {
                phase.items[index].batch_range = end - 1..end;
                group = Some((index, drawn_with));
            }
        }
    }
}
