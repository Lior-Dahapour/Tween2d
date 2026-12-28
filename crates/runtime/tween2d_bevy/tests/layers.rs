//! Layers over other clips, played by Bevy's own player and graph.
//!
//! AI-generated tests.

use std::time::Duration;

use bevy::time::{TimePlugin, TimeUpdateStrategy};
use bevy_animation::{
    AnimationClip, AnimationPlayer,
    graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex},
    transition::AnimationTransitions,
};
use bevy_app::{App, TaskPoolPlugin};
use bevy_asset::{Asset, AssetPlugin, Assets, Handle};
use bevy_color::LinearRgba;
use bevy_curve::EaseFunction::Linear;
use bevy_ecs::entity::Entity;
use tween2d_bevy::SkeletonPlugin;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BoneGroup, SkeletonBones, SkeletonCurve, SkeletonCurveBuilder, SkeletonInitial,
    SkeletonTemplate,
};

const BONES: [&str; 4] = ["hip", "leg", "spine", "arm"];
const SLOTS: [&str; 3] = ["on back", "in hand", "eyes"];
const FRAME: Duration = Duration::from_millis(125);

/// The sword starts on the back, not in the hand.
fn rig() -> SkeletonTemplate {
    let turned = |turn| Transform2d::IDENTITY.with_rotation(turn);
    SkeletonTemplate::builder("rig")
        .add("hip", None, turned(0.1))
        .add("leg", Some("hip"), turned(0.2))
        .add("spine", Some("hip"), turned(0.3))
        .add("arm", Some("spine"), turned(0.4))
        .add_slot("on back", "spine", LinearRgba::WHITE)
        .add_slot("in hand", "arm", LinearRgba::WHITE)
        .hidden()
        .add_slot("eyes", "spine", LinearRgba::WHITE)
        .add_group(BoneGroup::builder("upper").with_bone_and_below("spine"))
        .add_group(BoneGroup::builder("arm").with_bone("arm"))
        .build()
        .expect("valid")
}

/// One second in which every bone turns by its own angle, times `speed`.
fn clip(rig: &SkeletonTemplate, speed: f32) -> SkeletonCurveBuilder<'_> {
    let bones = BONES.iter().zip([1.0, 2.0, 3.0, 4.0]);
    bones.fold(SkeletonCurve::builder(rig), |clip, (bone, turn)| {
        clip.rotate(bone, [(0.0, 0.0, Linear), (1.0, speed * turn, Linear)])
    })
}

/// Hides the eyes, and says nothing of the sword.
fn run(rig: &SkeletonTemplate) -> SkeletonCurve {
    clip(rig, 1.0)
        .show("eyes", [(0.0, false)])
        .build()
        .expect("valid")
}

/// Moves the sword from the back to the hand, and says nothing of the eyes.
fn draw(rig: &SkeletonTemplate) -> SkeletonCurve {
    clip(rig, -3.0)
        .layer("upper")
        .show("on back", [(0.0, true), (0.3, false)])
        .show("in hand", [(0.0, false), (0.3, true)])
        .build()
        .expect("valid")
}

struct Test {
    app: App,
    rig: SkeletonTemplate,
}

impl Test {
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            AssetPlugin::default(),
            SkeletonPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
        Self { app, rig: rig() }
    }

    fn add<A: Asset>(&mut self, asset: impl Into<A>) -> Handle<A> {
        self.app
            .world_mut()
            .resource_mut::<Assets<A>>()
            .add(asset.into())
    }

    /// A graph of `clips`, the last one on top.
    fn graph<const N: usize>(
        &mut self,
        clips: [SkeletonCurve; N],
    ) -> (AnimationGraph, [AnimationNodeIndex; N]) {
        let clips = clips.map(|clip| self.add::<AnimationClip>(clip));
        let (graph, nodes) = AnimationGraph::from_clips(clips);
        (graph, nodes.try_into().expect("a node per clip"))
    }

    fn spawn(&mut self, graph: AnimationGraph, player: AnimationPlayer) -> Entity {
        let rig = self.rig.clone();
        let initial = SkeletonInitial {
            rig: self.add(rig),
            skins: Vec::new(),
        };
        let graph = AnimationGraphHandle(self.add(graph));
        // the graph is ready a frame after it is added
        self.app.update();
        self.app.world_mut().spawn((initial, graph, player)).id()
    }

    /// Each bone's turn.
    fn turns(&self, skeleton: Entity) -> [f32; 4] {
        let bones = self
            .app
            .world()
            .get::<SkeletonBones>(skeleton)
            .expect("the skeleton is ready");
        core::array::from_fn(|bone| bones.bones()[bone].local.rotation)
    }

    /// Whether each of [`SLOTS`] is visible.
    fn shown(&self, skeleton: Entity) -> [bool; 3] {
        let bones = self
            .app
            .world()
            .get::<SkeletonBones>(skeleton)
            .expect("the skeleton is ready");
        SLOTS.map(|slot| bones.is_visible(self.rig.find_slot(slot).expect("in the rig")))
    }

    /// Each bone's turn when `clip` plays alone, at `time`.
    fn alone(&self, clip: &SkeletonCurve, time: f32) -> [f32; 4] {
        let mut pose = [Transform2d::IDENTITY; 4];
        clip.sample(time, &mut pose);
        pose.map(|bone| bone.rotation)
    }
}

/// A player that holds each node at 0.5 seconds, with its weight.
fn halfway<const N: usize>(playing: [(AnimationNodeIndex, f32); N]) -> AnimationPlayer {
    let mut player = AnimationPlayer::default();
    for (node, weight) in playing {
        player.play(node).set_weight(weight).seek_to(0.5).pause();
    }
    player
}

#[track_caller]
fn assert_close(turns: [f32; 4], expected: [f32; 4]) {
    let close = turns
        .iter()
        .zip(expected)
        .all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(close, "{turns:?} is not {expected:?}");
}

#[test]
fn a_layer_covers_its_bones_by_its_weight_and_leaves_the_others() {
    let mut test = Test::new();
    let (run, draw) = (run(&test.rig), draw(&test.rig));
    let (below, above) = (test.alone(&run, 0.5), test.alone(&draw, 0.5));
    let (graph, [run, draw]) = test.graph([run, draw]);
    for weight in [1.0, 0.5, 0.25] {
        // the layer is played first: only the graph's order counts
        let player = halfway([(draw, weight), (run, 1.0)]);
        let skeleton = test.spawn(graph.clone(), player);
        test.app.update();
        let part = |bone: usize| below[bone] + (above[bone] - below[bone]) * weight;
        assert_close(test.turns(skeleton), [below[0], below[1], part(2), part(3)]);
        // the sword is as the layer says, the eyes as the run says
        assert_eq!(test.shown(skeleton), [false, true, false]);
    }
}

#[test]
fn a_layer_replaces_its_bones_under_an_additive_node_too() {
    let mut test = Test::new();
    let (run, draw) = (run(&test.rig), draw(&test.rig));
    let (below, above) = (test.alone(&run, 0.5), test.alone(&draw, 0.5));
    let mut graph = AnimationGraph::new();
    let top = graph.add_additive_blend(1.0, graph.root);
    let base = graph.add_blend(1.0, top);
    let run = graph.add_clip(test.add(run), 1.0, base);
    let draw = graph.add_clip(test.add(draw), 1.0, top);
    let skeleton = test.spawn(graph, halfway([(run, 1.0), (draw, 1.0)]));
    test.app.update();
    assert_close(
        test.turns(skeleton),
        [below[0], below[1], above[2], above[3]],
    );
}

#[test]
fn the_top_layer_covers_the_one_below_whatever_their_weights() {
    let mut test = Test::new();
    let wave = clip(&test.rig, 2.0).layer("arm").build().unwrap();
    let (run, draw) = (run(&test.rig), draw(&test.rig));
    let [r, d, w] = [&run, &draw, &wave].map(|clip| test.alone(clip, 0.5));
    let (graph, [run, draw, wave]) = test.graph([run, draw, wave]);
    for (weight, arm) in [(1.0, w[3]), (0.5, (d[3] + w[3]) / 2.0)] {
        let player = halfway([(run, 1.0), (draw, 1.0), (wave, weight)]);
        let skeleton = test.spawn(graph.clone(), player);
        test.app.update();
        assert_close(test.turns(skeleton), [r[0], r[1], d[2], arm]);
    }
}

#[test]
fn a_layer_goes_on_and_finishes_while_the_clip_below_changes() {
    let mut test = Test::new();
    let idle = clip(&test.rig, 0.0).build().unwrap();
    let (run, draw) = (run(&test.rig), draw(&test.rig));
    let drawn = draw.clone();
    let (graph, [idle, run, draw]) = test.graph([idle, run, draw]);
    let mut player = AnimationPlayer::default();
    let mut transitions = AnimationTransitions::new();
    transitions.play(&mut player, idle, Duration::ZERO).repeat();
    player.play(draw);
    let skeleton = test.spawn(graph, player);
    let world = test.app.world_mut();
    world.entity_mut(skeleton).insert(transitions);
    for _ in 0..3 {
        test.app.update();
    }

    let world = test.app.world_mut();
    let mut players = world.query::<(&mut AnimationPlayer, &mut AnimationTransitions)>();
    let (mut player, mut transitions) = players.single_mut(world).unwrap();
    let before = player.animation(draw).unwrap().seek_time();
    transitions.play(&mut player, run, FRAME * 2).repeat();
    test.app.update();
    let player = test.app.world().get::<AnimationPlayer>(skeleton).unwrap();
    let time = player.animation(draw).unwrap().seek_time();
    assert_eq!(time, before + FRAME.as_secs_f32());
    // idle and run are half mixed, and the arm is still all the layer's
    assert!(player.is_playing_animation(idle) && player.is_playing_animation(run));
    let arm = test.alone(&drawn, time)[3];
    assert!((test.turns(skeleton)[3] - arm).abs() < 1e-5);

    for _ in 0..8 {
        test.app.update();
    }
    let player = test.app.world().get::<AnimationPlayer>(skeleton).unwrap();
    assert!(player.animation(draw).unwrap().is_finished());
    assert!(!player.animation(run).unwrap().is_finished());
}

#[test]
fn the_next_skeleton_is_not_covered() {
    let mut test = Test::new();
    let (run, draw) = (run(&test.rig), draw(&test.rig));
    let (below, above) = (test.alone(&run, 0.5), test.alone(&draw, 0.5));
    let (graph, [run, draw]) = test.graph([run, draw]);
    let first = test.spawn(graph.clone(), halfway([(run, 1.0), (draw, 1.0)]));
    let second = test.spawn(graph, halfway([(run, 1.0)]));
    test.app.update();
    assert_close(test.turns(first), [below[0], below[1], above[2], above[3]]);
    assert_close(test.turns(second), below);
    assert_eq!(test.shown(second), [true, false, false]);
}

#[test]
fn a_layer_over_nothing_is_over_the_setup_pose() {
    let mut test = Test::new();
    let draw = draw(&test.rig);
    let above = test.alone(&draw, 0.5);
    let (graph, [draw]) = test.graph([draw]);
    let skeleton = test.spawn(graph, halfway([(draw, 1.0)]));
    test.app.update();
    assert_close(test.turns(skeleton), [0.1, 0.2, above[2], above[3]]);
    assert_eq!(test.shown(skeleton), [false, true, true]);
}
