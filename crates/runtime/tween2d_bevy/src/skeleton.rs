//! [`SkeletonPlugin`]: skeletons in a Bevy app.

use bevy_animation::{AnimationPlugin, animate_targets};
use bevy_app::{App, Plugin, PostUpdate};
use bevy_asset::{AssetApp, AssetEventSystems};
use bevy_ecs::schedule::IntoScheduleConfigs;
use tween2d_skeleton::{
    SkeletonInitial, SkeletonSystems, SkeletonTemplate, SkinChange, SkinTemplate, init_skeletons,
    unequip_on_remove, update_skeleton_drawables, update_world_transforms,
};
#[cfg(feature = "assets")]
use tween2d_skeleton_asset::{ClipLoader, SkeletonLoader, SkinLoader};

/// Adds skeletons, and Bevy's `AnimationPlugin` if it is missing; needs `AssetPlugin` and
/// `TimePlugin`, so add it after `DefaultPlugins`.
///
/// With the `assets` feature, `.t2skel`, `.t2skin` and `.t2clip` files load by their path.
#[derive(Debug, Default)]
pub struct SkeletonPlugin;

impl Plugin for SkeletonPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<AnimationPlugin>() {
            app.add_plugins(AnimationPlugin);
        }
        app.init_asset::<SkeletonTemplate>()
            .init_asset::<SkinTemplate>()
            // scene files find types by name
            .register_asset_reflect::<SkeletonTemplate>()
            .register_asset_reflect::<SkinTemplate>()
            .register_type::<SkeletonInitial>()
            .add_message::<SkinChange>()
            .add_observer(unequip_on_remove)
            .configure_sets(
                PostUpdate,
                (
                    SkeletonSystems::Init,
                    SkeletonSystems::Animate,
                    SkeletonSystems::World,
                )
                    .chain(),
            )
            // a new skeleton is animated the frame it appears, and drawn where its clips put it
            .configure_sets(
                PostUpdate,
                (
                    SkeletonSystems::Init.before(animate_targets),
                    SkeletonSystems::Animate.after(animate_targets),
                ),
            )
            // a set of its own: Bevy's text runs after animations but before asset events, so
            // `Init` can't wait for those; after `Init`, so a new skeleton's skins show the same frame
            .configure_sets(
                PostUpdate,
                SkeletonSystems::Drawables
                    .after(SkeletonSystems::Init)
                    .after(AssetEventSystems),
            )
            .add_systems(
                PostUpdate,
                (
                    init_skeletons.in_set(SkeletonSystems::Init),
                    update_skeleton_drawables.in_set(SkeletonSystems::Drawables),
                    update_world_transforms.in_set(SkeletonSystems::World),
                ),
            );
        #[cfg(feature = "assets")]
        app.init_asset_loader::<SkeletonLoader>()
            .init_asset_loader::<SkinLoader>()
            .init_asset_loader::<ClipLoader>();
    }
}
