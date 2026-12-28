//! [`upload_skin_images`]: puts the images of loaded skins in the texture array.

use bevy_asset::{AssetEvent, Assets};
use bevy_ecs::{
    message::MessageReader,
    system::{Res, ResMut},
};
use bevy_image::Image;
use bevy_log::warn;
use tween2d_render::GpuImages;
use tween2d_skeleton::SkinTemplate;

/// Uploads the images of each skin that finished loading; on quiet frames it does nothing.
pub fn upload_skin_images(
    mut events: MessageReader<AssetEvent<SkinTemplate>>,
    skins: Res<Assets<SkinTemplate>>,
    mut images: ResMut<Assets<Image>>,
    mut gpu_images: ResMut<GpuImages>,
) {
    for event in events.read() {
        let AssetEvent::LoadedWithDependencies { id } = event else {
            continue;
        };
        // dropped since it loaded
        let Some(skin) = skins.get(*id) else {
            continue;
        };
        for skin_drawable in skin.drawables() {
            let id = skin_drawable.drawable.image().id();
            // untracked: giving up its pixels is not an edit
            let Some(image) = images.get_mut_untracked(id) else {
                continue;
            };
            if let Err(error) = gpu_images.upload(id, image) {
                warn!("skin {:?} can't draw image {id}: {error}", skin.name());
            }
        }
    }
}
