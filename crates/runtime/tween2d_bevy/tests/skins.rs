//! Whole frames of equipping skins with [`SkeletonPlugin`]: skins show once loaded, top wins.
//!
//! AI-generated tests.

use core::time::Duration;
use std::{
    sync::{
        Mutex,
        mpsc::{Sender, channel},
    },
    thread::sleep,
};

use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy_app::{App, Last, TaskPoolPlugin};
use bevy_asset::{Asset, AssetApp, AssetPlugin, AssetServer, Assets, Handle};
use bevy_color::LinearRgba;
use bevy_ecs::{
    entity::Entity,
    lifecycle::Add,
    message::Messages,
    observer::On,
    query::Changed,
    resource::Resource,
    system::{Commands, Query, ResMut},
};
use bevy_image::Image;
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    Drawable, Skeleton, SkeletonDrawables, SkeletonInitial, SkeletonSkins, SkeletonTemplate,
    SkinChange, SkinCommands, SkinTemplate,
};
use uuid::Uuid;

/// Skeletons that changed in the last frame: their skins, and what they show.
#[derive(Resource, Default)]
struct LastChanged {
    skins: Vec<Entity>,
    drawables: Vec<Entity>,
}

fn record_changes(
    skins: Query<Entity, Changed<SkeletonSkins>>,
    drawables: Query<Entity, Changed<SkeletonDrawables>>,
    mut last: ResMut<LastChanged>,
) {
    last.skins = skins.iter().collect();
    last.drawables = drawables.iter().collect();
}

/// An app with one skeleton of a two-slot rig (head, body), the rig already loaded.
struct Scene {
    app: App,
    rig: SkeletonTemplate,
    rig_handle: Handle<SkeletonTemplate>,
    hero: Entity,
}

impl Scene {
    fn new() -> Self {
        let mut scene = Self::with_rig_loading();
        scene.load_rig();
        scene
    }

    /// The same scene, but its rig is still loading.
    fn with_rig_loading() -> Self {
        let rig = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("head", "hip", LinearRgba::WHITE)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            AssetPlugin::default(),
            SkeletonPlugin,
        ))
        // Bevy drops old messages, and the handles in them, once its fixed step has run
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<LastChanged>()
        .add_systems(Last, record_changes);
        let rig_handle = app
            .world()
            .resource::<Assets<SkeletonTemplate>>()
            .reserve_handle();
        let hero = app
            .world_mut()
            .spawn(SkeletonInitial {
                rig: rig_handle.clone(),
                skins: Vec::new(),
            })
            .id();
        app.update();
        Self {
            app,
            rig,
            rig_handle,
            hero,
        }
    }

    fn load_rig(&mut self) {
        self.app
            .world_mut()
            .resource_mut::<Assets<SkeletonTemplate>>()
            .insert(&self.rig_handle, self.rig.clone())
            .expect("the handle was reserved here");
        self.app.update();
    }

    /// A skin for the rig drawing image `n` on each named slot.
    fn skin(&self, slots: &[(&str, u128)]) -> SkinTemplate {
        slots
            .iter()
            .fold(
                SkinTemplate::builder("skin", &self.rig),
                |skin, &(slot, n)| skin.add_image(slot, image(n), Transform2d::IDENTITY),
            )
            .build()
            .expect("the skin is valid")
    }

    /// The same, loaded by the next frame.
    fn loaded_skin(&self, slots: &[(&str, u128)]) -> Handle<SkinTemplate> {
        self.server().add(self.skin(slots))
    }

    /// Replaces a loaded skin.
    fn edit(&mut self, handle: &Handle<SkinTemplate>, skin: SkinTemplate) {
        self.app
            .world_mut()
            .resource_mut::<Assets<SkinTemplate>>()
            .insert(handle, skin)
            .expect("its handle is held");
    }

    fn server(&self) -> &AssetServer {
        self.app.world().resource()
    }

    /// Runs frames up to the one in which `skin` and its images are loaded.
    fn update_until_loaded(&mut self, skin: &Handle<SkinTemplate>) {
        let mut frames = 0;
        while !self.server().is_loaded_with_dependencies(skin) {
            // the load ends on another thread
            sleep(Duration::from_millis(1));
            self.app.update();
            frames += 1;
            assert!(frames < 5000, "the skin never loaded");
        }
    }

    fn equip(&mut self, skin: &Handle<SkinTemplate>) {
        let world = self.app.world_mut();
        world.commands().entity(self.hero).equip_skin(skin.clone());
        world.flush();
    }

    fn unequip(&mut self, skin: &Handle<SkinTemplate>) {
        let world = self.app.world_mut();
        world.commands().entity(self.hero).unequip_skin(skin.id());
        world.flush();
    }

    fn slots(&self) -> Vec<Option<Drawable>> {
        self.slots_of(self.hero)
    }

    fn slots_of(&self, skeleton: Entity) -> Vec<Option<Drawable>> {
        let skins = self.app.world().resource::<Assets<SkinTemplate>>();
        self.app
            .world()
            .get::<SkeletonDrawables>(skeleton)
            .expect("the rig is loaded")
            .slots()
            .iter()
            .map(|slot| slot.and_then(|slot| slot.get(skins).cloned()))
            .collect()
    }

    fn last_changed(&self) -> &LastChanged {
        self.app.world().resource::<LastChanged>()
    }

    /// Another skeleton of the same rig, wearing `skins`.
    fn spawn(&mut self, skins: Vec<Handle<SkinTemplate>>) -> Entity {
        let rig = self.rig_handle.clone();
        self.app
            .world_mut()
            .spawn(SkeletonInitial { rig, skins })
            .id()
    }
}

/// An asset that stays loading until it is sent.
fn loading<A: Asset>(server: &AssetServer) -> (Handle<A>, Sender<A>) {
    let (send, receive) = channel::<A>();
    let receive = Mutex::new(receive);
    let handle = server.add_async(async move {
        let receive = receive.lock().expect("used once");
        receive.recv()
    });
    (handle, send)
}

fn image(n: u128) -> Handle<Image> {
    Handle::from(Uuid::from_u128(n))
}

fn drawn(n: u128) -> Option<Drawable> {
    Some(Drawable::Image {
        image: image(n),
        placement: Transform2d::IDENTITY,
    })
}

#[test]
fn a_skin_equipped_before_it_loads_shows_the_frame_it_loads() {
    let mut scene = Scene::new();
    let (handle, send) = loading(scene.server());

    scene.equip(&handle);
    scene.app.update();
    assert_eq!(scene.slots(), [None, None]);

    send.send(scene.skin(&[("head", 1)]))
        .expect("it is loading");
    scene.update_until_loaded(&handle);
    assert_eq!(scene.slots(), [drawn(1), None]);
}

#[test]
fn starting_skins_show_the_frame_the_rig_loads() {
    let mut scene = Scene::with_rig_loading();
    let base = scene.loaded_skin(&[("head", 1), ("body", 2)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);
    scene
        .app
        .world_mut()
        .get_mut::<SkeletonInitial>(scene.hero)
        .expect("the rig is still loading")
        .skins = vec![base, helmet];

    scene.load_rig();
    assert_eq!(scene.slots(), [drawn(3), drawn(2)]);
}

#[test]
fn unequipping_the_top_skin_shows_the_one_below() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1), ("body", 2)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);
    scene.equip(&base);
    scene.equip(&helmet);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(3), drawn(2)]);

    scene.unequip(&helmet);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(1), drawn(2)]);
}

#[test]
fn equips_in_one_frame_keep_their_order() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);

    scene.equip(&helmet);
    scene.equip(&base);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(1), None]);

    scene.equip(&helmet);
    scene.unequip(&helmet);
    scene.equip(&helmet);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(3), None]);
}

#[test]
fn a_shared_skin_shows_on_its_wearers_only_when_it_loads() {
    let mut scene = Scene::new();
    let (handle, send) = loading(scene.server());
    let friend = scene.spawn(vec![handle.clone()]);
    let bare = scene.spawn(Vec::new());
    scene.equip(&handle);
    scene.app.update();
    scene.app.update();

    send.send(scene.skin(&[("head", 1)]))
        .expect("it is loading");
    scene.update_until_loaded(&handle);
    assert_eq!(scene.slots(), [drawn(1), None]);
    assert_eq!(scene.slots_of(friend), [drawn(1), None]);
    assert!(!scene.last_changed().drawables.contains(&bare));
}

#[test]
fn a_changed_skin_shows_its_new_drawables() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    scene.equip(&base);
    scene.app.update();

    let edited = scene.skin(&[("body", 5)]);
    scene.edit(&base, edited);
    scene.app.update();
    assert_eq!(scene.slots(), [None, drawn(5)]);
}

#[test]
fn a_skin_shows_only_once_its_images_are_loaded() {
    let mut scene = Scene::new();
    scene.app.init_asset::<Image>();
    let shirt = scene.loaded_skin(&[("body", 1)]);
    let helmet = scene.loaded_skin(&[("head", 2)]);
    let (late, send) = loading::<Image>(scene.server());
    let armor = SkinTemplate::builder("armor", &scene.rig)
        .add_image("body", late.clone(), Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    let armor = scene.server().add(armor);
    scene.equip(&shirt);
    scene.equip(&armor);
    scene.app.update();
    let skins = scene.app.world().resource::<Assets<SkinTemplate>>();
    assert!(skins.contains(&armor), "only its image is late");
    assert_eq!(scene.slots(), [None, drawn(1)]);

    // another skin makes it look at all of them again
    scene.equip(&helmet);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(2), drawn(1)]);

    send.send(Image::default()).expect("it is loading");
    scene.update_until_loaded(&armor);
    let armored = Drawable::Image {
        image: late,
        placement: Transform2d::IDENTITY,
    };
    assert_eq!(scene.slots(), [drawn(2), Some(armored)]);
}

#[test]
fn an_edited_skin_tells_its_wearers_changed_even_on_the_same_slots() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    scene.spawn(Vec::new());
    scene.equip(&base);
    scene.app.update();
    scene.app.update();
    assert!(scene.last_changed().drawables.is_empty());

    let edited = scene.skin(&[("head", 5)]);
    scene.edit(&base, edited);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(5), None]);
    assert_eq!(scene.last_changed().drawables, [scene.hero]);

    scene.app.update();
    assert!(scene.last_changed().drawables.is_empty());
}

#[test]
fn a_removed_skin_shows_the_one_below() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);
    scene.equip(&base);
    scene.equip(&helmet);
    scene.app.update();

    scene
        .app
        .world_mut()
        .resource_mut::<Assets<SkinTemplate>>()
        .remove(&helmet);
    scene.app.update();
    assert_eq!(scene.slots(), [drawn(1), None]);
}

#[test]
fn a_skin_taken_off_no_longer_changes_the_skeleton() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    scene.equip(&base);
    scene.app.update();
    scene.unequip(&base);
    scene.app.update();
    assert_eq!(scene.slots(), [None, None]);

    let edited = scene.skin(&[("head", 5)]);
    scene.edit(&base, edited);
    scene.app.update();
    assert_eq!(scene.slots(), [None, None]);
    assert!(scene.last_changed().drawables.is_empty());
}

#[test]
fn a_skin_taken_off_is_unloaded_with_its_images() {
    let mut scene = Scene::new();
    scene.app.init_asset::<Image>();
    let image = scene.server().add(Image::default());
    let image_id = image.id();
    let skin = SkinTemplate::builder("hat", &scene.rig)
        .add_image("head", image, Transform2d::IDENTITY)
        .build()
        .expect("the skin is valid");
    let hat = scene.server().add(skin);
    let hat_id = hat.id();
    scene.equip(&hat);
    scene.app.update();
    assert!(scene.slots()[0].is_some());
    scene.unequip(&hat);
    drop(hat);

    // messages keep a handle for two frames, then the skin goes, then its image
    for _ in 0..6 {
        scene.app.update();
    }
    let world = scene.app.world();
    assert!(!world.resource::<Assets<SkinTemplate>>().contains(hat_id));
    assert!(!world.resource::<Assets<Image>>().contains(image_id));
}

#[test]
fn skins_equipped_while_the_rig_loads_show_when_it_does() {
    let mut scene = Scene::with_rig_loading();
    let base = scene.loaded_skin(&[("head", 1), ("body", 2)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);
    let hood = scene.loaded_skin(&[("head", 4)]);
    scene.equip(&helmet);
    scene.equip(&base);
    // already equipped: moves to the top
    scene.equip(&helmet);
    scene.equip(&hood);
    scene.unequip(&hood);
    scene.app.update();

    scene.load_rig();
    assert_eq!(scene.slots(), [drawn(3), drawn(2)]);
    let skins = scene.app.world().get::<SkeletonSkins>(scene.hero);
    assert_eq!(
        skins.map(SkeletonSkins::skins),
        Some([base, helmet].as_slice())
    );
}

#[test]
fn a_skin_equipped_as_soon_as_the_skeleton_is_ready_shows() {
    let mut scene = Scene::with_rig_loading();
    let hat = scene.loaded_skin(&[("head", 1)]);
    scene
        .app
        .add_observer(move |ready: On<Add<Skeleton>>, mut commands: Commands| {
            commands.entity(ready.entity).equip_skin(hat.clone());
        });

    scene.load_rig();
    assert_eq!(scene.slots(), [drawn(1), None]);
}

#[test]
fn a_despawned_skeleton_unequips_every_skin() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    let helmet = scene.loaded_skin(&[("head", 3)]);
    scene.equip(&base);
    scene.equip(&helmet);
    scene.app.update();
    let world = scene.app.world_mut();
    world.resource_mut::<Messages<SkinChange>>().clear();

    world.despawn(scene.hero);
    let unequipped: Vec<_> = world
        .resource::<Messages<SkinChange>>()
        .iter_current_update_messages()
        .map(|change| match change {
            SkinChange::Unequip { entity, skin } => (*entity, *skin),
            SkinChange::Equip { .. } => panic!("nothing was equipped"),
        })
        .collect();
    assert_eq!(
        unequipped,
        [(scene.hero, base.id()), (scene.hero, helmet.id())]
    );
}

#[test]
fn only_a_skin_that_shows_changes_what_the_skeleton_shows() {
    let mut scene = Scene::new();
    let shirt = scene.loaded_skin(&[("body", 1)]);
    let armor = scene.loaded_skin(&[("body", 2)]);
    // their load is over: from here only equipping changes anything
    scene.app.update();
    scene.app.update();

    scene.equip(&armor);
    scene.app.update();
    assert_eq!(scene.last_changed().drawables, [scene.hero]);

    // the shirt goes on top, the armor covers it again
    scene.equip(&shirt);
    scene.equip(&armor);
    scene.app.update();
    assert_eq!(scene.last_changed().skins, [scene.hero]);
    assert!(scene.last_changed().drawables.is_empty());

    scene.unequip(&armor);
    scene.app.update();
    assert_eq!(scene.slots(), [None, drawn(1)]);
    assert_eq!(scene.last_changed().drawables, [scene.hero]);
}

#[test]
fn quiet_frames_change_nothing() {
    let mut scene = Scene::new();
    let base = scene.loaded_skin(&[("head", 1)]);
    let never_worn = scene.loaded_skin(&[("head", 2)]);
    scene.equip(&base);
    scene.app.update();
    assert_eq!(scene.last_changed().skins, [scene.hero]);
    assert_eq!(scene.last_changed().drawables, [scene.hero]);

    scene.app.update();
    assert!(scene.last_changed().skins.is_empty());
    assert!(scene.last_changed().drawables.is_empty());

    // neither changes what it wears
    scene.equip(&base);
    scene.unequip(&never_worn);
    scene.app.update();
    assert!(scene.last_changed().skins.is_empty());
    assert!(scene.last_changed().drawables.is_empty());
}
