//! [`Skeleton`]: a skeleton entity's template.

use bevy_asset::Handle;
use bevy_ecs::{component::Component, reflect::ReflectComponent};
use bevy_reflect::Reflect;

use super::{SkeletonBones, SkeletonTemplate};
use crate::SkeletonSkins;

/// A skeleton entity whose template is loaded and bones are filled; spawn a
/// [`SkeletonInitial`](super::SkeletonInitial) to get one.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
#[require(SkeletonBones, SkeletonSkins)]
pub struct Skeleton {
    template: Handle<SkeletonTemplate>,
}

impl Skeleton {
    /// A skeleton of `template`, which is loaded.
    pub(super) fn new(template: Handle<SkeletonTemplate>) -> Self {
        Self { template }
    }

    /// Its template.
    pub fn template(&self) -> &Handle<SkeletonTemplate> {
        &self.template
    }
}
