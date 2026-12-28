//! Tween2d's skeleton, skin and clip files: saved by the export, loaded by games.

mod clip;
mod file;
mod skeleton;
mod skin;

pub use clip::{ClipLoader, save_clip};
pub use file::SkeletonFileError;
pub use skeleton::{SkeletonLoader, save_skeleton};
pub use skin::{SkinLoader, save_skin};
