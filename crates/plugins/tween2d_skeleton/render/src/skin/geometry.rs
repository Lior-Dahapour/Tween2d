//! [`SkeletonGeometry`]: skeletons' drawables as vertices and triangles.

use core::ops::Range;

use bevy_math::Vec2;
use thiserror::Error;
use tween2d_skeleton::{Drawable, SkeletonTemplate, SlotId};

use super::SkeletonVertex;

/// The most vertices of one skeleton: its triangles count them in 2 bytes.
const MAX_VERTICES: usize = 1 << 16;

/// An image's corners from its center, in image sizes, each with its uv: y points up in the
/// skeleton and down in the image.
const CORNERS: [(Vec2, Vec2); 4] = [
    (Vec2::new(-0.5, 0.5), Vec2::new(0.0, 0.0)),
    (Vec2::new(0.5, 0.5), Vec2::new(1.0, 0.0)),
    (Vec2::new(0.5, -0.5), Vec2::new(1.0, 1.0)),
    (Vec2::new(-0.5, -0.5), Vec2::new(0.0, 1.0)),
];

/// The two triangles over [`CORNERS`].
const CORNER_TRIANGLES: [[u16; 3]; 2] = [[0, 3, 2], [0, 2, 1]];

/// Two triangles: the GPU copies whole 4-byte words, and one triangle is 6 bytes.
pub(crate) type TrianglePair = [[u16; 3]; 2];

/// Fills a gap; it has no area, so it draws nothing.
const NO_TRIANGLE: [u16; 3] = [0; 3];

/// Why a drawable was refused by [`SkeletonGeometry::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GeometryError {
    /// The skeleton would have more than 65,536 vertices.
    #[error("a skeleton draws at most 65,536 vertices")]
    TooManyVertices,
    /// A mesh follows a bone the skeleton doesn't have: its skin was made for an older version.
    #[error("its mesh follows a bone the skeleton doesn't have")]
    MissingBone,
}

/// Skeletons' drawables, one skeleton after another, ready for the GPU; reused, so it stops
/// allocating once grown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkeletonGeometry {
    vertices: Vec<SkeletonVertex>,
    triangles: Vec<[u16; 3]>,
    /// Where the vertices of the skeleton being added start.
    first_vertex: usize,
}

impl SkeletonGeometry {
    /// The vertices, in the setup pose.
    pub fn vertices(&self) -> &[SkeletonVertex] {
        &self.vertices
    }

    /// The triangles, counting vertices from their skeleton's first one, in the order they were
    /// pushed: later ones draw over earlier ones.
    pub fn triangles(&self) -> &[[u16; 3]] {
        &self.triangles
    }

    /// Some of the vertices, to change them.
    pub(crate) fn vertices_mut(&mut self, part: Range<usize>) -> &mut [SkeletonVertex] {
        &mut self.vertices[part]
    }

    /// One skeleton's triangles in pairs, an odd last one with [`NO_TRIANGLE`].
    pub(crate) fn pairs(&self, triangles: Range<usize>) -> &[TrianglePair] {
        let end = triangles.start + triangles.len().next_multiple_of(2);
        bytemuck::cast_slice(&self.triangles[triangles.start..end])
    }

    /// Empties it and keeps its memory.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.triangles.clear();
        self.first_vertex = 0;
    }

    /// Starts another skeleton: what is pushed from here on is its own.
    pub fn start_skeleton(&mut self) {
        self.first_vertex = self.vertices.len();
    }

    /// Ends a skeleton: fills up its last pair of triangles.
    pub(crate) fn end_skeleton(&mut self) {
        if !self.triangles.len().is_multiple_of(2) {
            self.triangles.push(NO_TRIANGLE);
        }
    }

    /// Adds `drawable` on `slot`, over what is already there; `row` is the slot's row.
    ///
    /// `image_size` is the size of its image, in skeleton units; a mesh doesn't use it.
    ///
    /// # Errors
    ///
    /// Any [`GeometryError`], and nothing is added.
    ///
    /// # Panics
    ///
    /// If `slot` is not in `template`, or a mesh didn't come from a built skin.
    pub fn push(
        &mut self,
        drawable: &Drawable,
        image_size: Vec2,
        slot: SlotId,
        template: &SkeletonTemplate,
        row: u32,
    ) -> Result<(), GeometryError> {
        match drawable {
            Drawable::Image { placement, .. } => {
                let bone = template.slot(slot).bone;
                let to_skeleton = template.setup_worlds()[bone.index()] * placement.to_affine();
                let vertices = CORNERS.iter().map(|&(corner, uv)| {
                    let position = to_skeleton.transform_point2(corner * image_size);
                    SkeletonVertex::on_bone(position, uv, bone, row)
                });
                self.extend(vertices, &CORNER_TRIANGLES)
            }
            Drawable::Mesh { mesh, .. } => {
                let mut bones = mesh.vertices.iter().flat_map(|vertex| vertex.bones);
                if bones.any(|bone| bone.index() >= template.len()) {
                    return Err(GeometryError::MissingBone);
                }
                let vertices = mesh
                    .vertices
                    .iter()
                    .map(|vertex| SkeletonVertex::from_mesh(vertex, row));
                self.extend(vertices, &mesh.triangles)
            }
        }
    }

    /// Adds a drawable's vertices, and its triangles moved to point at them.
    fn extend(
        &mut self,
        vertices: impl ExactSizeIterator<Item = SkeletonVertex>,
        triangles: &[[u16; 3]],
    ) -> Result<(), GeometryError> {
        let first = self.vertices.len() - self.first_vertex;
        if first + vertices.len() > MAX_VERTICES {
            return Err(GeometryError::TooManyVertices);
        }
        let first = u16::try_from(first).map_err(|_| GeometryError::TooManyVertices)?;
        self.vertices.extend(vertices);
        let moved = triangles.iter().map(|corners| corners.map(|v| first + v));
        self.triangles.extend(moved);
        Ok(())
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::f32::consts::FRAC_PI_2;

    use bevy_asset::Handle;
    use bevy_color::LinearRgba;
    use bevy_math::Affine2;
    use tween2d_core::Transform2d;
    use tween2d_skeleton::{DrawableMesh, MeshVertex};

    use super::*;

    /// A hip at (10, 0) turned a quarter left, an arm 5 along it, and a slot on each.
    fn rig() -> SkeletonTemplate {
        let hip = Transform2d::from_translation(Vec2::new(10.0, 0.0)).with_rotation(FRAC_PI_2);
        SkeletonTemplate::builder("rig")
            .add("hip", None, hip)
            .add(
                "arm",
                Some("hip"),
                Transform2d::from_translation(Vec2::new(5.0, 0.0)),
            )
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("hand", "arm", LinearRgba::WHITE)
            .build()
            .expect("valid")
    }

    fn image(placement: Transform2d) -> Drawable {
        Drawable::Image {
            image: Handle::default(),
            placement,
        }
    }

    /// A mesh of `count` vertices between both bones, with one triangle on its last three.
    fn mesh(rig: &SkeletonTemplate, count: u16) -> Drawable {
        let [hip, arm] = ["hip", "arm"].map(|name| rig.find_bone(name).expect("in the rig"));
        let vertex = |index| MeshVertex {
            position: Vec2::new(f32::from(index), 1.0),
            uv: Vec2::new(0.25, 0.75),
            bones: [arm, hip, hip, hip],
            weights: [0.75, 0.25, 0.0, 0.0],
        };
        Drawable::Mesh {
            image: Handle::default(),
            mesh: DrawableMesh {
                vertices: (0..count).map(vertex).collect(),
                triangles: vec![[count - 3, count - 2, count - 1]],
            },
        }
    }

    fn slot(rig: &SkeletonTemplate, name: &str) -> SlotId {
        rig.find_slot(name).expect("in the rig")
    }

    /// The position of the vertex at `uv`.
    fn at_uv(geometry: &SkeletonGeometry, uv: [f32; 2]) -> Vec2 {
        let vertex = geometry.vertices().iter().find(|vertex| vertex.uv == uv);
        Vec2::from_array(vertex.expect("a corner").position)
    }

    #[test]
    fn an_image_sits_centered_on_its_placement_the_right_way_up() {
        let rig = rig();
        let mut geometry = SkeletonGeometry::default();
        // turned back a quarter, so it stands upright again
        let upright = Transform2d::IDENTITY.with_rotation(-FRAC_PI_2);
        geometry
            .push(
                &image(upright),
                Vec2::new(4.0, 2.0),
                slot(&rig, "hand"),
                &rig,
                7,
            )
            .expect("fits");

        // the arm is 5 along a hip that points up: its center is (10, 5)
        let corners = [
            ([0.0, 0.0], Vec2::new(8.0, 6.0)),
            ([1.0, 0.0], Vec2::new(12.0, 6.0)),
            ([1.0, 1.0], Vec2::new(12.0, 4.0)),
            ([0.0, 1.0], Vec2::new(8.0, 4.0)),
        ];
        for (uv, expected) in corners {
            let position = at_uv(&geometry, uv);
            assert!(position.abs_diff_eq(expected, 1e-5), "{uv:?}: {position}");
        }
        let arm = rig.find_bone("arm").expect("in the rig").index();
        for vertex in geometry.vertices() {
            assert_eq!(usize::from(vertex.bones[0]), arm);
            assert_eq!(vertex.weights, [65535, 0, 0, 0]);
            assert_eq!(vertex.row, 7);
        }
    }

    #[test]
    fn an_image_s_triangles_cover_it_once() {
        let rig = rig();
        let mut geometry = SkeletonGeometry::default();
        geometry
            .push(
                &image(Transform2d::IDENTITY),
                Vec2::new(4.0, 2.0),
                slot(&rig, "body"),
                &rig,
                0,
            )
            .expect("fits");
        // signed areas: overlap or opposite windings would not add up to 4 * 2
        let area: f32 = geometry
            .triangles()
            .iter()
            .map(|corners| {
                let [a, b, c] =
                    corners.map(|v| Vec2::from_array(geometry.vertices()[usize::from(v)].position));
                (b - a).perp_dot(c - a) / 2.0
            })
            .sum();
        assert!((area - 8.0).abs() < 1e-4, "{area}");
    }

    #[test]
    fn an_image_follows_its_bone_when_it_moves() {
        let rig = rig();
        let placement = Transform2d::from_translation(Vec2::new(1.0, 2.0)).with_rotation(0.3);
        let size = Vec2::new(4.0, 2.0);
        let mut geometry = SkeletonGeometry::default();
        geometry
            .push(&image(placement), size, slot(&rig, "hand"), &rig, 0)
            .expect("fits");

        let now =
            Affine2::from_scale_angle_translation(Vec2::new(2.0, 0.5), -1.2, Vec2::new(-7.0, 3.0));
        let arm = rig.find_bone("arm").expect("in the rig").index();
        let moved = now * rig.inverse_setups()[arm];
        // straight from the bone, without the setup pose
        let top_left = Vec2::new(-size.x, size.y) / 2.0;
        let expected = (now * placement.to_affine()).transform_point2(top_left);
        let position = moved.transform_point2(at_uv(&geometry, [0.0, 0.0]));
        assert!(
            position.abs_diff_eq(expected, 1e-4),
            "{position} {expected}"
        );
    }

    #[test]
    fn a_mesh_keeps_its_vertices_and_their_bones() {
        let rig = rig();
        let mut geometry = SkeletonGeometry::default();
        geometry
            .push(&mesh(&rig, 3), Vec2::ZERO, slot(&rig, "body"), &rig, 4)
            .expect("fits");
        assert_eq!(geometry.triangles(), &[[0, 1, 2]]);
        let last = geometry.vertices()[2];
        assert_eq!((last.position, last.uv), ([2.0, 1.0], [0.25, 0.75]));
        assert_eq!(last.bones, [1, 0, 0, 0]);
        assert_eq!(last.row, 4);
    }

    #[test]
    fn each_drawable_s_triangles_use_its_own_vertices() {
        let rig = rig();
        let mut geometry = SkeletonGeometry::default();
        let (body, hand) = (slot(&rig, "body"), slot(&rig, "hand"));
        geometry
            .push(&mesh(&rig, 5), Vec2::ZERO, body, &rig, 1)
            .expect("fits");
        geometry
            .push(&image(Transform2d::IDENTITY), Vec2::ONE, hand, &rig, 2)
            .expect("fits");
        geometry
            .push(&mesh(&rig, 3), Vec2::ZERO, body, &rig, 3)
            .expect("fits");

        let rows: Vec<[u32; 3]> = geometry
            .triangles()
            .iter()
            .map(|corners| corners.map(|v| geometry.vertices()[usize::from(v)].row))
            .collect();
        assert_eq!(rows, [[1; 3], [2; 3], [2; 3], [3; 3]]);
    }

    #[test]
    fn a_vertex_too_many_is_refused_and_adds_nothing() {
        let rig = rig();
        let body = slot(&rig, "body");
        let quad = image(Transform2d::IDENTITY);
        let mut geometry = SkeletonGeometry::default();
        geometry
            .push(&mesh(&rig, 65_533), Vec2::ZERO, body, &rig, 0)
            .expect("fits");
        let before = geometry.clone();
        let error = geometry.push(&quad, Vec2::ONE, body, &rig, 0);
        assert_eq!(error, Err(GeometryError::TooManyVertices));
        assert!(geometry == before);

        // exactly full: the last vertex is 65535
        geometry
            .push(&mesh(&rig, 3), Vec2::ZERO, body, &rig, 0)
            .expect("fits");
        assert_eq!(geometry.triangles().last(), Some(&[65_533, 65_534, 65_535]));
        let error = geometry.push(&quad, Vec2::ONE, body, &rig, 0);
        assert_eq!(error, Err(GeometryError::TooManyVertices));
    }
}
