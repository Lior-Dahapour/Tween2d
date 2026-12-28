//! Tween2d's demo: a knight walks, attacks while he walks, and changes his color.
//!
//! `cargo run --manifest-path apps/knight/Cargo.toml`; Space attacks, C changes his color.
//!
//! `assets` is written by `tween2d export knight assets`, from `knight.t2dproj`. The art is by
//! ChiliGames (CC0): <https://opengameart.org/content/knight-and-knight-animation>.

use bevy::prelude::*;
use tween2d_bevy::prelude::*;

/// His skins, one per color.
const COLORS: [&str; 4] = ["blue", "red", "green", "bronze"];

/// World units per pixel: he is about 380 units tall.
const ZOOM: f32 = 0.7;

#[derive(Component)]
struct Knight {
    attack: AnimationNodeIndex,
    colors: [Handle<SkinTemplate>; COLORS.len()],
    wears: usize,
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Tween2d Demo".into(),
                    ..default()
                }),
                ..default()
            }),
            Tween2dPlugins,
        ))
        .add_systems(Startup, setup)
        .add_systems(Update, (attack, change_color))
        .run();
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let view = OrthographicProjection {
        scale: ZOOM,
        ..OrthographicProjection::default_2d()
    };
    commands.spawn((Camera2d, Projection::Orthographic(view)));

    // the attack is a layer: it comes after the walk, so it plays over it
    let clips =
        ["walk", "attack"].map(|clip| assets.load(format!("skeletons/knight/clips/{clip}.t2clip")));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]).repeat();

    let colors = COLORS.map(|color| assets.load(format!("skeletons/knight/skins/{color}.t2skin")));
    commands.spawn((
        SkeletonInitial {
            rig: assets.load("skeletons/knight/knight.t2skel"),
            skins: vec![colors[0].clone()],
        },
        player,
        AnimationGraphHandle(graphs.add(graph)),
        Knight {
            attack: nodes[1],
            colors,
            wears: 0,
        },
    ));
}

/// Space starts the attack; once it ends, his arms walk again.
fn attack(keys: Res<ButtonInput<KeyCode>>, mut knights: Query<(&Knight, &mut AnimationPlayer)>) {
    for (knight, mut player) in &mut knights {
        if keys.just_pressed(KeyCode::Space) {
            player.start(knight.attack);
        } else if player
            .animation(knight.attack)
            .is_some_and(|attack| attack.is_finished())
        {
            player.stop(knight.attack);
        }
    }
}

fn change_color(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut knights: Query<(Entity, &mut Knight)>,
) {
    if !keys.just_pressed(KeyCode::KeyC) {
        return;
    }
    for (entity, mut knight) in &mut knights {
        let old = knight.colors[knight.wears].id();
        knight.wears = (knight.wears + 1) % COLORS.len();
        let new = knight.colors[knight.wears].clone();
        commands.entity(entity).unequip_skin(old).equip_skin(new);
    }
}
