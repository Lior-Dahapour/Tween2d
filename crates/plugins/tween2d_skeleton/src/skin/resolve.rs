//! [`resolve_slots`]: which drawable each slot of a skeleton shows, from its equipped skins.

use bevy_asset::AssetId;
use bevy_log::warn;

use super::{SkinTemplate, SlotDrawable};
use crate::SkeletonTemplate;

/// Fills `out` with each slot's drawable, by slot index; on each slot the top skin wins.
///
/// `skins` come bottom to top. A skin made for another skeleton template is skipped.
/// `out` is reused, so once it has grown to the slot count this allocates nothing.
pub(crate) fn resolve_slots<'a>(
    skeleton: &SkeletonTemplate,
    skins: impl IntoIterator<Item = (AssetId<SkinTemplate>, &'a SkinTemplate)>,
    out: &mut Vec<Option<SlotDrawable>>,
) {
    out.clear();
    out.resize(skeleton.slots().len(), None);
    for (id, skin) in skins {
        // skip skins that weren't meant for this skeleton
        if skin.skeleton() != skeleton.id() {
            warn!(
                "skin {:?} is for another skeleton, not {:?}; skipped",
                skin.name(),
                skeleton.name()
            );
            continue;
        }
        // place the drawable into the slots from bottom to top , so top always win
        for (index, drawable) in (0..).zip(skin.drawables()) {
            // a slot the skeleton doesn't have draws nothing
            if let Some(slot) = out.get_mut(drawable.slot.index()) {
                *slot = Some(SlotDrawable { skin: id, index });
            }
        }
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_asset::Handle;
    use bevy_color::LinearRgba;
    use tween2d_core::Transform2d;
    use uuid::Uuid;

    use super::*;

    /// A rig with three slots: head, body, hand.
    fn rig() -> SkeletonTemplate {
        SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("head", "hip", LinearRgba::WHITE)
            .add_slot("body", "hip", LinearRgba::WHITE)
            .add_slot("hand", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid")
    }

    fn id(n: u128) -> AssetId<SkinTemplate> {
        Handle::from(Uuid::from_u128(n)).id()
    }

    fn drawn(skin: u128, index: u16) -> Option<SlotDrawable> {
        Some(SlotDrawable {
            skin: id(skin),
            index,
        })
    }

    /// A skin for `rig` that draws an image on each named slot.
    fn skin(rig: &SkeletonTemplate, slots: &[&str]) -> SkinTemplate {
        slots
            .iter()
            .fold(SkinTemplate::builder("skin", rig), |skin, slot| {
                skin.add_image(slot, Handle::default(), Transform2d::IDENTITY)
            })
            .build()
            .expect("the skin is valid")
    }

    #[test]
    fn the_top_skin_wins_each_slot_it_draws() {
        let rig = rig();
        let base = skin(&rig, &["body", "head"]);
        let helmet = skin(&rig, &["head"]);
        let (base, helmet) = ((id(1), &base), (id(2), &helmet));
        let mut out = Vec::new();

        resolve_slots(&rig, [base, helmet], &mut out);
        assert_eq!(out, [drawn(2, 0), drawn(1, 0), None]);

        resolve_slots(&rig, [helmet, base], &mut out);
        assert_eq!(out, [drawn(1, 1), drawn(1, 0), None]);
    }

    #[test]
    fn a_skin_for_another_rig_changes_nothing() {
        let rig = rig();
        let other_rig = self::rig();
        let base = skin(&rig, &["head"]);
        let stranger = skin(&other_rig, &["head", "hand"]);
        let mut out = Vec::new();

        resolve_slots(&rig, [(id(1), &base), (id(2), &stranger)], &mut out);
        assert_eq!(out, [drawn(1, 0), None, None]);
    }

    #[test]
    fn no_skins_leave_every_slot_empty() {
        let rig = rig();
        let mut out = vec![drawn(7, 0); 5];

        resolve_slots(&rig, [], &mut out);
        assert_eq!(out, [None, None, None]);
    }

    #[test]
    fn a_slot_the_rig_does_not_have_is_ignored() {
        // the same rig (same id), before and after it lost its other slots
        let full = rig();
        let shorter = SkeletonTemplate::builder("rig")
            .with_id(full.id())
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("head", "hip", LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let base = skin(&full, &["head", "hand"]);
        let mut out = Vec::new();

        resolve_slots(&shorter, [(id(1), &base)], &mut out);
        assert_eq!(out, [drawn(1, 0)]);
    }
}
