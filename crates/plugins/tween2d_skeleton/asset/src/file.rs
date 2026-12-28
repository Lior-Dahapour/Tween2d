//! What every file has: a mark, a version, then `postcard`'s bytes.

use std::io;

use bevy_asset::{LoadDirectError, ParseAssetPathError};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tween2d_skeleton::{SkeletonCurveError, SkeletonError, SkinError};

/// Error for a skeleton, skin or clip that can't be saved or loaded.
#[derive(Debug, Error)]
pub enum SkeletonFileError {
    /// It couldn't be read at all.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// It doesn't start with this kind of file's mark.
    #[error("not a {0} file")]
    WrongKind(&'static str),
    /// It was saved by another version of Tween2d.
    #[error("the file has version {found}, this Tween2d reads {known}: export it again")]
    Version {
        /// The file's version.
        found: u16,
        /// The one version that can be read.
        known: u16,
    },
    /// It is cut short or damaged.
    #[error("the file is cut short or damaged")]
    Damaged,
    /// It holds a skeleton that can't exist.
    #[error(transparent)]
    Skeleton(#[from] SkeletonError),
    /// It holds a skin that doesn't fit its skeleton.
    #[error(transparent)]
    Skin(#[from] SkinError),
    /// It holds a clip that doesn't fit its skeleton.
    #[error(transparent)]
    Clip(#[from] SkeletonCurveError),
    /// A mesh follows a bone its skeleton doesn't have.
    #[error("a mesh follows bone {0:?}, which the skeleton doesn't have")]
    UnknownBone(String),
    /// The file of the skeleton it is for didn't load.
    #[error("the skeleton it is for didn't load: {0}")]
    SkeletonNotLoaded(#[from] Box<LoadDirectError>),
    /// It holds a path that can't be one.
    #[error(transparent)]
    BadPath(#[from] ParseAssetPathError),
    /// The skin or clip to save was made for another skeleton.
    #[error("it was made for another skeleton")]
    WrongSkeleton,
    /// The image to save on this slot has no path.
    #[error("the image on slot {0:?} has no path")]
    ImageWithoutPath(String),
}

/// One kind of file.
pub(crate) struct Kind {
    /// Its extension.
    pub extension: &'static str,
    /// Its first bytes.
    pub mark: [u8; 4],
    /// Goes up with every change to what is in it: `postcard` can't tell by itself.
    pub version: u16,
}

impl Kind {
    pub fn save(&self, content: &impl Serialize) -> Vec<u8> {
        let mut bytes = self.mark.to_vec();
        bytes.extend(self.version.to_le_bytes());
        postcard::to_extend(content, bytes)
            .expect("only lists of unknown length fail, and a Vec has room for all")
    }

    pub fn load<'a, T: Deserialize<'a>>(&self, bytes: &'a [u8]) -> Result<T, SkeletonFileError> {
        let bytes = bytes
            .strip_prefix(&self.mark)
            .ok_or(SkeletonFileError::WrongKind(self.extension))?;
        let (version, bytes) = bytes
            .split_first_chunk()
            .ok_or(SkeletonFileError::Damaged)?;
        let found = u16::from_le_bytes(*version);
        if found != self.version {
            let known = self.version;
            return Err(SkeletonFileError::Version { found, known });
        }
        match postcard::take_from_bytes(bytes) {
            Ok((content, [])) => Ok(content),
            // bytes left over: it isn't what was saved
            Ok(_) | Err(_) => Err(SkeletonFileError::Damaged),
        }
    }
}
