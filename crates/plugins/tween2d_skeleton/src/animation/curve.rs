//! [`SkeletonCurve`]: the keys of every bone a clip moves and every slot it shows or hides.

use bevy_math::Vec2;
use fixedbitset::{Block, FixedBitSet};
use tween2d_core::Transform2d;
use uuid::Uuid;

use super::{KeyCurve, SkeletonCurveBuilder, key_curve::KeyShape, timeline::Timeline};
use crate::{BoneId, GroupId, SkeletonTemplate, SlotId};

/// Bones or slots in each block of a [`FixedBitSet`].
pub(super) const BLOCK_BITS: usize = Block::BITS as usize;

/// When one slot is shown and hidden.
#[derive(Debug, Clone)]
pub(super) struct SlotKeys {
    pub slot: SlotId,
    /// Each key's time, and whether the slot is shown from then on.
    pub keys: Vec<(f32, bool)>,
}

/// What a layer takes over from the clips below it.
#[derive(Debug, Clone)]
pub(super) struct Layer {
    pub group: GroupId,
    /// The group's bones.
    pub bones: FixedBitSet,
    /// The slots it has keys for; filled by `build`.
    pub slots: FixedBitSet,
}

/// The keys of every bone a clip moves, as offsets from the setup pose, and of every slot it shows
/// or hides.
///
/// Each key has a [`KeyCurve`](crate::KeyCurve) to the next; a bone without keys stays in its
/// setup pose, also when clips are mixed: as another clip fades out, its bones go back there smoothly.
///
/// # Examples
///
/// ```
/// use core::f32::consts::FRAC_PI_2;
///
/// use bevy_curve::EaseFunction::{CubicInOut, Linear};
/// use bevy_math::Vec2;
/// use tween2d_skeleton::{SkeletonCurve, SkeletonCurveError, SkeletonTemplate};
///
/// fn wave(rig: &SkeletonTemplate) -> Result<SkeletonCurve, SkeletonCurveError> {
///     SkeletonCurve::builder(rig)
///         .rotate("arm", [(0.0, 0.0, CubicInOut), (0.5, FRAC_PI_2, Linear), (1.0, 0.0, Linear)])
///         .translate("hip", [(0.0, Vec2::ZERO, Linear), (1.0, Vec2::new(0.0, 2.0), Linear)])
///         .build()
/// }
/// ```
#[derive(Debug, Clone)]
pub struct SkeletonCurve {
    /// The id of the template it was made for.
    pub(super) skeleton: Uuid,
    /// Every bone's setup pose, by bone index.
    pub(super) setups: Vec<Transform2d>,
    /// Whether each slot is visible in the setup pose, by slot index.
    pub(super) visible: FixedBitSet,
    /// Turns in radians.
    pub(super) turns: Vec<Timeline<f32>>,
    pub(super) moves: Vec<Timeline<Vec2>>,
    pub(super) shows: Vec<SlotKeys>,
    /// The curves its timelines use, each once.
    pub(super) curves: Vec<KeyCurve>,
    /// The same, ready to play.
    pub(super) shapes: Vec<KeyShape>,
    /// What it takes over, if it is a layer.
    pub(super) layer: Option<Layer>,
}

impl SkeletonCurve {
    /// Starts building a curve for skeletons made from `skeleton`.
    pub fn builder(skeleton: &SkeletonTemplate) -> SkeletonCurveBuilder<'_> {
        SkeletonCurveBuilder::new(skeleton)
    }

    /// The id of the template it was made for.
    pub fn skeleton(&self) -> Uuid {
        self.skeleton
    }

    /// The group of bones it takes over, if it is a [`layer`](SkeletonCurveBuilder::layer).
    pub fn layer(&self) -> Option<GroupId> {
        self.layer.as_ref().map(|layer| layer.group)
    }

    /// Each bone that turns, with its keys as [`rotate`](SkeletonCurveBuilder::rotate) takes them.
    ///
    /// A single key comes back as two, the same from 0 to its time.
    pub fn rotations(
        &self,
    ) -> impl Iterator<Item = (BoneId, impl Iterator<Item = (f32, f32, KeyCurve)>)> {
        self.turns
            .iter()
            .flat_map(|turns| turns.keys_by_bone(&self.curves))
    }

    /// Each bone that moves, with its keys as [`translate`](SkeletonCurveBuilder::translate)
    /// takes them.
    ///
    /// A single key comes back as two, the same from 0 to its time.
    pub fn translations(
        &self,
    ) -> impl Iterator<Item = (BoneId, impl Iterator<Item = (f32, Vec2, KeyCurve)>)> {
        self.moves
            .iter()
            .flat_map(|moves| moves.keys_by_bone(&self.curves))
    }

    /// Each slot it shows or hides, with its keys as [`show`](SkeletonCurveBuilder::show) takes them.
    pub fn shown_slots(&self) -> impl Iterator<Item = (SlotId, &[(f32, bool)])> {
        self.shows.iter().map(|show| (show.slot, &*show.keys))
    }

    /// The time of its last key, in seconds.
    pub fn duration(&self) -> f32 {
        let turns = self.turns.iter().map(|timeline| &timeline.keys.times);
        let moves = self.moves.iter().map(|timeline| &timeline.keys.times);
        let lasts = turns.chain(moves).filter_map(|times| times.last());
        let shows = self.shows.iter().filter_map(|show| show.keys.last());
        let lasts = lasts.copied().chain(shows.map(|&(time, _)| time));
        lasts.fold(0.0, f32::max)
    }

    /// Writes every bone's local transform at `time` seconds into `pose`, by bone index.
    ///
    /// Before a bone's first key it holds that key, after its last the last.
    ///
    /// # Panics
    ///
    /// If `pose` doesn't have one place per bone.
    pub fn sample(&self, time: f32, pose: &mut [Transform2d]) {
        pose.copy_from_slice(&self.setups);
        self.add_to(time, pose);
    }

    /// Adds to `visible` the blocks of a bit set: which slots are visible at `time` seconds. A slot
    /// without keys is as in the setup pose.
    pub(super) fn push_visible(&self, time: f32, visible: &mut Vec<Block>) {
        let first = visible.len();
        visible.extend_from_slice(self.visible.as_slice());
        for show in &self.shows {
            // before its first key a slot holds that key, as bones do
            let next = show.keys.partition_point(|(at, _)| *at <= time);
            let shown = show.keys[next.max(1) - 1].1;
            let (block, bit) = (
                show.slot.index() / BLOCK_BITS,
                show.slot.index() % BLOCK_BITS,
            );
            let block = &mut visible[first + block];
            *block = *block & !(1 << bit) | Block::from(shown) << bit;
        }
    }

    /// Adds what the keys say at `time` seconds to `pose`.
    pub(super) fn add_to(&self, time: f32, pose: &mut [Transform2d]) {
        for timeline in &self.turns {
            timeline.sample(time, &self.shapes, |bone, turn| {
                pose[bone.index()].rotation += turn
            });
        }
        for timeline in &self.moves {
            timeline.sample(time, &self.shapes, |bone, moved| {
                pose[bone.index()].translation += moved
            });
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use core::f32::consts::{PI, TAU};

    use bevy_curve::{
        EaseFunction::{self, Linear},
        JumpAt,
    };

    use super::*;

    const HIP: Transform2d = Transform2d::from_translation(Vec2::new(5.0, 7.0));

    /// A hip away from the origin, a turned and stretched arm on it, and a head.
    fn rig() -> SkeletonTemplate {
        let arm = Transform2d {
            translation: Vec2::new(10.0, 0.0),
            rotation: 1.0,
            scale: Vec2::new(2.0, 1.0),
        };
        SkeletonTemplate::builder("rig")
            .add("hip", None, HIP)
            .add("arm", Some("hip"), arm)
            .add("head", Some("hip"), Transform2d::IDENTITY)
            .build()
            .expect("the rig is valid")
    }

    /// The hip, the arm and the head at `time`.
    fn pose(curve: &SkeletonCurve, time: f32) -> [Transform2d; 3] {
        let mut pose = [Transform2d::IDENTITY; 3];
        curve.sample(time, &mut pose);
        pose
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn keys_are_added_to_the_setup_pose() {
        let rig = rig();
        let curve = SkeletonCurve::builder(&rig)
            .rotate("arm", [(0.0, 0.5, Linear)])
            .translate("hip", [(0.0, Vec2::new(1.0, -2.0), Linear)])
            .build()
            .expect("valid");
        let [hip, arm, head] = pose(&curve, 0.0);
        assert!(hip.translation.abs_diff_eq(Vec2::new(6.0, 5.0), 1e-5));
        assert!(close(arm.rotation, 1.5));
        // what has no keys keeps its setup, whatever the pose held before
        assert_eq!(arm.translation, Vec2::new(10.0, 0.0));
        assert_eq!(arm.scale, Vec2::new(2.0, 1.0));
        assert_eq!(head, Transform2d::IDENTITY);
    }

    #[test]
    fn a_bone_goes_straight_from_key_to_key_and_holds_the_outer_ones() {
        let rig = rig();
        let curve = SkeletonCurve::builder(&rig)
            .translate(
                "head",
                [(1.0, 0.0), (2.0, 8.0), (4.0, 0.0)].map(|(at, x)| (at, Vec2::new(x, 0.0), Linear)),
            )
            .build()
            .expect("valid");
        let expected = [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.25, 2.0),
            (2.0, 8.0),
            (3.0, 4.0),
            (4.0, 0.0),
            (9.0, 0.0),
        ];
        for (time, x) in expected {
            let head = pose(&curve, time)[2];
            assert!(close(head.translation.x, x), "at {time}: {head:?}");
        }
        assert_eq!(curve.duration(), 4.0);
    }

    #[test]
    fn a_turn_past_a_full_circle_goes_all_the_way_around() {
        let rig = rig();
        let curve = SkeletonCurve::builder(&rig)
            .rotate("head", [(0.0, 0.0, Linear), (1.0, TAU + PI, Linear)])
            .build()
            .expect("valid");
        assert!(close(pose(&curve, 0.5)[2].rotation, 1.5 * PI));
        assert!(close(pose(&curve, 1.0)[2].rotation, 3.0 * PI));
    }

    #[test]
    fn a_single_key_holds_all_along() {
        let rig = rig();
        for time in [0.0, 0.5] {
            let curve = SkeletonCurve::builder(&rig)
                .rotate("head", [(time, 2.0, Linear)])
                .build()
                .expect("valid");
            assert!(close(curve.duration(), time));
            for time in [0.0, 0.25, 0.5, 9.0] {
                assert!(close(pose(&curve, time)[2].rotation, 2.0));
            }
        }
    }

    #[test]
    fn each_key_has_its_own_curve_to_the_next() {
        let rig = rig();
        let jump = EaseFunction::Steps(1, JumpAt::End).into();
        let bezier = KeyCurve::Bezier(Vec2::new(0.5, 0.0), Vec2::new(0.5, 1.0));
        let curve = SkeletonCurve::builder(&rig)
            .rotate(
                "head",
                [
                    (0.0, 0.0, bezier),
                    (1.0, 8.0, jump),
                    (2.0, 4.0, Linear.into()),
                    (3.0, 0.0, bezier),
                ],
            )
            // another bone, straight all along, isn't bent by it
            .rotate("arm", [(0.0, 0.0, Linear), (3.0, 3.0, Linear)])
            .build()
            .expect("valid");
        let head = |time| pose(&curve, time)[2].rotation;
        // the bezier is even on both sides: halfway at half the time, slower before
        assert!(close(head(0.5), 4.0));
        assert!(head(0.2) < 0.2 * 8.0 - 0.5 && head(0.8) > 0.8 * 8.0 + 0.5);
        for (time, turn) in [(1.0, 8.0), (1.99, 8.0), (2.0, 4.0), (2.5, 2.0), (3.0, 0.0)] {
            assert!(close(head(time), turn), "at {time}: {}", head(time));
        }
        for time in [0.2, 1.7, 2.9] {
            assert!(close(pose(&curve, time)[1].rotation, 1.0 + time));
        }
        // one bezier, one jump, however many keys use them
        assert_eq!(curve.shapes.len(), 2);
    }

    #[test]
    fn bones_with_the_same_times_share_a_timeline_and_move_as_they_did_alone() {
        let rig = rig();
        let bezier = KeyCurve::Bezier(Vec2::new(0.5, 0.0), Vec2::new(0.5, 1.0));
        let line = KeyCurve::from(Linear);
        // the hip and the head share their times, one bent and one straight; the arm has its own
        let hip = [(0.0, 1.0, line), (0.5, 3.0, line), (1.0, -2.0, line)];
        let arm = [(0.0, 5.0, bezier), (0.7, 6.0, line), (1.0, 0.0, line)];
        let head = [(0.0, 0.0, line), (0.5, 9.0, bezier), (1.0, 4.0, line)];
        let all = [("hip", hip), ("arm", arm), ("head", head)];
        let together = all
            .iter()
            .fold(SkeletonCurve::builder(&rig), |curve, (bone, keys)| {
                curve.rotate(bone, *keys)
            });
        let together = together.build().expect("valid");
        assert_eq!(together.turns.len(), 2);
        for (index, (bone, keys)) in all.into_iter().enumerate() {
            let alone = SkeletonCurve::builder(&rig).rotate(bone, keys);
            let alone = alone.build().expect("valid");
            for step in 0..=120 {
                let time = step as f32 / 100.0;
                let turn = pose(&together, time)[index].rotation;
                assert!(
                    close(turn, pose(&alone, time)[index].rotation),
                    "{bone} at {time}"
                );
            }
        }
    }
}
