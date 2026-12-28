//! The `tween2d` command, from a new project to a character in a game.
//!
//! AI-generated tests.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::Duration,
};

use bevy_animation::AnimationClip;
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{AssetApp, AssetPlugin, AssetServer, Assets};
use bevy_image::{CompressedImageFormats, Image, ImageLoader};
use tween2d_skeleton::{Drawable, SkeletonTemplate, SkinTemplate};
use tween2d_skeleton_asset::{ClipLoader, SkeletonLoader, SkinLoader};
use tween2d_sql::open_project;
use uuid::Uuid;

/// The ids of two images.
const SWORD: &str = "00000000000000000000000000000001";
const ARMOR: &str = "00000000000000000000000000000002";
/// A PNG of two red pixels, in hex.
const PNG: &str = "89504e470d0a1a0a0000000d4948445200000002000000010806000000f4227f8a\
    0000000e4944415478da63f8cfc0f01f840111f703fdfeadbb990000000049454e44ae426082";

/// A new, empty folder for the test named `test`.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("only this test uses it");
    }
    fs::create_dir_all(&folder).expect("the target folder can be written");
    folder
}

/// Runs `tween2d` in `folder`.
fn tween2d(folder: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tween2d"));
    let command = command.current_dir(folder).args(args);
    command.output().expect("it was just built")
}

/// What it said when it refused.
#[track_caller]
fn refused(output: Output) -> String {
    assert!(!output.status.success());
    String::from_utf8(output.stderr).expect("it writes text")
}

/// Runs `tween2d export town` in `folder`, with `args`.
fn export(folder: &Path, args: &[&str]) -> Output {
    tween2d(folder, &[&["export", "town"], args].concat())
}

/// Makes a project in `folder`: a man with a sword skin, a knight skin that is a mesh, and a walk
/// that turns his arm; a woman with a sword skin that shows the same image; and a dog without skins.
fn town(folder: &Path) {
    assert!(tween2d(folder, &["new", "town"]).status.success());
    let rows = format!(
        "INSERT INTO skeletons (name) VALUES ('man'), ('woman'), ('dog');
         INSERT INTO bones (skeleton, name) SELECT id, 'hip' FROM skeletons;
         INSERT INTO bones (skeleton, parent, name, x)
             SELECT skeleton, id, 'arm', 10 FROM bones WHERE name = 'hip';
         INSERT INTO slots (skeleton, bone, name, draw_order)
             SELECT skeleton, id, 'hand', 0 FROM bones WHERE name = 'arm';
         INSERT INTO images (id, name, png)
             VALUES (x'{SWORD}', 'sword', x'{PNG}'), (x'{ARMOR}', 'armor', x'{PNG}');
         INSERT INTO skins (skeleton, name) SELECT id, 'sword' FROM skeletons WHERE name != 'dog';
         INSERT INTO skins (skeleton, name) SELECT id, 'knight' FROM skeletons WHERE name = 'man';
         INSERT INTO drawables (skin, slot, kind, image)
             SELECT skins.id, slots.id, iif(skins.name = 'knight', 'mesh', 'image'),
                    iif(skins.name = 'knight', x'{ARMOR}', x'{SWORD}')
             FROM skins JOIN slots ON slots.skeleton = skins.skeleton;
         INSERT INTO mesh_vertices (drawable, number, x, y, u, v)
             SELECT id, column1, column2, column3, column2, column3
             FROM drawables, (VALUES (0, 0, 0), (1, 1, 0), (2, 0, 1)) WHERE kind = 'mesh';
         INSERT INTO mesh_triangles (drawable, a, b, c)
             SELECT id, 0, 1, 2 FROM drawables WHERE kind = 'mesh';
         INSERT INTO clips (skeleton, name) SELECT id, 'walk' FROM skeletons WHERE name = 'man';
         INSERT INTO timelines (clip, kind, bone, keys)
             SELECT clips.id, 'turn', bones.id,
                    '[[0, 0, {{\"Ease\": \"Linear\"}}], [0.5, 1, {{\"Ease\": \"Linear\"}}]]'
             FROM clips JOIN bones ON bones.skeleton = clips.skeleton AND bones.name = 'arm';"
    );
    let project = open_project(folder.join("town.t2dproj")).expect("just made");
    project.execute_batch(&rows).expect("the rows are valid");
}

/// Every file in `folder`, by its path from there, in order.
fn files(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).expect("it was exported") {
            let path = entry.expect("it can be read").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let path = path.strip_prefix(folder).expect("it is inside");
                files.push(path.to_str().expect("a plain name").into());
            }
        }
    }
    files.sort();
    files
}

#[test]
fn a_character_written_in_sql_loads_in_a_game() {
    let folder = folder("game");
    town(&folder);
    let exported = export(&folder, &["assets/some/where"]);
    assert!(exported.status.success(), "{exported:?}");

    let mut app = App::new();
    let assets = folder.join("assets");
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin {
            file_path: assets.to_str().unwrap().into(),
            ..Default::default()
        },
    ))
    .init_asset::<Image>()
    .init_asset::<SkeletonTemplate>()
    .init_asset::<SkinTemplate>()
    .init_asset::<AnimationClip>()
    .init_asset_loader::<SkeletonLoader>()
    .init_asset_loader::<SkinLoader>()
    .init_asset_loader::<ClipLoader>()
    .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE));
    let server = app.world().resource::<AssetServer>().clone();
    let load = |skin| {
        let skin = format!("some/where/skeletons/{skin}.t2skin");
        server.load::<SkinTemplate>(skin)
    };
    let skins = ["man/skins/sword", "woman/skins/sword", "man/skins/knight"].map(load);
    let man = server.load::<SkeletonTemplate>("some/where/skeletons/man/man.t2skel");
    let walk = server.load::<AnimationClip>("some/where/skeletons/man/clips/walk.t2clip");
    for _ in 0..500 {
        app.update();
        let ready = skins
            .iter()
            .all(|skin| server.is_loaded_with_dependencies(skin));
        if ready && server.is_loaded(&man) && server.is_loaded(&walk) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    let world = app.world();
    let skeletons = world.resource::<Assets<SkeletonTemplate>>();
    let man = skeletons.get(&man).expect("it had 5 seconds");
    let arm = man.find_bone("arm").unwrap();
    assert_eq!(man.bone(arm).parent, man.find_bone("hip"));
    assert_eq!(man.bone(arm).setup.translation.x, 10.0);
    let templates = world.resource::<Assets<SkinTemplate>>();
    let [his, hers, knight] = skins.map(|skin| {
        let skin = templates.get(&skin).expect("it had 5 seconds");
        assert_eq!(skin.drawables().len(), 1);
        skin.drawables()[0].drawable.clone()
    });
    let Drawable::Mesh { mesh, .. } = knight else {
        panic!("{knight:?}");
    };
    assert_eq!(mesh.triangles, [[0, 1, 2]]);
    assert_eq!(mesh.vertices[1].bones[0], arm);
    // one image, loaded once for both
    let [his, hers] = [his, hers].map(|drawable| drawable.image().clone());
    assert_eq!(his, hers);
    let sword = world.resource::<Assets<Image>>().get(&his).unwrap();
    assert_eq!((sword.width(), sword.height()), (2, 1));
    let walk = world.resource::<Assets<AnimationClip>>().get(&walk);
    assert_eq!(walk.expect("it had 5 seconds").duration(), 0.5);
}

#[test]
fn only_what_is_asked_for_is_exported() {
    let folder = folder("only");
    town(&folder);
    let sword = &*format!("skeletons/images/{}.png", Uuid::parse_str(SWORD).unwrap());
    let armor = &*format!("skeletons/images/{}.png", Uuid::parse_str(ARMOR).unwrap());
    let man = "skeletons/man/man.t2skel";
    let his_knight = "skeletons/man/skins/knight.t2skin";
    let his_sword = "skeletons/man/skins/sword.t2skin";
    let woman = "skeletons/woman/woman.t2skel";
    let her_sword = "skeletons/woman/skins/sword.t2skin";
    let dog = "skeletons/dog/dog.t2skel";
    let walk = "skeletons/man/clips/walk.t2clip";
    let cases: [(&[&str], &[&str]); 8] = [
        (
            &[],
            &[
                man, his_knight, his_sword, walk, woman, her_sword, dog, sword, armor,
            ],
        ),
        (
            &["--skeleton", "man"],
            &[man, his_knight, his_sword, walk, sword, armor],
        ),
        (&["--only", "skeleton"], &[man, woman, dog]),
        (
            &["--skeleton", "man", "--only", "skins"],
            &[his_knight, his_sword, sword, armor],
        ),
        (
            &["--skeleton", "man", "--skin", "sword"],
            &[his_sword, sword],
        ),
        (&["--only", "clips"], &[walk]),
        (&["--skeleton", "man", "--only", "clips"], &[walk]),
        (&["--skeleton", "man", "--clip", "walk"], &[walk]),
    ];
    for (index, (args, expected)) in cases.into_iter().enumerate() {
        let to = format!("out{index}");
        let exported = export(&folder, &[&[&*to], args].concat());
        assert!(exported.status.success(), "{args:?}: {exported:?}");
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        assert_eq!(files(&folder.join(to)), expected, "{args:?}");
    }
}

#[test]
fn a_name_that_is_not_there_is_an_error() {
    let folder = folder("typo");
    town(&folder);
    let cases: [(&[&str], &str); 6] = [
        (&["--skeleton", "mna"], "no skeleton named \"mna\""),
        (
            &["--skeleton", "man", "--skin", "kinght"],
            "skeleton \"man\" has no skin named \"kinght\"",
        ),
        (
            &["--skeleton", "man", "--clip", "wlak"],
            "skeleton \"man\" has no clip named \"wlak\"",
        ),
        // whose knight?
        (&["--skin", "knight"], "--skeleton <NAME>"),
        (&["--clip", "walk"], "--skeleton <NAME>"),
        (
            &["--only", "skin"],
            "possible values: skeleton, skins, clips",
        ),
    ];
    for (args, expected) in cases {
        let error = refused(export(&folder, &[&["assets"], args].concat()));
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn a_project_is_named_with_or_without_its_extension() {
    let folder = folder("name");
    for name in ["man", "dog.t2dproj", "man.v2"] {
        assert!(tween2d(&folder, &["new", name]).status.success());
    }
    for file in ["man.t2dproj", "dog.t2dproj", "man.v2.t2dproj"] {
        assert!(folder.join(file).exists(), "{file}");
    }
}

#[test]
fn new_leaves_a_project_that_is_already_there() {
    let folder = folder("twice");
    fs::write(folder.join("man.t2dproj"), "work").unwrap();
    let error = refused(tween2d(&folder, &["new", "man"]));
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(fs::read(folder.join("man.t2dproj")).unwrap(), b"work");
}

#[test]
fn export_does_not_make_a_missing_project() {
    let folder = folder("missing");
    let error = refused(tween2d(&folder, &["export", "man", "assets"]));
    assert!(error.contains("doesn't exist"), "{error}");
    assert!(!folder.join("man.t2dproj").exists());
}

#[test]
fn rows_written_with_foreign_keys_off_are_checked() {
    let folder = folder("lost");
    assert!(tween2d(&folder, &["new", "man"]).status.success());
    open_project(folder.join("man.t2dproj"))
        .unwrap()
        .execute_batch(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO bones (skeleton, name) VALUES (x'01', 'hip');",
        )
        .unwrap();
    let error = refused(tween2d(&folder, &["export", "man", "assets"]));
    assert!(error.contains("a row in bones points"), "{error}");
}
