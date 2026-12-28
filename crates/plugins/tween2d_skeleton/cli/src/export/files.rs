//! Where every exported file goes:
//!
//! ```text
//! skeletons/images/<id>.png
//! skeletons/<skeleton>/<skeleton>.t2skel
//! skeletons/<skeleton>/skins/<skin>.t2skin
//! skeletons/<skeleton>/clips/<clip>.t2clip
//! ```

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use bevy_asset::AssetPath;
use uuid::Uuid;

/// The folder all is written in, next to those of other plugins.
pub struct Files(PathBuf);

impl Files {
    pub fn new(folder: &Path) -> Self {
        Self(folder.join("skeletons"))
    }

    pub fn skeleton(&self, name: &str) -> PathBuf {
        self.0.join(format!("{name}/{name}.t2skel"))
    }

    pub fn skin(&self, skeleton: &str, name: &str) -> PathBuf {
        self.0.join(format!("{skeleton}/skins/{name}.t2skin"))
    }

    pub fn clip(&self, skeleton: &str, name: &str) -> PathBuf {
        self.0.join(format!("{skeleton}/clips/{name}.t2clip"))
    }

    pub fn image(&self, id: Uuid) -> PathBuf {
        self.0.join(format!("images/{id}.png"))
    }
}

/// The path a skin's or clip's file has for its skeleton.
pub fn skeleton_from_part(name: &str) -> AssetPath<'static> {
    format!("../{name}.t2skel").into()
}

/// The path a skin's file has for an image.
pub fn image_from_skin(id: Uuid) -> AssetPath<'static> {
    format!("../../images/{id}.png").into()
}

/// Writes `bytes` to `file`, making its folder first.
pub fn write(file: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, bytes)
}
