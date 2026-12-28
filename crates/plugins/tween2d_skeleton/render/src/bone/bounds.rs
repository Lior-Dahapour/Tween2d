//! [`BoneBounds`]: what each bone of a skeleton moves, for knowing whether it is on screen.

use bevy_camera::primitives::Aabb;
use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    query::{Changed, Or},
    system::Query,
};
use bevy_math::{Affine2, Rect, Vec2};
use tween2d_skeleton::{BonePose, SkeletonBones, SkeletonTemplate};

use crate::SkeletonVertex;

/// For each bone of a skeleton, a box around every vertex it pulls, as seen from the bone.
///
/// The boxes stay the same while it moves; they are made again when it shows something new.
#[derive(Component, Debug, Clone, Default)]
pub struct BoneBounds {
    bounds: Vec<Option<Rect>>,
}

impl BoneBounds {
    /// Each bone's box, by bone index; `None` if it pulls no vertex.
    pub fn bounds(&self) -> &[Option<Rect>] {
        &self.bounds
    }

    /// A box around all that the bones move, in the skeleton's space; `None` if they move nothing.
    /// `worlds` is where each bone is now, by bone index.
    ///
    /// Never too small: a vertex is always between where each of its bones alone would put it.
    pub fn enclose(&self, worlds: impl Iterator<Item = Affine2>) -> Option<Rect> {
        let boxes = worlds.zip(&self.bounds);
        boxes
            .filter_map(|(world, bounds)| {
                let bounds = (*bounds)?;
                let (right, up) = (world.matrix2.x_axis, world.matrix2.y_axis);
                let center = world.transform_point2(bounds.center());
                let half = bounds.half_size();
                // how far the turned box reaches to each side
                let half = right.abs() * half.x + up.abs() * half.y;
                Some(Rect {
                    min: center - half,
                    max: center + half,
                })
            })
            .reduce(|a, b| a.union(b))
    }

    /// Makes the boxes of a skeleton of `template` that draws `vertices`.
    pub(crate) fn set(&mut self, vertices: &[SkeletonVertex], template: &SkeletonTemplate) {
        self.bounds.clear();
        self.bounds.resize(template.len(), None);
        for vertex in vertices {
            for (bone, weight) in vertex.bones.into_iter().zip(vertex.weights) {
                if weight == 0 {
                    continue;
                }
                let bone = usize::from(bone);
                let to_bone = template.inverse_setups()[bone];
                let point = to_bone.transform_point2(Vec2::from(vertex.position));
                let bounds = self.bounds[bone].get_or_insert(Rect {
                    min: point,
                    max: point,
                });
                bounds.min = bounds.min.min(point);
                bounds.max = bounds.max.max(point);
            }
        }
    }
}

/// Fits each skeleton's [`Aabb`] around it if its bones moved or it shows something new; Bevy then
/// finds out which cameras see it.
pub fn update_skeleton_aabbs(
    mut skeletons: Query<
        (&SkeletonBones, &BoneBounds, &mut Aabb),
        Or<(Changed<SkeletonBones>, Changed<BoneBounds>)>,
    >,
) {
    skeletons
        .par_iter_mut()
        .for_each(|(bones, bounds, mut aabb)| {
            // one that shows nothing keeps an empty box
            let new = bounds
                .enclose(bones.bones().iter().map(BonePose::world))
                .map_or_else(Aabb::default, |all| {
                    Aabb::from_min_max(all.min.extend(0.0), all.max.extend(0.0))
                });
            aabb.set_if_neq(new);
        });
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::f32::consts::FRAC_PI_2;

    use bevy_color::LinearRgba;
    use tween2d_core::Transform2d;

    use super::*;

    /// A hip at the origin, and a hand 50 right and 80 up from it, turned a quarter to the left.
    fn rig() -> SkeletonTemplate {
        let hand = Transform2d::from_translation(Vec2::new(50.0, 80.0)).with_rotation(FRAC_PI_2);
        SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add("hand", Some("hip"), hand)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid")
    }

    /// A vertex pulled by the hip and the hand, by these weights.
    fn vertex(x: f32, y: f32, weights: [u16; 2]) -> SkeletonVertex {
        SkeletonVertex {
            position: [x, y],
            uv: [0.0; 2],
            bones: [0, 1, 0, 0],
            weights: [weights[0], weights[1], 0, 0],
            row: 0,
        }
    }

    #[track_caller]
    fn assert_box(bounds: Option<Rect>, min: Vec2, max: Vec2) {
        let bounds = bounds.expect("the bone pulls a vertex");
        assert!(bounds.min.abs_diff_eq(min, 1e-4), "{bounds:?}");
        assert!(bounds.max.abs_diff_eq(max, 1e-4), "{bounds:?}");
    }

    #[test]
    fn a_box_is_as_its_bone_sees_it() {
        // a sword from the hand 60 to the left, 10 wide: 60 up, as the turned hand sees it
        let sword = [(50.0, 75.0), (50.0, 85.0), (-10.0, 75.0), (-10.0, 85.0)];
        let sword = sword.map(|(x, y)| vertex(x, y, [0, u16::MAX]));
        let mut bounds = BoneBounds::default();
        bounds.set(&sword, &rig());
        let [hip, hand] = bounds.bounds()[..] else {
            panic!("one per bone");
        };
        assert!(hip.is_none(), "it pulls nothing");
        assert_box(hand, Vec2::new(-5.0, 0.0), Vec2::new(5.0, 60.0));
    }

    #[test]
    fn a_turned_box_is_as_wide_as_it_was_tall() {
        let mut bounds = BoneBounds::default();
        let hand = Some(Rect {
            min: Vec2::new(-5.0, 0.0),
            max: Vec2::new(5.0, 60.0),
        });
        bounds.bounds = vec![None, hand];
        let turned = Affine2::from_angle_translation(FRAC_PI_2, Vec2::new(50.0, 80.0));
        let all = bounds.enclose([Affine2::IDENTITY, turned].into_iter());
        assert_box(all, Vec2::new(-10.0, 75.0), Vec2::new(50.0, 85.0));

        bounds.bounds = vec![None, None];
        assert!(bounds.enclose([Affine2::IDENTITY; 2].into_iter()).is_none());
    }

    #[test]
    fn every_vertex_stays_inside_in_any_pose() {
        let rig = rig();
        // the same numbers every run, between -1 and 1
        let mut seed = 1_u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 32_768.0 - 1.0
        };
        for _ in 0..200 {
            let vertices: Vec<_> = (0..20)
                .map(|_| {
                    let hip = (random().abs() * 65_535.0) as u16;
                    let (x, y) = (random() * 100.0, random() * 100.0);
                    vertex(x, y, [hip, u16::MAX - hip])
                })
                .collect();
            let mut bounds = BoneBounds::default();
            bounds.set(&vertices, &rig);
            // turned, moved, stretched and mirrored
            let worlds = [(); 2].map(|()| {
                Affine2::from_scale_angle_translation(
                    Vec2::new(random() * 3.0, random() * 3.0),
                    random() * 4.0,
                    Vec2::new(random() * 500.0, random() * 500.0),
                )
            });
            let all = bounds.enclose(worlds.into_iter()).expect("it draws");
            for vertex in &vertices {
                let setup = Vec2::from(vertex.position);
                let point: Vec2 = (0..2)
                    .map(|bone| {
                        let weight = f32::from(vertex.weights[bone]) / 65_535.0;
                        let to_now = worlds[bone] * rig.inverse_setups()[bone];
                        to_now.transform_point2(setup) * weight
                    })
                    .sum();
                let slack = Vec2::splat(0.01);
                assert!(point.cmpge(all.min - slack).all(), "{point} {all:?}");
                assert!(point.cmple(all.max + slack).all(), "{point} {all:?}");
            }
        }
    }

    #[test]
    fn a_vertex_is_in_the_box_of_every_bone_that_pulls_it() {
        let shared = [vertex(50.0, 80.0, [40_000, 25_535])];
        let mut bounds = BoneBounds::default();
        bounds.set(&shared, &rig());
        assert_box(
            bounds.bounds()[0],
            Vec2::new(50.0, 80.0),
            Vec2::new(50.0, 80.0),
        );
        assert_box(bounds.bounds()[1], Vec2::ZERO, Vec2::ZERO);
    }

    #[test]
    fn new_equipment_replaces_the_old_boxes() {
        let rig = rig();
        let mut bounds = BoneBounds::default();
        bounds.set(&[vertex(100.0, 100.0, [0, u16::MAX])], &rig);
        bounds.set(&[vertex(1.0, 2.0, [u16::MAX, 0])], &rig);
        assert_box(bounds.bounds()[0], Vec2::new(1.0, 2.0), Vec2::new(1.0, 2.0));
        assert!(bounds.bounds()[1].is_none());

        bounds.set(&[], &rig);
        assert!(bounds.bounds().iter().all(Option::is_none));
    }
}
