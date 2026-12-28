//! Tween2d for Bevy: the crate a game adds. It has a plugin per feature, and [`Tween2dPlugins`]
//! adds them all.
//!
//! # Examples
//!
//! A character that walks, from the files `tween2d export` writes:
//!
//! ```
//! use bevy::prelude::*;
//! # use bevy_animation::{AnimationPlayer, graph::{AnimationGraph, AnimationGraphHandle}};
//! use tween2d_bevy::prelude::*;
//!
//! fn spawn_hero(
//!     mut commands: Commands,
//!     assets: Res<AssetServer>,
//!     mut graphs: ResMut<Assets<AnimationGraph>>,
//! ) {
//!     let walk = assets.load("skeletons/hero/clips/walk.t2clip");
//!     let (graph, walk) = AnimationGraph::from_clip(walk);
//!     let mut player = AnimationPlayer::default();
//!     player.play(walk).repeat();
//!     commands.spawn((
//!         SkeletonInitial {
//!             rig: assets.load("skeletons/hero/hero.t2skel"),
//!             skins: vec![assets.load("skeletons/hero/skins/body.t2skin")],
//!         },
//!         player,
//!         AnimationGraphHandle(graphs.add(graph)),
//!     ));
//! }
//! # let mut app = App::new();
//! # app.add_plugins((MinimalPlugins, AssetPlugin::default(), Tween2dPlugins))
//! #     .add_systems(Startup, spawn_hero);
//! # app.update();
//! ```

mod plugins;
pub mod prelude;
#[cfg(feature = "render")]
mod render;
mod skeleton;
#[cfg(feature = "render")]
mod skeleton_render;

pub use plugins::Tween2dPlugins;
#[cfg(feature = "render")]
pub use render::Tween2dRenderPlugin;
pub use skeleton::SkeletonPlugin;
#[cfg(feature = "render")]
pub use skeleton_render::SkeletonRenderPlugin;
