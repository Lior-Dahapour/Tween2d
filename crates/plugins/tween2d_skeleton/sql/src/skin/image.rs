//! The images skins show.

use rusqlite::Connection;
use uuid::Uuid;

use crate::SkeletonSqlError;

/// An image's PNG.
const PNG: &str = "SELECT png FROM images WHERE id = ?1";

/// The images a skin shows, each once.
const IMAGES: &str = "SELECT DISTINCT image FROM drawables WHERE skin = ?1";

/// The PNG of the image with id `id` in `project`.
///
/// # Errors
///
/// If `project` has no such image.
pub fn load_image(project: &Connection, id: Uuid) -> Result<Vec<u8>, SkeletonSqlError> {
    Ok(project.query_row(PNG, [id], |row| row.get(0))?)
}

/// The ids of the images that the skin with id `skin` shows in `project`, each once.
///
/// # Errors
///
/// If `project` can't be read.
pub fn images_of(project: &Connection, skin: Uuid) -> Result<Vec<Uuid>, SkeletonSqlError> {
    let mut images = project.prepare(IMAGES)?;
    let images = images.query_map([skin], |row| row.get(0))?;
    Ok(images.collect::<Result<_, _>>()?)
}
