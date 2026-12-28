//! [`SkeletonVertex`]: the one vertex format, for images and meshes alike.

use bevy_math::Vec2;
use bytemuck::{Pod, Zeroable};
use tween2d_skeleton::{BONES_PER_VERTEX, BoneId, MeshVertex};

/// Weight 1 as the GPU reads it: `Unorm16` maps 65535 to 1.
const FULL_WEIGHT: u16 = u16::MAX;

/// One vertex as the GPU reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SkeletonVertex {
    /// Where it is in the skeleton's setup pose.
    pub position: [f32; 2],
    /// Where it is in its image: (0, 0) is the top left, (1, 1) the bottom right.
    pub uv: [f32; 2],
    /// The bones that pull it, by index in its skeleton.
    pub bones: [u16; BONES_PER_VERTEX],
    /// How much each of `bones` pulls it; they sum to 65535, which means 1.
    pub weights: [u16; BONES_PER_VERTEX],
    /// Its slot's row: which skeleton, image and tint.
    pub row: u32,
}

impl SkeletonVertex {
    /// A vertex that follows only `bone`.
    pub(crate) fn on_bone(position: Vec2, uv: Vec2, bone: BoneId, row: u32) -> Self {
        Self {
            position: position.to_array(),
            uv: uv.to_array(),
            bones: [bone_index(bone); BONES_PER_VERTEX],
            weights: [FULL_WEIGHT, 0, 0, 0],
            row,
        }
    }

    /// A mesh's vertex.
    pub(crate) fn from_mesh(vertex: &MeshVertex, row: u32) -> Self {
        Self {
            position: vertex.position.to_array(),
            uv: vertex.uv.to_array(),
            bones: vertex.bones.map(bone_index),
            weights: pack_weights(vertex.weights),
            row,
        }
    }
}

fn bone_index(bone: BoneId) -> u16 {
    u16::try_from(bone.index()).expect("a BoneId is made from a u16")
}

/// Rounds the weights so they still sum to exactly [`FULL_WEIGHT`], else the vertex drifts.
fn pack_weights(weights: [f32; BONES_PER_VERTEX]) -> [u16; BONES_PER_VERTEX] {
    let full = i32::from(FULL_WEIGHT);
    let mut packed = weights.map(|weight| (weight * f32::from(FULL_WEIGHT)).round() as i32);
    let left_over = full - packed.iter().sum::<i32>();
    // the biggest hides it best
    let biggest = packed
        .iter_mut()
        .max()
        .expect("a vertex has room for four weights");
    *biggest += left_over;
    packed.map(|weight| u16::try_from(weight).expect("a skin's weights are positive and sum to 1"))
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vertex_is_36_bytes() {
        assert_eq!(size_of::<SkeletonVertex>(), 36);
    }

    #[test]
    fn packed_weights_sum_to_one() {
        let third = 1.0 / 3.0;
        for weights in [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 0.5, 0.0, 0.0],
            [third, third, third, 0.0],
            [0.25, 0.25, 0.25, 0.25],
            [0.7, 0.1, 0.1, 0.1],
            // as rounded in a file: a little under and over 1
            [0.33333, 0.33333, 0.33333, 0.0],
            [1.00005, 0.0, 0.0, 0.0],
        ] {
            let packed = pack_weights(weights);
            let sum: u32 = packed.iter().copied().map(u32::from).sum();
            assert_eq!(sum, 65535, "{weights:?}");
            for (packed, weight) in packed.into_iter().zip(weights) {
                let back = f32::from(packed) / 65535.0;
                assert!((back - weight).abs() < 1e-4, "{weight} became {back}");
            }
        }
    }
}
