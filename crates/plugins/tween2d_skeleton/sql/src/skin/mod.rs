//! Skins: the images they show in a skeleton's slots.

mod find;
mod image;
mod load;
mod mesh;
mod tables;

pub use find::{find_skin, skins_of};
pub use image::{images_of, load_image};
pub use load::load_skin;
pub(crate) use tables::TABLES;
