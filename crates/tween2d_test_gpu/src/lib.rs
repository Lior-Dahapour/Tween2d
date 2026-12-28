//! A GPU for Tween2d's tests, fake or real, without an app.

use core::fmt;

use bevy_platform::future::block_on;
use bevy_render::{
    render_resource::{
        Buffer, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, MapMode, PollType,
    },
    renderer::{RenderDevice, RenderQueue},
};
use bytemuck::Pod;
use wgpu::{
    Backends, DeviceDescriptor, Instance, InstanceDescriptor, Limits, RequestAdapterOptions,
};

/// A device and its queue.
pub struct Gpu {
    /// Creates things on the GPU.
    pub device: RenderDevice,
    /// Sends work to it.
    pub queue: RenderQueue,
}

impl fmt::Debug for Gpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gpu").finish_non_exhaustive()
    }
}

impl Gpu {
    /// wgpu's fake GPU: it stores and copies buffers, and draws nothing. Works on any machine.
    pub fn fake() -> Self {
        Self::new(Backends::NOOP, Limits::default())
    }

    /// The same, but no buffer can be bigger than `bytes`; Bevy's slabs need over 1 MiB.
    pub fn fake_with_max_buffer(bytes: u64) -> Self {
        let limits = Limits {
            max_buffer_size: bytes,
            ..Limits::default()
        };
        Self::new(Backends::NOOP, limits)
    }

    /// This machine's GPU.
    ///
    /// # Panics
    ///
    /// If it has none.
    pub fn real() -> Self {
        Self::new(Backends::PRIMARY, Limits::default())
    }

    fn new(backends: Backends, limits: Limits) -> Self {
        let mut descriptor = InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        descriptor.backend_options.noop.enable = true;
        let instance = Instance::new(descriptor);
        let adapter = block_on(instance.request_adapter(&RequestAdapterOptions::default()))
            .expect("this machine has such a GPU");
        let (device, queue) = block_on(adapter.request_device(&DeviceDescriptor {
            required_limits: limits,
            ..DeviceDescriptor::default()
        }))
        .expect("the GPU gives a device");
        Self {
            device: RenderDevice::from(device),
            queue: RenderQueue::new(queue),
        }
    }

    /// `count` `T`s of `buffer`, from its `start`th one, copied back from the GPU.
    ///
    /// # Panics
    ///
    /// If they are not all inside `buffer`.
    pub fn read<T: Pod>(&self, buffer: &Buffer, start: u32, count: usize) -> Vec<T> {
        let item = size_of::<T>() as u64;
        let size = count as u64 * item;
        let copy = self.device.create_buffer(&BufferDescriptor {
            label: Some("read_back"),
            size,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor { label: None });
        encoder.copy_buffer_to_buffer(buffer, u64::from(start) * item, &copy, 0, size);
        self.queue.submit([encoder.finish()]);
        let slice = copy.slice(..);
        slice.map_async(MapMode::Read, |result| result.expect("the buffer maps"));
        self.device
            .poll(PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let bytes = slice.get_mapped_range().expect("mapped");
        bytemuck::pod_collect_to_vec(&bytes)
    }
}
