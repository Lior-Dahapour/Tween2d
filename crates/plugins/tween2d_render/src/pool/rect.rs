//! [`GpuImageRect`]: where an image sits in the texture array.

use bevy_math::UVec2;

/// An image's layer and rectangle, in texels, padding excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuImageRect {
    /// Its layer in the texture array.
    pub layer: u32,
    /// Its top-left corner.
    pub min: UVec2,
    /// Its size.
    pub size: UVec2,
}
