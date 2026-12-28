//! Skeletons and Bevy's text in one app: their systems must fit in one schedule.
//!
//! AI-generated tests.

use bevy::{
    MinimalPlugins,
    camera::CameraPlugin,
    image::ImagePlugin,
    input::InputPlugin,
    mesh::MeshPlugin,
    sprite::{SpritePlugin, Text2d},
    text::TextPlugin,
    transform::TransformPlugin,
    ui::{UiPlugin, widget::Text},
    window::WindowPlugin,
};
use bevy_app::App;
use bevy_asset::AssetPlugin;
use tween2d_bevy::SkeletonPlugin;

#[test]
fn skeletons_run_next_to_bevy_s_text() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        InputPlugin,
        WindowPlugin::default(),
        ImagePlugin::default(),
        MeshPlugin,
        CameraPlugin,
        TextPlugin,
        SpritePlugin,
        UiPlugin,
        SkeletonPlugin,
    ));
    app.world_mut().spawn(Text2d::new("in the world"));
    app.world_mut().spawn(Text::new("on the screen"));
    app.update();
}
