//! Every table skeletons need.

use rusqlite::Connection;

use crate::{clip, skeleton, skin};

/// Makes the tables of skeletons, skins and clips in `project`, those that aren't there yet.
///
/// # Errors
///
/// If `project` can't be written.
pub fn create_tables(project: &Connection) -> rusqlite::Result<()> {
    for tables in [skeleton::TABLES, skin::TABLES, clip::TABLES] {
        project.execute_batch(tables)?;
    }
    Ok(())
}
