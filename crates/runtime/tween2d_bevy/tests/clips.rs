//! Whole frames of clips: Bevy's player and graph moving skeletons.
//!
//! AI-generated tests.

use core::f32::consts::PI;
use std::time::Duration;

use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex},
};
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{Asset, AssetPlugin, Assets, Handle};
use bevy_curve::EaseFunction::Linear;
use bevy_ecs::{change_detection::DetectChanges, entity::Entity, world::Ref};
use bevy_math::Vec2;
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{SkeletonBones, SkeletonCurve, SkeletonInitial, SkeletonTemplate};

/// One frame, in seconds.
const FRAME: f32 = 0.125;

/// A hip at (5, 0), and an arm on it turned by 1 radian.
fn rig() -> SkeletonTemplate {
    let hip = Transform2d::from_translation(Vec2::new(5.0, 0.0));
    SkeletonTemplate::builder("rig")
        .add("hip", None, hip)
        .add("arm", Some("hip"), Transform2d::IDENTITY.with_rotation(1.0))
        .build()
        .expect("the rig is valid")
}

/// The arm turns by `from` to `to`, in one second.
fn turn(rig: &SkeletonTemplate, from: f32, to: f32) -> SkeletonCurve {
    SkeletonCurve::builder(rig)
        .rotate("arm", [(0.0, from, Linear), (1.0, to, Linear)])
        .build()
        .expect("the clip is valid")
}

/// An app whose every frame is [`FRAME`] long.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        AssetPlugin::default(),
        SkeletonPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        FRAME,
    )));
    app
}

fn add<A: Asset>(app: &mut App, asset: impl Into<A>) -> Handle<A> {
    app.world_mut().resource_mut::<Assets<A>>().add(asset)
}

/// A skeleton of `rig` with `player` on `graph`, which a frame has made ready.
fn spawn(
    app: &mut App,
    rig: &SkeletonTemplate,
    graph: AnimationGraph,
    player: AnimationPlayer,
) -> Entity {
    let rig = add(app, rig.clone());
    let graph = AnimationGraphHandle(add(app, graph));
    // Bevy plays a new graph from the next frame on
    app.update();
    let skins = Vec::new();
    let initial = SkeletonInitial { rig, skins };
    app.world_mut().spawn((initial, graph, player)).id()
}

/// A graph where `curves` are mixed, and their nodes.
fn mix<const N: usize>(
    app: &mut App,
    curves: [SkeletonCurve; N],
) -> (AnimationGraph, Vec<AnimationNodeIndex>) {
    AnimationGraph::from_clips(curves.map(|curve| add::<AnimationClip>(app, curve)))
}

/// The local transform of the hip and the arm.
fn locals(app: &App, skeleton: Entity) -> [Transform2d; 2] {
    let bones = app.world().get::<SkeletonBones>(skeleton);
    let bones = bones.expect("the rig is loaded").bones();
    [bones[0].local, bones[1].local]
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn a_playing_clip_moves_its_skeleton_from_the_first_frame_and_loops() {
    let (mut app, rig) = (app(), rig());
    let (graph, nodes) = mix(&mut app, [turn(&rig, 2.0, 10.0)]);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]).repeat();
    let skeleton = spawn(&mut app, &rig, graph, player);
    // over a second, so it starts again
    for frame in 0..12 {
        app.update();
        let time = ((frame + 1) as f32 * FRAME) % 1.0;
        let [hip, arm] = locals(&app, skeleton);
        // on top of the setup's 1 radian
        assert!(
            close(arm.rotation, 1.0 + 2.0 + 8.0 * time),
            "frame {frame}: {arm:?}"
        );
        assert_eq!(hip.translation, Vec2::new(5.0, 0.0));
        let bones = app.world().get::<SkeletonBones>(skeleton).expect("filled");
        // the world pass ran after it, in the same frame
        let world = bones.world(rig.find_bone("arm").expect("it has one"));
        let expected = Vec2::from_angle(arm.rotation);
        assert!(
            world
                .expect("filled")
                .matrix2
                .x_axis
                .abs_diff_eq(expected, 1e-4)
        );
    }
}

#[test]
fn two_clips_mix_by_weight_also_more_than_half_a_circle_apart() {
    let (mut app, rig) = (app(), rig());
    // like a raised arm over a walk's
    let still = [0.0, 1.2 * PI].map(|at| turn(&rig, at, at));
    let (graph, nodes) = mix(&mut app, still);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]).set_weight(1.0);
    player.play(nodes[1]).set_weight(3.0);
    let skeleton = spawn(&mut app, &rig, graph, player);
    app.update();
    let turned = locals(&app, skeleton)[1].rotation - 1.0;
    // three quarters of the way, not around the other side
    assert!(close(turned, 0.9 * PI), "{turned}");
}

#[test]
fn a_mix_inside_a_mix_counts_by_its_own_weight() {
    let (mut app, rig) = (app(), rig());
    let [low, high, other] =
        [0.2, 0.6, 0.1].map(|at| add::<AnimationClip>(&mut app, turn(&rig, at, at)));
    let mut graph = AnimationGraph::new();
    let inner = graph.add_blend(3.0, graph.root);
    let low = graph.add_clip(low, 1.0, inner);
    let high = graph.add_clip(high, 1.0, inner);
    let other = graph.add_clip(other, 1.0, graph.root);
    let mut player = AnimationPlayer::default();
    player.play(low);
    player.play(high).set_weight(3.0);
    player.play(other);
    let skeleton = spawn(&mut app, &rig, graph, player);
    app.update();
    // inside: 1 part of 0.2 and 3 of 0.6 are 0.5; outside: 3 parts of that and 1 of 0.1
    let arm = locals(&app, skeleton)[1];
    assert!(close(arm.rotation, 1.0 + 0.4), "{arm:?}");
}

#[test]
fn a_bone_the_next_clip_does_not_move_goes_back_to_its_setup_smoothly() {
    let rig = rig();
    // the wave turns the arm; the walk only moves the hip
    let walk = SkeletonCurve::builder(&rig)
        .translate("hip", [(0.0, Vec2::new(4.0, 0.0), Linear)])
        .build()
        .expect("valid");
    // the wave fades out as the walk fades in
    for walks in [0.0, 0.25, 0.5, 0.75, 0.99, 1.0] {
        let mut app = app();
        let (graph, nodes) = mix(&mut app, [turn(&rig, 2.0, 2.0), walk.clone()]);
        let mut player = AnimationPlayer::default();
        player.play(nodes[0]).set_weight(1.0 - walks);
        player.play(nodes[1]).set_weight(walks);
        let skeleton = spawn(&mut app, &rig, graph, player);
        app.update();
        let [hip, arm] = locals(&app, skeleton);
        assert!(
            close(arm.rotation, 1.0 + 2.0 * (1.0 - walks)),
            "{walks}: {arm:?}"
        );
        assert!(
            close(hip.translation.x, 5.0 + 4.0 * walks),
            "{walks}: {hip:?}"
        );
    }
}

#[test]
fn clips_added_on_top_of_another_do_not_add_the_setup_again() {
    let (mut app, rig) = (app(), rig());
    let sway = SkeletonCurve::builder(&rig)
        .translate("hip", [(0.0, Vec2::new(4.0, 2.0), Linear)])
        .rotate("arm", [(0.0, 0.5, Linear)])
        .build()
        .expect("valid");
    let clips = [turn(&rig, 0.25, 0.25), sway].map(|curve| add::<AnimationClip>(&mut app, curve));
    let mut graph = AnimationGraph::new();
    let both = graph.add_additive_blend(1.0, graph.root);
    let nodes = clips.map(|clip| graph.add_clip(clip, 1.0, both));
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]).set_weight(0.8);
    player.play(nodes[1]).set_weight(0.5);
    let skeleton = spawn(&mut app, &rig, graph, player);
    app.update();
    let [hip, arm] = locals(&app, skeleton);
    assert!(
        hip.translation.abs_diff_eq(Vec2::new(7.0, 1.0), 1e-4),
        "{hip:?}"
    );
    assert!(close(arm.rotation, 1.0 + 0.2 + 0.25), "{arm:?}");
    assert_eq!(arm.scale, Vec2::ONE);
}

#[test]
fn a_clip_of_another_skeleton_does_not_move_it_nor_its_neighbors() {
    let (mut app, rig) = (app(), rig());
    // the same bones: only its id tells it is another
    let other = self::rig();
    let (graph, nodes) = mix(&mut app, [turn(&other, 2.0, 2.0), turn(&rig, 3.0, 3.0)]);
    let mut wrong = AnimationPlayer::default();
    wrong.play(nodes[0]);
    let mut right = wrong.clone();
    right.play(nodes[1]);
    let wrong = spawn(&mut app, &rig, graph.clone(), wrong);
    let right = spawn(&mut app, &rig, graph, right);
    app.update();
    assert!(close(locals(&app, wrong)[1].rotation, 1.0));
    assert!(close(locals(&app, right)[1].rotation, 4.0));
}

#[test]
fn a_skeleton_whose_rig_has_other_bones_than_its_clip_is_left_alone() {
    let (mut app, rig) = (app(), rig());
    // the same id, one bone less: an older version of the file
    let old = SkeletonTemplate::builder("rig")
        .with_id(rig.id())
        .add("hip", None, Transform2d::IDENTITY)
        .build()
        .expect("valid");
    let still = SkeletonCurve::builder(&old)
        .rotate("hip", [(0.0, 2.0, Linear)])
        .build()
        .expect("valid");
    let (graph, nodes) = mix(&mut app, [still, turn(&rig, 3.0, 3.0)]);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]);
    let left_alone = spawn(&mut app, &rig, graph.clone(), player.clone());
    player.stop_all().play(nodes[1]);
    let playing = spawn(&mut app, &rig, graph, player);
    app.update();
    assert_eq!(
        locals(&app, left_alone),
        [rig.bones()[0].setup, rig.bones()[1].setup]
    );
    assert!(close(locals(&app, playing)[1].rotation, 4.0));
}

#[test]
fn a_finished_clip_holds_its_end_without_marking_the_bones_changed() {
    let (mut app, rig) = (app(), rig());
    let (graph, nodes) = mix(&mut app, [turn(&rig, 0.0, 8.0)]);
    let mut player = AnimationPlayer::default();
    player.play(nodes[0]);
    let skeleton = spawn(&mut app, &rig, graph, player);
    let changed = |app: &mut App| {
        app.update();
        let world = app.world_mut();
        let ticks = world.entity(skeleton).get_ref::<SkeletonBones>();
        ticks.map(|bones: Ref<SkeletonBones>| bones.last_changed())
    };
    for _ in 0..10 {
        app.update();
    }
    let before = changed(&mut app);
    assert!(close(locals(&app, skeleton)[1].rotation, 9.0));
    assert_eq!(changed(&mut app), before);
}
