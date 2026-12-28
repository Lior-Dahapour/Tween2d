//! [`GpuImageSlot`]: a stable id for one image in the pool.

/// One image in the pool; stays the same when the image moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpuImageSlot {
    index: u32,
    generation: u32,
}

impl GpuImageSlot {
    pub(super) const fn new(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    /// Its row in the placement table.
    pub fn index(self) -> usize {
        self.index as usize
    }

    pub(super) const fn generation(self) -> u32 {
        self.generation
    }
}
