//! What a game uses every day, to import next to Bevy's own prelude.
//!
//! # Examples
//!
//! ```
//! use bevy::prelude::*;
//! use tween2d_bevy::prelude::*;
//!
//! fn spawn_hero(mut commands: Commands, assets: Res<AssetServer>) {
//!     commands
//!         .spawn(SkeletonInitial {
//!             rig: assets.load("skeletons/hero/hero.t2skel"),
//!             skins: vec![assets.load("skeletons/hero/skins/body.t2skin")],
//!         })
//!         .equip_skin(assets.load("skeletons/hero/skins/helmet.t2skin"));
//! }
//!
//! fn main() {
//!     let mut app = App::new();
//!     app.add_plugins((MinimalPlugins, AssetPlugin::default(), Tween2dPlugins))
//!         .add_systems(Startup, spawn_hero);
//!     app.update();
//! }
//! ```

pub use tween2d_skeleton::{
    Skeleton, SkeletonBones, SkeletonInitial, SkeletonSystems, SkeletonTemplate, SkinCommands,
    SkinTemplate,
};

pub use crate::{SkeletonPlugin, Tween2dPlugins};
#[cfg(feature = "render")]
pub use crate::{SkeletonRenderPlugin, Tween2dRenderPlugin};
