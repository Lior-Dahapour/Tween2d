//! The options, and what they export.

use std::path::Path;

use clap::{Args, ValueEnum};
use rusqlite::Connection;
use tween2d_skeleton_sql::skeleton_names;

use super::{
    SkeletonExportError,
    clip::{export_clip, export_clips},
    skeleton::export_skeleton,
    skin::{export_skin, export_skins},
};

/// What to export: every skeleton with all it has, unless something is asked for.
#[derive(Debug, Args)]
pub struct SkeletonExport {
    /// Only this skeleton, with all it has.
    #[arg(long, value_name = "NAME")]
    skeleton: Option<String>,
    /// Only this skin of the skeleton, with its images.
    #[arg(long, value_name = "NAME", requires = "skeleton")]
    skin: Option<String>,
    /// Only this clip of the skeleton.
    #[arg(
        long,
        value_name = "NAME",
        requires = "skeleton",
        conflicts_with = "skin"
    )]
    clip: Option<String>,
    /// Only one part of each skeleton.
    #[arg(long, value_name = "PART", conflicts_with_all = ["skin", "clip"])]
    only: Option<Only>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Only {
    /// Its bones, slots and groups.
    Skeleton,
    /// Its skins and their images.
    Skins,
    /// Its clips.
    Clips,
}

impl SkeletonExport {
    /// Writes it from `project` to `folder`.
    ///
    /// # Errors
    ///
    /// If something asked for isn't in `project`, or can't be loaded or written.
    pub fn run(&self, project: &Connection, folder: &Path) -> Result<(), SkeletonExportError> {
        if let (Some(skeleton), Some(skin)) = (&self.skeleton, &self.skin) {
            return export_skin(project, skeleton, skin, folder);
        }
        if let (Some(skeleton), Some(clip)) = (&self.skeleton, &self.clip) {
            return export_clip(project, skeleton, clip, folder);
        }
        let skeletons = match &self.skeleton {
            Some(name) => vec![name.clone()],
            None => skeleton_names(project)?,
        };
        for skeleton in &skeletons {
            match self.only {
                Some(Only::Skeleton) => export_skeleton(project, skeleton, folder)?,
                Some(Only::Skins) => export_skins(project, skeleton, folder)?,
                Some(Only::Clips) => export_clips(project, skeleton, folder)?,
                None => {
                    export_skeleton(project, skeleton, folder)?;
                    export_skins(project, skeleton, folder)?;
                    export_clips(project, skeleton, folder)?;
                }
            }
        }
        Ok(())
    }
}
