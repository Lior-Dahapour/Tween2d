//! `tween2d new`.

use std::{error::Error, path::PathBuf};

use clap::Args;
use tween2d_skeleton_sql::create_tables;
use tween2d_sql::open_project;

use crate::project;

/// Makes a project file, with its tables.
#[derive(Debug, Args)]
pub struct New {
    /// Its name: `man` makes `man.t2dproj`.
    project: PathBuf,
}

impl New {
    pub fn run(self) -> Result<(), Box<dyn Error>> {
        let path = project::file(self.project);
        if path.exists() {
            return Err(format!("{} already exists", path.display()).into());
        }
        create_tables(&open_project(path)?)?;
        Ok(())
    }
}
