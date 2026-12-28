//! [`free_removed_images`]: makes room when an image is gone.

use bevy_asset::AssetEvent;
use bevy_ecs::{message::MessageReader, system::ResMut};
use bevy_image::Image;

use super::GpuImages;

/// Frees the place of each uploaded image Bevy removed: its last handle was dropped.
pub fn free_removed_images(
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<GpuImages>,
) {
    for event in events.read() {
        if let AssetEvent::Removed { id } = event {
            images.forget(*id);
        }
    }
}
