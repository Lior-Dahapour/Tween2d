//! [`DrawSkeletons`]: what Bevy runs to draw a group of skeletons.

use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::system::{SystemParamItem, lifetimeless::SRes};
use bevy_render::{
    render_phase::{
        PhaseItem, RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass,
    },
    render_resource::{DrawIndexedIndirectArgs, IndexFormat},
};
use bevy_sprite_render::SetMesh2dViewBindGroup;

use crate::{SkeletonAllocator, SkeletonBindGroups, SkeletonPoses};

/// The steps to draw a group of skeletons, in order.
pub type DrawSkeletons = (
    SetItemPipeline,
    SetMesh2dViewBindGroup<0>,
    DrawSkeletonGroup,
);

/// The last step: draws neighbors in the sorted list in one call.
#[derive(Debug)]
pub struct DrawSkeletonGroup;

impl RenderCommand<Transparent2d> for DrawSkeletonGroup {
    type Param = (
        SRes<SkeletonAllocator>,
        SRes<SkeletonBindGroups>,
        SRes<SkeletonPoses>,
    );
    type ViewQuery = ();
    type ItemQuery = ();

    /// `item` is the group's first; its `batch_range` is the group's part of the commands.
    fn render<'w>(
        item: &Transparent2d,
        _view: (),
        _entity: Option<()>,
        (allocator, bind_groups, poses): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let (allocator, bind_groups) = (allocator.into_inner(), bind_groups.into_inner());
        // the whole group is in the same buffers: `add_draw_commands` made sure
        let Some(buffers) = allocator.buffers(item.main_entity().id()) else {
            return RenderCommandResult::Skip;
        };
        let (Some(bind_group), Some(commands)) = (
            bind_groups.get(buffers.rows),
            poses.into_inner().commands.buffer(),
        ) else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(1, bind_group, &[]);
        pass.set_vertex_buffer(0, buffers.vertices.slice(..));
        pass.set_index_buffer(buffers.triangles.slice(..), IndexFormat::Uint16);

        let group = item.batch_range();
        let command_size = size_of::<DrawIndexedIndirectArgs>() as u64;
        let offset = u64::from(group.start) * command_size;
        // TODO(webgl2): it can't draw from a buffer of commands; one `draw_indexed` each instead
        pass.multi_draw_indexed_indirect(commands, offset, group.len() as u32);
        RenderCommandResult::Success
    }
}
