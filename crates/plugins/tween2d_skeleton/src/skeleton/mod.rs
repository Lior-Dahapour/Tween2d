//! Skeleton templates, their builder, skeleton entities and their systems.

mod bone;
mod bones;
mod builder;
mod component;
mod group;
mod initial;
mod pose;
mod sets;
mod slot;
mod template;
mod world;

pub use bone::{BoneId, BoneTemplate};
pub use bones::SkeletonBones;
pub use builder::{SkeletonBuilder, SkeletonError};
pub use component::Skeleton;
pub use group::{BoneGroup, BoneGroupBuilder, GroupId};
pub use initial::{SkeletonInitial, init_skeletons};
pub use pose::BonePose;
pub use sets::SkeletonSystems;
pub use slot::{SlotId, SlotTemplate};
pub use template::SkeletonTemplate;
pub use world::update_world_transforms;
