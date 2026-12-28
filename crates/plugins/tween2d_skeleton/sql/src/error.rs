//! [`SkeletonSqlError`].

use thiserror::Error;
use tween2d_skeleton::{BONES_PER_VERTEX, SkeletonCurveError, SkeletonError, SkinError};

/// Error for rows that can't be loaded.
#[derive(Debug, Error)]
pub enum SkeletonSqlError {
    /// The project couldn't be read, or has no such row.
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    /// The project has no skeleton with this name.
    #[error("the project has no skeleton named {0:?}")]
    UnknownSkeleton(String),
    /// The skeleton has no skin with this name.
    #[error("skeleton {skeleton:?} has no skin named {skin:?}")]
    UnknownSkin {
        /// The skeleton's name.
        skeleton: String,
        /// The skin's name.
        skin: String,
    },
    /// The skeleton has no clip with this name.
    #[error("skeleton {skeleton:?} has no clip named {clip:?}")]
    UnknownClip {
        /// The skeleton's name.
        skeleton: String,
        /// The clip's name.
        clip: String,
    },
    /// The rows are a skeleton that can't exist.
    #[error("skeleton {skeleton:?}: {source}")]
    Skeleton {
        /// The skeleton's name.
        skeleton: String,
        /// What is wrong with it.
        source: SkeletonError,
    },
    /// The rows are a skin that doesn't fit its skeleton.
    #[error("skin {skin:?} of {skeleton:?}: {source}")]
    Skin {
        /// The skeleton's name.
        skeleton: String,
        /// The skin's name.
        skin: String,
        /// What is wrong with it.
        source: SkinError,
    },
    /// A vertex of a mesh follows more bones than the runtime can.
    #[error(
        "skin {skin:?} of {skeleton:?}: vertex {vertex} in slot {slot:?} follows more than {BONES_PER_VERTEX} bones"
    )]
    TooManyBones {
        /// The skeleton's name.
        skeleton: String,
        /// The skin's name.
        skin: String,
        /// The name of the mesh's slot.
        slot: String,
        /// The vertex's number.
        vertex: u32,
    },
    /// The keys of a bone or slot in a clip aren't the JSON they should be.
    #[error("clip {clip:?} of {skeleton:?}: the keys of {bone_or_slot:?} can't be read: {source}")]
    BadKeys {
        /// The skeleton's name.
        skeleton: String,
        /// The clip's name.
        clip: String,
        /// The bone's or slot's name.
        bone_or_slot: String,
        /// What serde_json found.
        source: serde_json::Error,
    },
    /// The keys are a clip that doesn't fit its skeleton.
    #[error("clip {clip:?} of {skeleton:?}: {source}")]
    Curve {
        /// The skeleton's name.
        skeleton: String,
        /// The clip's name.
        clip: String,
        /// What is wrong with it.
        source: SkeletonCurveError,
    },
}
