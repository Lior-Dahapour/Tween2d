//! Clips: the keys that turn and move a skeleton's bones and show its slots.

mod find;
mod load;
mod tables;

pub use find::{clip_names, find_clip};
pub use load::load_clip;
pub(crate) use tables::TABLES;
