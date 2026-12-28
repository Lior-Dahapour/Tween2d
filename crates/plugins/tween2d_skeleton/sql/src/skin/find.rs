//! Finds a skeleton's skins.

use rusqlite::{Connection, OptionalExtension};
use tween2d_skeleton::SkeletonTemplate;
use uuid::Uuid;

use crate::SkeletonSqlError;

/// The ids of a skeleton's skins, by name.
const SKINS: &str = "SELECT id FROM skins WHERE skeleton = ?1 ORDER BY name";

/// The id of a skeleton's skin with this name.
const SKIN: &str = "SELECT id FROM skins WHERE skeleton = ?1 AND name = ?2";

/// The ids of every skin of `skeleton` in `project`.
///
/// # Errors
///
/// If `project` can't be read.
pub fn skins_of(
    project: &Connection,
    skeleton: &SkeletonTemplate,
) -> Result<Vec<Uuid>, SkeletonSqlError> {
    let mut skins = project.prepare(SKINS)?;
    let skins = skins.query_map([skeleton.id()], |row| row.get(0))?;
    Ok(skins.collect::<Result<_, _>>()?)
}

/// The id of the skin of `skeleton` named `name` in `project`.
///
/// # Errors
///
/// If `skeleton` has no such skin.
pub fn find_skin(
    project: &Connection,
    skeleton: &SkeletonTemplate,
    name: &str,
) -> Result<Uuid, SkeletonSqlError> {
    let id = project.query_row(SKIN, (skeleton.id(), name), |row| row.get(0));
    id.optional()?.ok_or_else(|| SkeletonSqlError::UnknownSkin {
        skeleton: skeleton.name().into(),
        skin: name.into(),
    })
}
