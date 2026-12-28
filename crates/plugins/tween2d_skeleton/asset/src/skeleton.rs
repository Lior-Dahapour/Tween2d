//! `.t2skel`: a [`SkeletonTemplate`] in a file.

use bevy_asset::{AssetLoader, LoadContext, io::Reader};
use bevy_color::{ColorToComponents, LinearRgba};
use bevy_math::Vec2;
use bevy_reflect::TypePath;
use serde::{Deserialize, Serialize};
use tween2d_core::Transform2d;
use tween2d_skeleton::{BoneGroup, SkeletonTemplate};
use uuid::Uuid;

use crate::{SkeletonFileError, file::Kind};

const KIND: Kind = Kind {
    extension: "t2skel",
    mark: *b"T2SK",
    version: 3,
};

/// What a `.t2skel` holds. A change here needs a new version in [`KIND`].
#[derive(Serialize, Deserialize)]
struct SkeletonFile<'a> {
    id: [u8; 16],
    name: &'a str,
    /// Parents first.
    #[serde(borrow)]
    bones: Vec<BoneFile<'a>>,
    /// Back to front.
    #[serde(borrow)]
    slots: Vec<SlotFile<'a>>,
    #[serde(borrow)]
    groups: Vec<GroupFile<'a>>,
}

#[derive(Serialize, Deserialize)]
struct BoneFile<'a> {
    id: [u8; 16],
    name: &'a str,
    parent: Option<&'a str>,
    translation: [f32; 2],
    rotation: f32,
    scale: [f32; 2],
}

#[derive(Serialize, Deserialize)]
struct SlotFile<'a> {
    id: [u8; 16],
    name: &'a str,
    bone: &'a str,
    /// Linear red, green, blue and alpha.
    tint: [f32; 4],
    hidden: bool,
}

#[derive(Serialize, Deserialize)]
struct GroupFile<'a> {
    name: &'a str,
    #[serde(borrow)]
    bones: Vec<&'a str>,
}

/// The bytes of a `.t2skel` file that holds `skeleton`.
pub fn save_skeleton(skeleton: &SkeletonTemplate) -> Vec<u8> {
    let bone_name = |bone| skeleton.bone(bone).name.as_str();
    let bones = skeleton.bones().iter().map(|bone| BoneFile {
        id: bone.id.into_bytes(),
        name: &bone.name,
        parent: bone.parent.map(bone_name),
        translation: bone.setup.translation.to_array(),
        rotation: bone.setup.rotation,
        scale: bone.setup.scale.to_array(),
    });
    let slots = skeleton.slots().iter().map(|slot| SlotFile {
        id: slot.id.into_bytes(),
        name: &slot.name,
        bone: bone_name(slot.bone),
        tint: slot.tint.to_f32_array(),
        hidden: slot.hidden,
    });
    let groups = skeleton.groups().iter().map(|group| GroupFile {
        name: &group.name,
        bones: group
            .bones
            .ones()
            .map(|bone| skeleton.bones()[bone].name.as_str())
            .collect(),
    });
    KIND.save(&SkeletonFile {
        id: skeleton.id().into_bytes(),
        name: skeleton.name(),
        bones: bones.collect(),
        slots: slots.collect(),
        groups: groups.collect(),
    })
}

/// The skeleton in the bytes of a `.t2skel` file.
fn load_skeleton(bytes: &[u8]) -> Result<SkeletonTemplate, SkeletonFileError> {
    let file: SkeletonFile = KIND.load(bytes)?;
    let mut skeleton = SkeletonTemplate::builder(file.name).with_id(Uuid::from_bytes(file.id));
    for bone in file.bones {
        let setup = Transform2d {
            translation: Vec2::from(bone.translation),
            rotation: bone.rotation,
            scale: Vec2::from(bone.scale),
        };
        let id = Uuid::from_bytes(bone.id);
        skeleton = skeleton.add_with_id(id, bone.name, bone.parent, setup);
    }
    for slot in file.slots {
        let id = Uuid::from_bytes(slot.id);
        let tint = LinearRgba::from_f32_array(slot.tint);
        skeleton = skeleton.add_slot_with_id(id, slot.name, slot.bone, tint);
        if slot.hidden {
            skeleton = skeleton.hidden();
        }
    }
    for group in file.groups {
        let bones = group.bones.into_iter();
        let group = bones.fold(BoneGroup::builder(group.name), |group, bone| {
            group.with_bone(bone)
        });
        skeleton = skeleton.add_group(group);
    }
    Ok(skeleton.build()?)
}

/// Loads a [`SkeletonTemplate`] from a `.t2skel` file.
#[derive(Debug, Default, TypePath)]
pub struct SkeletonLoader;

impl AssetLoader for SkeletonLoader {
    type Asset = SkeletonTemplate;
    type Settings = ();
    type Error = SkeletonFileError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        _: &mut LoadContext<'_>,
    ) -> Result<SkeletonTemplate, SkeletonFileError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        load_skeleton(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &[KIND.extension]
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_skeleton::SkeletonError;

    use super::*;

    /// A hip and an arm on it, with a sword in front of the body.
    fn rig() -> SkeletonTemplate {
        let arm = Transform2d {
            translation: Vec2::new(10.0, -0.5),
            rotation: 1.5,
            scale: Vec2::new(1.0, 2.0),
        };
        let id = Uuid::from_u128;
        SkeletonTemplate::builder("rig")
            .with_id(id(1))
            .add_with_id(id(2), "hip", None, Transform2d::IDENTITY)
            .add_with_id(id(3), "arm", Some("hip"), arm)
            .add_slot_with_id(id(4), "body", "hip", LinearRgba::WHITE)
            .add_slot_with_id(id(5), "sword", "arm", LinearRgba::new(2.0, 0.5, 0.0, 0.25))
            .hidden()
            .add_group(BoneGroup::builder("all").with_bone_and_below("hip"))
            .add_group(BoneGroup::builder("upper").with_bone("arm"))
            .build()
            .expect("the rig is valid")
    }

    #[test]
    fn a_saved_skeleton_loads_the_same() {
        let rig = rig();
        let loaded = load_skeleton(&save_skeleton(&rig)).expect("just saved");
        assert_eq!(loaded.id(), rig.id());
        assert_eq!(loaded.name(), rig.name());
        assert_eq!(loaded.bones(), rig.bones());
        assert_eq!(loaded.slots(), rig.slots());
        assert_eq!(loaded.groups(), rig.groups());
        assert_eq!(loaded.inverse_setups(), rig.inverse_setups());
    }

    /// If this fails, files already saved can't be read any more: give [`KIND`] a new version.
    #[test]
    fn version_3_is_these_bytes() {
        let small = SkeletonTemplate::builder("a")
            .with_id(Uuid::from_bytes([1; 16]))
            .add_with_id(
                Uuid::from_bytes([2; 16]),
                "hip",
                None,
                Transform2d::IDENTITY,
            )
            .add_slot_with_id(Uuid::from_bytes([3; 16]), "b", "hip", LinearRgba::WHITE)
            .add_group(BoneGroup::builder("low").with_bone("hip"))
            .build()
            .expect("valid");
        let one = [0, 0, 0x80, 0x3f]; // 1.0
        let expected = [
            &b"T2SK\x03\x00"[..],
            &[1; 16],
            b"\x01a",
            // one bone: no parent, no move, no turn, scale 1
            &[1],
            &[2; 16],
            b"\x03hip\x00",
            &[0; 12],
            &one,
            &one,
            // one slot, white, not hidden
            &[1],
            &[3; 16],
            b"\x01b\x03hip",
            &one,
            &one,
            &one,
            &one,
            &[0],
            // one group, of one bone
            b"\x01\x03low\x01\x03hip",
        ];
        assert_eq!(save_skeleton(&small), expected.concat());
    }

    #[test]
    fn a_file_cut_anywhere_or_with_more_is_refused() {
        let mut bytes = save_skeleton(&rig());
        for end in 0..bytes.len() {
            assert!(load_skeleton(&bytes[..end]).is_err(), "cut at {end}");
        }
        bytes.push(0);
        assert!(matches!(
            load_skeleton(&bytes),
            Err(SkeletonFileError::Damaged)
        ));
    }

    #[test]
    fn a_damaged_byte_never_panics() {
        let bytes = save_skeleton(&rig());
        for index in 0..bytes.len() {
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut damaged = bytes.clone();
                damaged[index] = value;
                // a number or a letter may still be valid; only a panic is wrong
                let _ = load_skeleton(&damaged);
            }
        }
    }

    #[test]
    fn other_files_and_other_versions_are_told_apart() {
        let png = load_skeleton(b"\x89PNG\r\n\x1a\n");
        assert!(matches!(png, Err(SkeletonFileError::WrongKind("t2skel"))));

        let mut newer = save_skeleton(&rig());
        newer[4] = 4;
        let newer = load_skeleton(&newer);
        assert!(matches!(
            newer,
            Err(SkeletonFileError::Version { found: 4, known: 3 })
        ));
    }

    #[test]
    fn a_skeleton_that_can_t_exist_is_refused() {
        let bone = || BoneFile {
            id: [2; 16],
            name: "hip",
            parent: Some("tail"),
            translation: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
        };
        let bytes = KIND.save(&SkeletonFile {
            id: [1; 16],
            name: "rig",
            bones: vec![bone()],
            slots: Vec::new(),
            groups: Vec::new(),
        });
        let expected = SkeletonError::UnknownParent("tail".into());
        match load_skeleton(&bytes) {
            Err(SkeletonFileError::Skeleton(error)) => assert_eq!(error, expected),
            other => panic!("{other:?}"),
        }
    }
}
