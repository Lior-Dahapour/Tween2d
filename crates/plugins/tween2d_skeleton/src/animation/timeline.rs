//! [`Timeline`]: one list of times, and the values of the bones that share it.

use bevy_curve::cores::{ChunkedUnevenCore, InterpolationDatum, uneven_interp};
use bevy_math::VectorSpace;

use super::key_curve::{KeyCurve, KeyShape};
use crate::BoneId;

/// Bones whose keys are at the same times.
#[derive(Debug, Clone)]
pub(super) struct Timeline<T> {
    pub bones: Vec<BoneId>,
    /// The times, and at each one a value per bone, side by side in memory.
    pub keys: ChunkedUnevenCore<T>,
    /// For each of `keys`' values, its curve to the next key: 0 is a straight line, others are one
    /// past their index in the clip's shapes. Empty when all are straight.
    pub curves: Vec<u16>,
}

impl<T: VectorSpace<Scalar = f32>> Timeline<T> {
    /// Calls `write` with each bone and its value at `time`.
    ///
    /// Before the first key it is the first value, after the last the last. `shapes` are the
    /// clip's.
    pub fn sample(&self, time: f32, shapes: &[KeyShape], mut write: impl FnMut(BoneId, T)) {
        match uneven_interp(&self.keys.times, time) {
            InterpolationDatum::Exact(key)
            | InterpolationDatum::LeftTail(key)
            | InterpolationDatum::RightTail(key) => {
                for (&bone, &value) in self.bones.iter().zip(self.row(&self.keys.values, key)) {
                    write(bone, value);
                }
            }
            InterpolationDatum::Between(key, next, part) => {
                let from = self.row(&self.keys.values, key);
                let to = self.row(&self.keys.values, next);
                let ways = self.bones.iter().zip(from).zip(to);
                if self.curves.is_empty() {
                    for ((&bone, from), &to) in ways {
                        write(bone, from.lerp(to, part));
                    }
                } else {
                    for (((&bone, from), &to), &curve) in ways.zip(self.row(&self.curves, key)) {
                        let part = match curve {
                            0 => part,
                            _ => shapes[usize::from(curve) - 1].at(part),
                        };
                        write(bone, from.lerp(to, part));
                    }
                }
            }
        }
    }

    /// Each bone's keys: time, value and curve to the next; `curves` are the clip's.
    pub fn keys_by_bone(
        &self,
        curves: &[KeyCurve],
    ) -> impl Iterator<Item = (BoneId, impl Iterator<Item = (f32, T, KeyCurve)>)> {
        self.bones.iter().enumerate().map(move |(column, &bone)| {
            let times = self.keys.times.iter().enumerate();
            let keys = times.map(move |(key, &time)| {
                let place = key * self.bones.len() + column;
                let curve = match self.curves.get(place) {
                    None | Some(0) => KeyCurve::LINE,
                    Some(&curve) => curves[usize::from(curve) - 1],
                };
                (time, self.keys.values[place], curve)
            });
            (bone, keys)
        })
    }

    /// Makes one timeline of those with the same times: one search for all their bones.
    pub fn merge(timelines: Vec<Self>) -> Vec<Self> {
        let mut groups: Vec<Vec<Self>> = Vec::new();
        for timeline in timelines {
            let same = |group: &&mut Vec<Self>| group[0].keys.times == timeline.keys.times;
            match groups.iter_mut().find(same) {
                Some(group) => group.push(timeline),
                None => groups.push(vec![timeline]),
            }
        }
        groups.iter().map(|group| Self::join(group)).collect()
    }

    /// One timeline of all of `group`, whose times are the same.
    fn join(group: &[Self]) -> Self {
        let bones: Vec<_> = group.iter().flat_map(|one| &one.bones).copied().collect();
        let times = &group[0].keys.times;
        let mut values = Vec::with_capacity(times.len() * bones.len());
        let mut curves = Vec::new();
        let straight = group.iter().all(|one| one.curves.is_empty());
        for key in 0..times.len() {
            for one in group {
                values.extend_from_slice(one.row(&one.keys.values, key));
                if one.curves.is_empty() && !straight {
                    curves.extend(one.bones.iter().map(|_| 0));
                } else if !straight {
                    curves.extend_from_slice(one.row(&one.curves, key));
                }
            }
        }
        let keys = ChunkedUnevenCore::new(times.iter().copied(), values, bones.len());
        Self {
            keys: keys.expect("the times come from a timeline"),
            bones,
            curves,
        }
    }

    /// What `list` has for each bone at key `key`.
    fn row<'a, V>(&self, list: &'a [V], key: usize) -> &'a [V] {
        let bones = self.bones.len();
        &list[key * bones..][..bones]
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use super::*;

    /// The wave: an arm and a leg at 0, 0.3 and 1 second.
    fn wave() -> Timeline<f32> {
        let values = [0.0, 0.0, 90.0, 10.0, 20.0, -4.0];
        Timeline {
            bones: vec![BoneId::new(4), BoneId::new(1)],
            keys: ChunkedUnevenCore::new([0.0, 0.3, 1.0], values, 2).expect("two values a key"),
            curves: Vec::new(),
        }
    }

    fn at(timeline: &Timeline<f32>, time: f32) -> Vec<(usize, f32)> {
        let mut all = Vec::new();
        timeline.sample(time, &[], |bone, value| all.push((bone.index(), value)));
        all
    }

    #[test]
    fn each_bone_has_its_own_value_at_a_key() {
        assert_eq!(at(&wave(), 0.3), [(4, 90.0), (1, 10.0)]);
        assert_eq!(at(&wave(), 1.0), [(4, 20.0), (1, -4.0)]);
    }

    #[test]
    fn between_keys_each_bone_goes_straight() {
        // halfway from 0.3 to 1
        let [(4, arm), (1, leg)] = at(&wave(), 0.65)[..] else {
            panic!("an arm, then a leg");
        };
        assert!((arm - 55.0).abs() < 1e-3, "{arm}");
        assert!((leg - 3.0).abs() < 1e-3, "{leg}");
    }

    #[test]
    fn outside_the_keys_the_nearest_one_holds() {
        assert_eq!(at(&wave(), -1.0), at(&wave(), 0.0));
        assert_eq!(at(&wave(), 9.0), at(&wave(), 1.0));
    }
}
