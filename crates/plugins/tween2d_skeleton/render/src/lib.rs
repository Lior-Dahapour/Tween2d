//! Draws Tween2d's skeletons.

mod bind_group;
mod bone;
mod commands;
mod draw;
mod pipeline;
mod queue;
mod skin;

pub use bind_group::{SkeletonBindGroups, prepare_skeleton_bind_groups};
pub use bone::{
    BoneBounds, BoneMatrix, SkeletonPose, SkeletonPoses, SkeletonRow, build_skeleton_poses,
    extract_skeleton_poses, update_skeleton_aabbs, write_skeleton_poses,
};
pub use commands::{add_draw_commands, write_draw_commands};
pub use draw::{DrawSkeletonGroup, DrawSkeletons};
pub use pipeline::{SkeletonPipeline, init_skeleton_pipeline};
pub use queue::queue_skeletons;
pub use skin::{
    GeometryError, SkeletonAllocator, SkeletonBuffers, SkeletonGeometry, SkeletonRanges,
    SkeletonTicket, SkeletonUpload, SkeletonUploads, SkeletonVertex, SlotRow,
    build_skeleton_uploads, extract_skeleton_uploads, init_skeleton_allocator, upload_skin_images,
    write_skeleton_uploads,
};
