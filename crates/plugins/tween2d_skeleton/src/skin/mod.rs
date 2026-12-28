//! Skins: what is drawn on a skeleton's slots, and the skins a skeleton has equipped.

mod builder;
mod commands;
mod drawable;
mod mesh;
mod resolve;
mod skins;
mod template;
mod update;

pub use builder::{SkinBuilder, SkinError};
pub use commands::{SkinChange, SkinCommands};
pub use drawable::{Drawable, SkinDrawable};
pub use mesh::{BONES_PER_VERTEX, DrawableMesh, MeshError, MeshVertex};
pub use skins::{SkeletonDrawables, SkeletonSkins, SlotDrawable};
pub use template::SkinTemplate;
pub use update::{unequip_on_remove, update_skeleton_drawables};
