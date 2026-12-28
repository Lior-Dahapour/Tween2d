//! [`SkeletonInitial`]: what a skeleton is spawned from, until its rig is loaded.

use bevy_animation::{AnimatedBy, AnimationTargetId};
use bevy_asset::{AssetId, Assets, Handle};
use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    lifecycle::RemovedComponents,
    message::MessageWriter,
    query::Changed,
    reflect::ReflectComponent,
    system::{Commands, Local, Query, Res},
    template::FromTemplate,
};
use bevy_math::Affine2;
use bevy_platform::collections::HashMap;
use bevy_reflect::Reflect;

use super::{BonePose, Skeleton, SkeletonBones, SkeletonTemplate};
use crate::{SkinChange, SkinTemplate};

/// Spawn this to make a skeleton: once `rig` is loaded, [`Skeleton`] takes its place.
#[derive(Component, Debug, Clone, Reflect, FromTemplate)]
#[reflect(Component)]
#[component(storage = "SparseSet")]
pub struct SkeletonInitial {
    /// The skeleton template to make it from.
    pub rig: Handle<SkeletonTemplate>,
    /// The skins it starts with, bottom to top; they may still be loading.
    #[template(built_in)]
    pub skins: Vec<Handle<SkinTemplate>>,
}

// TODO: a `SkeletonInitial` on a living skeleton must leave it like a new one: today its old tag
// (`AnimationTargetId`), skins and drawables stay. Clear them here, then equip the new skins.
// TODO: a loaded rig that is modified doesn't reach the skeletons made from it.
/// Turns each [`SkeletonInitial`] whose rig is loaded into a [`Skeleton`] wearing its skins.
///
/// `pending` holds the others by rig, so a frame only looks up the rigs still loading.
pub fn init_skeletons(
    mut commands: Commands,
    changed: Query<(Entity, &SkeletonInitial), Changed<SkeletonInitial>>,
    mut removed: RemovedComponents<SkeletonInitial>,
    initials: Query<&SkeletonInitial>,
    templates: Res<Assets<SkeletonTemplate>>,
    mut skin_changes: MessageWriter<SkinChange>,
    mut pending: Local<HashMap<AssetId<SkeletonTemplate>, EntityHashSet>>,
) {
    // despawned while waiting: its rig may never load, so don't wait for that to forget it
    for entity in removed.read() {
        forget(&mut pending, entity);
    }
    for (entity, initial) in &changed {
        // it may have waited for another rig
        forget(&mut pending, entity);
        pending.entry(initial.rig.id()).or_default().insert(entity);
    }

    pending.retain(|&rig, entities| {
        let Some(template) = templates.get(rig) else {
            return true;
        };
        for &entity in entities.iter() {
            let Ok(initial) = initials.get(entity) else {
                continue;
            };
            // try: another system may despawn it before these apply; remove first, or a skin
            // equipped by an observer of `Skeleton` would go into the old `SkeletonInitial`
            commands
                .entity(entity)
                .try_remove::<SkeletonInitial>()
                .try_insert((Skeleton::new(initial.rig.clone()), setup_bones(template)))
                // a player on the skeleton itself, unless the game chose another
                .try_insert_if_new((AnimationTargetId(template.id()), AnimatedBy(entity)));
            skin_changes.write_batch(initial.skins.iter().map(|skin| SkinChange::Equip {
                entity,
                skin: skin.clone(),
            }));
        }
        false
    });
}

/// Stops `entity` waiting for any rig.
fn forget(pending: &mut HashMap<AssetId<SkeletonTemplate>, EntityHashSet>, entity: Entity) {
    pending.retain(|_, entities| {
        entities.remove(&entity);
        !entities.is_empty()
    });
}

/// `template`'s bones and visible slots in its setup pose.
fn setup_bones(template: &SkeletonTemplate) -> SkeletonBones {
    let bones = template
        .bones()
        .iter()
        .map(|bone| BonePose {
            parent: bone.parent,
            local: bone.setup,
            world: Affine2::IDENTITY,
        })
        .collect();
    SkeletonBones {
        bones,
        visible: template.setup_visible(),
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_color::LinearRgba;
    use bevy_ecs::{message::Messages, system::SystemState, world::World};
    use tween2d_core::Transform2d;

    use super::*;

    type Params = (
        Commands<'static, 'static>,
        Query<'static, 'static, (Entity, &'static SkeletonInitial), Changed<SkeletonInitial>>,
        RemovedComponents<'static, 'static, SkeletonInitial>,
        Query<'static, 'static, &'static SkeletonInitial>,
        Res<'static, Assets<SkeletonTemplate>>,
        MessageWriter<'static, SkinChange>,
        Local<'static, HashMap<AssetId<SkeletonTemplate>, EntityHashSet>>,
    );

    /// Runs the system once; returns how many skeletons wait for each rig after it.
    fn run(world: &mut World, state: &mut SystemState<Params>) -> Vec<usize> {
        let (commands, changed, removed, initials, templates, skins, pending) =
            state.get_mut(world).unwrap();
        init_skeletons(
            commands, changed, removed, initials, templates, skins, pending,
        );
        state.apply(world);
        let (.., pending) = state.get_mut(world).unwrap();
        pending.values().map(|waiting| waiting.len()).collect()
    }

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<Assets<SkeletonTemplate>>();
        world.init_resource::<Messages<SkinChange>>();
        world
    }

    fn initial(world: &World) -> SkeletonInitial {
        SkeletonInitial {
            rig: world
                .resource::<Assets<SkeletonTemplate>>()
                .reserve_handle(),
            skins: Vec::new(),
        }
    }

    #[test]
    fn a_new_skeleton_s_hidden_slots_are_not_visible() {
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("sheath", "hip", LinearRgba::WHITE)
            .add_slot("sword", "hip", LinearRgba::WHITE)
            .hidden()
            .build()
            .expect("the rig is valid");
        let bones = setup_bones(&rig);
        let visible = ["sheath", "sword"].map(|slot| {
            let slot = rig.find_slot(slot).expect("in the rig");
            bones.is_visible(slot)
        });
        assert_eq!(visible, [true, false]);
    }

    #[test]
    fn a_skeleton_despawned_before_its_rig_loads_is_forgotten() {
        let mut world = world();
        let mut state = SystemState::new(&mut world);
        let initial = initial(&world);
        let gone = world.spawn(initial.clone()).id();
        world.spawn(initial);
        assert_eq!(run(&mut world, &mut state), [2]);

        world.despawn(gone);
        assert_eq!(run(&mut world, &mut state), [1]);
    }

    #[test]
    fn a_rig_swapped_before_it_loads_is_forgotten() {
        let mut world = world();
        let mut state = SystemState::new(&mut world);
        let (first, second) = (initial(&world), initial(&world));
        let skeleton = world.spawn(first).id();
        assert_eq!(run(&mut world, &mut state), [1]);

        world.entity_mut(skeleton).insert(second);
        assert_eq!(run(&mut world, &mut state), [1]);
    }
}
