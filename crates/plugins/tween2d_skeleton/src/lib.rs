//! Skeletons: shared templates, the entities made from them, the skins drawn on them,
//! and the clips that move them.
//!
//! - **Rig**: a [`SkeletonTemplate`], the bones and slots that all skeletons of a kind share.
//! - **Setup pose**: how its bones stand when no clip plays.
//! - **Slot**: a place on a bone where a skin can show something, such as "in hand".
//! - **Skin**: a [`SkinTemplate`], a [`Drawable`] for some of the slots. A skeleton wears many.
//! - **Drawable**: what a skin shows in a slot, an image or a mesh.
//! - **Clip**: a [`SkeletonCurve`], the keys that move bones and show slots. Bevy plays it as an
//!   `AnimationClip`.

mod animation;
mod skeleton;
mod skin;

pub use animation::{KeyCurve, SkeletonCurve, SkeletonCurveBuilder, SkeletonCurveError};
pub use skeleton::{
    BoneGroup, BoneGroupBuilder, BoneId, BonePose, BoneTemplate, GroupId, Skeleton, SkeletonBones,
    SkeletonBuilder, SkeletonError, SkeletonInitial, SkeletonSystems, SkeletonTemplate, SlotId,
    SlotTemplate, init_skeletons, update_world_transforms,
};
pub use skin::{
    BONES_PER_VERTEX, Drawable, DrawableMesh, MeshError, MeshVertex, SkeletonDrawables,
    SkeletonSkins, SkinBuilder, SkinChange, SkinCommands, SkinDrawable, SkinError, SkinTemplate,
    SlotDrawable, unequip_on_remove, update_skeleton_drawables,
};
