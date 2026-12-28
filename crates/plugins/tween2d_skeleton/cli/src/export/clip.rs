//! Exports clips.

use std::path::Path;

use rusqlite::Connection;
use tween2d_skeleton::SkeletonTemplate;
use tween2d_skeleton_asset::save_clip;
use tween2d_skeleton_sql::{clip_names, find_clip, find_skeleton, load_clip};

use super::{
    SkeletonExportError,
    files::{Files, skeleton_from_part, write},
};

/// Writes the clip named `clip` of the skeleton named `skeleton` to `folder`.
///
/// # Errors
///
/// If `project` has no such skeleton or clip, or it can't be loaded or written.
pub fn export_clip(
    project: &Connection,
    skeleton: &str,
    clip: &str,
    folder: &Path,
) -> Result<(), SkeletonExportError> {
    let skeleton = find_skeleton(project, skeleton)?;
    write_clip(project, clip, &skeleton, &Files::new(folder))
}

/// Writes every clip of the skeleton named `skeleton` to `folder`.
///
/// # Errors
///
/// If `project` has no such skeleton, or a clip can't be loaded or written.
pub fn export_clips(
    project: &Connection,
    skeleton: &str,
    folder: &Path,
) -> Result<(), SkeletonExportError> {
    let skeleton = find_skeleton(project, skeleton)?;
    for clip in clip_names(project, &skeleton)? {
        write_clip(project, &clip, &skeleton, &Files::new(folder))?;
    }
    Ok(())
}

fn write_clip(
    project: &Connection,
    name: &str,
    skeleton: &SkeletonTemplate,
    files: &Files,
) -> Result<(), SkeletonExportError> {
    let id = find_clip(project, skeleton, name)?;
    let clip = load_clip(project, id, skeleton)?;
    let bytes = save_clip(&clip, skeleton, &skeleton_from_part(skeleton.name()))?;
    write(&files.clip(skeleton.name(), name), &bytes)?;
    Ok(())
}
