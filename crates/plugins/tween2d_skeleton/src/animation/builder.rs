//! [`SkeletonCurveBuilder`]: makes a [`SkeletonCurve`] for one skeleton template, keeping the
//! first error.

use bevy_curve::cores::ChunkedUnevenCore;
use bevy_math::Vec2;
use fixedbitset::FixedBitSet;
use smol_str::SmolStr;
use thiserror::Error;

use super::{
    KeyCurve, SkeletonCurve,
    curve::{Layer, SlotKeys},
    key_curve::KeyShape,
    timeline::Timeline,
};
use crate::SkeletonTemplate;

/// Curve error for [`SkeletonCurveBuilder`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkeletonCurveError {
    /// The skeleton template has no bone with this name.
    #[error("the skeleton has no bone named {0:?}")]
    UnknownBone(SmolStr),
    /// The bone already has keys of this kind.
    #[error("bone {0:?} already has these keys")]
    BoneTaken(SmolStr),
    /// The bone was given no keys.
    #[error("bone {0:?} has no keys")]
    NoKeys(SmolStr),
    /// A key of the bone is before 0, or not after the key ahead of it.
    #[error("a key of bone {0:?} is before 0, or not after the key ahead of it")]
    OutOfOrder(SmolStr),
    /// A key of the bone is infinite or not a number.
    #[error("a key of bone {0:?} isn't finite")]
    NotFinite(SmolStr),
    /// A curve of the bone gives no value at some time, or has a handle outside the time.
    #[error("a curve of bone {0:?} gives no value at some time, or has a handle outside the time")]
    BadCurve(SmolStr),
    /// More than 65,535 different curves.
    #[error("a clip holds at most 65,535 different curves")]
    TooManyCurves,
    /// The skeleton template has no slot with this name.
    #[error("the skeleton has no slot named {0:?}")]
    UnknownSlot(SmolStr),
    /// The slot has no keys or has them twice, or a key's time isn't after the one ahead of it.
    #[error("slot {0:?} has no keys or has them twice, or a key's time isn't after the one ahead")]
    BadSlotKeys(SmolStr),
    /// The skeleton template has no group with this name.
    #[error("the skeleton has no group named {0:?}")]
    UnknownGroup(SmolStr),
}

/// Builds a [`SkeletonCurve`]: `.rotate(..).translate(..).build()`, keeping the first error.
///
/// Each key is its time in seconds, its offset from the setup pose, and its [`KeyCurve`] to the
/// next key; the last key's curve is ignored.
#[derive(Debug, Clone)]
pub struct SkeletonCurveBuilder<'a> {
    skeleton: &'a SkeletonTemplate,
    curve: SkeletonCurve,
    error: Option<SkeletonCurveError>,
}

impl<'a> SkeletonCurveBuilder<'a> {
    pub(super) fn new(skeleton: &'a SkeletonTemplate) -> Self {
        Self {
            skeleton,
            curve: SkeletonCurve {
                skeleton: skeleton.id(),
                setups: skeleton.bones().iter().map(|bone| bone.setup).collect(),
                visible: skeleton.setup_visible(),
                turns: Vec::new(),
                moves: Vec::new(),
                shows: Vec::new(),
                curves: Vec::new(),
                shapes: Vec::new(),
                layer: None,
            },
            error: None,
        }
    }

    /// Makes it a layer: over the clips before it in the animation graph, it takes over the bones of
    /// the group named `group` and the slots it has keys for; does nothing after an error.
    ///
    /// Its weight blends the bones, halfway at 0.5; the slots are taken over at any weight.
    pub fn layer(mut self, group: &str) -> Self {
        if self.error.is_none() {
            match self.skeleton.find_group(group) {
                Some(group) => {
                    self.curve.layer = Some(Layer {
                        group,
                        bones: self.skeleton.group(group).bones.clone(),
                        slots: FixedBitSet::with_capacity(self.skeleton.slots().len()),
                    });
                }
                None => self.error = Some(SkeletonCurveError::UnknownGroup(group.into())),
            }
        }
        self
    }

    /// Turns the bone named `bone` by each key's radians, counterclockwise; does nothing after an
    /// error.
    ///
    /// Turns aren't wrapped: 0 to 4π spins twice.
    pub fn rotate<C: Into<KeyCurve>>(
        mut self,
        bone: &str,
        keys: impl IntoIterator<Item = (f32, f32, C)>,
    ) -> Self {
        if self.error.is_none() {
            let curves = &mut self.curve.curves;
            let timeline = timeline(self.skeleton, curves, bone, keys, f32::is_finite);
            self.error = add(&mut self.curve.turns, timeline, bone).err();
        }
        self
    }

    /// Moves the bone named `bone` by each key's offset, along its parent's axes; does nothing
    /// after an error.
    pub fn translate<C: Into<KeyCurve>>(
        mut self,
        bone: &str,
        keys: impl IntoIterator<Item = (f32, Vec2, C)>,
    ) -> Self {
        if self.error.is_none() {
            let curves = &mut self.curve.curves;
            let timeline = timeline(self.skeleton, curves, bone, keys, Vec2::is_finite);
            self.error = add(&mut self.curve.moves, timeline, bone).err();
        }
        self
    }

    /// Shows or hides the slot named `slot` from each key's time until the next; does nothing after
    /// an error.
    pub fn show(mut self, slot: &str, keys: impl IntoIterator<Item = (f32, bool)>) -> Self {
        if self.error.is_none() {
            match slot_keys(self.skeleton, &self.curve.shows, slot, keys) {
                Ok(show) => self.curve.shows.push(show),
                Err(error) => self.error = Some(error),
            }
        }
        self
    }

    /// The finished curve.
    ///
    /// # Errors
    ///
    /// The first [`SkeletonCurveError`].
    pub fn build(mut self) -> Result<SkeletonCurve, SkeletonCurveError> {
        match self.error {
            Some(error) => Err(error),
            None => {
                self.curve.turns = Timeline::merge(self.curve.turns);
                self.curve.moves = Timeline::merge(self.curve.moves);
                let shapes = self.curve.curves.iter().map(|curve| KeyShape::new(*curve));
                self.curve.shapes = shapes.collect();
                if let Some(layer) = &mut self.curve.layer {
                    let slots = self.curve.shows.iter().map(|show| show.slot.index());
                    layer.slots.extend(slots);
                }
                Ok(self.curve)
            }
        }
    }
}

/// Adds `timeline`, for the bone named `name`, unless the bone already has one.
fn add<T>(
    timelines: &mut Vec<Timeline<T>>,
    timeline: Result<Timeline<T>, SkeletonCurveError>,
    name: &str,
) -> Result<(), SkeletonCurveError> {
    let timeline = timeline?;
    if timelines.iter().any(|other| other.bones == timeline.bones) {
        return Err(SkeletonCurveError::BoneTaken(name.into()));
    }
    timelines.push(timeline);
    Ok(())
}

/// The timeline of the bone named `name`; its curves join `curves`, each once.
fn timeline<T: Copy, C: Into<KeyCurve>>(
    skeleton: &SkeletonTemplate,
    curves: &mut Vec<KeyCurve>,
    name: &str,
    keys: impl IntoIterator<Item = (f32, T, C)>,
    is_finite: fn(T) -> bool,
) -> Result<Timeline<T>, SkeletonCurveError> {
    let bone = skeleton
        .find_bone(name)
        .ok_or_else(|| SkeletonCurveError::UnknownBone(name.into()))?;
    let mut times = Vec::new();
    let mut values = Vec::new();
    let mut key_curves = Vec::new();
    for (time, value, curve) in keys {
        if !time.is_finite() || !is_finite(value) {
            return Err(SkeletonCurveError::NotFinite(name.into()));
        }
        if time < 0.0 || times.last().is_some_and(|&last| time <= last) {
            return Err(SkeletonCurveError::OutOfOrder(name.into()));
        }
        times.push(time);
        values.push(value);
        key_curves.push(curve.into());
    }
    // nothing comes after the last key
    let Some(last) = key_curves.last_mut() else {
        return Err(SkeletonCurveError::NoKeys(name.into()));
    };
    *last = KeyCurve::LINE;
    if !key_curves.iter().all(KeyCurve::is_valid) {
        return Err(SkeletonCurveError::BadCurve(name.into()));
    }
    let straight = key_curves.iter().all(|curve| *curve == KeyCurve::LINE);
    let numbers = if straight {
        Vec::new()
    } else {
        let numbers = key_curves.into_iter().map(|curve| number(curves, curve));
        numbers.collect::<Result<_, _>>()?
    };
    if times.len() == 1 {
        // Bevy's keys need two: the same value from the start to that key
        times = vec![0.0, times[0].max(f32::EPSILON)];
        values.push(values[0]);
    }
    Ok(Timeline {
        bones: vec![bone],
        keys: ChunkedUnevenCore::new(times, values, 1).expect("the times were just checked"),
        curves: numbers,
    })
}

/// The keys of the slot named `name`, which has none in `shows` yet.
fn slot_keys(
    skeleton: &SkeletonTemplate,
    shows: &[SlotKeys],
    name: &str,
    keys: impl IntoIterator<Item = (f32, bool)>,
) -> Result<SlotKeys, SkeletonCurveError> {
    let slot = skeleton
        .find_slot(name)
        .ok_or_else(|| SkeletonCurveError::UnknownSlot(name.into()))?;
    let keys: Vec<_> = keys.into_iter().collect();
    let good = !keys.is_empty()
        && keys
            .iter()
            .all(|(time, _)| time.is_finite() && *time >= 0.0)
        && keys.is_sorted_by(|(time, _), (next, _)| time < next)
        && shows.iter().all(|other| other.slot != slot);
    good.then_some(SlotKeys { slot, keys })
        .ok_or_else(|| SkeletonCurveError::BadSlotKeys(name.into()))
}

/// The number a [`Timeline`] has for `curve`, which joins `curves` if it is new.
fn number(curves: &mut Vec<KeyCurve>, curve: KeyCurve) -> Result<u16, SkeletonCurveError> {
    if curve == KeyCurve::LINE {
        return Ok(0);
    }
    let known = curves.iter().position(|other| *other == curve);
    let index = known.unwrap_or_else(|| {
        curves.push(curve);
        curves.len() - 1
    });
    u16::try_from(index + 1).map_err(|_| SkeletonCurveError::TooManyCurves)
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_color::LinearRgba;
    use bevy_curve::EaseFunction::Linear;
    use tween2d_core::Transform2d;

    use super::*;
    use crate::BoneGroup;

    fn rig() -> SkeletonTemplate {
        SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add("arm", Some("hip"), Transform2d::IDENTITY)
            .add_slot("sword", "arm", LinearRgba::WHITE)
            .add_group(BoneGroup::builder("lower").with_bone("hip"))
            .add_group(BoneGroup::builder("upper").with_bone("arm"))
            .build()
            .expect("the rig is valid")
    }

    #[test]
    fn bad_keys_are_refused() {
        let rig = rig();
        let error = |bone, keys: &[(f32, f32)]| {
            let curve = SkeletonCurve::builder(&rig)
                .rotate(bone, keys.iter().map(|&(at, turn)| (at, turn, Linear)));
            curve.build().expect_err("the keys are bad")
        };
        let arm = || SmolStr::from("arm");
        assert_eq!(
            error("tail", &[(0.0, 0.0)]),
            SkeletonCurveError::UnknownBone("tail".into())
        );
        assert_eq!(error("arm", &[]), SkeletonCurveError::NoKeys(arm()));
        for keys in [
            [(1.0, 0.0), (0.5, 0.0)],
            [(1.0, 0.0), (1.0, 2.0)],
            [(-1.0, 0.0), (0.0, 0.0)],
        ] {
            assert_eq!(error("arm", &keys), SkeletonCurveError::OutOfOrder(arm()));
        }
        for key in [(f32::NAN, 0.0), (f32::INFINITY, 0.0), (0.0, f32::NAN)] {
            assert_eq!(error("arm", &[key]), SkeletonCurveError::NotFinite(arm()));
        }
    }

    #[test]
    fn a_bone_can_turn_and_move_but_each_only_once() {
        let rig = rig();
        let still = [(0.0, Vec2::ZERO, Linear)];
        let both = SkeletonCurve::builder(&rig)
            .rotate("arm", [(0.0, 0.0, Linear)])
            .translate("arm", still);
        assert!(both.clone().build().is_ok());
        assert_eq!(
            both.translate("arm", still).build().unwrap_err(),
            SkeletonCurveError::BoneTaken("arm".into())
        );
    }

    #[test]
    fn a_slot_s_keys_are_kept_and_count_for_the_duration() {
        let rig = rig();
        let keys = [(0.5, true), (2.0, false)];
        let curve = SkeletonCurve::builder(&rig)
            .rotate("arm", [(1.0, 0.0, Linear)])
            .show("sword", keys)
            .build()
            .expect("valid");
        let sword = rig.find_slot("sword").expect("in the rig");
        assert!(curve.shown_slots().eq([(sword, &keys[..])]));
        assert_eq!(curve.duration(), 2.0);
    }

    #[test]
    fn bad_slot_keys_are_refused() {
        let rig = rig();
        let bad: [&[(f32, bool)]; 5] = [
            &[],
            &[(1.0, true), (0.5, false)],
            &[(1.0, true), (1.0, false)],
            &[(-1.0, true)],
            &[(f32::NAN, true)],
        ];
        let error = SkeletonCurveError::BadSlotKeys("sword".into());
        for keys in bad {
            let curve = SkeletonCurve::builder(&rig).show("sword", keys.iter().copied());
            assert_eq!(curve.build().unwrap_err(), error, "{keys:?}");
        }
        let still = [(0.0, true)];
        let curve = SkeletonCurve::builder(&rig);
        let twice = curve.clone().show("sword", still).show("sword", still);
        assert_eq!(twice.build().unwrap_err(), error);
        // a bone's name isn't a slot's
        assert_eq!(
            curve.show("arm", still).build().unwrap_err(),
            SkeletonCurveError::UnknownSlot("arm".into())
        );
    }

    #[test]
    fn a_layer_knows_its_group() {
        let rig = rig();
        let clip = SkeletonCurve::builder(&rig).rotate("arm", [(0.0, 0.0, Linear)]);
        assert_eq!(clip.clone().build().unwrap().layer(), None);
        let layer = clip.clone().layer("upper").build().unwrap().layer();
        assert_eq!(rig.group(layer.unwrap()).name, "upper");
        // a bone's name isn't a group's
        assert_eq!(
            clip.layer("arm").build().unwrap_err(),
            SkeletonCurveError::UnknownGroup("arm".into())
        );
    }

    #[test]
    fn the_first_error_is_kept() {
        let rig = rig();
        let curve = SkeletonCurve::builder(&rig)
            .rotate("tail", [(0.0, 0.0, Linear)])
            .translate("arm", [(f32::NAN, Vec2::ZERO, Linear)]);
        assert_eq!(
            curve.build().unwrap_err(),
            SkeletonCurveError::UnknownBone("tail".into())
        );
    }

    #[test]
    fn a_curve_without_a_value_is_refused_unless_nothing_follows_it() {
        let rig = rig();
        let bad = KeyCurve::Bezier(Vec2::new(2.0, 0.0), Vec2::ONE);
        let line = KeyCurve::LINE;
        let build = |keys: [(f32, f32, KeyCurve); 2]| {
            SkeletonCurve::builder(&rig).rotate("arm", keys).build()
        };
        assert_eq!(
            build([(0.0, 0.0, bad), (1.0, 1.0, line)]).unwrap_err(),
            SkeletonCurveError::BadCurve("arm".into())
        );
        assert!(build([(0.0, 0.0, line), (1.0, 1.0, bad)]).is_ok());
    }
}
