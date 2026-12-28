//! [`BonePose`]: one bone of one skeleton.

use bevy_math::Affine2;
use bevy_reflect::Reflect;
use tween2d_core::Transform2d;

use super::BoneId;

/// One bone of one skeleton: its parent and transforms.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
pub struct BonePose {
    pub(super) parent: Option<BoneId>,
    /// Relative to its parent; what animation writes.
    pub local: Transform2d,
    pub(super) world: Affine2,
}

impl BonePose {
    /// Its parent, copied from the template; `None` for a root.
    pub fn parent(&self) -> Option<BoneId> {
        self.parent
    }

    /// In skeleton space; written by the world pass.
    pub fn world(&self) -> Affine2 {
        self.world
    }
}
