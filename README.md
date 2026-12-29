# Tween2d

2D skeletal animation for [Bevy](https://bevy.org), written in Rust.



https://github.com/user-attachments/assets/fee3ac97-fe25-4a77-b400-f53809ade8a5



## What it does

- **Skeletons**: bones, and slots that skins fill.
- **Skins**: images and weighted meshes. A character wears many at once, and changes them while it plays.
- **Clips**: turn and move bones, show and hide slots. Bevy's own `AnimationPlayer` plays them.
- **Layers**: the arms attack while the legs walk.
- **Loads only what you use**: every skeleton, skin and clip is its own file.
- **Drawn on the GPU**: it bends the meshes, so crowds stay cheap ([benchmarks](https://github.com/Lior-Dahapour/Tween2d/blob/main/BENCH.md)).
- **Made for AI**: a project is one SQLite file, and an AI tool can write it with plain SQL.

## Play it

```rust
use bevy::prelude::*;
use tween2d_bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, Tween2dPlugins))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    commands.spawn(Camera2d);

    let walk = assets.load("skeletons/hero/clips/walk.t2clip");
    let (graph, walk) = AnimationGraph::from_clip(walk);
    let mut player = AnimationPlayer::default();
    player.play(walk).repeat();

    commands.spawn((
        SkeletonInitial {
            rig: assets.load("skeletons/hero/hero.t2skel"),
            skins: vec![assets.load("skeletons/hero/skins/body.t2skin")],
        },
        player,
        AnimationGraphHandle(graphs.add(graph)),
    ));
}
```

## Where it is going

- **Now**: skeletons, skins and clips. If your game uses basic skeleton animation, you can
  already move to Tween2d.
- **Next**: probably constraints, such as IK; there are none yet.
- **The editor**: not planned for now. Keep the animation software you use today, and let an AI
  tool move your files into a Tween2d project.
  Want to lead the editor? [Take it over](https://github.com/Lior-Dahapour/Tween2d/blob/main/CONTRIBUTING.md#the-editor-needs-a-lead).
- **The goal**: a complete 2D animation tool for Bevy, from skeletons to simulation such as smoke
  and water, maybe lights, and much more.

[CONTRIBUTING.md](https://github.com/Lior-Dahapour/Tween2d/blob/main/CONTRIBUTING.md) says why it is built this way, and how to help.

## License

[MIT](https://github.com/Lior-Dahapour/Tween2d/blob/main/LICENSE-MIT) or [Apache-2.0](https://github.com/Lior-Dahapour/Tween2d/blob/main/LICENSE-APACHE), as you prefer. The knight in `apps/knight` is by
[ChiliGames](https://opengameart.org/content/knight-and-knight-animation), CC0.
