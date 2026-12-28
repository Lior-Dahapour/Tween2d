//! [`BoneId`] and [`BoneTemplate`].

use bevy_reflect::Reflect;
use smol_str::SmolStr;
use tween2d_core::Transform2d;
use uuid::Uuid;

/// A bone's index in its template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect)]
pub struct BoneId(u16);

impl BoneId {
    /// The id of the bone at `index`.
    #[inline]
    pub(crate) const fn new(index: u16) -> Self {
        Self(index)
    }

    /// The bone's index.
    #[inline]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// One bone of a [`SkeletonTemplate`](super::SkeletonTemplate).
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct BoneTemplate {
    /// Its id in the project file.
    pub id: Uuid,
    /// Its name, unique in its template.
    pub name: SmolStr,
    /// Its parent, or `None` for a root.
    pub parent: Option<BoneId>,
    /// Its setup-pose transform, relative to its parent.
    pub setup: Transform2d,
}
