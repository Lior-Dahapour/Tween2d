//! [`SlotId`] and [`SlotTemplate`].

use bevy_color::LinearRgba;
use bevy_reflect::Reflect;
use smol_str::SmolStr;
use uuid::Uuid;

use super::BoneId;

/// A slot's index in its template; also its place in the setup draw order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect)]
pub struct SlotId(u16);

impl SlotId {
    /// The id of the slot at `index`.
    #[inline]
    pub(crate) const fn new(index: u16) -> Self {
        Self(index)
    }

    /// The slot's index.
    #[inline]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// One slot of a [`SkeletonTemplate`](super::SkeletonTemplate): a place in the draw order that skins fill.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct SlotTemplate {
    /// Its id in the project file.
    pub id: Uuid,
    /// Its name, unique among its template's slots.
    pub name: SmolStr,
    /// The bone it follows.
    pub bone: BoneId,
    /// Its setup color, multiplied into its images; white leaves them as drawn.
    pub tint: LinearRgba,
    /// Whether it starts hidden, until a clip shows it.
    pub hidden: bool,
}
