//! [`GpuTexturePool`]: packs images into the layers of a texture array.

use core::fmt;

use bevy_math::UVec2;
use etagere::{AllocId, AtlasAllocator, size2};
use thiserror::Error;

use super::{GpuImageRect, GpuImageSlot};

/// Texels around each image, copies of its edge, so drawing its border never picks up a neighbor.
pub(crate) const PADDING: u32 = 2;

/// Image pool error for [`GpuTexturePool::alloc`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PoolError {
    /// The image has no texels.
    #[error("the image is empty")]
    Empty,
    /// The image and its padding are bigger than a layer.
    #[error("a {size} image does not fit in a {layer_size} texel layer")]
    TooLarge {
        /// The image's size.
        size: UVec2,
        /// The pool's layer size.
        layer_size: u32,
    },
    /// No layer has room left.
    #[error("no layer has room for a {0} image")]
    Full(UVec2),
}

/// Packs images into a fixed number of square layers and hands out stable slots.
pub struct GpuTexturePool {
    layer_size: u32,
    layers: Vec<AtlasAllocator>,
    slots: Vec<Slot>,
    free_slots: Vec<u32>,
}

impl fmt::Debug for GpuTexturePool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuTexturePool")
            .field("layer_size", &self.layer_size)
            .field("layers", &self.layers.len())
            .field("images", &(self.slots.len() - self.free_slots.len()))
            .finish()
    }
}

/// One row of the slot table.
#[derive(Debug, Clone, Copy)]
struct Slot {
    generation: u32,
    image: Option<SlotImage>,
}

/// The image a used slot holds.
#[derive(Debug, Clone, Copy)]
struct SlotImage {
    alloc: AllocId,
    placement: GpuImageRect,
}

impl GpuTexturePool {
    /// A pool of `layers` layers, each `layer_size` texels square.
    ///
    /// # Panics
    ///
    /// If `layer_size` is 0 or above 65,535, the most `etagere` packs.
    pub fn new(layer_size: u32, layers: u32) -> Self {
        assert!(
            (1..=u32::from(u16::MAX)).contains(&layer_size),
            "a layer is 1 to 65,535 texels wide"
        );
        let side = i32::try_from(layer_size).expect("checked above");
        Self {
            layer_size,
            layers: (0..layers)
                .map(|_| AtlasAllocator::new(size2(side, side)))
                .collect(),
            slots: Vec::new(),
            free_slots: Vec::new(),
        }
    }

    /// Finds room for a `size` image and gives it a slot.
    ///
    /// # Errors
    ///
    /// [`PoolError`] if the image is empty, bigger than a layer, or no layer has room.
    pub fn alloc(&mut self, size: UVec2) -> Result<GpuImageSlot, PoolError> {
        if size.x == 0 || size.y == 0 {
            return Err(PoolError::Empty);
        }
        // saturating: a huge size stays too large instead of wrapping to a small one
        let padded = size.saturating_add(UVec2::splat(2 * PADDING));
        if padded.x > self.layer_size || padded.y > self.layer_size {
            return Err(PoolError::TooLarge {
                size,
                layer_size: self.layer_size,
            });
        }
        let request = size2(
            i32::try_from(padded.x).expect("at most a layer wide"),
            i32::try_from(padded.y).expect("at most a layer high"),
        );
        let (layer, allocation) = self
            .layers
            .iter_mut()
            .enumerate()
            .find_map(|(layer, allocator)| Some((layer, allocator.allocate(request)?)))
            .ok_or(PoolError::Full(size))?;
        let corner = allocation.rectangle.min;
        let placement = GpuImageRect {
            layer: u32::try_from(layer).expect("layer count is a u32"),
            min: UVec2::new(
                u32::try_from(corner.x).expect("etagere places inside the layer"),
                u32::try_from(corner.y).expect("etagere places inside the layer"),
            ) + PADDING,
            size,
        };
        let image = Some(SlotImage {
            alloc: allocation.id,
            placement,
        });
        Ok(match self.free_slots.pop() {
            Some(index) => {
                let slot = &mut self.slots[index as usize];
                slot.image = image;
                GpuImageSlot::new(index, slot.generation)
            }
            None => {
                let index = u32::try_from(self.slots.len()).expect("fewer than 4 billion images");
                self.slots.push(Slot {
                    generation: 0,
                    image,
                });
                GpuImageSlot::new(index, 0)
            }
        })
    }

    /// Frees `slot`'s rectangle; the slot goes stale.
    ///
    /// # Panics
    ///
    /// If `slot` is stale: freed already, or from another pool.
    pub fn free(&mut self, slot: GpuImageSlot) {
        let entry = self
            .slots
            .get_mut(slot.index())
            .filter(|entry| entry.generation == slot.generation())
            .expect("a slot is freed once, by its own pool");
        let image = entry.image.take().expect("a live slot holds an image");
        entry.generation = entry.generation.wrapping_add(1);
        self.layers[image.placement.layer as usize].deallocate(image.alloc);
        self.free_slots
            .push(u32::try_from(slot.index()).expect("came from a u32"));
    }

    /// Where `slot`'s image sits now; `None` if the slot is stale.
    pub fn placement(&self, slot: GpuImageSlot) -> Option<GpuImageRect> {
        let entry = self.slots.get(slot.index())?;
        (entry.generation == slot.generation())
            .then_some(entry.image?)
            .map(|image| image.placement)
    }

    /// Each layer's side, in texels.
    pub fn layer_size(&self) -> u32 {
        self.layer_size
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// A layer that holds exactly one 60 × 60 image with its padding.
    const SMALL_LAYER: u32 = 60 + 2 * PADDING;

    fn padded_rect(placement: GpuImageRect) -> (UVec2, UVec2) {
        (
            placement.min - PADDING,
            placement.min + placement.size + PADDING,
        )
    }

    #[test]
    fn a_placement_keeps_its_size_and_its_padding_inside_the_layer() {
        let mut pool = GpuTexturePool::new(256, 1);
        let slot = pool.alloc(UVec2::new(100, 40)).unwrap();
        let placement = pool.placement(slot).unwrap();

        assert_eq!(placement.size, UVec2::new(100, 40));
        let max = placement.min + placement.size + PADDING;
        assert!(placement.min.cmpge(UVec2::splat(PADDING)).all());
        assert!(max.cmple(UVec2::splat(256)).all());
    }

    #[test]
    fn images_never_overlap_with_their_padding() {
        let mut pool = GpuTexturePool::new(512, 2);
        // varied sizes from a fixed sequence, so the test is repeatable
        let mut seed = 7u32;
        let mut placements = Vec::new();
        for _ in 0..200 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let size = UVec2::new(8 + (seed >> 8) % 90, 8 + (seed >> 20) % 90);
            if let Ok(slot) = pool.alloc(size) {
                placements.push(pool.placement(slot).unwrap());
            }
        }
        assert!(placements.len() > 50, "the pool packs a fair number");

        for (i, a) in placements.iter().enumerate() {
            for b in &placements[i + 1..] {
                if a.layer != b.layer {
                    continue;
                }
                let ((a_min, a_max), (b_min, b_max)) = (padded_rect(*a), padded_rect(*b));
                let apart = a_max.x <= b_min.x
                    || b_max.x <= a_min.x
                    || a_max.y <= b_min.y
                    || b_max.y <= a_min.y;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn images_spill_into_the_next_layer_until_all_are_full() {
        let mut pool = GpuTexturePool::new(SMALL_LAYER, 2);
        let first = pool.alloc(UVec2::splat(60)).unwrap();
        let second = pool.alloc(UVec2::splat(60)).unwrap();

        assert_eq!(pool.placement(first).unwrap().layer, 0);
        assert_eq!(pool.placement(second).unwrap().layer, 1);
        assert_eq!(
            pool.alloc(UVec2::splat(60)),
            Err(PoolError::Full(UVec2::splat(60)))
        );
    }

    #[test]
    fn freed_room_is_used_again() {
        let mut pool = GpuTexturePool::new(SMALL_LAYER, 1);
        let slot = pool.alloc(UVec2::splat(60)).unwrap();
        assert!(pool.alloc(UVec2::splat(60)).is_err());

        pool.free(slot);
        assert!(pool.alloc(UVec2::splat(60)).is_ok());
    }

    #[test]
    fn a_freed_slot_goes_stale_while_its_row_is_reused() {
        let mut pool = GpuTexturePool::new(256, 1);
        let old = pool.alloc(UVec2::splat(10)).unwrap();
        pool.free(old);
        let new = pool.alloc(UVec2::splat(10)).unwrap();

        assert_eq!(new.index(), old.index());
        assert_ne!(new, old);
        assert!(pool.placement(old).is_none());
        assert!(pool.placement(new).is_some());
    }

    #[test]
    fn empty_and_oversized_images_are_refused() {
        let mut pool = GpuTexturePool::new(SMALL_LAYER, 1);

        assert_eq!(pool.alloc(UVec2::new(0, 10)), Err(PoolError::Empty));
        assert_eq!(
            pool.alloc(UVec2::new(61, 10)),
            Err(PoolError::TooLarge {
                size: UVec2::new(61, 10),
                layer_size: SMALL_LAYER
            })
        );
    }

    #[test]
    fn a_size_near_the_u32_limit_is_too_large_not_wrapped() {
        let mut pool = GpuTexturePool::new(SMALL_LAYER, 1);
        let size = UVec2::new(u32::MAX - 1, 1);

        assert_eq!(
            pool.alloc(size),
            Err(PoolError::TooLarge {
                size,
                layer_size: SMALL_LAYER
            })
        );
    }

    #[test]
    #[should_panic(expected = "a slot is freed once")]
    fn freeing_a_slot_twice_panics() {
        let mut pool = GpuTexturePool::new(256, 1);
        let slot = pool.alloc(UVec2::splat(10)).unwrap();
        pool.free(slot);
        pool.free(slot);
    }
}
