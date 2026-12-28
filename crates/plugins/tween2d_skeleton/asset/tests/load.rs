//! Files loaded by a real `AssetServer`, from memory.
//!
//! AI-generated tests.

use std::{path::Path, thread, time::Duration};

use bevy_animation::{AnimationClip, AnimationTargetId};
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{
    Asset, AssetApp, AssetLoader, AssetPlugin, AssetServer, Assets, Handle, LoadContext,
    RecursiveDependencyLoadState, RenderAssetUsages,
    io::{
        AssetSourceBuilder, AssetSourceId, Reader,
        memory::{Dir, MemoryAssetReader},
    },
};
use bevy_color::LinearRgba;
use bevy_curve::EaseFunction::{CubicInOut, Linear};
use bevy_image::{Image, ImageLoaderSettings};
use bevy_math::Vec2;
use bevy_reflect::TypePath;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    DrawableMesh, KeyCurve, MeshVertex, SkeletonCurve, SkeletonTemplate, SkinTemplate,
};
use tween2d_skeleton_asset::{
    ClipLoader, SkeletonFileError, SkeletonLoader, SkinLoader, save_clip, save_skeleton, save_skin,
};
use uuid::Uuid;

/// Frames to wait for a file.
const FRAMES: usize = 1000;

/// Stands in for Bevy's image loader, which needs a renderer.
#[derive(Default, TypePath)]
struct BlankImages;

impl AssetLoader for BlankImages {
    type Asset = Image;
    type Settings = ImageLoaderSettings;
    type Error = std::io::Error;

    async fn load(
        &self,
        _: &mut dyn Reader,
        settings: &ImageLoaderSettings,
        _: &mut LoadContext<'_>,
    ) -> Result<Image, std::io::Error> {
        Ok(Image {
            asset_usage: settings.asset_usage,
            ..Image::default()
        })
    }

    fn extensions(&self) -> &[&str] {
        &["png"]
    }
}

/// An app whose asset folder is `files`.
fn app(files: &Dir) -> App {
    let mut app = App::new();
    let root = files.clone();
    let source =
        AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() }));
    app.register_asset_source(AssetSourceId::Default, source)
        .add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
        .init_asset::<SkeletonTemplate>()
        .init_asset::<SkinTemplate>()
        .init_asset::<Image>()
        .init_asset::<AnimationClip>()
        .init_asset_loader::<SkeletonLoader>()
        .init_asset_loader::<SkinLoader>()
        .init_asset_loader::<ClipLoader>()
        .init_asset_loader::<BlankImages>();
    app
}

/// Whether `handle` and all it needs loaded, once they did or one failed.
fn loads<A: Asset>(app: &mut App, handle: &Handle<A>) -> bool {
    for _ in 0..FRAMES {
        app.update();
        match app
            .world()
            .resource::<AssetServer>()
            .recursive_dependency_load_state(handle)
        {
            RecursiveDependencyLoadState::Loaded => return true,
            RecursiveDependencyLoadState::Failed(_) => return false,
            RecursiveDependencyLoadState::NotLoaded | RecursiveDependencyLoadState::Loading => {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
    panic!("the file took too long");
}

/// A hip and an arm, with a slot on each.
fn human() -> SkeletonTemplate {
    SkeletonTemplate::builder("human")
        .add("hip", None, Transform2d::IDENTITY)
        .add("arm", Some("hip"), Transform2d::IDENTITY)
        .add_slot("body", "hip", LinearRgba::WHITE)
        .add_slot("hand", "arm", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid")
}

#[test]
fn a_skeleton_loads_by_its_path() {
    let rig = human();
    let files = Dir::default();
    let bytes = save_skeleton(&rig);
    files.insert_asset(Path::new("human/human.t2skel"), bytes.clone());
    files.insert_asset(Path::new("cut.t2skel"), bytes[..bytes.len() / 2].to_vec());

    let mut app = app(&files);
    let server = app.world().resource::<AssetServer>().clone();
    let human = server.load("human/human.t2skel");
    assert!(loads(&mut app, &human));
    let rigs = app.world().resource::<Assets<SkeletonTemplate>>();
    let loaded = rigs.get(&human).expect("loaded");
    assert_eq!(loaded.id(), rig.id());
    assert_eq!(loaded.bones(), rig.bones());

    assert!(!loads(
        &mut app,
        &server.load::<SkeletonTemplate>("cut.t2skel")
    ));
}

#[test]
fn a_skin_finds_its_skeleton_and_images_wherever_its_folder_is() {
    let rig = human();
    let [hip, arm] = ["hip", "arm"].map(|name| rig.find_bone(name).expect("it has both"));
    let vertex = |x, y| MeshVertex {
        position: Vec2::new(x, y),
        uv: Vec2::new(x, y),
        bones: [hip, arm, hip, hip],
        weights: [0.75, 0.25, 0.0, 0.0],
    };
    let mesh = DrawableMesh {
        vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
        triangles: vec![[0, 1, 2]],
    };
    let placement = Transform2d::from_translation(Vec2::new(3.0, -4.0)).with_rotation(0.5);
    let knight = |shirt, sword| {
        SkinTemplate::builder("knight", &rig)
            .add_mesh("body", shirt, mesh.clone())
            .add_image("hand", sword, placement)
            .build()
            .expect("it fits")
    };
    let [shirt, sword] = [1, 2].map(|id| Handle::<Image>::from(Uuid::from_u128(id)));
    let skin = knight(shirt.clone(), sword);
    let save = |skeleton: &'static str| {
        let image_path = |image: &_| {
            let name = if *image == shirt { "shirt" } else { "sword" };
            Some(format!("../../images/{name}.png").into())
        };
        save_skin(&skin, &rig, &skeleton.into(), image_path).expect("its own skeleton")
    };

    let files = Dir::default();
    for root in ["", "game/art/"] {
        let file =
            |path: &str, bytes| files.insert_asset(Path::new(&format!("{root}{path}")), bytes);
        file("human/human.t2skel", save_skeleton(&rig));
        file("images/shirt.png", Vec::new());
        file("images/sword.png", Vec::new());
        file("human/skins/knight.t2skin", save("../human.t2skel"));
        file("human/skins/lost.t2skin", save("../lost.t2skel"));
    }
    let mut app = app(&files);
    let server = app.world().resource::<AssetServer>().clone();
    for root in ["", "game/art/"] {
        let handle = server.load(format!("{root}human/skins/knight.t2skin"));
        assert!(loads(&mut app, &handle), "in {root:?}");
        let skins = app.world().resource::<Assets<SkinTemplate>>();
        let loaded = skins.get(&handle).expect("loaded");
        assert_eq!(loaded.id(), skin.id());
        assert_eq!(loaded.name(), "knight");
        assert_eq!(loaded.skeleton(), rig.id());
        // the images too: a path has one handle
        let image = |name| server.load(format!("{root}images/{name}.png"));
        let expected = knight(image("shirt"), image("sword"));
        assert_eq!(loaded.drawables(), expected.drawables());
        let images = app.world().resource::<Assets<Image>>();
        for drawn in loaded.drawables() {
            let image = images.get(drawn.drawable.image()).expect("loaded");
            assert_eq!(image.asset_usage, RenderAssetUsages::MAIN_WORLD);
        }

        // the same skin, its skeleton's file missing
        let lost = server.load::<SkinTemplate>(format!("{root}human/skins/lost.t2skin"));
        assert!(!loads(&mut app, &lost));
    }
}

#[test]
fn a_skin_no_file_can_hold_is_not_saved() {
    let rig = human();
    let skin = SkinTemplate::builder("knight", &rig)
        .add_image("hand", Handle::default(), Transform2d::IDENTITY)
        .build()
        .expect("it fits");
    let path = "human.t2skel".into();
    match save_skin(&skin, &rig, &path, |image| image.path().cloned()) {
        Err(SkeletonFileError::ImageWithoutPath(slot)) => assert_eq!(slot, "hand"),
        other => panic!("{other:?}"),
    }
    let other_rig = save_skin(&skin, &human(), &path, |_| None);
    assert!(matches!(other_rig, Err(SkeletonFileError::WrongSkeleton)));
}

#[test]
fn a_clip_loads_with_its_skeleton_and_moves_its_skeleton_the_same() {
    let rig = human();
    let bezier = KeyCurve::Bezier(Vec2::new(0.3, 0.0), Vec2::new(0.6, 1.4));
    let wave = SkeletonCurve::builder(&rig)
        .rotate(
            "arm",
            [
                (0.0, 0.0, bezier),
                (0.4, 9.0, CubicInOut.into()),
                (1.0, -1.0, bezier),
            ],
        )
        .rotate("hip", [(0.7, 0.5, Linear)])
        .translate(
            "hip",
            [
                (0.0, Vec2::ZERO, Linear),
                (1.0, Vec2::new(3.0, -4.0), Linear),
            ],
        )
        .build()
        .expect("it fits");
    let files = Dir::default();
    let file = |path: &str, bytes| files.insert_asset(Path::new(path), bytes);
    file("human/human.t2skel", save_skeleton(&rig));
    let save = |path: &'static str| save_clip(&wave, &rig, &path.into()).expect("its own skeleton");
    file("human/clips/wave.t2clip", save("../human.t2skel"));
    file("human/clips/lost.t2clip", save("../lost.t2skel"));

    let mut app = app(&files);
    let server = app.world().resource::<AssetServer>().clone();
    let handle = server.load("human/clips/wave.t2clip");
    assert!(loads(&mut app, &handle));
    let clips = app.world().resource::<Assets<AnimationClip>>();
    let clip = clips.get(&handle).expect("loaded");
    assert_eq!(clip.duration(), 1.0);
    let curves = clip.curves_for_target(AnimationTargetId(rig.id()));
    let [loaded] = curves.expect("it is for this skeleton").as_slice() else {
        panic!("one curve moves the whole skeleton");
    };
    for step in 0..=50 {
        let time = step as f32 / 40.0;
        let mut pose = vec![Transform2d::IDENTITY; rig.len()];
        wave.sample(time, &mut pose);
        let played = loaded.0.sample_clamped(time);
        assert_eq!(played.downcast_ref(), Some(&pose), "at {time}");
    }

    // its skeleton's file is missing
    assert!(!loads(
        &mut app,
        &server.load::<AnimationClip>("human/clips/lost.t2clip")
    ));
    let other = save_clip(&wave, &human(), &"human.t2skel".into());
    assert!(matches!(other, Err(SkeletonFileError::WrongSkeleton)));
}
