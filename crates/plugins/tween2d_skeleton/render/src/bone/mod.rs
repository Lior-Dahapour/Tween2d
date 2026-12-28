//! Where each skeleton's bones are now, every frame.

mod bounds;
mod poses;

pub use bounds::{BoneBounds, update_skeleton_aabbs};
pub(crate) use poses::send;
pub use poses::{
    BoneMatrix, SkeletonPose, SkeletonPoses, SkeletonRow, build_skeleton_poses,
    extract_skeleton_poses, write_skeleton_poses,
};
