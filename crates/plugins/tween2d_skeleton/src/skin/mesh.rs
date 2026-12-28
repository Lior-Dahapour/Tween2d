//! [`DrawableMesh`]: a textured mesh whose vertices follow the bones.

use bevy_math::Vec2;
use bevy_reflect::Reflect;
use thiserror::Error;

use crate::BoneId;

/// The most bones that pull one vertex.
pub const BONES_PER_VERTEX: usize = 4;

/// How far a vertex's weights may sum from 1: files round each to about 5 decimals.
const WEIGHT_SUM_TOLERANCE: f32 = 1e-4;

/// One vertex of a [`DrawableMesh`].
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
pub struct MeshVertex {
    /// Where it is in the skeleton's setup pose, relative to the skeleton, not to a bone.
    pub position: Vec2,
    /// Where it is in the image: (0, 0) is the top left, (1, 1) the bottom right.
    pub uv: Vec2,
    /// The bones that pull it; places left over repeat any bone, with weight 0.
    pub bones: [BoneId; BONES_PER_VERTEX],
    /// How much each of `bones` pulls it; they sum to 1.
    pub weights: [f32; BONES_PER_VERTEX],
}

/// A textured mesh whose vertices follow the bones.
#[derive(Debug, Clone, Default, PartialEq, Reflect)]
pub struct DrawableMesh {
    /// Its vertices.
    pub vertices: Vec<MeshVertex>,
    /// Its triangles, as indices into `vertices`; later ones draw over earlier ones.
    pub triangles: Vec<[u16; 3]>,
}

/// What is wrong with a [`DrawableMesh`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MeshError {
    /// It has no triangles.
    #[error("it has no triangles")]
    NoTriangles,
    /// A triangle uses a vertex the mesh doesn't have.
    #[error("triangle {triangle} uses a vertex the mesh doesn't have")]
    MissingVertex {
        /// The triangle's index.
        triangle: usize,
    },
    /// A vertex follows a bone the skeleton doesn't have.
    #[error("vertex {vertex} follows a bone the skeleton doesn't have")]
    MissingBone {
        /// The vertex's index.
        vertex: usize,
    },
    /// A vertex's weights are negative or don't sum to 1.
    #[error("the weights of vertex {vertex} are negative or don't sum to 1")]
    BadWeights {
        /// The vertex's index.
        vertex: usize,
    },
    /// A vertex's position or uv is infinite or not a number.
    #[error("the position or uv of vertex {vertex} is not finite")]
    NotFinite {
        /// The vertex's index.
        vertex: usize,
    },
}

impl DrawableMesh {
    /// Checks it can be drawn on a skeleton of `bone_count` bones.
    pub(super) fn check(&self, bone_count: usize) -> Result<(), MeshError> {
        if self.triangles.is_empty() {
            return Err(MeshError::NoTriangles);
        }
        for (vertex, data) in self.vertices.iter().enumerate() {
            if !data.position.is_finite() || !data.uv.is_finite() {
                return Err(MeshError::NotFinite { vertex });
            }
            if data.bones.iter().any(|bone| bone.index() >= bone_count) {
                return Err(MeshError::MissingBone { vertex });
            }
            let sum: f32 = data.weights.iter().sum();
            // written so a NaN weight is refused too
            let positive = data.weights.iter().all(|&weight| weight >= 0.0);
            if !positive || (sum - 1.0).abs() > WEIGHT_SUM_TOLERANCE {
                return Err(MeshError::BadWeights { vertex });
            }
        }
        let missing = |corners: &[u16; 3]| {
            corners
                .iter()
                .any(|&v| usize::from(v) >= self.vertices.len())
        };
        match self.triangles.iter().position(missing) {
            Some(triangle) => Err(MeshError::MissingVertex { triangle }),
            None => Ok(()),
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// A triangle on a two-bone skeleton, its last vertex between both bones.
    fn triangle() -> DrawableMesh {
        let vertex = |x, y, weights| MeshVertex {
            position: Vec2::new(x, y),
            uv: Vec2::new(x, y),
            bones: [0, 1, 0, 0].map(BoneId::new),
            weights,
        };
        DrawableMesh {
            vertices: vec![
                vertex(0.0, 0.0, [1.0, 0.0, 0.0, 0.0]),
                vertex(1.0, 0.0, [0.0, 1.0, 0.0, 0.0]),
                vertex(0.0, 1.0, [0.3, 0.7, 0.0, 0.0]),
            ],
            triangles: vec![[0, 1, 2]],
        }
    }

    /// The error of `triangle` after `edit`.
    fn error(edit: impl FnOnce(&mut DrawableMesh)) -> MeshError {
        let mut mesh = triangle();
        edit(&mut mesh);
        mesh.check(2).unwrap_err()
    }

    #[test]
    fn a_mesh_on_the_skeleton_s_bones_passes() {
        assert_eq!(triangle().check(2), Ok(()));
    }

    #[test]
    fn weights_rounded_in_a_file_pass() {
        let mut mesh = triangle();
        mesh.vertices[2].weights = [0.33333, 0.33333, 0.33333, 0.0];
        assert_eq!(mesh.check(2), Ok(()));
    }

    #[test]
    fn a_mesh_that_draws_nothing_is_refused() {
        assert_eq!(
            DrawableMesh::default().check(2),
            Err(MeshError::NoTriangles)
        );
    }

    #[test]
    fn a_triangle_on_a_missing_vertex_is_refused() {
        let error = error(|mesh| mesh.triangles.push([0, 1, 3]));
        assert_eq!(error, MeshError::MissingVertex { triangle: 1 });
    }

    #[test]
    fn a_bone_past_the_skeleton_is_refused_even_with_no_weight() {
        let error = error(|mesh| mesh.vertices[1].bones[3] = BoneId::new(2));
        assert_eq!(error, MeshError::MissingBone { vertex: 1 });
    }

    #[test]
    fn weights_that_would_pull_a_vertex_away_are_refused() {
        for weights in [
            [0.5, 0.4, 0.0, 0.0],
            [1.5, -0.5, 0.0, 0.0],
            [f32::NAN, 1.0, 0.0, 0.0],
        ] {
            let error = error(|mesh| mesh.vertices[2].weights = weights);
            assert_eq!(error, MeshError::BadWeights { vertex: 2 });
        }
    }

    #[test]
    fn a_vertex_nowhere_is_refused() {
        let nowhere = error(|mesh| mesh.vertices[0].position.x = f32::INFINITY);
        assert_eq!(nowhere, MeshError::NotFinite { vertex: 0 });
        let no_uv = error(|mesh| mesh.vertices[2].uv.y = f32::NAN);
        assert_eq!(no_uv, MeshError::NotFinite { vertex: 2 });
    }
}
