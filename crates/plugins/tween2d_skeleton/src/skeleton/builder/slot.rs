//! [`SkeletonBuilder`]'s slots: added back to front, each following a bone added before it.

use bevy_color::LinearRgba;
use smol_str::SmolStr;
use uuid::Uuid;

use super::{SkeletonBuilder, SkeletonError};
use crate::{SlotId, SlotTemplate};

impl SkeletonBuilder {
    /// Adds a slot with a new id, in front of the slots so far; does nothing after an error.
    pub fn add_slot(self, name: &str, bone: &str, tint: LinearRgba) -> Self {
        self.add_slot_with_id(Uuid::new_v4(), name, bone, tint)
    }

    /// Adds a slot with id `id`, as loaded from the project file; does nothing after an error.
    pub fn add_slot_with_id(mut self, id: Uuid, name: &str, bone: &str, tint: LinearRgba) -> Self {
        if self.error.is_none()
            && let Err(error) = self.push_slot(id, name.into(), bone, tint)
        {
            self.error = Some(error);
        }
        self
    }

    /// Makes the slot just added start hidden, until a clip shows it; does nothing after an error.
    ///
    /// # Panics
    ///
    /// If no slot was added yet.
    pub fn hidden(mut self) -> Self {
        if self.error.is_none() {
            let slot = self.template.slots.last_mut();
            slot.expect("`hidden` comes after `add_slot`").hidden = true;
        }
        self
    }

    fn push_slot(
        &mut self,
        id: Uuid,
        name: SmolStr,
        bone: &str,
        tint: LinearRgba,
    ) -> Result<(), SkeletonError> {
        if name.is_empty() {
            return Err(SkeletonError::EmptySlotName);
        }
        if self.slot_names.contains(&name) {
            return Err(SkeletonError::DuplicateSlotName(name));
        }
        if self.slot_ids.contains(&id) {
            return Err(SkeletonError::DuplicateSlotId(id));
        }
        let bone = *self
            .names
            .get(bone)
            .ok_or_else(|| SkeletonError::UnknownBone(bone.into()))?;
        u16::try_from(self.template.slots.len())
            .map(SlotId::new)
            .map_err(|_| SkeletonError::TooManySlots)?;
        self.slot_names.insert(name.clone());
        self.slot_ids.insert(id);
        self.template.slots.push(SlotTemplate {
            id,
            name,
            bone,
            tint,
            hidden: false,
        });
        Ok(())
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_core::Transform2d;

    use super::*;
    use crate::SkeletonTemplate;

    fn with_bones() -> SkeletonBuilder {
        SkeletonTemplate::builder("hero")
            .add("hip", None, Transform2d::IDENTITY)
            .add("arm", Some("hip"), Transform2d::IDENTITY)
    }

    #[test]
    fn slots_follow_their_bone_and_keep_their_tint() {
        let red = LinearRgba::rgb(1.0, 0.0, 0.0);
        let template = with_bones()
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("hand", "arm", red)
            .build()
            .unwrap();

        let hand = template.slot(template.find_slot("hand").unwrap());
        assert_eq!(hand.bone, template.find_bone("arm").unwrap());
        assert_eq!(hand.tint, red);
        assert_eq!(template.find_slot("tail"), None);
    }

    #[test]
    fn only_the_slot_before_hidden_starts_hidden() {
        let template = with_bones()
            .add_slot("side", "hip", LinearRgba::WHITE)
            .add_slot("sword", "arm", LinearRgba::WHITE)
            .hidden()
            .add_slot("hand", "arm", LinearRgba::WHITE)
            .build()
            .unwrap();
        let hidden: Vec<_> = template.slots().iter().map(|slot| slot.hidden).collect();
        assert_eq!(hidden, [false, true, false]);
    }

    #[test]
    fn slots_draw_in_the_order_they_were_added() {
        let template = with_bones()
            .add_slot("back_arm", "arm", LinearRgba::WHITE)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("front_arm", "arm", LinearRgba::WHITE)
            .build()
            .unwrap();

        let order: Vec<&str> = template
            .slots()
            .iter()
            .map(|slot| slot.name.as_str())
            .collect();
        assert_eq!(order, ["back_arm", "body", "front_arm"]);
        assert_eq!(template.find_slot("front_arm").unwrap().index(), 2);
    }

    #[test]
    fn a_slot_and_a_bone_may_share_a_name() {
        let template = with_bones()
            .add_slot("arm", "arm", LinearRgba::WHITE)
            .build()
            .unwrap();
        assert!(template.find_slot("arm").is_some());
    }

    #[test]
    fn the_first_refused_slot_is_the_error() {
        let taken = Uuid::new_v4();
        let cases = [
            (Uuid::new_v4(), "", "hip", SkeletonError::EmptySlotName),
            (
                Uuid::new_v4(),
                "body",
                "hip",
                SkeletonError::DuplicateSlotName("body".into()),
            ),
            (taken, "hand", "arm", SkeletonError::DuplicateSlotId(taken)),
            (
                Uuid::new_v4(),
                "hand",
                "leg",
                SkeletonError::UnknownBone("leg".into()),
            ),
        ];
        for (id, name, bone, error) in cases {
            let builder = with_bones()
                .add_slot_with_id(taken, "body", "hip", LinearRgba::WHITE)
                .add_slot_with_id(id, name, bone, LinearRgba::WHITE);
            assert!(!builder.check(), "{error}");
            // ignored after an error
            let built = builder.add_slot("tail", "hip", LinearRgba::WHITE).build();
            assert_eq!(built.unwrap_err(), error);
        }
    }

    #[test]
    fn a_slot_cannot_follow_a_bone_added_after_it() {
        let built = SkeletonTemplate::builder("hero")
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add("hip", None, Transform2d::IDENTITY)
            .build();
        assert_eq!(built.unwrap_err(), SkeletonError::UnknownBone("hip".into()));
    }

    #[test]
    fn a_template_stops_at_65536_slots() {
        let mut builder = with_bones();
        for index in 0..=u16::MAX {
            builder = builder.add_slot(&format!("s{index}"), "hip", LinearRgba::WHITE);
        }
        assert!(builder.check());
        let builder = builder.add_slot("one too many", "hip", LinearRgba::WHITE);
        assert_eq!(builder.build().unwrap_err(), SkeletonError::TooManySlots);
    }
}
