//! [`SkeletonRenderPlugin`]: draws skeletons.

use bevy_app::{App, Plugin, PostUpdate};
use bevy_asset::AssetEventSystems;
use bevy_camera::{
    primitives::Aabb,
    visibility::{Visibility, VisibilityClass, VisibilitySystems, add_visibility_class},
};
use bevy_core_pipeline::core_2d::Transparent2d;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_render::{
    ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
    render_phase::AddRenderCommand, render_resource::SpecializedRenderPipelines,
};
use bevy_sprite_render::init_mesh_2d_pipeline;
use bevy_transform::{TransformSystems, components::Transform};
use tween2d_render::{GpuImages, free_removed_images};
use tween2d_skeleton::{Skeleton, SkeletonSystems};
use tween2d_skeleton_render::{
    BoneBounds, DrawSkeletons, SkeletonBindGroups, SkeletonPipeline, SkeletonPoses,
    SkeletonUploads, build_skeleton_poses, build_skeleton_uploads, extract_skeleton_poses,
    extract_skeleton_uploads, init_skeleton_allocator, init_skeleton_pipeline,
    prepare_skeleton_bind_groups, queue_skeletons, update_skeleton_aabbs, upload_skin_images,
    write_draw_commands, write_skeleton_poses, write_skeleton_uploads,
};

/// Draws skeletons; needs Bevy's `SpriteRenderPlugin`.
///
/// Add it after [`SkeletonPlugin`](crate::SkeletonPlugin) and
/// [`Tween2dRenderPlugin`](crate::Tween2dRenderPlugin), without whose images it adds nothing.
#[derive(Debug, Default)]
pub struct SkeletonRenderPlugin;

impl Plugin for SkeletonRenderPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<GpuImages>() {
            return;
        }
        // no renderer, no `GpuImages`: it returned above
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .init_resource::<SkeletonUploads>()
                .init_resource::<SkeletonPoses>()
                .init_resource::<SkeletonBindGroups>()
                .init_gpu_resource::<SpecializedRenderPipelines<SkeletonPipeline>>()
                .add_render_command::<Transparent2d, DrawSkeletons>()
                .add_systems(
                    RenderStartup,
                    (
                        init_skeleton_allocator,
                        init_skeleton_pipeline.after(init_mesh_2d_pipeline),
                    ),
                )
                .add_systems(
                    ExtractSchedule,
                    (extract_skeleton_uploads, extract_skeleton_poses),
                )
                .add_systems(
                    Render,
                    // the poses need the tickets, the commands the places on the GPU
                    (
                        queue_skeletons.in_set(RenderSystems::Queue),
                        (
                            write_skeleton_uploads,
                            write_skeleton_poses,
                            write_draw_commands,
                        )
                            .chain()
                            .in_set(RenderSystems::PrepareResources),
                        prepare_skeleton_bind_groups.in_set(RenderSystems::PrepareBindGroups),
                    ),
                );
        }
        app.register_required_components::<Skeleton, BoneBounds>()
            // what Bevy needs to find out which cameras see it
            .register_required_components::<Skeleton, Transform>()
            .register_required_components::<Skeleton, Visibility>()
            .register_required_components::<Skeleton, VisibilityClass>()
            .register_required_components::<Skeleton, Aabb>()
            .init_resource::<SkeletonUploads>()
            .init_resource::<SkeletonPoses>()
            // else a new skeleton is hidden, or at the origin, in its first frame
            .configure_sets(
                PostUpdate,
                SkeletonSystems::Init.before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                (
                    upload_skin_images
                        .after(AssetEventSystems)
                        // new images can use the space
                        .after(free_removed_images),
                    // the uploads need the images' places
                    build_skeleton_uploads
                        .after(upload_skin_images)
                        .after(SkeletonSystems::Drawables),
                    update_skeleton_aabbs
                        .after(build_skeleton_uploads)
                        .after(SkeletonSystems::World)
                        .in_set(VisibilitySystems::CalculateBounds),
                    build_skeleton_poses.after(VisibilitySystems::CheckVisibility),
                ),
            );
        app.world_mut()
            .register_component_hooks::<Skeleton>()
            .on_add(add_visibility_class::<Skeleton>);
    }
}
