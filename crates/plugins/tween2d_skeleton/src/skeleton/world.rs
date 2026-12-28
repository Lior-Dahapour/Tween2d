//! [`update_world_transforms`]: the world pass.

use bevy_ecs::{change_detection::DetectChangesMut, query::Changed, system::Query};

use super::SkeletonBones;

/// Recomputes world transforms of skeletons whose bones changed, without marking them changed.
pub fn update_world_transforms(mut skeletons: Query<&mut SkeletonBones, Changed<SkeletonBones>>) {
    skeletons.par_iter_mut().for_each(|mut bones| {
        let bones = &mut bones.bypass_change_detection().bones;
        for index in 0..bones.len() {
            let local = bones[index].local.to_affine();
            bones[index].world = match bones[index].parent {
                Some(parent) => {
                    assert!(parent.index() < index, "a parent comes before its child");
                    bones[parent.index()].world * local
                }
                None => local,
            };
        }
    });
}
