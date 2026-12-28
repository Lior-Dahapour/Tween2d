//! `tween2d export`.

use std::{error::Error, path::PathBuf};

use clap::Args;
use rusqlite::{Connection, OptionalExtension};
use tween2d_skeleton_cli::SkeletonExport;
use tween2d_sql::open_project;

use crate::project;

/// Writes the files games load: all of them, or only those asked for. Files already there are
/// replaced.
#[derive(Debug, Args)]
pub struct Export {
    /// Its name: `man` for `man.t2dproj`.
    project: PathBuf,
    /// The folder to write in, made if it isn't there: anywhere in the game's assets.
    folder: PathBuf,
    #[command(flatten)]
    skeleton: SkeletonExport,
}

impl Export {
    pub fn run(self) -> Result<(), Box<dyn Error>> {
        let path = project::file(self.project);
        // opening it would make it
        if !path.exists() {
            return Err(format!("{} doesn't exist", path.display()).into());
        }
        let project = open_project(path)?;
        check_links(&project)?;
        self.skeleton.run(&project, &self.folder)?;
        Ok(())
    }
}

/// Refuses rows that point to one that isn't there: other tools can write with foreign keys off.
fn check_links(project: &Connection) -> Result<(), Box<dyn Error>> {
    let lost = "SELECT \"table\", parent FROM pragma_foreign_key_check";
    let lost = project.query_row(lost, (), |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    });
    match lost.optional()? {
        Some((from, to)) => {
            Err(format!("a row in {from} points to a row in {to} that isn't there").into())
        }
        None => Ok(()),
    }
}
