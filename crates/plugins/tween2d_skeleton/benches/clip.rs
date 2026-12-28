//! Working out one skeleton's pose from one clip.

use std::hint::black_box;

use bevy_curve::EaseFunction::Linear;
use bevy_math::Vec2;
use criterion::{Criterion, criterion_group, criterion_main};
use tween2d_core::Transform2d;
use tween2d_skeleton::{KeyCurve, SkeletonCurve, SkeletonTemplate};

/// Bones and keys of a typical character's walk.
const BONES: usize = 30;
const KEYS: usize = 25;

/// Every bone turns; `apart` moves each bone's inner keys, so none share their times.
fn clip(rig: &SkeletonTemplate, curve: KeyCurve, apart: f32) -> SkeletonCurve {
    let clip = rig.bones().iter().enumerate();
    let clip = clip.fold(SkeletonCurve::builder(rig), |clip, (index, bone)| {
        let keys = (0..KEYS).map(|key| {
            let time = key as f32 / (KEYS - 1) as f32;
            let inner = key != 0 && key != KEYS - 1;
            let time = time + if inner { apart * index as f32 } else { 0.0 };
            (time, (key * 7 % 5) as f32 * 0.1, curve)
        });
        clip.rotate(&bone.name, keys)
    });
    clip.build().expect("the clip is valid")
}

fn sample(c: &mut Criterion) {
    let rig = (0..BONES).fold(SkeletonTemplate::builder("rig"), |rig, bone| {
        rig.add(&format!("bone {bone}"), None, Transform2d::IDENTITY)
    });
    let rig = rig.build().expect("the rig is valid");
    let line = KeyCurve::from(Linear);
    let bezier = KeyCurve::Bezier(Vec2::new(0.4, 0.0), Vec2::new(0.6, 1.0));
    let mut group = c.benchmark_group("sample 30 bones");
    for (name, clip) in [
        ("straight, same times", clip(&rig, line, 0.0)),
        ("bezier, same times", clip(&rig, bezier, 0.0)),
        ("straight, own times", clip(&rig, line, 0.0005)),
    ] {
        let mut pose = vec![Transform2d::IDENTITY; BONES];
        let mut time = 0.0;
        group.bench_function(name, |b| {
            b.iter(|| {
                // a step that visits all of the clip, in no order the processor could learn
                time = (time + 0.618_034) % 1.0;
                clip.sample(black_box(time), &mut pose);
                black_box(&mut pose);
            });
        });
    }
    group.finish();
}

criterion_group!(benches, sample);
criterion_main!(benches);
