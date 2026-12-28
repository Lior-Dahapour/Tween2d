//! Finds skeletons by name.

use rusqlite::{Connection, OptionalExtension};
use tween2d_skeleton::SkeletonTemplate;

use super::load_skeleton;
use crate::SkeletonSqlError;

/// Every skeleton's name, in order.
const NAMES: &str = "SELECT name FROM skeletons ORDER BY name";

/// The id of the skeleton with this name.
const ID: &str = "SELECT id FROM skeletons WHERE name = ?1";

/// The names of every skeleton in `project`.
///
/// # Errors
///
/// If `project` can't be read.
pub fn skeleton_names(project: &Connection) -> Result<Vec<String>, SkeletonSqlError> {
    let mut names = project.prepare(NAMES)?;
    let names = names.query_map((), |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// The skeleton named `name` in `project`.
///
/// # Errors
///
/// If `project` has no such skeleton, or its rows are one that can't exist.
pub fn find_skeleton(
    project: &Connection,
    name: &str,
) -> Result<SkeletonTemplate, SkeletonSqlError> {
    let id = project.query_row(ID, [name], |row| row.get(0)).optional()?;
    let id = id.ok_or_else(|| SkeletonSqlError::UnknownSkeleton(name.into()))?;
    load_skeleton(project, id)
}
