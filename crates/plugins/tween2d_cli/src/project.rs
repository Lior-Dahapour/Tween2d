//! Where a project is.

use std::path::PathBuf;

/// The extension of a project file.
const EXTENSION: &str = "t2dproj";

/// The file of the project named `project`, which may have the extension already.
pub fn file(project: PathBuf) -> PathBuf {
    if project.extension().is_some_and(|end| end == EXTENSION) {
        project
    } else {
        project.with_added_extension(EXTENSION)
    }
}
