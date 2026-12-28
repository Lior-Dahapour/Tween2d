//! [`Transform2d`]: a 2D transform relative to a parent. World transforms are glam's [`Affine2`].

use bevy_math::{Affine2, Vec2};
use bevy_reflect::prelude::*;

/// A transform relative to a parent: scale, then rotate, then translate.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Default, Debug, PartialEq)]
pub struct Transform2d {
    /// Offset from the parent's origin.
    pub translation: Vec2,
    /// Counterclockwise rotation in radians. Not wrapped, so lerping 0 to 4π spins twice.
    pub rotation: f32,
    /// Scale along its own axes.
    pub scale: Vec2,
}

impl Default for Transform2d {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2d {
    /// No offset, no rotation, scale 1.
    pub const IDENTITY: Self = Self {
        translation: Vec2::ZERO,
        rotation: 0.0,
        scale: Vec2::ONE,
    };

    /// A transform that only moves.
    pub const fn from_translation(translation: Vec2) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// This transform with its rotation set to `rotation` radians.
    pub const fn with_rotation(self, rotation: f32) -> Self {
        Self { rotation, ..self }
    }

    /// Blends toward `to` by `weight` (0 is `self`), turning as far as the two rotations say.
    #[inline]
    pub fn blend(&self, to: &Self, weight: f32) -> Self {
        let turn = to.rotation - self.rotation;
        Self {
            translation: self.translation.lerp(to.translation, weight),
            rotation: self.rotation + turn * weight,
            scale: self.scale.lerp(to.scale, weight),
        }
    }

    /// This transform as an affine matrix.
    #[inline]
    pub fn to_affine(self) -> Affine2 {
        Affine2::from_scale_angle_translation(self.scale, self.rotation, self.translation)
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::FRAC_PI_2;

    #[test]
    fn to_affine_scales_then_rotates_then_moves() {
        let t = Transform2d {
            translation: Vec2::new(5.0, 0.0),
            rotation: FRAC_PI_2,
            scale: Vec2::new(2.0, 1.0),
        };
        let affine = t.to_affine();
        // (1,0): scaled to (2,0), turned to (0,2), moved to (5,2)
        assert!(
            affine
                .transform_point2(Vec2::X)
                .abs_diff_eq(Vec2::new(5.0, 2.0), 1e-6)
        );
        // (0,1): scale leaves it, turned to (-1,0), moved to (4,0)
        assert!(
            affine
                .transform_point2(Vec2::Y)
                .abs_diff_eq(Vec2::new(4.0, 0.0), 1e-6)
        );
    }

    #[test]
    fn blend_turns_as_far_as_the_rotations_say() {
        let halfway = |degrees: f32| {
            let to = Transform2d::IDENTITY.with_rotation(degrees.to_radians());
            let mixed = Transform2d::IDENTITY.blend(&to, 0.5);
            mixed.rotation.to_degrees()
        };
        // past half a circle it goes on, not to the other side
        assert!((halfway(179.0) - 89.5).abs() < 1e-3);
        assert!((halfway(200.0) - 100.0).abs() < 1e-3);
        assert!((halfway(-360.0) + 180.0).abs() < 1e-3);
    }

    #[test]
    fn blend_ends_where_it_should() {
        let from = Transform2d::from_translation(Vec2::new(1.0, 2.0)).with_rotation(0.3);
        let to = Transform2d {
            translation: Vec2::new(-4.0, 6.0),
            rotation: 1.1,
            scale: Vec2::new(2.0, 0.5),
        };
        assert_eq!(from.blend(&to, 0.0), from);
        let end = from.blend(&to, 1.0);
        assert!(end.translation.abs_diff_eq(to.translation, 1e-6));
        assert!((end.rotation - to.rotation).abs() < 1e-6);
        assert!(end.scale.abs_diff_eq(to.scale, 1e-6));
    }
}
