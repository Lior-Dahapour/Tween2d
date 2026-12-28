//! [`SkeletonPoses`]: where the bones of every skeleton on screen are and which of its slots are
//! visible, sent to the GPU each frame.

use core::fmt;

use bevy_asset::Assets;
use bevy_camera::visibility::ViewVisibility;
use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use bevy_math::{Affine2, Affine3A, Mat2, Vec3Swizzles};
use bevy_render::{
    MainWorld,
    render_resource::{BufferUsages, DrawIndexedIndirectArgs, RawBufferVec},
    renderer::{RenderDevice, RenderQueue},
};
use bevy_transform::components::GlobalTransform;
use bytemuck::{Pod, Zeroable};
use tween2d_skeleton::{BonePose, Skeleton, SkeletonBones, SkeletonTemplate};

use crate::SkeletonAllocator;

/// Moves a vertex from the setup pose to where its bone puts it in the world; a `mat3x2f` in WGSL.
///
/// Not an `Affine2`, which is 32 bytes on some machines.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BoneMatrix(pub [[f32; 2]; 3]);

/// One skeleton as the GPU reads it, by ticket.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SkeletonRow {
    /// The matrix of its first bone.
    pub first_bone: u32,
    /// The visible bits of its first slots.
    pub first_visible: u32,
    /// Its z in the world: Bevy's opaque meshes hide what is behind them.
    pub z: f32,
}

/// A skeleton on screen, and its part of the matrices and the visible bits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkeletonPose {
    /// The skeleton.
    pub entity: Entity,
    /// The matrix of its first bone; its others follow, by bone index.
    pub first_bone: u32,
    /// The visible bits of its first 32 slots; its others follow, by slot index.
    pub first_visible: u32,
    /// Its z in the world: higher is in front.
    pub z: f32,
}

/// The skeletons any camera sees this frame, and their bones' matrices and visible bits, one
/// skeleton after another.
///
/// Both worlds have one and trade them each frame: the main world fills it, the render world sends
/// it to the GPU.
#[derive(Resource)]
pub struct SkeletonPoses {
    /// Who is on screen, each once.
    pub skeletons: Vec<SkeletonPose>,
    /// Their bones' matrices, and the GPU buffer they are sent to.
    pub matrices: RawBufferVec<BoneMatrix>,
    /// Which of their slots are visible, a bit each, and the GPU buffer they are sent to.
    pub visible: RawBufferVec<u32>,
    /// By ticket, each skeleton's row, and the GPU buffer they are sent to; filled in the render
    /// world, where the tickets are.
    pub rows: RawBufferVec<SkeletonRow>,
    /// One command per skeleton and camera that sees it, in drawing order, and the GPU buffer they
    /// are sent to; filled in the render world, once Bevy has sorted.
    pub commands: RawBufferVec<DrawIndexedIndirectArgs>,
}

impl Default for SkeletonPoses {
    fn default() -> Self {
        let mut matrices = RawBufferVec::new(BufferUsages::STORAGE);
        matrices.set_label(Some("tween2d_bone_matrices"));
        let mut visible = RawBufferVec::new(BufferUsages::STORAGE);
        visible.set_label(Some("tween2d_visible_slots"));
        let mut rows = RawBufferVec::new(BufferUsages::STORAGE);
        rows.set_label(Some("tween2d_skeleton_rows"));
        let mut commands = RawBufferVec::new(BufferUsages::INDIRECT);
        commands.set_label(Some("tween2d_skeleton_commands"));
        Self {
            skeletons: Vec::new(),
            matrices,
            visible,
            rows,
            commands,
        }
    }
}

impl fmt::Debug for SkeletonPoses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SkeletonPoses")
            .field("skeletons", &self.skeletons)
            .field("matrices", self.matrices.values())
            .field("visible", self.visible.values())
            .field("rows", self.rows.values())
            .field("commands", self.commands.values())
            .finish()
    }
}

/// Works out the matrices of every skeleton a camera sees, and copies its visible bits.
pub fn build_skeleton_poses(
    skeletons: Query<(
        Entity,
        &Skeleton,
        &SkeletonBones,
        &GlobalTransform,
        &ViewVisibility,
    )>,
    templates: Res<Assets<SkeletonTemplate>>,
    mut poses: ResMut<SkeletonPoses>,
) {
    let SkeletonPoses {
        skeletons: seen,
        matrices,
        visible,
        ..
    } = &mut *poses;
    seen.clear();
    matrices.clear();
    visible.clear();
    for (entity, skeleton, bones, transform, visibility) in &skeletons {
        if !visibility.get() {
            continue;
        }
        let Some(template) = templates.get(skeleton.template()) else {
            continue;
        };
        seen.push(SkeletonPose {
            entity,
            first_bone: matrices.len() as u32,
            first_visible: visible.len() as u32,
            z: transform.translation().z,
        });
        let worlds = bones.bones().iter().map(BonePose::world);
        let place = flat(transform.affine());
        matrices
            .values_mut()
            .extend(bone_matrices(place, worlds, template.inverse_setups()));
        // in 32-bit halves, the low one first on every machine Bevy runs on
        let halves: &[u32] = bytemuck::cast_slice(bones.visible_blocks());
        visible.values_mut().extend_from_slice(halves);
    }
}

/// Each bone's matrix, for a skeleton at `place` in the world.
fn bone_matrices(
    place: Affine2,
    worlds: impl Iterator<Item = Affine2>,
    inverse_setups: &[Affine2],
) -> impl Iterator<Item = BoneMatrix> {
    worlds
        .zip(inverse_setups)
        .map(move |(world, inverse_setup)| {
            BoneMatrix((place * world * *inverse_setup).to_cols_array_2d())
        })
}

/// `transform` as seen in 2D; its z is sent on its own.
fn flat(transform: Affine3A) -> Affine2 {
    let (x_axis, y_axis) = (transform.matrix3.x_axis.xy(), transform.matrix3.y_axis.xy());
    Affine2::from_mat2_translation(Mat2::from_cols(x_axis, y_axis), transform.translation.xy())
}

/// Trades last frame's poses for the main world's new ones.
pub fn extract_skeleton_poses(mut main: ResMut<MainWorld>, mut poses: ResMut<SkeletonPoses>) {
    core::mem::swap(&mut *poses, &mut *main.resource_mut::<SkeletonPoses>());
}

/// Fills in each skeleton's row, and sends the rows, the matrices and the visible bits to the GPU.
pub fn write_skeleton_poses(
    mut poses: ResMut<SkeletonPoses>,
    allocator: Res<SkeletonAllocator>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let SkeletonPoses {
        skeletons,
        matrices,
        visible,
        rows,
        ..
    } = &mut *poses;
    let table = rows.values_mut();
    // old rows can stay: nothing reads the row of one that is off screen
    table.resize(allocator.ticket_count(), SkeletonRow::zeroed());
    for pose in skeletons.iter() {
        // none if it draws nothing
        if let Some(ranges) = allocator.ranges(pose.entity) {
            table[ranges.ticket.index()] = SkeletonRow {
                first_bone: pose.first_bone,
                first_visible: pose.first_visible,
                z: pose.z,
            };
        }
    }
    send(rows, &device, &queue);
    send(matrices, &device, &queue);
    send(visible, &device, &queue);
}

/// Sends `list` to its buffer, with room for as many as the list has, so one more skeleton rarely
/// means a new buffer.
pub(crate) fn send<T: Pod>(list: &mut RawBufferVec<T>, device: &RenderDevice, queue: &RenderQueue) {
    if list.is_empty() {
        return;
    }
    list.reserve(list.values().capacity(), device);
    list.write_buffer(device, queue);
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::f32::consts::FRAC_PI_2;

    use bevy_math::Vec2;

    use super::*;

    fn moved(matrix: BoneMatrix, point: Vec2) -> Vec2 {
        Affine2::from_cols_array_2d(&matrix.0).transform_point2(point)
    }

    #[test]
    fn a_matrix_moves_a_setup_vertex_to_where_its_bone_is() {
        // the setup hand: at (50, 80), turned to the left, so its sword's tip is at (-10, 80)
        let setup = Affine2::from_angle_translation(FRAC_PI_2, Vec2::new(50.0, 80.0));
        let tip = Vec2::new(-10.0, 80.0);
        // now the hand is at the hip and points up: the tip is 60 above it
        let now = [Affine2::IDENTITY].into_iter();
        // twice as big, 100 to the right
        let place =
            Affine2::from_scale_angle_translation(Vec2::splat(2.0), 0.0, Vec2::new(100.0, 0.0));
        let matrices: Vec<_> = bone_matrices(place, now, &[setup.inverse()]).collect();
        let tip = moved(matrices[0], tip);
        assert!(tip.abs_diff_eq(Vec2::new(100.0, 120.0), 1e-3), "{tip}");
    }

    #[test]
    fn a_matrix_is_three_pairs_as_the_shader_reads_it() {
        assert_eq!(size_of::<BoneMatrix>(), 24);
    }

    #[test]
    fn a_skeleton_row_is_12_bytes_in_the_order_the_shader_reads() {
        let row = SkeletonRow {
            first_bone: 29,
            first_visible: 2,
            z: -2.5,
        };
        let words: [u32; 3] = bytemuck::cast(row);
        assert_eq!(words, [29, 2, (-2.5_f32).to_bits()]);
    }

    #[test]
    fn a_flat_transform_keeps_turn_scale_and_place() {
        let place = GlobalTransform::from(
            bevy_transform::components::Transform::from_xyz(10.0, 20.0, 5.0)
                .with_rotation(bevy_math::Quat::from_rotation_z(FRAC_PI_2))
                .with_scale(bevy_math::Vec3::new(2.0, 3.0, 7.0)),
        );
        let right = flat(place.affine()).transform_point2(Vec2::X);
        let up = flat(place.affine()).transform_point2(Vec2::Y);
        assert!(right.abs_diff_eq(Vec2::new(10.0, 22.0), 1e-4), "{right}");
        assert!(up.abs_diff_eq(Vec2::new(7.0, 20.0), 1e-4), "{up}");
    }
}
