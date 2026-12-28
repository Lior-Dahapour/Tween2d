//! [`SkeletonExportError`].

use std::io;

use thiserror::Error;
use tween2d_skeleton_asset::SkeletonFileError;
use tween2d_skeleton_sql::SkeletonSqlError;

/// Error for what can't be exported.
#[derive(Debug, Error)]
pub enum SkeletonExportError {
    /// It can't be loaded from the project.
    #[error(transparent)]
    Load(#[from] SkeletonSqlError),
    /// It can't be saved as a file for games.
    #[error(transparent)]
    Save(#[from] SkeletonFileError),
    /// The file can't be written.
    #[error(transparent)]
    Write(#[from] io::Error),
}
