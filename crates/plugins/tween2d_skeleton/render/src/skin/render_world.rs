//! The render world's side: takes the [`SkeletonUploads`] and puts them on the GPU.

use bevy_ecs::system::{Commands, Res, ResMut};
use bevy_render::{
    MainWorld,
    renderer::{RenderDevice, RenderQueue},
};

use super::{SkeletonAllocator, SkeletonUploads};

/// Adds an empty [`SkeletonAllocator`] once there is a GPU.
pub fn init_skeleton_allocator(mut commands: Commands, device: Res<RenderDevice>) {
    commands.insert_resource(SkeletonAllocator::new(&device));
}

// TODO: after a lost GPU everything must be uploaded again; the images can't be, their pixels are
// gone. `SkeletonPoses` needs new buffers too.
// TODO: a frame Bevy extracts but doesn't render, after a GPU error, loses its uploads.
/// Trades last frame's lists, emptied, for the main world's new ones.
pub fn extract_skeleton_uploads(mut main: ResMut<MainWorld>, mut uploads: ResMut<SkeletonUploads>) {
    uploads.clear();
    // read first: a quiet frame marks nothing changed in the main world
    if main
        .get_resource::<SkeletonUploads>()
        .is_none_or(SkeletonUploads::is_empty)
    {
        return;
    }
    core::mem::swap(&mut *uploads, &mut *main.resource_mut::<SkeletonUploads>());
}

/// Frees the skeletons that are gone and puts the changed ones on the GPU.
pub fn write_skeleton_uploads(
    mut uploads: ResMut<SkeletonUploads>,
    mut allocator: ResMut<SkeletonAllocator>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if uploads.is_empty() {
        return;
    }
    allocator.free(uploads.removed.iter().copied());
    allocator.insert(&mut uploads, &device, &queue);
}
