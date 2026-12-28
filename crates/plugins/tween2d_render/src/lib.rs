//! Tween2d's shared rendering services, used by each plugin's renderer.

mod array;
mod buffer;
mod init;
mod pool;
mod queue;
mod table;

pub use array::{ArrayError, GpuTextureArray, ImageArraySettings, write_image_uploads};
pub use buffer::RangeAllocator;
pub use init::init_gpu_images;
pub use pool::{GpuImageRect, GpuImageSlot, GpuTexturePool, PoolError};
pub use queue::{
    GpuImages, ImageError, ImageUpload, ImageUploads, extract_image_uploads, free_removed_images,
};
pub use table::GpuPlacementTable;
