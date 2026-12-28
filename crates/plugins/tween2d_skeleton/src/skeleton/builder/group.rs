//! [`SkeletonBuilder`]'s bone groups: kept by name until `build` knows every bone.

use super::{SkeletonBuilder, SkeletonError};
use crate::BoneGroupBuilder;

impl SkeletonBuilder {
    /// Adds a group of bones, which may be added after it; [`build`](Self::build) checks it.
    pub fn add_group(mut self, group: BoneGroupBuilder) -> Self {
        self.groups.push(group);
        self
    }

    /// Finishes every group, now that all bones are there.
    pub(super) fn build_groups(&mut self) -> Result<(), SkeletonError> {
        for group in self.groups.drain(..) {
            let group = group.build(&self.template)?;
            if group.name.is_empty() {
                return Err(SkeletonError::EmptyGroupName);
            }
            if self.template.find_group(&group.name).is_some() {
                return Err(SkeletonError::DuplicateGroupName(group.name));
            }
            self.template.groups.push(group);
        }
        Ok(())
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_core::Transform2d;

    use super::*;
    use crate::{BoneGroup, SkeletonTemplate};

    /// A body whose legs come before and between the bones of its upper part.
    const BODY: [(&str, Option<&str>); 8] = [
        ("hip", None),
        ("thigh", Some("hip")),
        ("shin", Some("thigh")),
        ("spine", Some("hip")),
        ("arm", Some("spine")),
        ("tail", Some("hip")),
        ("hand", Some("arm")),
        ("head", Some("spine")),
    ];

    fn add_body(builder: SkeletonBuilder) -> SkeletonBuilder {
        BODY.into_iter().fold(builder, |body, (name, parent)| {
            body.add(name, parent, Transform2d::IDENTITY)
        })
    }

    /// The names of the bones in `group`.
    fn bones(group: BoneGroupBuilder) -> Vec<String> {
        // before the bones, on purpose
        let body = add_body(SkeletonTemplate::builder("body").add_group(group));
        let body = body.build().unwrap();
        let group = body.find_group("group").unwrap();
        let bones = body.group(group).bones.ones();
        bones
            .map(|bone| body.bones()[bone].name.to_string())
            .collect()
    }

    #[test]
    fn a_group_has_the_picked_bones_and_no_others() {
        let group = BoneGroup::builder("group");
        assert!(bones(group.clone()).is_empty());
        let group = group.with_bone("arm").with_bone("thigh");
        assert_eq!(bones(group), ["thigh", "arm"]);
    }

    #[test]
    fn a_group_can_take_all_below_a_bone() {
        let upper = BoneGroup::builder("group").with_bone_and_below("spine");
        assert_eq!(bones(upper.clone()), ["spine", "arm", "hand", "head"]);
        // the thigh alone, not the shin below it
        let more = upper.with_bone("thigh");
        assert_eq!(bones(more), ["thigh", "spine", "arm", "hand", "head"]);
    }

    #[test]
    fn a_bad_group_is_refused_by_build() {
        let unknown = SkeletonError::UnknownBone("wing".into());
        let upper = || BoneGroup::builder("upper").with_bone("spine");
        for (group, error) in [
            (BoneGroup::builder("fly").with_bone("wing"), unknown.clone()),
            (
                BoneGroup::builder("fly").with_bone_and_below("wing"),
                unknown,
            ),
            (BoneGroup::builder(""), SkeletonError::EmptyGroupName),
            (upper(), SkeletonError::DuplicateGroupName("upper".into())),
        ] {
            let body = add_body(SkeletonTemplate::builder("body"));
            let built = body.add_group(upper()).add_group(group).build();
            assert_eq!(built.unwrap_err(), error);
        }
    }
}
