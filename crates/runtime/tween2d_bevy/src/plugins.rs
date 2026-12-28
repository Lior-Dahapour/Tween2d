//! [`Tween2dPlugins`]: all of Tween2d in one line.

use bevy_app::plugin_group;

plugin_group! {
    /// Every Tween2d plugin whose feature is on; add it after Bevy's `DefaultPlugins`.
    pub struct Tween2dPlugins {
        crate:::SkeletonPlugin,
        // the images first: without them `SkeletonRenderPlugin` adds nothing
        #[cfg(feature = "render")]
        crate:::Tween2dRenderPlugin,
        #[cfg(feature = "render")]
        crate:::SkeletonRenderPlugin,
    }
}
