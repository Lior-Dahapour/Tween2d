//! `.t2clip`: a [`SkeletonCurve`] in a file, next to the path of its skeleton.

use bevy_animation::AnimationClip;
use bevy_asset::{AssetLoader, AssetPath, LoadContext, io::Reader};
use bevy_curve::EaseFunction;
use bevy_math::Vec2;
use bevy_reflect::TypePath;
use serde::{Deserialize, Serialize};
use tween2d_skeleton::{BoneId, KeyCurve, SkeletonCurve, SkeletonTemplate};

use crate::{SkeletonFileError, file::Kind};

const KIND: Kind = Kind {
    extension: "t2clip",
    mark: *b"T2CL",
    version: 4,
};

/// What a `.t2clip` holds. A change here needs a new version in [`KIND`].
#[derive(Serialize, Deserialize)]
struct ClipFile<'a> {
    /// The path of its `.t2skel`, from this file's folder.
    skeleton: &'a str,
    /// The group of bones it takes over, if it is a layer.
    layer: Option<&'a str>,
    /// The curves its keys use, each once.
    curves: Vec<CurveFile>,
    /// In radians.
    #[serde(borrow)]
    turns: Vec<TimelineFile<'a, f32>>,
    #[serde(borrow)]
    moves: Vec<TimelineFile<'a, [f32; 2]>>,
    #[serde(borrow)]
    shows: Vec<SlotKeysFile<'a>>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
enum CurveFile {
    /// Saved by Bevy's own serde.
    Ease(EaseFunction),
    Bezier([f32; 2], [f32; 2]),
}

/// Bones whose keys are at the same times.
#[derive(Serialize, Deserialize)]
struct TimelineFile<'a, T> {
    times: Vec<f32>,
    #[serde(borrow)]
    bones: Vec<BoneKeysFile<'a, T>>,
}

#[derive(Serialize, Deserialize)]
struct BoneKeysFile<'a, T> {
    bone: &'a str,
    /// One per time.
    values: Vec<T>,
    /// One per time: 0 is a straight line, others are one past their index in
    /// [`ClipFile::curves`]. Empty when all are straight.
    curves: Vec<u16>,
}

#[derive(Serialize, Deserialize)]
struct SlotKeysFile<'a> {
    slot: &'a str,
    /// Each key's time, and whether the slot is shown from then on.
    keys: Vec<(f32, bool)>,
}

/// The bytes of a `.t2clip` file that holds `clip`, made for `skeleton`, whose own file is at
/// `skeleton_path`.
///
/// The path starts from the folder the `.t2clip` will be in, such as `../human.t2skel`; from the
/// asset folder if it starts with `/`.
///
/// # Errors
///
/// If `clip` was made for another skeleton.
pub fn save_clip(
    clip: &SkeletonCurve,
    skeleton: &SkeletonTemplate,
    skeleton_path: &AssetPath,
) -> Result<Vec<u8>, SkeletonFileError> {
    if clip.skeleton() != skeleton.id() {
        return Err(SkeletonFileError::WrongSkeleton);
    }
    let mut curves = Vec::new();
    let turns = timelines(clip.rotations(), skeleton, &mut curves, |turn| turn);
    let moves = timelines(
        clip.translations(),
        skeleton,
        &mut curves,
        |offset: Vec2| offset.to_array(),
    );
    let shows = clip.shown_slots().map(|(slot, keys)| SlotKeysFile {
        slot: &skeleton.slot(slot).name,
        keys: keys.to_vec(),
    });
    let curves = curves.into_iter().map(|curve| match curve {
        KeyCurve::Ease(ease) => CurveFile::Ease(ease),
        KeyCurve::Bezier(a, b) => CurveFile::Bezier(a.to_array(), b.to_array()),
    });
    Ok(KIND.save(&ClipFile {
        skeleton: &skeleton_path.to_string(),
        layer: clip.layer().map(|group| &*skeleton.group(group).name),
        curves: curves.collect(),
        turns,
        moves,
        shows: shows.collect(),
    }))
}

/// The keys of `bones`, those with the same times together; their curves join `curves`, each once.
fn timelines<'a, T, V>(
    bones: impl Iterator<Item = (BoneId, impl Iterator<Item = (f32, T, KeyCurve)>)>,
    skeleton: &'a SkeletonTemplate,
    curves: &mut Vec<KeyCurve>,
    save: fn(T) -> V,
) -> Vec<TimelineFile<'a, V>> {
    let mut timelines: Vec<TimelineFile<V>> = Vec::new();
    for (bone, keys) in bones {
        let mut times = Vec::new();
        let mut saved = BoneKeysFile {
            bone: &skeleton.bone(bone).name,
            values: Vec::new(),
            curves: Vec::new(),
        };
        for (time, value, curve) in keys {
            times.push(time);
            saved.values.push(save(value));
            saved.curves.push(number(curves, curve));
        }
        if saved.curves.iter().all(|&curve| curve == 0) {
            saved.curves.clear();
        }
        match timelines.iter_mut().find(|other| other.times == times) {
            Some(timeline) => timeline.bones.push(saved),
            None => timelines.push(TimelineFile {
                times,
                bones: vec![saved],
            }),
        }
    }
    timelines
}

/// The number a [`BoneKeysFile`] has for `curve`, which joins `curves` if it is new.
fn number(curves: &mut Vec<KeyCurve>, curve: KeyCurve) -> u16 {
    if curve == KeyCurve::Ease(EaseFunction::Linear) {
        return 0;
    }
    let known = curves.iter().position(|other| *other == curve);
    let index = known.unwrap_or_else(|| {
        curves.push(curve);
        curves.len() - 1
    });
    u16::try_from(index + 1).expect("a clip holds at most 65,535 different curves")
}

/// The clip in `file`, fitted to `skeleton`.
fn build_clip(
    file: &ClipFile,
    skeleton: &SkeletonTemplate,
) -> Result<SkeletonCurve, SkeletonFileError> {
    let mut clip = SkeletonCurve::builder(skeleton);
    if let Some(group) = file.layer {
        clip = clip.layer(group);
    }
    for timeline in &file.turns {
        for bone in &timeline.bones {
            clip = clip.rotate(bone.bone, keys(file, timeline, bone, |turn| turn)?);
        }
    }
    for timeline in &file.moves {
        for bone in &timeline.bones {
            clip = clip.translate(bone.bone, keys(file, timeline, bone, Vec2::from)?);
        }
    }
    for show in &file.shows {
        clip = clip.show(show.slot, show.keys.iter().copied());
    }
    Ok(clip.build()?)
}

/// The keys of `bone`, in `timeline` of `file`, as the builder takes them.
fn keys<V: Copy, T>(
    file: &ClipFile,
    timeline: &TimelineFile<V>,
    bone: &BoneKeysFile<V>,
    load: fn(V) -> T,
) -> Result<Vec<(f32, T, KeyCurve)>, SkeletonFileError> {
    let count = timeline.times.len();
    let straight = bone.curves.is_empty();
    if bone.values.len() != count || !(straight || bone.curves.len() == count) {
        return Err(SkeletonFileError::Damaged);
    }
    let keys = timeline.times.iter().zip(&bone.values).enumerate();
    let keys = keys.map(|(key, (&time, &value))| {
        let curve = match bone.curves.get(key) {
            None | Some(0) => KeyCurve::Ease(EaseFunction::Linear),
            Some(&number) => match file.curves.get(usize::from(number) - 1) {
                Some(&CurveFile::Ease(ease)) => KeyCurve::Ease(ease),
                Some(&CurveFile::Bezier(a, b)) => KeyCurve::Bezier(a.into(), b.into()),
                None => return Err(SkeletonFileError::Damaged),
            },
        };
        Ok((time, load(value), curve))
    });
    keys.collect()
}

/// Loads a `.t2clip` file as Bevy's [`AnimationClip`], for the skeletons of the `.t2skel` it was
/// saved with.
#[derive(Debug, Default, TypePath)]
pub struct ClipLoader;

impl AssetLoader for ClipLoader {
    type Asset = AnimationClip;
    type Settings = ();
    type Error = SkeletonFileError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        context: &mut LoadContext<'_>,
    ) -> Result<AnimationClip, SkeletonFileError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file: ClipFile = KIND.load(&bytes)?;
        let skeleton = context.path().resolve_embed_str(file.skeleton)?;
        let skeleton = context
            .load_builder()
            .load_value::<SkeletonTemplate>(skeleton)
            .await
            .map_err(Box::new)?;
        Ok(build_clip(&file, skeleton.get())?.into())
    }

    fn extensions(&self) -> &[&str] {
        &[KIND.extension]
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_color::LinearRgba;
    use bevy_curve::JumpAt;
    use tween2d_core::Transform2d;
    use tween2d_skeleton::{BoneGroup, SkeletonCurveError};

    use super::*;

    /// A skeleton with `bones`, all roots, a sword on the arm, and the arm as its upper body.
    fn rig(bones: &[&str]) -> SkeletonTemplate {
        let mut rig = SkeletonTemplate::builder("rig");
        for bone in bones {
            rig = rig.add(bone, None, Transform2d::IDENTITY);
        }
        let rig = rig
            .add_slot("sword", "arm", LinearRgba::WHITE)
            .add_group(BoneGroup::builder("upper").with_bone("arm"));
        rig.build().expect("the rig is valid")
    }

    /// The arm turns to 2 with a curve while the hip goes straight to 4, and the arm jumps to
    /// (1, 0) at 0.5; the sword shows from 0 to 0.5. A layer for the upper body.
    fn file() -> ClipFile<'static> {
        let keys = |bone, values, curves| BoneKeysFile {
            bone,
            values,
            curves,
        };
        ClipFile {
            skeleton: "rig.t2skel",
            layer: Some("upper"),
            curves: vec![
                CurveFile::Bezier([0.5, 0.0], [0.5, 1.0]),
                CurveFile::Ease(EaseFunction::Steps(1, JumpAt::End)),
            ],
            turns: vec![TimelineFile {
                times: vec![0.0, 1.0],
                bones: vec![
                    keys("arm", vec![0.0, 2.0], vec![1, 0]),
                    keys("hip", vec![0.0, 4.0], Vec::new()),
                ],
            }],
            moves: vec![TimelineFile {
                times: vec![0.0, 0.5],
                bones: vec![BoneKeysFile {
                    bone: "arm",
                    values: vec![[0.0, 0.0], [1.0, 0.0]],
                    curves: vec![2, 0],
                }],
            }],
            shows: vec![SlotKeysFile {
                slot: "sword",
                keys: vec![(0.0, true), (0.5, false)],
            }],
        }
    }

    #[test]
    fn a_clip_moves_its_bones_by_name_when_their_order_changed() {
        let rig = rig(&["head", "arm", "hip"]);
        let clip = build_clip(&file(), &rig).expect("it fits");
        let at = |time| {
            let mut pose = [Transform2d::IDENTITY; 3];
            clip.sample(time, &mut pose);
            pose
        };
        let [head, arm, hip] = at(0.25);
        assert_eq!(head, Transform2d::IDENTITY);
        assert!(arm.rotation > 0.0 && arm.rotation < 0.4, "{arm:?}");
        assert_eq!(arm.translation, Vec2::ZERO);
        assert!((hip.rotation - 1.0).abs() < 1e-5, "{hip:?}");
        let [_, arm, _] = at(0.5);
        assert!((arm.rotation - 1.0).abs() < 1e-3, "{arm:?}");
        assert_eq!(arm.translation, Vec2::X);
    }

    #[test]
    fn a_clip_that_doesn_t_fit_is_refused() {
        match build_clip(&file(), &rig(&["arm"])) {
            Err(SkeletonFileError::Clip(error)) => {
                assert_eq!(error, SkeletonCurveError::UnknownBone("hip".into()));
            }
            other => panic!("{other:?}"),
        }
        let rig = rig(&["arm", "hip"]);
        let mut lower = file();
        lower.layer = Some("lower");
        match build_clip(&lower, &rig) {
            Err(SkeletonFileError::Clip(error)) => {
                assert_eq!(error, SkeletonCurveError::UnknownGroup("lower".into()));
            }
            other => panic!("{other:?}"),
        }
        let damage: [fn(&mut ClipFile); 3] = [
            |file| file.turns[0].bones[0].values.truncate(1),
            |file| file.turns[0].bones[0].curves.truncate(1),
            |file| file.turns[0].bones[0].curves[0] = 3,
        ];
        for damage in damage {
            let mut file = file();
            damage(&mut file);
            let refused = build_clip(&file, &rig);
            assert!(matches!(refused, Err(SkeletonFileError::Damaged)));
        }
    }

    #[test]
    fn saving_a_loaded_clip_gives_the_same_bytes() {
        let rig = rig(&["arm", "hip"]);
        for layer in [Some("upper"), None] {
            let file = ClipFile { layer, ..file() };
            let clip = build_clip(&file, &rig).expect("it fits");
            assert_eq!(clip.layer(), layer.and_then(|name| rig.find_group(name)));
            let saved = save_clip(&clip, &rig, &"rig.t2skel".into()).expect("its own skeleton");
            assert_eq!(saved, KIND.save(&file));
        }
    }

    #[test]
    fn a_damaged_byte_never_panics() {
        let rig = rig(&["arm", "hip"]);
        let bytes = KIND.save(&file());
        for index in 0..bytes.len() {
            assert!(KIND.load::<ClipFile>(&bytes[..index]).is_err());
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut damaged = bytes.clone();
                damaged[index] = value;
                // a number or a letter may still be valid; only a panic is wrong
                if let Ok(file) = KIND.load(&damaged) {
                    let _ = build_clip(&file, &rig);
                }
            }
        }
    }

    /// If this fails, files already saved can't be read any more: give [`KIND`] a new version.
    #[test]
    fn version_4_is_these_bytes() {
        let [half, one, two, four] = [0.5_f32, 1.0, 2.0, 4.0].map(f32::to_le_bytes);
        let zero = [0; 4];
        let expected = [
            &b"T2CL\x04\x00\x0arig.t2skel"[..],
            // a layer
            b"\x01\x05upper",
            // two curves: a bezier, then Bevy's shape 37, one step, jump at the end
            &[2, 1],
            &half,
            &zero,
            &half,
            &one,
            &[0, 37, 1, 1],
            // turns: one timeline, two times, two bones
            &[1, 2],
            &zero,
            &one,
            b"\x02\x03arm\x02",
            &zero,
            &two,
            &[2, 1, 0],
            b"\x03hip\x02",
            &zero,
            &four,
            &[0],
            // moves: one timeline, two times, one bone
            &[1, 2],
            &zero,
            &half,
            b"\x01\x03arm\x02",
            &zero,
            &zero,
            &one,
            &zero,
            &[2, 2, 0],
            // shows: one slot, two keys
            b"\x01\x05sword\x02",
            &zero,
            &[1],
            &half,
            &[0],
        ];
        assert_eq!(KIND.save(&file()), expected.concat());
    }

    /// If this fails, Bevy numbers its shapes anew, and saved clips would play others: give
    /// [`KIND`] a new version.
    #[test]
    fn bevy_s_shapes_keep_their_numbers() {
        use EaseFunction::*;
        let shapes = [
            Linear,
            QuadraticIn,
            QuadraticOut,
            QuadraticInOut,
            CubicIn,
            CubicOut,
            CubicInOut,
            QuarticIn,
            QuarticOut,
            QuarticInOut,
            QuinticIn,
            QuinticOut,
            QuinticInOut,
            SmoothStepIn,
            SmoothStepOut,
            SmoothStep,
            SmootherStepIn,
            SmootherStepOut,
            SmootherStep,
            SineIn,
            SineOut,
            SineInOut,
            CircularIn,
            CircularOut,
            CircularInOut,
            ExponentialIn,
            ExponentialOut,
            ExponentialInOut,
            ElasticIn,
            ElasticOut,
            ElasticInOut,
            BackIn,
            BackOut,
            BackInOut,
            BounceIn,
            BounceOut,
            BounceInOut,
            Steps(3, JumpAt::Start),
            Elastic(1.0),
        ];
        for (number, shape) in shapes.iter().enumerate() {
            let bytes = postcard::to_stdvec(shape).expect("a Vec has room");
            assert_eq!(usize::from(bytes[0]), number, "{shape:?}");
        }
        let jumps = [JumpAt::Start, JumpAt::End, JumpAt::None, JumpAt::Both];
        for (number, jump) in jumps.iter().enumerate() {
            let bytes = postcard::to_stdvec(jump).expect("a Vec has room");
            assert_eq!(usize::from(bytes[0]), number, "{jump:?}");
        }
    }
}
