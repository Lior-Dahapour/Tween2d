//! Lets Bevy's `AnimationPlayer` play a [`SkeletonCurve`].

use core::any::{Any, TypeId};

use bevy_animation::{
    AnimationClip, AnimationEntityMut, AnimationEvaluationError, AnimationTargetId,
    animation_curves::{AnimationCurve, AnimationCurveEvaluator, EvaluatorId},
    graph::AnimationNodeIndex,
};
use bevy_curve::Interval;
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_math::Vec2;
use fixedbitset::Block;
use tween2d_core::Transform2d;

use super::{SkeletonCurve, curve::BLOCK_BITS};
use crate::SkeletonBones;

impl From<SkeletonCurve> for AnimationClip {
    /// A clip that plays on the skeletons `curve` was made for, and on no others.
    fn from(curve: SkeletonCurve) -> Self {
        let mut clip = Self::default();
        clip.add_curve_to_target(AnimationTargetId(curve.skeleton), curve);
        clip
    }
}

impl AnimationCurve for SkeletonCurve {
    fn clone_value(&self) -> Box<dyn AnimationCurve> {
        Box::new(self.clone())
    }

    fn domain(&self) -> Interval {
        // an interval can't be empty
        let end = self.duration().max(f32::EPSILON);
        Interval::new(0.0, end).expect("the end is after 0")
    }

    fn evaluator_id(&self) -> EvaluatorId<'_> {
        EvaluatorId::Type(TypeId::of::<SkeletonCurveEvaluator>())
    }

    fn create_evaluator(&self) -> Box<dyn AnimationCurveEvaluator> {
        Box::new(SkeletonCurveEvaluator::default())
    }

    fn apply(
        &self,
        evaluator: &mut dyn AnimationCurveEvaluator,
        time: f32,
        weight: f32,
        node: AnimationNodeIndex,
    ) -> Result<(), AnimationEvaluationError> {
        evaluator
            .downcast_mut::<SkeletonCurveEvaluator>()
            .expect("Bevy keeps evaluators by the id above")
            .push(self, time, weight, node)
    }

    fn sample_clamped(&self, time: f32) -> Box<dyn Any> {
        let mut pose = self.setups.clone();
        self.sample(time, &mut pose);
        Box::new(pose)
    }
}

/// Mixes the clips one skeleton plays, then writes its bones and which slots are visible; reused
/// for the next skeleton.
///
/// Poses are kept relative to the setup pose, so clips can be added on top of others. Its two
/// parts are as in Bevy's trait: a stack of poses, and the register they are mixed in.
#[derive(Debug, Default)]
struct SkeletonCurveEvaluator {
    /// The skeleton's setup pose; empty until its first clip.
    setups: Vec<Transform2d>,
    /// Whole poses, one after the other.
    stack: Vec<Transform2d>,
    /// The weight and node of each pose in `stack`, and whether it is a layer's.
    entries: Vec<(f32, AnimationNodeIndex, bool)>,
    /// For each layer in `stack`: the blocks of its bones, then of its slots.
    stack_layers: Vec<Block>,
    /// Which slots each pose in `stack` shows: the blocks of its bit set, one pose after the other.
    stack_visible: Vec<Block>,
    register: Vec<Transform2d>,
    register_weight: Option<f32>,
    /// Slots can't be half visible: these are the heaviest pose's.
    register_visible: Vec<Block>,
    /// The weight of that pose.
    heaviest: f32,
}

impl SkeletonCurveEvaluator {
    /// Puts `curve`'s pose at `time` on the stack.
    fn push(
        &mut self,
        curve: &SkeletonCurve,
        time: f32,
        weight: f32,
        node: AnimationNodeIndex,
    ) -> Result<(), AnimationEvaluationError> {
        if self.setups.is_empty() {
            self.setups.extend_from_slice(&curve.setups);
        } else if self.setups.len() != curve.setups.len() {
            return Err(not_its_bones());
        }
        let start = self.stack.len();
        self.stack
            .resize(start + self.setups.len(), Transform2d::IDENTITY);
        curve.add_to(time, &mut self.stack[start..]);
        curve.push_visible(time, &mut self.stack_visible);
        if let Some(layer) = &curve.layer {
            self.stack_layers.extend_from_slice(layer.bones.as_slice());
            self.stack_layers.extend_from_slice(layer.slots.as_slice());
        }
        self.entries.push((weight, node, curve.layer.is_some()));
        Ok(())
    }

    /// Takes a layer's pose, just popped from `entries`, off the stack and lays its bones and slots
    /// over the register.
    fn lay_over(&mut self, weight: f32) {
        // every pose has as many blocks
        let slot_blocks = self.stack_visible.len() / (self.entries.len() + 1);
        let bone_blocks = self.setups.len().div_ceil(BLOCK_BITS);
        let start = self.stack.len() - self.setups.len();
        let visible_start = self.stack_visible.len() - slot_blocks;
        let layer_start = self.stack_layers.len() - bone_blocks - slot_blocks;
        let pose = &self.stack[start..];
        let visible = &self.stack_visible[visible_start..];
        let (bones, slots) = self.stack_layers[layer_start..].split_at(bone_blocks);
        if self.register_weight.is_none() {
            // nothing below: over the setup pose, which weighs nothing in a later mix
            self.register_weight = Some(0.0);
            self.heaviest = 0.0;
            self.register.clear();
            self.register.resize(pose.len(), Transform2d::IDENTITY);
            self.register_visible.clear();
            self.register_visible.extend_from_slice(visible);
        }
        for (block, &bits) in bones.iter().enumerate() {
            let mut left = bits;
            while left != 0 {
                let bone = block * BLOCK_BITS + left.trailing_zeros() as usize;
                // clears the lowest bit
                left &= left - 1;
                self.register[bone] = self.register[bone].blend(&pose[bone], weight);
            }
        }
        for ((below, &shown), &slots) in self.register_visible.iter_mut().zip(visible).zip(slots) {
            *below = *below & !slots | shown & slots;
        }
        self.stack.truncate(start);
        self.stack_visible.truncate(visible_start);
        self.stack_layers.truncate(layer_start);
    }

    /// Takes the top pose off the stack, if it is `node`'s, and mixes it into the register.
    fn combine(&mut self, node: AnimationNodeIndex, additive: bool) {
        let Some((weight, _, is_layer)) = self.entries.pop_if(|(_, top, _)| *top == node) else {
            return;
        };
        if is_layer {
            return self.lay_over(weight);
        }
        // every pose has as many blocks
        let blocks = self.stack_visible.len() / (self.entries.len() + 1);
        let visible = self
            .stack_visible
            .drain(self.stack_visible.len() - blocks..);
        let start = self.stack.len() - self.setups.len();
        let poses = self.stack.drain(start..);
        let total = self.register_weight.unwrap_or(0.0) + weight;
        let first = self.register_weight.replace(total).is_none();
        if first {
            self.register.clear();
        }
        if first || weight > self.heaviest {
            self.heaviest = weight;
            self.register_visible.clear();
            self.register_visible.extend(visible);
        }
        match (first, additive) {
            (true, false) => self.register.extend(poses),
            (true, true) => self
                .register
                .extend(poses.map(|pose| on_top(Transform2d::IDENTITY, pose, weight))),
            (false, true) => {
                for (mixed, pose) in self.register.iter_mut().zip(poses) {
                    *mixed = on_top(*mixed, pose, weight);
                }
            }
            (false, false) => {
                // all weights 0: nothing to mix, and 0 / 0 isn't a number
                let part = if total > 0.0 { weight / total } else { 0.0 };
                for (mixed, pose) in self.register.iter_mut().zip(poses) {
                    *mixed = mixed.blend(&pose, part);
                }
            }
        }
    }
}

impl AnimationCurveEvaluator for SkeletonCurveEvaluator {
    fn blend(&mut self, node: AnimationNodeIndex) -> Result<(), AnimationEvaluationError> {
        self.combine(node, false);
        Ok(())
    }

    fn add(&mut self, node: AnimationNodeIndex) -> Result<(), AnimationEvaluationError> {
        self.combine(node, true);
        Ok(())
    }

    fn push_blend_register(
        &mut self,
        weight: f32,
        node: AnimationNodeIndex,
    ) -> Result<(), AnimationEvaluationError> {
        if self.register_weight.take().is_some() {
            self.stack.append(&mut self.register);
            self.stack_visible.append(&mut self.register_visible);
            self.entries.push((weight, node, false));
        }
        Ok(())
    }

    fn commit(&mut self, mut entity: AnimationEntityMut) -> Result<(), AnimationEvaluationError> {
        let written = self.write(&mut entity);
        // the next skeleton starts clean, unless another curve of the clip failed: then Bevy skips this
        self.setups.clear();
        self.stack.clear();
        self.stack_visible.clear();
        self.stack_layers.clear();
        self.entries.clear();
        self.register_weight = None;
        written
    }
}

impl SkeletonCurveEvaluator {
    /// Writes the top pose into `entity`'s [`SkeletonBones`], marked changed only if they are.
    fn write(&self, entity: &mut AnimationEntityMut) -> Result<(), AnimationEvaluationError> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let mut skeleton = entity.get_mut::<SkeletonBones>().ok_or(
            AnimationEvaluationError::ComponentNotPresent(TypeId::of::<SkeletonBones>()),
        )?;
        let SkeletonBones { bones, visible } = skeleton.bypass_change_detection();
        if bones.len() != self.setups.len() {
            return Err(not_its_bones());
        }
        let pose = &self.stack[self.stack.len() - bones.len()..];
        let mut changed = false;
        for ((bone, &setup), &offset) in bones.iter_mut().zip(&self.setups).zip(pose) {
            let local = on_top(setup, offset, 1.0);
            changed |= bone.local != local;
            bone.local = local;
        }
        let blocks = self.stack_visible.len() / self.entries.len();
        let shown = &self.stack_visible[self.stack_visible.len() - blocks..];
        for (block, &shown) in visible.as_mut_slice().iter_mut().zip(shown) {
            changed |= *block != shown;
            *block = shown;
        }
        if changed {
            skeleton.set_changed();
        }
        Ok(())
    }
}

/// `pose` with `weight` of `offset` added.
fn on_top(pose: Transform2d, offset: Transform2d, weight: f32) -> Transform2d {
    Transform2d {
        translation: pose.translation + offset.translation * weight,
        rotation: pose.rotation + offset.rotation * weight,
        scale: pose.scale * Vec2::ONE.lerp(offset.scale, weight),
    }
}

/// The clip has other bones than the skeleton.
fn not_its_bones() -> AnimationEvaluationError {
    AnimationEvaluationError::PropertyNotPresent(TypeId::of::<SkeletonBones>())
}
