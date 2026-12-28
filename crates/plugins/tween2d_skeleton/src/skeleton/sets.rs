//! [`SkeletonSystems`]: the order skeleton systems run in each frame.

use bevy_ecs::schedule::SystemSet;

/// Skeleton system sets: `Init`, `Animate`, `World` run in this order, `Drawables` after `Init`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkeletonSystems {
    /// Makes skeletons whose rig is loaded.
    Init,
    /// Works out what slots show, after Bevy's `AssetEventSystems`.
    Drawables,
    /// Writes local poses: user code, on top of what Bevy's `animate_targets` just wrote.
    Animate,
    /// Computes world transforms.
    World,
}
