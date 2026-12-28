//! The project file: an SQLite database that tools read and write. Games never open it.

use std::path::Path;

use rusqlite::Connection;

/// Opens the project file at `path`, made if it isn't there, with foreign keys on.
///
/// # Errors
///
/// If the file can't be opened or isn't an SQLite database.
pub fn open_project(path: impl AsRef<Path>) -> rusqlite::Result<Connection> {
    let project = Connection::open(path)?;
    // SQLite has them off in every new connection
    project.pragma_update(None, "foreign_keys", true)?;
    Ok(project)
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use rusqlite::ErrorCode;

    use super::*;

    #[test]
    fn a_row_cannot_point_to_one_that_is_not_there() {
        let project = open_project(":memory:").unwrap();
        project
            .execute_batch(
                "CREATE TABLE bones (id INTEGER PRIMARY KEY);
                 CREATE TABLE slots (bone INTEGER REFERENCES bones(id));
                 INSERT INTO bones VALUES (1);
                 INSERT INTO slots VALUES (1);",
            )
            .unwrap();
        let lost = project.execute("INSERT INTO slots VALUES (2)", ());
        assert_eq!(
            lost.unwrap_err().sqlite_error_code(),
            Some(ErrorCode::ConstraintViolation)
        );
    }
}
