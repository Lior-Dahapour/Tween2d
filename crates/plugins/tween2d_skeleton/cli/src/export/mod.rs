//! `tween2d export`'s part for skeletons: loads them from the project, saves them as the files
//! games load. Files already there are replaced.

mod clip;
mod error;
mod files;
mod options;
mod skeleton;
mod skin;

pub use error::SkeletonExportError;
pub use options::SkeletonExport;
