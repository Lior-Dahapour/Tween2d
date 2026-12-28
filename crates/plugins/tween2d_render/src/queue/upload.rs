//! [`ImageUpload`]: one image's pixels waiting to be written into the texture array.

use bevy_ecs::resource::Resource;

use crate::{GpuImageRect, GpuImageSlot};

/// One image to write: where it goes and its pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageUpload {
    /// The image it belongs to.
    pub slot: GpuImageSlot,
    /// Where its pixels go.
    pub rect: GpuImageRect,
    /// RGBA8, row by row.
    pub pixels: Vec<u8>,
}

/// The render world's uploads, in the order they were queued.
#[derive(Resource, Debug, Default)]
pub struct ImageUploads(pub Vec<ImageUpload>);
