//! The texture array on the GPU, and writing images into it.

mod descriptor;
mod format;
mod pad;
mod settings;
mod texture;
mod write;

pub(crate) use format::{BYTES_PER_TEXEL, FORMAT};
pub use settings::ImageArraySettings;
pub use texture::{ArrayError, GpuTextureArray};
pub use write::write_image_uploads;
