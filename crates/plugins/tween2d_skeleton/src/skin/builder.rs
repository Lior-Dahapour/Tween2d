//! [`SkinBuilder`]: makes a [`SkinTemplate`] for one skeleton template, keeping the first error.

use bevy_asset::Handle;
use bevy_image::Image;
use smol_str::SmolStr;
use thiserror::Error;
use tween2d_core::Transform2d;
use uuid::Uuid;

use super::{Drawable, DrawableMesh, MeshError, SkinDrawable, SkinTemplate};
use crate::SkeletonTemplate;

/// Skin error for [`SkinBuilder`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkinError {
    /// The skin name is empty.
    #[error("a skin name cannot be empty")]
    EmptyName,
    /// The skeleton template has no slot with this name.
    #[error("the skeleton has no slot named {0:?}")]
    UnknownSlot(SmolStr),
    /// The slot already has a drawable in this skin.
    #[error("slot {0:?} already has a drawable in this skin")]
    SlotTaken(SmolStr),
    /// The slot's mesh can't be drawn on the skeleton.
    #[error("bad mesh on slot {slot:?}: {error}")]
    BadMesh {
        /// The slot's name.
        slot: SmolStr,
        /// What is wrong with the mesh.
        #[source]
        error: MeshError,
    },
}

/// Builds a [`SkinTemplate`]: `.add_image(..).add_image(..).build()`, keeping the first error.
///
/// Borrows the skeleton template to find slots by name, so it lives for one chain: no `check()`.
#[derive(Debug, Clone)]
pub struct SkinBuilder<'a> {
    skeleton: &'a SkeletonTemplate,
    template: SkinTemplate,
    /// Whether each slot has a drawable yet, by slot index.
    slot_taken: Vec<bool>,
    error: Option<SkinError>,
}

impl<'a> SkinBuilder<'a> {
    /// A builder for a skin named `name` that fits `skeleton`, with a new id.
    pub(super) fn new(name: SmolStr, skeleton: &'a SkeletonTemplate) -> Self {
        let error = name.is_empty().then_some(SkinError::EmptyName);
        Self {
            skeleton,
            template: SkinTemplate {
                id: Uuid::new_v4(),
                name,
                skeleton: skeleton.id(),
                drawables: Vec::new(),
            },
            slot_taken: vec![false; skeleton.slots().len()],
            error,
        }
    }

    /// Sets the skin's id, as loaded from the project file.
    pub fn with_id(mut self, id: Uuid) -> Self {
        self.template.id = id;
        self
    }

    /// Draws `image` on the slot named `slot`, at `placement` from its bone; does nothing after
    /// an error.
    pub fn add_image(self, slot: &str, image: Handle<Image>, placement: Transform2d) -> Self {
        self.add(slot, Drawable::Image { image, placement })
    }

    /// Draws `image` on `mesh` on the slot named `slot`; does nothing after an error.
    ///
    /// The mesh follows its own bones, not the slot's: the slot sets its draw order and tint.
    pub fn add_mesh(self, slot: &str, image: Handle<Image>, mesh: DrawableMesh) -> Self {
        self.add(slot, Drawable::Mesh { image, mesh })
    }

    fn add(mut self, slot: &str, drawable: Drawable) -> Self {
        if self.error.is_none()
            && let Err(error) = self.push(slot, drawable)
        {
            self.error = Some(error);
        }
        self
    }

    fn push(&mut self, name: &str, drawable: Drawable) -> Result<(), SkinError> {
        let slot = self
            .skeleton
            .find_slot(name)
            .ok_or_else(|| SkinError::UnknownSlot(name.into()))?;
        if core::mem::replace(&mut self.slot_taken[slot.index()], true) {
            return Err(SkinError::SlotTaken(name.into()));
        }
        if let Drawable::Mesh { mesh, .. } = &drawable {
            mesh.check(self.skeleton.len())
                .map_err(|error| SkinError::BadMesh {
                    slot: name.into(),
                    error,
                })?;
        }
        self.template
            .drawables
            .push(SkinDrawable { slot, drawable });
        Ok(())
    }

    /// The finished skin.
    ///
    /// # Errors
    ///
    /// The first [`SkinError`].
    pub fn build(self) -> Result<SkinTemplate, SkinError> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(self.template),
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_color::LinearRgba;
    use bevy_math::Vec2;

    use super::*;
    use crate::{BoneId, MeshVertex};

    /// A hip with two slots on it: `body`, then `arm` in front.
    fn rig() -> SkeletonTemplate {
        SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("arm", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid")
    }

    fn handle(n: u128) -> Handle<Image> {
        Handle::from(Uuid::from_u128(n))
    }

    #[test]
    fn a_skin_fits_the_skeleton_it_was_built_for() {
        let rig = rig();
        let skin = SkinTemplate::builder("knight", &rig)
            .build()
            .expect("a named skin is valid");
        assert_eq!(skin.name(), "knight");
        assert_eq!(skin.skeleton(), rig.id());
        assert!(skin.drawables().is_empty());
    }

    #[test]
    fn each_skin_gets_its_own_id_unless_given_one() {
        let rig = rig();
        let a = SkinTemplate::builder("a", &rig).build().expect("valid");
        let b = SkinTemplate::builder("b", &rig).build().expect("valid");
        assert_ne!(a.id(), b.id());

        let id = Uuid::new_v4();
        let loaded = SkinTemplate::builder("c", &rig)
            .with_id(id)
            .build()
            .expect("valid");
        assert_eq!(loaded.id(), id);
    }

    #[test]
    fn an_image_lands_on_its_slot() {
        let rig = rig();
        let placement = Transform2d::from_translation(Vec2::new(3.0, -1.0));
        let skin = SkinTemplate::builder("knight", &rig)
            .add_image("arm", handle(1), placement)
            .build()
            .expect("valid");

        let [drawable] = skin.drawables() else {
            panic!("one drawable, got {:?}", skin.drawables());
        };
        assert_eq!(Some(drawable.slot), rig.find_slot("arm"));
        assert_eq!(
            drawable.drawable,
            Drawable::Image {
                image: handle(1),
                placement
            }
        );
    }

    /// A triangle that follows the bone at `bone`.
    fn mesh(bone: u16) -> DrawableMesh {
        let vertex = |x, y| MeshVertex {
            position: Vec2::new(x, y),
            uv: Vec2::new(x, y),
            bones: [BoneId::new(bone); 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        DrawableMesh {
            vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
            triangles: vec![[0, 1, 2]],
        }
    }

    #[test]
    fn a_mesh_lands_on_its_slot() {
        let rig = rig();
        let skin = SkinTemplate::builder("knight", &rig)
            .add_mesh("arm", handle(1), mesh(0))
            .build()
            .expect("valid");

        let [drawable] = skin.drawables() else {
            panic!("one drawable, got {:?}", skin.drawables());
        };
        assert_eq!(Some(drawable.slot), rig.find_slot("arm"));
        let expected = Drawable::Mesh {
            image: handle(1),
            mesh: mesh(0),
        };
        assert_eq!(drawable.drawable, expected);
    }

    #[test]
    fn a_mesh_for_other_bones_is_refused_with_its_slot() {
        let error = SkinTemplate::builder("knight", &rig())
            .add_mesh("arm", handle(1), mesh(1))
            .build()
            .unwrap_err();
        assert_eq!(
            error,
            SkinError::BadMesh {
                slot: "arm".into(),
                error: MeshError::MissingBone { vertex: 0 },
            }
        );
    }

    #[test]
    fn bad_input_is_refused() {
        let rig = rig();
        let error = |builder: SkinBuilder| builder.build().unwrap_err();
        assert_eq!(error(SkinTemplate::builder("", &rig)), SkinError::EmptyName);
        assert_eq!(
            error(SkinTemplate::builder("knight", &rig).add_image(
                "leg",
                handle(1),
                Transform2d::IDENTITY
            )),
            SkinError::UnknownSlot("leg".into())
        );
        assert_eq!(
            error(
                SkinTemplate::builder("knight", &rig)
                    .add_image("arm", handle(1), Transform2d::IDENTITY)
                    .add_image("arm", handle(2), Transform2d::IDENTITY)
            ),
            SkinError::SlotTaken("arm".into())
        );
    }

    #[test]
    fn the_first_error_is_kept() {
        let rig = rig();
        let error = SkinTemplate::builder("", &rig)
            .add_image("leg", handle(1), Transform2d::IDENTITY)
            .build()
            .unwrap_err();
        assert_eq!(error, SkinError::EmptyName);

        let error = SkinTemplate::builder("knight", &rig)
            .add_image("leg", handle(1), Transform2d::IDENTITY)
            .add_image("arm", handle(1), Transform2d::IDENTITY)
            .add_image("arm", handle(1), Transform2d::IDENTITY)
            .build()
            .unwrap_err();
        assert_eq!(error, SkinError::UnknownSlot("leg".into()));
    }
}
