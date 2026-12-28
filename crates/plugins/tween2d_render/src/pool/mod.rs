//! The image pool: where each image sits in the texture array's layers.

mod rect;
mod slot;
mod texture_pool;

pub use rect::GpuImageRect;
pub use slot::GpuImageSlot;
pub(crate) use texture_pool::PADDING;
pub use texture_pool::{GpuTexturePool, PoolError};
