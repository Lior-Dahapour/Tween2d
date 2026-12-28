//! [`GroupId`], [`BoneGroup`] and its builder.

use bevy_reflect::Reflect;
use fixedbitset::FixedBitSet;
use smol_str::SmolStr;

use super::{BoneId, SkeletonError, SkeletonTemplate};

/// A bone group's index in its template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect)]
pub struct GroupId(u16);

impl GroupId {
    /// The id of the group at `index`.
    #[inline]
    pub(crate) const fn new(index: u16) -> Self {
        Self(index)
    }

    /// The group's index.
    #[inline]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A named set of a [`SkeletonTemplate`]'s bones.
#[derive(Debug, Clone, PartialEq, Reflect)]
pub struct BoneGroup {
    /// Its name, unique among its template's groups.
    pub name: SmolStr,
    /// A bit per bone, by bone index.
    // Bevy can't reflect a bit set
    #[reflect(ignore)]
    pub bones: FixedBitSet,
}

impl BoneGroup {
    /// Starts a group named `name`, with no bones, for
    /// [`SkeletonBuilder::add_group`](super::SkeletonBuilder::add_group).
    pub fn builder(name: &str) -> BoneGroupBuilder {
        BoneGroupBuilder {
            name: name.into(),
            bones: Vec::new(),
            branches: Vec::new(),
        }
    }
}

/// Picks a [`BoneGroup`]'s bones by name; the skeleton's `build` checks them.
#[derive(Debug, Clone)]
pub struct BoneGroupBuilder {
    name: SmolStr,
    bones: Vec<SmolStr>,
    /// Bones picked with all below them.
    branches: Vec<SmolStr>,
}

impl BoneGroupBuilder {
    /// Adds the bone named `bone`, and no other.
    pub fn with_bone(mut self, bone: &str) -> Self {
        self.bones.push(bone.into());
        self
    }

    /// Adds the bone named `bone` and every bone below it.
    pub fn with_bone_and_below(mut self, bone: &str) -> Self {
        self.branches.push(bone.into());
        self
    }

    /// The group, for `skeleton`, whose bones are all there.
    pub(super) fn build(self, skeleton: &SkeletonTemplate) -> Result<BoneGroup, SkeletonError> {
        let find = |name: SmolStr| {
            let bone = skeleton.find_bone(&name).map(BoneId::index);
            bone.ok_or(SkeletonError::UnknownBone(name))
        };
        let mut bones = FixedBitSet::with_capacity(skeleton.len());
        for name in self.branches {
            bones.insert(find(name)?);
        }
        for (index, bone) in skeleton.bones().iter().enumerate() {
            // parents come first, so the parent's bit is already right
            if bone
                .parent
                .is_some_and(|parent| bones.contains(parent.index()))
            {
                bones.insert(index);
            }
        }
        // after the branches, or these would bring the bones below them too
        for name in self.bones {
            bones.insert(find(name)?);
        }
        Ok(BoneGroup {
            name: self.name,
            bones,
        })
    }
}
