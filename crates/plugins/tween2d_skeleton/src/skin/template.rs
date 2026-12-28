//! [`SkinTemplate`]: drawables for one skeleton template's slots.

use bevy_asset::Asset;
use bevy_reflect::Reflect;
use smol_str::SmolStr;
use uuid::Uuid;

use super::{SkinBuilder, SkinDrawable};
use crate::SkeletonTemplate;

/// Drawables for one skeleton template's slots, shared by every skeleton wearing it.
///
/// Made in code, it and its images go through the [`AssetServer`](bevy_asset::AssetServer), which
/// waits for the images; added straight to [`Assets`](bevy_asset::Assets), it never shows.
///
/// Its images are uploaded once, when it loads: a loaded skin can't be given new images; make
/// another skin instead.
///
/// # Examples
///
/// ```
/// use bevy_asset::{AssetServer, Handle};
/// use bevy_image::Image;
/// use tween2d_core::Transform2d;
/// use tween2d_skeleton::{SkeletonTemplate, SkinError, SkinTemplate};
///
/// fn add_knight(
///     server: &AssetServer,
///     rig: &SkeletonTemplate,
///     sword: Image,
/// ) -> Result<Handle<SkinTemplate>, SkinError> {
///     let skin = SkinTemplate::builder("knight", rig)
///         .add_image("hand", server.add(sword), Transform2d::IDENTITY)
///         .build()?;
///     Ok(server.add(skin))
/// }
/// ```
#[derive(Asset, Debug, Clone, Reflect)]
pub struct SkinTemplate {
    pub(super) id: Uuid,
    pub(super) name: SmolStr,
    pub(super) skeleton: Uuid,
    /// Their images load with the skin.
    #[dependency]
    pub(super) drawables: Vec<SkinDrawable>,
}

impl SkinTemplate {
    /// Starts building a skin named `name` for `skeleton`, with a new id.
    pub fn builder<'a>(name: &str, skeleton: &'a SkeletonTemplate) -> SkinBuilder<'a> {
        SkinBuilder::new(name.into(), skeleton)
    }

    /// Its id in the project file.
    pub fn id(&self) -> Uuid {
        self.id
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The id of the skeleton template it fits.
    pub fn skeleton(&self) -> Uuid {
        self.skeleton
    }

    /// Every drawable, at most one per slot.
    pub fn drawables(&self) -> &[SkinDrawable] {
        &self.drawables
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_asset::{Handle, UntypedAssetId, VisitAssetDependencies};
    use bevy_color::LinearRgba;
    use bevy_image::Image;
    use bevy_math::Vec2;
    use tween2d_core::Transform2d;

    use super::*;
    use crate::{BoneId, DrawableMesh, MeshVertex};

    #[test]
    fn its_images_load_with_it() {
        let hip = |x, y| MeshVertex {
            position: Vec2::new(x, y),
            uv: Vec2::new(x, y),
            bones: [BoneId::new(0); 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let mesh = DrawableMesh {
            vertices: vec![hip(0.0, 0.0), hip(1.0, 0.0), hip(0.0, 1.0)],
            triangles: vec![[0, 1, 2]],
        };
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("arm", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let body: Handle<Image> = Handle::from(Uuid::from_u128(1));
        let arm: Handle<Image> = Handle::from(Uuid::from_u128(2));
        let skin = SkinTemplate::builder("knight", &rig)
            .add_image("body", body.clone(), Transform2d::IDENTITY)
            .add_mesh("arm", arm.clone(), mesh)
            .build()
            .expect("valid");

        let mut dependencies = Vec::new();
        skin.visit_dependencies(&mut |id: UntypedAssetId| dependencies.push(id));
        assert_eq!(dependencies, [body.id().untyped(), arm.id().untyped()]);
    }
}
