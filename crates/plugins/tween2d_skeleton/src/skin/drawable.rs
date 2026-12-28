//! [`SkinDrawable`]: what a skin draws on one slot.

use bevy_asset::{Handle, VisitAssetDependencies};
use bevy_image::Image;
use bevy_reflect::Reflect;
use tween2d_core::Transform2d;

use super::DrawableMesh;
use crate::SlotId;

/// What gets drawn.
#[derive(Debug, Clone, PartialEq, Reflect, VisitAssetDependencies)]
pub enum Drawable {
    /// A whole image.
    Image {
        /// The image.
        #[dependency]
        image: Handle<Image>,
        /// Where it sits, relative to its slot's bone.
        placement: Transform2d,
    },
    /// An image on a mesh that bends with the bones.
    Mesh {
        /// The image.
        #[dependency]
        image: Handle<Image>,
        /// The mesh.
        mesh: DrawableMesh,
    },
}

impl Drawable {
    /// Its image.
    pub fn image(&self) -> &Handle<Image> {
        match self {
            Self::Image { image, .. } | Self::Mesh { image, .. } => image,
        }
    }
}

/// One drawable on one slot.
#[derive(Debug, Clone, PartialEq, Reflect, VisitAssetDependencies)]
pub struct SkinDrawable {
    /// The slot it is drawn in.
    pub slot: SlotId,
    /// What is drawn there.
    #[dependency]
    pub drawable: Drawable,
}
