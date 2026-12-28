//! [`extract_image_uploads`]: hands queued uploads to the render world.

use bevy_ecs::system::ResMut;
use bevy_extract::MainWorld;

use super::{GpuImages, ImageUploads};

/// Moves the main world's queued uploads to the end of the render world's.
pub fn extract_image_uploads(mut main: ResMut<MainWorld>, mut uploads: ResMut<ImageUploads>) {
    if main
        .get_resource::<GpuImages>()
        .is_none_or(|images| images.uploads.is_empty())
    {
        return;
    }
    let mut images = main.resource_mut::<GpuImages>();
    uploads.0.append(&mut images.uploads);
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_ecs::{system::RunSystemOnce, world::World};
    use bevy_math::UVec2;

    use super::*;
    use crate::ImageArraySettings;

    /// A render world whose main world holds `images`.
    fn render_world(images: GpuImages) -> World {
        let mut main = MainWorld::default();
        main.insert_resource(images);
        let mut render = World::new();
        render.insert_resource(main);
        render.init_resource::<ImageUploads>();
        render
    }

    fn alloc(images: &mut GpuImages, side: u32) {
        let pixels = vec![0; (side * side * 4) as usize];
        images.alloc(UVec2::splat(side), pixels).unwrap();
    }

    #[test]
    fn uploads_move_to_the_render_world_in_order() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        });
        alloc(&mut images, 10);
        alloc(&mut images, 20);
        let mut render = render_world(images);

        render.run_system_once(extract_image_uploads).unwrap();
        let sides: Vec<u32> = render
            .resource::<ImageUploads>()
            .0
            .iter()
            .map(|u| u.rect.size.x)
            .collect();
        assert_eq!(sides, [10, 20]);
        assert!(
            render
                .resource::<MainWorld>()
                .resource::<GpuImages>()
                .uploads
                .is_empty()
        );
    }

    #[test]
    fn uploads_not_yet_written_are_kept() {
        let mut images = GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        });
        alloc(&mut images, 10);
        let mut render = render_world(images);
        render.run_system_once(extract_image_uploads).unwrap();

        alloc(
            &mut render
                .resource_mut::<MainWorld>()
                .resource_mut::<GpuImages>(),
            20,
        );
        render.run_system_once(extract_image_uploads).unwrap();
        assert_eq!(render.resource::<ImageUploads>().0.len(), 2);
    }

    #[test]
    fn an_empty_queue_leaves_the_main_world_unchanged() {
        let mut render = render_world(GpuImages::new(ImageArraySettings {
            layer_size: 256,
            layers: 1,
        }));
        let before = render
            .resource::<MainWorld>()
            .get_resource_change_ticks::<GpuImages>()
            .unwrap()
            .changed;
        render.resource_mut::<MainWorld>().increment_change_tick();

        render.run_system_once(extract_image_uploads).unwrap();
        let after = render
            .resource::<MainWorld>()
            .get_resource_change_ticks::<GpuImages>()
            .unwrap()
            .changed;
        assert_eq!(after, before);
    }
}
