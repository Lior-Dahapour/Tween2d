//! [`RangeAllocator`]: many entities' data in one GPU buffer.

use core::{any::type_name, fmt, marker::PhantomData};
use std::borrow::Cow;

use bevy_ecs::entity::Entity;
use bevy_render::{
    render_resource::{Buffer, BufferUsages},
    renderer::{RenderDevice, RenderQueue},
    slab_allocator::{SlabAllocator, SlabAllocatorSettings, SlabItem, SlabItemLayout},
};
use bytemuck::Pod;
use offset_allocator::ext::min_allocator_size;

/// Many entities' `T`s in one GPU buffer, each entity's in its own range.
///
/// The CPU keeps only who has which range. The buffer grows as needed, and a range never moves
/// while its entity keeps it, so its start can be remembered.
pub struct RangeAllocator<T: Pod> {
    slabs: SlabAllocator<Item<T>>,
    layout: Layout,
    settings: SlabAllocatorSettings,
}

impl<T: Pod> RangeAllocator<T> {
    /// An empty allocator for buffers used as `usages`.
    pub fn new(device: &RenderDevice, usages: BufferUsages) -> Self {
        // the GPU copies whole 4-byte words
        const { assert!(size_of::<T>() > 0 && size_of::<T>().is_multiple_of(4)) }
        let limits = device.limits();
        let mut settings = SlabAllocatorSettings::default();
        settings.max_slab_size = settings.max_slab_size.min(limits.max_buffer_size);
        if usages.contains(BufferUsages::STORAGE) {
            let max = limits.max_storage_buffer_binding_size;
            settings.max_slab_size = settings.max_slab_size.min(max);
        }
        Self {
            slabs: SlabAllocator::new(),
            layout: Layout {
                size: size_of::<T>() as u64,
                usages,
            },
            settings,
        }
    }

    /// Gives each entity a range and writes its data there, in place of what it had; an entity
    /// without data gets no range.
    ///
    /// Pass everyone who changed at once: the buffer then grows at most once. Each entity must come
    /// once, else its data can run over its neighbor's.
    pub fn insert<'a>(
        &mut self,
        items: impl Iterator<Item = (Entity, &'a [T])> + Clone,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) {
        let empty = items.clone().filter(|(_, data)| data.is_empty());
        self.free(empty.map(|(entity, _)| entity));

        let filled = items.filter(|(_, data)| !data.is_empty());
        let mut stage = self.slabs.stage_allocation();
        for (entity, data) in filled.clone() {
            let count = u32::try_from(data.len()).expect("a GPU buffer holds less than u32::MAX");
            // rounded up to a size the allocator groups gaps by, at most 1/8 more: it can't find
            // a gap of any other size again for data that fits it exactly
            let bytes = u64::from(min_allocator_size(count)) * self.layout.size;
            stage.allocate(&entity, bytes, self.layout, &self.settings);
        }
        stage.commit(device, queue);
        // ranges stay where they are when the buffer grows, so nobody needs this list
        self.slabs.clear_displaced_keys();

        for (entity, data) in filled {
            let bytes: &[u8] = bytemuck::cast_slice(data);
            let fill = |mut out: wgpu_types::WriteOnly<[u8]>| out.copy_from_slice(bytes);
            self.slabs
                .copy_element_data(&entity, bytes.len(), fill, device, queue);
        }
    }

    /// Gives back the ranges of `entities`; one without a range is skipped.
    pub fn free(&mut self, entities: impl Iterator<Item = Entity>) {
        let mut stage = self.slabs.stage_deallocation();
        for entity in entities {
            stage.free(&entity);
        }
        stage.commit();
    }

    /// The buffer `entity`'s data is in, and where it starts there, in `T`s; `None` if it has none.
    ///
    /// Everyone shares one buffer until it reaches this GPU's limit; then a second one starts.
    /// This is a hash lookup: remember the start instead of asking every frame.
    pub fn get(&self, entity: Entity) -> Option<(&Buffer, u32)> {
        let slab = *self.slabs.key_to_slab.get(&entity)?;
        let slice = self.slabs.slab_allocation_slice(&entity, slab)?;
        Some((slice.buffer, slice.range.start))
    }

    /// All its buffers: one, until it reaches this GPU's limit.
    pub fn buffers(&self) -> impl Iterator<Item = &Buffer> {
        self.slabs.slabs.values().filter_map(|slab| slab.buffer())
    }
}

impl<T: Pod> fmt::Debug for RangeAllocator<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RangeAllocator")
            .field("item", &type_name::<T>())
            .field("entities", &self.slabs.key_to_slab.len())
            .field("buffers", &self.slabs.slab_count())
            .field("bytes", &self.slabs.slabs_size())
            .finish_non_exhaustive()
    }
}

/// Tells Bevy's allocator that entities are the keys.
struct Item<T>(PhantomData<T>);

impl<T: Pod> SlabItem for Item<T> {
    type Key = Entity;
    type Layout = Layout;

    fn label() -> Cow<'static, str> {
        type_name::<T>().into()
    }
}

/// One `T`, as Bevy's allocator sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Layout {
    size: u64,
    usages: BufferUsages,
}

impl SlabItemLayout for Layout {
    fn size(&self) -> u64 {
        self.size
    }

    fn elements_per_slot(&self) -> u32 {
        1
    }

    fn buffer_usages(&self) -> BufferUsages {
        self.usages
    }
}
