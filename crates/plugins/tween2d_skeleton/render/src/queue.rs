//! [`queue_skeletons`]: puts the skeletons in line with all else that is drawn in 2D.

use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::system::{Query, Res, ResMut};
use bevy_math::FloatOrd;
use bevy_render::{
    render_phase::{DrawFunctions, PhaseItemExtraIndex, ViewSortedRenderPhases},
    render_resource::{PipelineCache, SpecializedRenderPipelines},
    sync_world::MainEntity,
    view::{ExtractedView, RenderVisibleEntities},
};
use bevy_sprite_render::ViewKeyCache;
use tween2d_skeleton::Skeleton;

use crate::{DrawSkeletons, SkeletonPipeline, SkeletonPoses};

/// Adds each skeleton to the list of every 2D camera that sees it; Bevy then sorts the lists by z.
#[expect(
    clippy::too_many_arguments,
    reason = "a system, called only by Bevy: one parameter per resource"
)]
pub fn queue_skeletons(
    cameras: Query<(&MainEntity, &ExtractedView, &RenderVisibleEntities)>,
    poses: Res<SkeletonPoses>,
    keys: Res<ViewKeyCache>,
    pipeline: Res<SkeletonPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<SkeletonPipeline>>,
    cache: Res<PipelineCache>,
    draw_functions: Res<DrawFunctions<Transparent2d>>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
) {
    let draw_function = draw_functions.read().id::<DrawSkeletons>();
    for (camera, view, visible) in &cameras {
        // no list: not a 2D camera
        let (Some(phase), Some(key), Some(visible)) = (
            phases.get_mut(&view.retained_view_entity),
            keys.get(camera),
            visible.get::<Skeleton>(),
        ) else {
            continue;
        };
        // sorted by the main world's entity
        let visible = &visible.entities_cpu_culling;
        if visible.is_empty() {
            continue;
        }
        let pipeline = pipelines.specialize(&cache, &pipeline, *key);
        for pose in &poses.skeletons {
            let main = MainEntity::from(pose.entity);
            let Ok(index) = visible.binary_search_by_key(&main, |(_, main)| *main) else {
                continue;
            };
            phase.add_transient(Transparent2d {
                sort_key: FloatOrd(pose.z),
                entity: visible[index],
                pipeline,
                draw_function,
                // empty: Bevy skips it, unless `add_draw_commands` makes it a group's first
                batch_range: 0..0,
                // only sprites have one
                extracted_index: usize::MAX,
                extra_index: PhaseItemExtraIndex::None,
                indexed: true,
            });
        }
    }
}
