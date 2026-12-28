//! Skeletons, their skins and clips in the project file.

mod clip;
mod error;
mod skeleton;
mod skin;
mod tables;

pub use clip::{clip_names, find_clip, load_clip};
pub use error::SkeletonSqlError;
pub use skeleton::{find_skeleton, load_skeleton, skeleton_names};
pub use skin::{find_skin, images_of, load_image, load_skin, skins_of};
pub use tables::create_tables;
