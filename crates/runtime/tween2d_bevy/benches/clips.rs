//! Whole frames of 1,000 skeletons playing clips, without drawing.

use std::time::Duration;

use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle},
};
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{AssetPlugin, Assets};
use bevy_curve::EaseFunction::Linear;
use criterion::{Criterion, criterion_group, criterion_main};
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{BoneGroup, SkeletonCurve, SkeletonInitial, SkeletonTemplate};

const SKELETONS: usize = 1000;
/// Bones, keys and clips of a typical character.
const BONES: usize = 30;
const KEYS: usize = 25;
const CLIPS: usize = 20;
/// Bones a layer takes over: an upper body.
const LAYER_BONES: usize = 20;

/// Skeletons that each play `playing` clips at once, of a graph that has [`CLIPS`]; with `layers`
/// its second half are layers, and each skeleton's second clip is one.
fn app(playing: usize, layers: bool) -> App {
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        AssetPlugin::default(),
        SkeletonPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        16,
    )));
    let rig = (0..BONES).fold(SkeletonTemplate::builder("rig"), |rig, bone| {
        rig.add(&format!("bone {bone}"), None, Transform2d::IDENTITY)
    });
    let upper = (0..LAYER_BONES).fold(BoneGroup::builder("upper"), |upper, bone| {
        upper.with_bone(&format!("bone {bone}"))
    });
    let rig = rig.add_group(upper).build().expect("the rig is valid");
    let clips: Vec<AnimationClip> = (0..CLIPS)
        .map(|clip| {
            let curve = rig
                .bones()
                .iter()
                .fold(SkeletonCurve::builder(&rig), |curve, bone| {
                    let keys = (0..KEYS).map(|key| {
                        let time = key as f32 / (KEYS - 1) as f32;
                        (time, ((key + clip) * 7 % 5) as f32 * 0.1, Linear)
                    });
                    curve.rotate(&bone.name, keys)
                });
            let curve = if layers && clip >= CLIPS / 2 {
                curve.layer("upper")
            } else {
                curve
            };
            curve.build().expect("the clip is valid").into()
        })
        .collect();
    let world = app.world_mut();
    let mut assets = world.resource_mut::<Assets<AnimationClip>>();
    let clips: Vec<_> = clips.into_iter().map(|clip| assets.add(clip)).collect();
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
    let rig = world.resource_mut::<Assets<SkeletonTemplate>>().add(rig);
    for skeleton in 0..SKELETONS {
        let mut player = AnimationPlayer::default();
        for clip in 0..playing {
            let node = if layers {
                nodes[skeleton % (CLIPS / 2) + clip * CLIPS / 2]
            } else {
                nodes[(skeleton + clip) % CLIPS]
            };
            let start = skeleton as f32 / SKELETONS as f32;
            player.play(node).repeat().seek_to(start);
        }
        let initial = SkeletonInitial {
            rig: rig.clone(),
            skins: Vec::new(),
        };
        world.spawn((initial, player, AnimationGraphHandle(graph.clone())));
    }
    // the skeletons are made and the graph is ready
    for _ in 0..5 {
        app.update();
    }
    app
}

fn frame(c: &mut Criterion) {
    let mut group = c.benchmark_group("a frame of 1000 skeletons");
    for (name, playing, layers) in [
        ("none plays", 0, false),
        ("a clip each", 1, false),
        ("two mixed each", 2, false),
        ("a clip and a layer each", 2, true),
    ] {
        let mut app = app(playing, layers);
        group.bench_function(name, |b| b.iter(|| app.update()));
    }
    group.finish();
}

criterion_group!(benches, frame);
criterion_main!(benches);
