//! [`SkeletonBones`]: a skeleton entity's own bones, and which of its slots are visible.

use bevy_ecs::{component::Component, reflect::ReflectComponent};
use bevy_math::Affine2;
use bevy_reflect::Reflect;
use fixedbitset::FixedBitSet;
use tween2d_core::Transform2d;

use super::{BoneId, BonePose, SlotId};

/// What clips change in a skeleton entity: its bones, parents first, and which slots are visible.
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component)]
pub struct SkeletonBones {
    pub(crate) bones: Vec<BonePose>,
    /// By slot index.
    // Bevy can't reflect a bit set
    #[reflect(ignore)]
    pub(crate) visible: FixedBitSet,
}

impl SkeletonBones {
    /// Every bone, parents first.
    pub fn bones(&self) -> &[BonePose] {
        &self.bones
    }

    /// The local transform of `bone`, to move it; `None` if it has no such bone.
    pub fn local_mut(&mut self, bone: BoneId) -> Option<&mut Transform2d> {
        self.bones.get_mut(bone.index()).map(|pose| &mut pose.local)
    }

    /// Where `bone` is in the skeleton's space, not the game's world; `None` if it has no such bone.
    pub fn world(&self, bone: BoneId) -> Option<Affine2> {
        self.bones.get(bone.index()).map(|pose| pose.world)
    }

    /// Whether `slot` is visible now; `false` if it has no such slot.
    pub fn is_visible(&self, slot: SlotId) -> bool {
        self.visible.contains(slot.index())
    }

    /// Which slots are visible, a bit each: slot 0 is the lowest bit of the first block.
    pub fn visible_blocks(&self) -> &[usize] {
        self.visible.as_slice()
    }
}
