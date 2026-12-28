//! What each skeleton shows, sent to the GPU only when it changes.

mod allocator;
mod geometry;
mod images;
mod render_world;
mod row;
mod ticket;
mod uploads;
mod vertex;

pub use allocator::{SkeletonAllocator, SkeletonBuffers, SkeletonRanges};
pub use geometry::{GeometryError, SkeletonGeometry};
pub use images::upload_skin_images;
pub use render_world::{extract_skeleton_uploads, init_skeleton_allocator, write_skeleton_uploads};
pub use row::SlotRow;
pub use ticket::SkeletonTicket;
pub use uploads::{SkeletonUpload, SkeletonUploads, build_skeleton_uploads};
pub use vertex::SkeletonVertex;
