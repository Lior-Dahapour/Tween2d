//! [`SkeletonBindGroups`]: what the skeleton shader reads, besides the camera.

use bevy_ecs::{
    resource::Resource,
    system::{Res, ResMut},
};
use bevy_render::{
    render_resource::{BindGroup, BindGroupEntries, Buffer, BufferId, PipelineCache},
    renderer::RenderDevice,
};
use tween2d_render::{GpuPlacementTable, GpuTextureArray};

use crate::{SkeletonAllocator, SkeletonPipeline, SkeletonPoses};

/// One bind group per buffer of slot rows, so nearly always one; all else in them is the same.
#[derive(Resource, Debug, Default)]
pub struct SkeletonBindGroups {
    groups: Vec<(BufferId, BindGroup)>,
}

impl SkeletonBindGroups {
    /// The one that reads `rows`; `None` if no skeleton is on screen.
    pub fn get(&self, rows: &Buffer) -> Option<&BindGroup> {
        let id = rows.id();
        let found = self.groups.iter().find(|(buffer, _)| *buffer == id);
        found.map(|(_, group)| group)
    }
}

/// Makes the bind groups again each frame, as Bevy does for its views: a buffer that grew is a new one.
#[expect(
    clippy::too_many_arguments,
    reason = "a system, called only by Bevy: one parameter per resource"
)]
pub fn prepare_skeleton_bind_groups(
    mut groups: ResMut<SkeletonBindGroups>,
    pipeline: Res<SkeletonPipeline>,
    poses: Res<SkeletonPoses>,
    allocator: Res<SkeletonAllocator>,
    placements: Res<GpuPlacementTable>,
    images: Res<GpuTextureArray>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    groups.groups.clear();
    if poses.skeletons.is_empty() {
        return;
    }
    // none yet if nobody on screen draws anything
    let (Some(skeletons), Some(matrices), Some(visible)) = (
        poses.rows.buffer(),
        poses.matrices.buffer(),
        poses.visible.buffer(),
    ) else {
        return;
    };
    let layout = cache.get_bind_group_layout(&pipeline.layout);
    for rows in allocator.row_buffers() {
        let group = device.create_bind_group(
            "tween2d_skeleton_bind_group",
            &layout,
            // in the order of the pipeline's layout
            &BindGroupEntries::sequential((
                rows.as_entire_binding(),
                skeletons.as_entire_binding(),
                matrices.as_entire_binding(),
                visible.as_entire_binding(),
                placements.view(),
                images.view(),
                &pipeline.sampler,
            )),
        );
        groups.groups.push((rows.id(), group));
    }
}
