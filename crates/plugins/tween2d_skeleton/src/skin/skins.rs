//! [`SkeletonSkins`]: the skins a skeleton has equipped, and [`SkeletonDrawables`]: what each
//! slot shows from them.

use bevy_asset::{AssetId, Assets, Handle};
use bevy_ecs::{component::Component, reflect::ReflectComponent};
use bevy_reflect::Reflect;

use super::{Drawable, SkinDrawable, SkinTemplate};

/// The skins a skeleton has equipped, bottom to top: on each slot, the top skin with a drawable wins.
///
/// Read-only: change it with [`SkinCommands`](super::SkinCommands).
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component)]
#[require(SkeletonDrawables)]
pub struct SkeletonSkins {
    skins: Vec<Handle<SkinTemplate>>,
}

impl SkeletonSkins {
    /// The equipped skins, bottom to top.
    pub fn skins(&self) -> &[Handle<SkinTemplate>] {
        &self.skins
    }

    /// Puts `skin` on top; a skin already equipped moves to the top.
    pub(crate) fn equip(&mut self, skin: Handle<SkinTemplate>) {
        self.unequip(skin.id());
        self.skins.push(skin);
    }

    /// Takes `skin` off; `false` if it wasn't equipped.
    pub(crate) fn unequip(&mut self, skin: AssetId<SkinTemplate>) -> bool {
        let Some(index) = self.skins.iter().position(|equipped| equipped.id() == skin) else {
            return false;
        };
        self.skins.remove(index);
        true
    }
}

/// The drawable a slot shows: which one of which skin, so skeletons share the skin's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect)]
pub struct SlotDrawable {
    pub(super) skin: AssetId<SkinTemplate>,
    /// Into the skin's drawables: at most one per slot, so it fits like a slot index.
    pub(super) index: u16,
}

impl SlotDrawable {
    /// The skin it is in.
    pub fn skin(&self) -> AssetId<SkinTemplate> {
        self.skin
    }

    /// The drawable, looked up in `skins`; `None` if its skin is no longer loaded.
    pub fn get<'a>(&self, skins: &'a Assets<SkinTemplate>) -> Option<&'a Drawable> {
        Some(&self.with_slot(skins)?.drawable)
    }

    /// The same, with the slot it is on.
    fn with_slot<'a>(&self, skins: &'a Assets<SkinTemplate>) -> Option<&'a SkinDrawable> {
        let skin = skins.get(self.skin)?;
        skin.drawables().get(usize::from(self.index))
    }
}

/// What each slot of a skeleton has to show, by slot index; `None` draws nothing there.
///
/// Marked changed only when that is new, also when only the content of a skin it wears is: to
/// follow it, use `Changed`. Whether a slot is visible now is in
/// [`SkeletonBones`](crate::SkeletonBones).
#[derive(Component, Debug, Clone, Default, Reflect)]
#[reflect(Component)]
pub struct SkeletonDrawables {
    pub(super) slots: Vec<Option<SlotDrawable>>,
}

impl SkeletonDrawables {
    /// Each slot's drawable, by slot index; empty (nothing drawn) until first worked out.
    pub fn slots(&self) -> &[Option<SlotDrawable>] {
        &self.slots
    }

    /// Each slot that has a drawable, also hidden ones, looked up in `skins`, bottom to top.
    pub fn shown<'a>(
        &'a self,
        skins: &'a Assets<SkinTemplate>,
    ) -> impl Iterator<Item = &'a SkinDrawable> {
        self.slots
            .iter()
            .flatten()
            .filter_map(|slot| slot.with_slot(skins))
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn skin(n: u128) -> Handle<SkinTemplate> {
        Handle::from(Uuid::from_u128(n))
    }

    #[test]
    fn equipped_skins_stack_bottom_to_top() {
        let mut equipped = SkeletonSkins::default();
        equipped.equip(skin(1));
        equipped.equip(skin(2));
        equipped.equip(skin(3));
        assert_eq!(equipped.skins(), &[skin(1), skin(2), skin(3)]);
    }

    #[test]
    fn equipping_an_equipped_skin_moves_it_to_the_top() {
        let mut equipped = SkeletonSkins::default();
        equipped.equip(skin(1));
        equipped.equip(skin(2));
        equipped.equip(skin(1));
        assert_eq!(equipped.skins(), &[skin(2), skin(1)]);
    }

    #[test]
    fn unequip_takes_off_only_an_equipped_skin() {
        let mut equipped = SkeletonSkins::default();
        equipped.equip(skin(1));
        equipped.equip(skin(2));
        assert!(equipped.unequip(skin(1).id()));
        assert_eq!(equipped.skins(), &[skin(2)]);
        assert!(!equipped.unequip(skin(1).id()));
        assert_eq!(equipped.skins(), &[skin(2)]);
    }
}
