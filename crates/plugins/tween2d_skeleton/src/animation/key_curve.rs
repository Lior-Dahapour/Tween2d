//! [`KeyCurve`]: how a bone goes from one key to the next.

use bevy_curve::{
    Curve, CurveResampleExt, EaseFunction, FunctionCurve, Interval, SampleAutoCurve,
    cubic_splines::CubicSegment,
};
use bevy_math::Vec2;
use serde::{Deserialize, Serialize};

/// Straight pieces a [`KeyCurve::Bezier`] becomes: measured, usual ones stay within 0.15° on a
/// 90° turn.
const PIECES: usize = 64;

/// Halvings to find a point of a Bézier: as fine as an `f32` gets.
const HALVINGS: usize = 24;

/// How a bone goes from one key to the next.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum KeyCurve {
    /// One of Bevy's shapes. `Linear` is a straight line, `Steps(1, JumpAt::End)` stays, then
    /// jumps at the next key.
    Ease(EaseFunction),
    /// A curve with two handles, as in animation editors: x is the part of the time, from 0 to 1,
    /// and y the part of the way, which may go past both ends.
    Bezier(Vec2, Vec2),
}

impl From<EaseFunction> for KeyCurve {
    fn from(ease: EaseFunction) -> Self {
        Self::Ease(ease)
    }
}

impl KeyCurve {
    pub(super) const LINE: Self = Self::Ease(EaseFunction::Linear);

    /// Whether it gives a value at every time.
    pub(super) fn is_valid(&self) -> bool {
        match self {
            // a shape can hold a broken number
            Self::Ease(ease) => ease.sample_clamped(0.5).is_finite(),
            Self::Bezier(a, b) => {
                let in_time = |handle: &Vec2| (0.0..=1.0).contains(&handle.x);
                in_time(a) && in_time(b) && a.y.is_finite() && b.y.is_finite()
            }
        }
    }
}

/// A [`KeyCurve`] ready to play.
#[derive(Debug, Clone)]
pub(super) enum KeyShape {
    Ease(EaseFunction),
    /// A Bézier, solved ahead at evenly spaced times.
    Points(SampleAutoCurve<f32>),
}

impl KeyShape {
    pub fn new(curve: KeyCurve) -> Self {
        match curve {
            KeyCurve::Ease(ease) => Self::Ease(ease),
            KeyCurve::Bezier(a, b) => {
                let curve = CubicSegment::new_bezier_easing(a, b);
                let points = FunctionCurve::new(Interval::UNIT, |time| height(&curve, time));
                let points = points.resample_auto(PIECES);
                Self::Points(points.expect("0 to 1 can be cut in pieces"))
            }
        }
    }

    /// The part of the way done at `part` of the time.
    #[inline]
    pub fn at(&self, part: f32) -> f32 {
        match self {
            Self::Ease(ease) => ease.sample_clamped(part),
            Self::Points(points) => points.sample_clamped(part),
        }
    }
}

/// The height of `curve` at `time`.
///
/// By halving, not `CubicSegment::ease`: that one runs away on handles like (1, 0) and (0, 1).
fn height(curve: &CubicSegment<Vec2>, time: f32) -> f32 {
    // the ends exactly
    if time <= 0.0 || time >= 1.0 {
        return time.clamp(0.0, 1.0);
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..HALVINGS {
        let middle = 0.5 * (low + high);
        if curve.position(middle).x < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve.position(low).y
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    const EXTREME: KeyCurve = KeyCurve::Bezier(Vec2::X, Vec2::Y);

    #[test]
    fn a_bezier_goes_where_css_puts_it() {
        // CSS's `ease`, solved separately in f64
        let ease = KeyShape::new(KeyCurve::Bezier(Vec2::new(0.25, 0.1), Vec2::new(0.25, 1.0)));
        for (part, way) in [
            (0.0, 0.0),
            (0.25, 0.4085),
            (0.5, 0.8024),
            (0.75, 0.9605),
            (1.0, 1.0),
        ] {
            assert!(
                (ease.at(part) - way).abs() < 2e-3,
                "{part}: {}",
                ease.at(part)
            );
        }
    }

    #[test]
    fn the_steepest_handles_stay_in_bounds_and_never_turn_back() {
        let extreme = KeyShape::new(EXTREME);
        let mut before = 0.0;
        for step in 0..=1000 {
            let way = extreme.at(step as f32 / 1000.0);
            assert!((before..=1.0).contains(&way), "{step}: {before} then {way}");
            before = way;
        }
        assert!((extreme.at(0.5) - 0.5).abs() < 0.05);
        assert_eq!(before, 1.0);
    }

    #[test]
    fn a_handle_can_send_it_past_the_end() {
        let past = KeyShape::new(KeyCurve::Bezier(Vec2::new(0.3, 1.6), Vec2::new(0.6, 1.0)));
        assert!((0..100).any(|step| past.at(step as f32 / 100.0) > 1.05));
        assert_eq!(past.at(1.0), 1.0);
    }

    #[test]
    fn curves_without_a_value_are_told_apart() {
        for curve in [
            KeyCurve::Bezier(Vec2::new(-0.1, 0.0), Vec2::ONE),
            KeyCurve::Bezier(Vec2::ZERO, Vec2::new(1.1, 1.0)),
            KeyCurve::Bezier(Vec2::new(0.5, f32::NAN), Vec2::ONE),
            KeyCurve::Ease(EaseFunction::Elastic(f32::NAN)),
        ] {
            assert!(!curve.is_valid(), "{curve:?}");
        }
        for curve in [EXTREME, KeyCurve::LINE, EaseFunction::BounceOut.into()] {
            assert!(curve.is_valid(), "{curve:?}");
        }
    }
}
