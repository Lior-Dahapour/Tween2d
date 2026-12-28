//! Skeletons: their bones, slots and groups.

mod find;
mod load;
mod tables;

pub use find::{find_skeleton, skeleton_names};
pub use load::load_skeleton;
pub(crate) use tables::TABLES;
