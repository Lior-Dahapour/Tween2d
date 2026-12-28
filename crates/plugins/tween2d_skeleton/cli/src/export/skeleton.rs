//! Exports skeletons.

use std::path::Path;

use rusqlite::Connection;
use tween2d_skeleton_asset::save_skeleton;
use tween2d_skeleton_sql::find_skeleton;

use super::{
    SkeletonExportError,
    files::{Files, write},
};

/// Writes the skeleton named `name` to `folder`, without its skins.
///
/// # Errors
///
/// If `project` has no such skeleton, or it can't be loaded or written.
pub fn export_skeleton(
    project: &Connection,
    name: &str,
    folder: &Path,
) -> Result<(), SkeletonExportError> {
    let skeleton = find_skeleton(project, name)?;
    write(
        &Files::new(folder).skeleton(name),
        &save_skeleton(&skeleton),
    )?;
    Ok(())
}
