//! [`SkeletonTemplate`]: bones and slots shared by every skeleton made from it.

use bevy_asset::Asset;
use bevy_math::Affine2;
use bevy_reflect::Reflect;
use fixedbitset::FixedBitSet;
use smol_str::SmolStr;
use uuid::Uuid;

use super::{BoneGroup, BoneId, BoneTemplate, GroupId, SkeletonBuilder, SlotId, SlotTemplate};

/// Bones and slots shared by every skeleton made from it.
#[derive(Asset, Debug, Clone, Reflect)]
pub struct SkeletonTemplate {
    pub(super) id: Uuid,
    pub(super) name: SmolStr,
    /// Parents first.
    pub(super) bones: Vec<BoneTemplate>,
    /// By bone index; worked out by the builder, never saved.
    pub(super) setup_worlds: Vec<Affine2>,
    /// By bone index; worked out by the builder, never saved.
    pub(super) inverse_setups: Vec<Affine2>,
    /// In setup draw order, back to front.
    pub(super) slots: Vec<SlotTemplate>,
    pub(super) groups: Vec<BoneGroup>,
}

impl SkeletonTemplate {
    /// Starts building a template named `name`, with a new id.
    pub fn builder(name: &str) -> SkeletonBuilder {
        SkeletonBuilder::new(name.into())
    }

    /// Its id in the project file.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Number of bones.
    pub fn len(&self) -> usize {
        self.bones.len()
    }

    /// Whether the template has no bones.
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    /// Every bone, parents first.
    pub fn bones(&self) -> &[BoneTemplate] {
        &self.bones
    }

    /// The bone `bone`.
    ///
    /// # Panics
    ///
    /// If `bone` is not in this template.
    pub fn bone(&self, bone: BoneId) -> &BoneTemplate {
        &self.bones[bone.index()]
    }

    /// Each bone's setup pose in skeleton space, by bone index.
    pub fn setup_worlds(&self) -> &[Affine2] {
        &self.setup_worlds
    }

    /// The inverse of each of [`setup_worlds`](Self::setup_worlds): skeleton space as seen from
    /// the bone.
    ///
    /// A bone's world transform times this moves a point from the setup pose to the current one.
    pub fn inverse_setups(&self) -> &[Affine2] {
        &self.inverse_setups
    }

    /// The bone named `name`, if any.
    pub fn find_bone(&self, name: &str) -> Option<BoneId> {
        let index = self.bones.iter().position(|bone| bone.name == name)?;
        Some(BoneId::new(
            u16::try_from(index).expect("the builder stops at 65,536 bones"),
        ))
    }

    /// Every group, in the order they were added.
    pub fn groups(&self) -> &[BoneGroup] {
        &self.groups
    }

    /// The group `group`.
    ///
    /// # Panics
    ///
    /// If `group` is not in this template.
    pub fn group(&self, group: GroupId) -> &BoneGroup {
        &self.groups[group.index()]
    }

    /// The group named `name`, if any.
    pub fn find_group(&self, name: &str) -> Option<GroupId> {
        let index = self.groups.iter().position(|group| group.name == name)?;
        Some(GroupId::new(
            u16::try_from(index).expect("a skeleton has far fewer than 65,536 groups"),
        ))
    }

    /// Every slot, in setup draw order: the first is drawn first, at the back.
    pub fn slots(&self) -> &[SlotTemplate] {
        &self.slots
    }

    /// The slot `slot`.
    ///
    /// # Panics
    ///
    /// If `slot` is not in this template.
    pub fn slot(&self, slot: SlotId) -> &SlotTemplate {
        &self.slots[slot.index()]
    }

    /// The slots that are visible until a clip says otherwise, by slot index.
    pub(crate) fn setup_visible(&self) -> FixedBitSet {
        let mut visible = FixedBitSet::with_capacity(self.slots.len());
        for (index, slot) in self.slots.iter().enumerate() {
            visible.set(index, !slot.hidden);
        }
        visible
    }

    /// The slot named `name`, if any.
    pub fn find_slot(&self, name: &str) -> Option<SlotId> {
        let index = self.slots.iter().position(|slot| slot.name == name)?;
        Some(SlotId::new(
            u16::try_from(index).expect("the builder stops at 65,536 slots"),
        ))
    }
}
