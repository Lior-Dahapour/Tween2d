//! [`update_skeleton_drawables`]: applies skin changes and works out what each slot shows;
//! [`unequip_on_remove`] lets go of skeletons that are gone.

use bevy_asset::{AssetEvent, AssetId, AssetServer, Assets};
use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{EntityHashMap, EntityHashSet},
    lifecycle::Remove,
    message::{MessageReader, MessageWriter},
    observer::On,
    system::{Local, Query, Res},
};
use bevy_log::warn;
use bevy_platform::collections::HashMap;

use super::{
    SkeletonDrawables, SkeletonSkins, SkinChange, SkinTemplate, SlotDrawable,
    resolve::resolve_slots,
};
use crate::{Skeleton, SkeletonTemplate};

// TODO: a skeleton with `Disabled` is missed here and in `init_skeletons` (skin changes, despawns).
// TODO: a cloned skeleton isn't counted as a wearer, so its skins can't be taken off.
// TODO: a cloned skeleton isn't drawn until its skins change.
// TODO: no live updates yet: a loaded skin edited to use a new image shows it before it is uploaded.
/// Applies [`SkinChange`]s, then refills [`SkeletonDrawables`] for each skeleton whose skins
/// changed, loaded or were removed; on quiet frames it does nothing.
///
/// A skin shows once its images are loaded too. Marks [`SkeletonDrawables`] changed
/// only if it shows something new, also when only the content of a skin it wears is new.
#[expect(
    clippy::too_many_arguments,
    reason = "a system's parameters are the data it reads and writes"
)]
pub fn update_skeleton_drawables(
    mut changes: MessageReader<SkinChange>,
    mut skin_events: MessageReader<AssetEvent<SkinTemplate>>,
    asset_server: Res<AssetServer>,
    skin_templates: Res<Assets<SkinTemplate>>,
    skeleton_templates: Res<Assets<SkeletonTemplate>>,
    mut skeletons: Query<(&Skeleton, &mut SkeletonSkins, &mut SkeletonDrawables)>,
    mut wearers: Local<HashMap<AssetId<SkinTemplate>, EntityHashSet>>,
    // true: a skin it wears has new content
    mut stale: Local<EntityHashMap<bool>>,
    mut resolved: Local<Vec<Option<SlotDrawable>>>,
) {
    for change in changes.read() {
        match change {
            SkinChange::Equip { entity, skin } => {
                let Ok((_, mut skins, _)) = skeletons.get_mut(*entity) else {
                    warn!("equip_skin on {entity:?}, which is not a skeleton; ignored");
                    continue;
                };
                // already on top: nothing changes.
                if skins.skins().last() == Some(skin) {
                    continue;
                }
                skins.equip(skin.clone());
                wearers.entry(skin.id()).or_default().insert(*entity);
                stale.insert(*entity, false); // this entity need slot update!
            }
            SkinChange::Unequip { entity, skin } => {
                // the map says who wears it, so nothing is marked changed for a skin not worn
                let Some(entities) = wearers.get_mut(skin) else {
                    continue;
                };
                if !entities.remove(entity) {
                    continue;
                }
                if entities.is_empty() {
                    wearers.remove(skin);
                }
                // despawned: nothing left to take it off
                if let Ok((_, mut skins, _)) = skeletons.get_mut(*entity) {
                    skins.unequip(*skin);
                    stale.insert(*entity, false);
                }
            }
        }
    }

    for event in skin_events.read() {
        // not `Added`: its images may still be loading
        let (AssetEvent::LoadedWithDependencies { id }
        | AssetEvent::Modified { id }
        | AssetEvent::Removed { id }) = event
        else {
            continue;
        };
        if let Some(entities) = wearers.get(id) {
            stale.extend(entities.iter().map(|&entity| (entity, true)));
        }
    }

    for (entity, new_content) in stale.drain() {
        let Ok((skeleton, skins, mut drawables)) = skeletons.get_mut(entity) else {
            continue;
        };
        let Some(template) = skeleton_templates.get(skeleton.template()) else {
            continue;
        };
        // skins still loading drop out; their LoadedWithDependencies event comes back here
        let loaded = skins
            .skins()
            .iter()
            .filter(|skin| asset_server.is_loaded_with_dependencies(*skin))
            .filter_map(|skin| Some((skin.id(), skin_templates.get(skin)?)));
        resolve_slots(template, loaded, &mut resolved);
        if drawables.slots != *resolved {
            // swap, not copy: the old list becomes next skeleton's buffer
            core::mem::swap(&mut drawables.slots, &mut *resolved);
        } else if new_content {
            drawables.set_changed();
        }
    }
}

/// Unequips every skin of a skeleton that is despawned, so no skin still counts it as a wearer.
pub fn unequip_on_remove(
    removed: On<Remove<SkeletonSkins>>,
    skeletons: Query<&SkeletonSkins>,
    mut changes: MessageWriter<SkinChange>,
) {
    let entity = removed.entity;
    // still there: observers run before the component goes
    let Ok(skins) = skeletons.get(entity) else {
        return;
    };
    changes.write_batch(skins.skins().iter().map(|skin| SkinChange::Unequip {
        entity,
        skin: skin.id(),
    }));
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_app::{App, TaskPoolPlugin};
    use bevy_asset::{AssetApp, AssetPlugin, Handle};
    use bevy_ecs::{system::SystemState, world::World};
    use uuid::Uuid;

    use super::*;
    use crate::{SkeletonInitial, SkinCommands, init_skeletons};

    type Params = (
        MessageReader<'static, 'static, SkinChange>,
        MessageReader<'static, 'static, AssetEvent<SkinTemplate>>,
        Res<'static, AssetServer>,
        Res<'static, Assets<SkinTemplate>>,
        Res<'static, Assets<SkeletonTemplate>>,
        Query<
            'static,
            'static,
            (
                &'static Skeleton,
                &'static mut SkeletonSkins,
                &'static mut SkeletonDrawables,
            ),
        >,
        Local<'static, HashMap<AssetId<SkinTemplate>, EntityHashSet>>,
        Local<'static, EntityHashMap<bool>>,
        Local<'static, Vec<Option<SlotDrawable>>>,
    );

    /// Runs the system once; returns how many skeletons wear each skin after it.
    fn run(world: &mut World, state: &mut SystemState<Params>) -> Vec<usize> {
        let (changes, events, server, skins, rigs, skeletons, wearers, stale, resolved) =
            state.get_mut(world).unwrap();
        update_skeleton_drawables(
            changes, events, server, skins, rigs, skeletons, wearers, stale, resolved,
        );
        let (.., wearers, _, _) = state.get_mut(world).unwrap();
        wearers.values().map(|entities| entities.len()).collect()
    }

    #[test]
    fn a_despawned_skeleton_no_longer_wears_its_skin() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<SkeletonTemplate>()
            .init_asset::<SkinTemplate>()
            .add_message::<SkinChange>()
            .add_observer(unequip_on_remove);
        let world = app.world_mut();
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, tween2d_core::Transform2d::IDENTITY)
            .build()
            .expect("the rig is valid");
        let rig = world.resource_mut::<Assets<SkeletonTemplate>>().add(rig);
        let hat: Handle<SkinTemplate> = Handle::from(Uuid::from_u128(1));
        let [hero, friend] = [(); 2].map(|()| {
            world
                .spawn(SkeletonInitial {
                    rig: rig.clone(),
                    skins: Vec::new(),
                })
                .id()
        });
        world.run_system_cached(init_skeletons).unwrap();
        world.commands().entity(hero).equip_skin(hat.clone());
        world.commands().entity(friend).equip_skin(hat);
        world.flush();
        let mut state = SystemState::new(world);
        assert_eq!(run(world, &mut state), [2]);

        world.despawn(hero);
        assert_eq!(run(world, &mut state), [1]);
        world.despawn(friend);
        assert!(run(world, &mut state).is_empty());
    }
}
