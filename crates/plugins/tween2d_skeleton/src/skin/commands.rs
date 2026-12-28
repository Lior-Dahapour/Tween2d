//! [`SkinCommands`]: equip and unequip skins through commands, as [`SkinChange`] messages.

use bevy_asset::{AssetId, Handle};
use bevy_ecs::{entity::Entity, message::Message, system::EntityCommands, world::World};

use super::SkinTemplate;
use crate::SkeletonInitial;

/// A change to a skeleton's equipped skins; written by [`SkinCommands`], in the order called.
///
/// One message type for both, so an equip and an unequip in the same frame keep their order.
#[derive(Message, Debug, Clone)]
pub enum SkinChange {
    /// Put `skin` on top of `entity`'s skins.
    Equip {
        /// The skeleton entity.
        entity: Entity,
        /// The skin; it may still be loading.
        skin: Handle<SkinTemplate>,
    },
    /// Take `skin` off `entity`.
    Unequip {
        /// The skeleton entity.
        entity: Entity,
        /// The skin.
        skin: AssetId<SkinTemplate>,
    },
}

/// Equips and unequips skins on a skeleton entity; they show once loaded, without waiting.
///
/// While its rig is still loading, they change the skins it starts with.
///
/// Call these from `Update` or earlier: they apply at the end of the schedule, before the
/// skeleton systems in `PostUpdate`.
///
/// # Examples
///
/// ```
/// use bevy_asset::Handle;
/// use bevy_ecs::{entity::Entity, system::Commands};
/// use tween2d_skeleton::{SkinCommands, SkinTemplate};
///
/// fn dress(commands: &mut Commands, hero: Entity, base: Handle<SkinTemplate>, helmet: Handle<SkinTemplate>) {
///     commands
///         .entity(hero)
///         .equip_skin(base)
///         .equip_skin(helmet.clone())
///         .unequip_skin(helmet.id());
/// }
/// ```
pub trait SkinCommands {
    /// Puts `skin` on top of this skeleton's skins; a skin already equipped moves to the top.
    fn equip_skin(&mut self, skin: Handle<SkinTemplate>) -> &mut Self;

    /// Takes `skin` off this skeleton; nothing happens if it isn't equipped.
    fn unequip_skin(&mut self, skin: AssetId<SkinTemplate>) -> &mut Self;
}

impl SkinCommands for EntityCommands<'_> {
    fn equip_skin(&mut self, skin: Handle<SkinTemplate>) -> &mut Self {
        let entity = self.id();
        self.commands().queue(move |world: &mut World| {
            if let Some(mut initial) = world.get_mut::<SkeletonInitial>(entity) {
                initial.skins.retain(|equipped| *equipped != skin);
                initial.skins.push(skin);
            } else {
                world.write_message(SkinChange::Equip { entity, skin });
            }
        });
        self
    }

    fn unequip_skin(&mut self, skin: AssetId<SkinTemplate>) -> &mut Self {
        let entity = self.id();
        self.commands().queue(move |world: &mut World| {
            if let Some(mut initial) = world.get_mut::<SkeletonInitial>(entity) {
                initial.skins.retain(|equipped| equipped.id() != skin);
            } else {
                world.write_message(SkinChange::Unequip { entity, skin });
            }
        });
        self
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_ecs::{message::Messages, world::World};
    use uuid::Uuid;

    use super::*;

    fn skin(n: u128) -> Handle<SkinTemplate> {
        Handle::from(Uuid::from_u128(n))
    }

    #[test]
    fn commands_write_their_changes_in_call_order() {
        let mut world = World::new();
        world.init_resource::<Messages<SkinChange>>();
        let hero = world.spawn_empty().id();

        let mut commands = world.commands();
        commands
            .entity(hero)
            .equip_skin(skin(1))
            .unequip_skin(skin(1).id())
            .equip_skin(skin(2));
        world.flush();

        let changes: Vec<_> = world
            .resource_mut::<Messages<SkinChange>>()
            .drain()
            .map(|change| match change {
                SkinChange::Equip { entity, skin } => (entity, true, skin.id()),
                SkinChange::Unequip { entity, skin } => (entity, false, skin),
            })
            .collect();
        assert_eq!(
            changes,
            [
                (hero, true, skin(1).id()),
                (hero, false, skin(1).id()),
                (hero, true, skin(2).id()),
            ]
        );
    }
}
