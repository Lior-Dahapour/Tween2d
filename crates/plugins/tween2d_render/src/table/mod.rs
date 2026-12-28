//! The placement table: one row per slot, where the shaders find each image.

mod layout;
mod row;
mod texture;
mod write;

pub(crate) use layout::{TABLE_HEIGHT, TABLE_SLOTS, row_texel, table_descriptor};
pub(crate) use row::{PlacementRow, TABLE_FORMAT};
pub use texture::GpuPlacementTable;
pub(crate) use write::write_row;
