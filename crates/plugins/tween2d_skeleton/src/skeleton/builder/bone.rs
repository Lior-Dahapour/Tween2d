//! [`SkeletonBuilder`]'s bones: added parents first, each under a bone added before it.

use bevy_math::Affine2;
use smol_str::SmolStr;
use tween2d_core::Transform2d;
use uuid::Uuid;

use super::{SkeletonBuilder, SkeletonError};
use crate::{BoneId, BoneTemplate};

impl SkeletonBuilder {
    /// Adds a bone with a new id under `parent` (a root for `None`); does nothing after an error.
    pub fn add(self, name: &str, parent: Option<&str>, setup: Transform2d) -> Self {
        self.add_with_id(Uuid::new_v4(), name, parent, setup)
    }

    /// Adds a bone with id `id`, as loaded from the project file; does nothing after an error.
    pub fn add_with_id(
        mut self,
        id: Uuid,
        name: &str,
        parent: Option<&str>,
        setup: Transform2d,
    ) -> Self {
        if self.error.is_none()
            && let Err(error) = self.push(id, name.into(), parent, setup)
        {
            self.error = Some(error);
        }
        self
    }

    fn push(
        &mut self,
        id: Uuid,
        name: SmolStr,
        parent: Option<&str>,
        setup: Transform2d,
    ) -> Result<(), SkeletonError> {
        if name.is_empty() {
            return Err(SkeletonError::EmptyName);
        }
        if self.names.contains_key(&name) {
            return Err(SkeletonError::DuplicateName(name));
        }
        if self.ids.contains(&id) {
            return Err(SkeletonError::DuplicateId(id));
        }
        let parent = match parent {
            Some(parent) => Some(
                *self
                    .names
                    .get(parent)
                    .ok_or_else(|| SkeletonError::UnknownParent(parent.into()))?,
            ),
            None => None,
        };
        let bone = u16::try_from(self.template.len())
            .map(BoneId::new)
            .map_err(|_| SkeletonError::TooManyBones)?;
        let world = match parent {
            Some(parent) => self.template.setup_worlds[parent.index()] * setup.to_affine(),
            None => setup.to_affine(),
        };
        let inverse = inverse(world).ok_or_else(|| SkeletonError::BadSetup(name.clone()))?;
        self.template.setup_worlds.push(world);
        self.template.inverse_setups.push(inverse);
        self.names.insert(name.clone(), bone);
        self.ids.insert(id);
        self.template.bones.push(BoneTemplate {
            id,
            name,
            parent,
            setup,
        });
        Ok(())
    }
}

/// The inverse of `world`; `None` if it squashes space flat or isn't finite.
fn inverse(world: Affine2) -> Option<Affine2> {
    // checked first: glam may assert on it
    if world.matrix2.determinant() == 0.0 {
        return None;
    }
    let inverse = world.inverse();
    (world.is_finite() && inverse.is_finite()).then_some(inverse)
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::f32::consts::FRAC_PI_2;

    use bevy_math::Vec2;

    use super::*;
    use crate::SkeletonTemplate;

    #[test]
    fn bones_keep_their_parent_name_and_setup_pose() {
        let raised = Transform2d::from_translation(Vec2::new(0.0, 10.0)).with_rotation(0.5);
        let template = SkeletonTemplate::builder("hero")
            .add("hip", None, Transform2d::IDENTITY)
            .add("arm", Some("hip"), raised)
            .build()
            .unwrap();

        let hip = template.find_bone("hip").unwrap();
        let arm = template.find_bone("arm").unwrap();
        assert_eq!(template.name(), "hero");
        assert_eq!(template.len(), 2);
        assert_eq!(template.bone(hip).parent, None);
        let bone = template.bone(arm);
        assert_eq!(
            (bone.name.as_str(), bone.parent, bone.setup),
            ("arm", Some(hip), raised)
        );
        assert_eq!(template.find_bone("leg"), None);
    }

    #[test]
    fn setup_matrices_go_to_skeleton_space_and_back() {
        let turned = Transform2d {
            translation: Vec2::new(10.0, 0.0),
            rotation: FRAC_PI_2,
            scale: Vec2::new(2.0, 1.0),
        };
        let template = SkeletonTemplate::builder("hero")
            .add("arm", None, turned)
            .add(
                "hand",
                Some("arm"),
                Transform2d::from_translation(Vec2::new(3.0, 0.0)),
            )
            .build()
            .unwrap();
        let hand = template.find_bone("hand").unwrap().index();

        // 3 along the arm: doubled to 6, turned to point up, from (10, 0)
        let in_skeleton = Vec2::new(10.0, 6.0);
        let world = template.setup_worlds()[hand];
        assert!(
            world
                .transform_point2(Vec2::ZERO)
                .abs_diff_eq(in_skeleton, 1e-5)
        );
        let inverse = template.inverse_setups()[hand];
        assert!(
            inverse
                .transform_point2(in_skeleton)
                .abs_diff_eq(Vec2::ZERO, 1e-5)
        );
        // one more along the hand is 2 up in the skeleton
        let fingertip = Vec2::new(10.0, 8.0);
        assert!(
            inverse
                .transform_point2(fingertip)
                .abs_diff_eq(Vec2::X, 1e-5)
        );
    }

    #[test]
    fn a_setup_pose_that_cannot_be_undone_is_refused() {
        let scaled = |x, y| Transform2d {
            scale: Vec2::new(x, y),
            ..Transform2d::IDENTITY
        };
        let bad = [
            scaled(0.0, 0.0),
            scaled(1.0, 0.0),
            scaled(0.0, 1.0).with_rotation(0.7),
            scaled(f32::INFINITY, 1.0),
            Transform2d::from_translation(Vec2::new(f32::NAN, 0.0)),
        ];
        for setup in bad {
            let error = SkeletonTemplate::builder("hero")
                .add("hip", None, Transform2d::IDENTITY)
                .add("arm", Some("hip"), setup)
                .build()
                .unwrap_err();
            assert_eq!(error, SkeletonError::BadSetup("arm".into()), "{setup:?}");
        }
        // mirrored is fine
        let mirrored = SkeletonTemplate::builder("hero").add("hip", None, scaled(-1.0, 1.0));
        assert!(mirrored.check());
    }

    #[test]
    fn loaded_ids_are_kept_and_new_ones_differ() {
        let (skeleton, bone) = (Uuid::new_v4(), Uuid::new_v4());
        let template = SkeletonTemplate::builder("hero")
            .with_id(skeleton)
            .add_with_id(bone, "hip", None, Transform2d::IDENTITY)
            .add("arm", Some("hip"), Transform2d::IDENTITY)
            .build()
            .unwrap();
        assert_eq!(template.id(), skeleton);
        assert_eq!(template.bones()[0].id, bone);
        assert_ne!(template.bones()[1].id, bone);
    }

    #[test]
    fn every_parent_comes_before_its_children() {
        let mut builder =
            SkeletonTemplate::builder("tree").add("bone0", None, Transform2d::IDENTITY);
        for index in 1..50 {
            // a binary tree
            let parent = format!("bone{}", index / 2);
            builder = builder.add(
                &format!("bone{index}"),
                Some(&parent),
                Transform2d::IDENTITY,
            );
        }
        let template = builder.build().unwrap();
        for index in 0..template.len() {
            let bone = template.find_bone(&format!("bone{index}")).unwrap();
            if let Some(parent) = template.bone(bone).parent {
                assert!(parent.index() < bone.index(), "{parent:?} after {bone:?}");
            }
        }
    }

    #[test]
    fn the_first_refused_bone_is_the_error() {
        let taken = Uuid::new_v4();
        let cases = [
            (Uuid::new_v4(), "", None, SkeletonError::EmptyName),
            (
                Uuid::new_v4(),
                "hip",
                None,
                SkeletonError::DuplicateName("hip".into()),
            ),
            (taken, "arm", None, SkeletonError::DuplicateId(taken)),
            (
                Uuid::new_v4(),
                "arm",
                Some("leg"),
                SkeletonError::UnknownParent("leg".into()),
            ),
        ];
        for (id, name, parent, error) in cases {
            let builder = SkeletonTemplate::builder("hero")
                .add_with_id(taken, "hip", None, Transform2d::IDENTITY)
                .add_with_id(id, name, parent, Transform2d::IDENTITY);
            assert!(!builder.check(), "{error}");
            // ignored after an error
            let built = builder
                .add("tail", Some("hip"), Transform2d::IDENTITY)
                .build();
            assert_eq!(built.unwrap_err(), error);
        }
    }

    #[test]
    fn a_template_stops_at_65536_bones() {
        let mut builder = SkeletonTemplate::builder("big");
        for index in 0..=u16::MAX {
            builder = builder.add(&format!("b{index}"), None, Transform2d::IDENTITY);
        }
        assert!(builder.check());
        let builder = builder.add("one too many", None, Transform2d::IDENTITY);
        assert_eq!(builder.build().unwrap_err(), SkeletonError::TooManyBones);
    }
}
