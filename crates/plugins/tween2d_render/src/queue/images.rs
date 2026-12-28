//! [`GpuImages`]: the main world's side of the texture array.

use bevy_asset::{AssetId, RenderAssetUsages};
use bevy_ecs::resource::Resource;
use bevy_image::Image;
use bevy_math::UVec2;
use bevy_platform::collections::HashMap;
use thiserror::Error;

use super::ImageUpload;
use crate::{
    GpuImageRect, GpuImageSlot, GpuTexturePool, ImageArraySettings, PoolError,
    array::{BYTES_PER_TEXEL, FORMAT},
    table::TABLE_SLOTS,
};

/// Image error for [`GpuImages`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImageError {
    /// The pool has no place for it.
    #[error(transparent)]
    Pool(#[from] PoolError),
    /// The image's format is not the array's.
    #[error("its format is not {FORMAT:?}")]
    Format,
    /// The image's pixels are not in main memory.
    #[error("its pixels are gone; load it with RenderAssetUsages::MAIN_WORLD")]
    NoPixels,
    /// The pixels do not match the size.
    #[error("a {size} image needs {expected} bytes, got {actual}")]
    Pixels {
        /// The image's size.
        size: UVec2,
        /// Bytes its size needs.
        expected: usize,
        /// Bytes it was given.
        actual: usize,
    },
    /// Every row of the placement table is taken.
    #[error("the placement table is full at {slots} images")]
    TableFull {
        /// Rows the table has.
        slots: usize,
    },
}

/// The texture array's pool, and the uploads not yet sent to the render world.
#[derive(Resource, Debug)]
pub struct GpuImages {
    pool: GpuTexturePool,
    /// Bevy's images that are in the array.
    slots: HashMap<AssetId<Image>, GpuImageSlot>,
    pub(super) uploads: Vec<ImageUpload>,
}

impl GpuImages {
    /// Images for the array `settings` describe.
    ///
    /// # Panics
    ///
    /// If `layer_size` is 0 or above 65,535.
    pub fn new(settings: ImageArraySettings) -> Self {
        Self {
            pool: GpuTexturePool::new(settings.layer_size, settings.layers),
            slots: HashMap::new(),
            uploads: Vec::new(),
        }
    }

    // TODO: an image edited after its upload keeps its old pixels.
    /// Places `image` and queues its pixels for upload; an image already in the array stays.
    ///
    /// An image only the main world uses gives up its pixels and keeps its size.
    ///
    /// # Errors
    ///
    /// [`ImageError`] if its format or pixels can't be used, or there is no place for it.
    pub fn upload(
        &mut self,
        id: AssetId<Image>,
        image: &mut Image,
    ) -> Result<GpuImageSlot, ImageError> {
        if let Some(slot) = self.slot(id) {
            return Ok(slot);
        }
        if image.texture_descriptor.format != FORMAT {
            return Err(ImageError::Format);
        }
        let pixels = if image.asset_usage == RenderAssetUsages::MAIN_WORLD {
            image.data.take()
        } else {
            // Bevy still has to upload it for its own renderer
            image.data.clone()
        };
        let slot = self.alloc(image.size(), pixels.ok_or(ImageError::NoPixels)?)?;
        self.slots.insert(id, slot);
        Ok(slot)
    }

    /// The slot of an [`upload`](Self::upload)ed image; `None` if it isn't in the array.
    ///
    /// A hash lookup: keep the slot instead of asking every frame.
    pub fn slot(&self, id: AssetId<Image>) -> Option<GpuImageSlot> {
        self.slots.get(&id).copied()
    }

    /// Frees the place of `id`, if it was uploaded.
    pub(super) fn forget(&mut self, id: AssetId<Image>) {
        if let Some(slot) = self.slots.remove(&id) {
            self.pool.free(slot);
        }
    }

    /// Places a `size` image and queues its `pixels` for upload.
    ///
    /// # Errors
    ///
    /// [`ImageError`] if `pixels` does not match `size`, the pool has no place for it, or the
    /// placement table is full.
    pub fn alloc(&mut self, size: UVec2, pixels: Vec<u8>) -> Result<GpuImageSlot, ImageError> {
        let expected = (size.x as usize)
            .checked_mul(size.y as usize)
            .and_then(|texels| texels.checked_mul(BYTES_PER_TEXEL));
        // more bytes than a usize holds is far past any layer
        let Some(expected) = expected else {
            let layer_size = self.pool.layer_size();
            return Err(PoolError::TooLarge { size, layer_size }.into());
        };
        if pixels.len() != expected {
            return Err(ImageError::Pixels {
                size,
                expected,
                actual: pixels.len(),
            });
        }
        let slot = self.pool.alloc(size)?;
        // free slots are reused first, so an index past the table means every row is taken
        if slot.index() >= TABLE_SLOTS {
            self.pool.free(slot);
            return Err(ImageError::TableFull { slots: TABLE_SLOTS });
        }
        let rect = self.pool.placement(slot).expect("just allocated");
        self.uploads.push(ImageUpload { slot, rect, pixels });
        Ok(slot)
    }

    /// Where `slot`'s image sits now; `None` if the slot is stale.
    pub fn placement(&self, slot: GpuImageSlot) -> Option<GpuImageRect> {
        self.pool.placement(slot)
    }

    /// Frees `slot`'s place for other images.
    ///
    /// # Panics
    ///
    /// If `slot` is stale.
    pub fn free(&mut self, slot: GpuImageSlot) {
        self.pool.free(slot);
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(size: UVec2) -> Vec<u8> {
        vec![255; size.x as usize * size.y as usize * BYTES_PER_TEXEL]
    }

    #[test]
    fn alloc_queues_the_pixels_where_the_pool_placed_them() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        });
        let size = UVec2::new(10, 4);
        let slot = images.alloc(size, pixels(size)).unwrap();

        let [upload] = images.uploads.as_slice() else {
            panic!("one upload queued");
        };
        assert_eq!(upload.slot, slot);
        assert_eq!(upload.rect, images.pool.placement(slot).unwrap());
        assert_eq!(upload.pixels, pixels(size));
    }

    #[test]
    fn wrong_pixels_are_refused_before_anything_is_placed() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        });
        let size = UVec2::new(10, 4);

        assert_eq!(
            images.alloc(size, vec![0; 3]),
            Err(ImageError::Pixels {
                size,
                expected: 160,
                actual: 3
            })
        );
        assert!(images.uploads.is_empty());
        // the whole layer is still free
        assert!(
            images
                .alloc(UVec2::splat(252), pixels(UVec2::splat(252)))
                .is_ok()
        );
    }

    #[test]
    fn a_size_whose_bytes_overflow_is_too_large() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        });
        let size = UVec2::splat(u32::MAX);

        assert_eq!(
            images.alloc(size, Vec::new()),
            Err(ImageError::Pool(PoolError::TooLarge {
                size,
                layer_size: 256
            }))
        );
        assert!(images.uploads.is_empty());
    }

    #[test]
    fn free_makes_room_without_queuing_anything() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 64,
            layers: 1,
        });
        let size = UVec2::splat(60);
        let slot = images.alloc(size, pixels(size)).unwrap();
        images.uploads.clear();

        images.free(slot);
        assert!(images.uploads.is_empty());
        assert!(images.alloc(size, pixels(size)).is_ok());
    }

    #[test]
    fn past_the_table_alloc_is_refused_until_a_row_is_freed() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 2048,
            layers: 2,
        });
        let size = UVec2::ONE;
        let slots: Vec<_> = (0..TABLE_SLOTS)
            .map(|_| images.alloc(size, pixels(size)).expect("a row is free"))
            .collect();
        let queued = images.uploads.len();

        assert_eq!(
            images.alloc(size, pixels(size)),
            Err(ImageError::TableFull { slots: TABLE_SLOTS })
        );
        assert_eq!(
            images.uploads.len(),
            queued,
            "nothing queued for a refused image"
        );

        images.free(slots[7]);
        let slot = images
            .alloc(size, pixels(size))
            .expect("the freed row is reused");
        assert!(slot.index() < TABLE_SLOTS);
    }
}
