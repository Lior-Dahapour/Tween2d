//! [`Tween2dRenderPlugin`] in an app without a renderer.
//!
//! AI-generated tests.
#![cfg(feature = "render")]

use bevy_app::App;
use tween2d_bevy::Tween2dRenderPlugin;
use tween2d_render::GpuImages;

#[test]
fn without_a_renderer_there_are_no_images_to_pile_up() {
    let mut app = App::new();
    app.add_plugins(Tween2dRenderPlugin::default());
    app.update();

    assert!(app.world().get_resource::<GpuImages>().is_none());
}
