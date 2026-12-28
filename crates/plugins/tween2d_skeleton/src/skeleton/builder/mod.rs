//! [`SkeletonBuilder`]: makes a [`SkeletonTemplate`] from bones, slots and groups, keeping the first error.

mod bone;
mod group;
mod slot;

use bevy_platform::collections::{HashMap, HashSet};
use smol_str::SmolStr;
use thiserror::Error;
use uuid::Uuid;

use crate::{BoneGroupBuilder, BoneId, SkeletonTemplate};

/// Skeleton error for [`SkeletonBuilder`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkeletonError {
    /// The template name is empty.
    #[error("a skeleton name cannot be empty")]
    EmptyTemplateName,
    /// The bone name is empty.
    #[error("a bone name cannot be empty")]
    EmptyName,
    /// Another bone has this name.
    #[error("a bone named {0:?} already exists")]
    DuplicateName(SmolStr),
    /// Another bone has this id.
    #[error("a bone with id {0} already exists")]
    DuplicateId(Uuid),
    /// No bone added so far has this name.
    #[error("no bone named {0:?} to be the parent")]
    UnknownParent(SmolStr),
    /// The bone's setup pose has scale 0 or isn't finite, so meshes can't follow it.
    #[error("the setup pose of bone {0:?} has scale 0 or isn't finite")]
    BadSetup(SmolStr),
    /// More than 65,536 bones.
    #[error("a skeleton holds at most 65,536 bones")]
    TooManyBones,
    /// The slot name is empty.
    #[error("a slot name cannot be empty")]
    EmptySlotName,
    /// Another slot has this name.
    #[error("a slot named {0:?} already exists")]
    DuplicateSlotName(SmolStr),
    /// Another slot has this id.
    #[error("a slot with id {0} already exists")]
    DuplicateSlotId(Uuid),
    /// No bone has this name; for a slot, none added so far.
    #[error("no bone named {0:?} for the slot or group")]
    UnknownBone(SmolStr),
    /// More than 65,536 slots.
    #[error("a skeleton holds at most 65,536 slots")]
    TooManySlots,
    /// The group name is empty.
    #[error("a group name cannot be empty")]
    EmptyGroupName,
    /// Another group has this name.
    #[error("a group named {0:?} already exists")]
    DuplicateGroupName(SmolStr),
}

/// Builds a [`SkeletonTemplate`]: `.add(..).add(..).build()`, keeping the first error.
#[derive(Debug, Clone)]
pub struct SkeletonBuilder {
    template: SkeletonTemplate,
    /// Bones by name.
    names: HashMap<SmolStr, BoneId>,
    /// Bone ids taken.
    ids: HashSet<Uuid>,
    /// Slot names taken.
    slot_names: HashSet<SmolStr>,
    /// Slot ids taken.
    slot_ids: HashSet<Uuid>,
    /// Groups whose bones aren't checked yet.
    groups: Vec<BoneGroupBuilder>,
    error: Option<SkeletonError>,
}

impl SkeletonBuilder {
    /// A builder for a template named `name`, with a new id.
    pub(super) fn new(name: SmolStr) -> Self {
        let error = name.is_empty().then_some(SkeletonError::EmptyTemplateName);
        Self {
            template: SkeletonTemplate {
                id: Uuid::new_v4(),
                name,
                bones: Vec::new(),
                setup_worlds: Vec::new(),
                inverse_setups: Vec::new(),
                slots: Vec::new(),
                groups: Vec::new(),
            },
            names: HashMap::new(),
            ids: HashSet::new(),
            slot_names: HashSet::new(),
            slot_ids: HashSet::new(),
            groups: Vec::new(),
            error,
        }
    }

    /// Sets the template's id, as loaded from the project file.
    pub fn with_id(mut self, id: Uuid) -> Self {
        self.template.id = id;
        self
    }

    /// Whether every step so far was accepted; groups are only checked by [`build`](Self::build).
    pub fn check(&self) -> bool {
        self.error.is_none()
    }

    /// The finished template.
    ///
    /// # Errors
    ///
    /// The first [`SkeletonError`].
    pub fn build(mut self) -> Result<SkeletonTemplate, SkeletonError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        self.build_groups()?;
        Ok(self.template)
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_core::Transform2d;

    use super::*;

    #[test]
    fn an_empty_template_name_is_refused() {
        let builder = SkeletonTemplate::builder("").add("hip", None, Transform2d::IDENTITY);
        assert!(!builder.check());
        assert_eq!(
            builder.build().unwrap_err(),
            SkeletonError::EmptyTemplateName
        );
    }

    #[test]
    fn check_passes_while_every_bone_is_accepted() {
        let builder = SkeletonTemplate::builder("hero");
        assert!(builder.check());
        let builder = builder.add("hip", None, Transform2d::IDENTITY).add(
            "arm",
            Some("hip"),
            Transform2d::IDENTITY,
        );
        assert!(builder.check());
    }
}
