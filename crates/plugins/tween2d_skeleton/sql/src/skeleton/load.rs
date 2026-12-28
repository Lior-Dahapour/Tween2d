//! From rows to a [`SkeletonTemplate`].

use bevy_color::LinearRgba;
use bevy_math::Vec2;
use rusqlite::Connection;
use tween2d_core::Transform2d;
use tween2d_skeleton::{BoneGroup, SkeletonBuilder, SkeletonTemplate};
use uuid::Uuid;

use crate::SkeletonSqlError;

/// A skeleton's name.
const NAME: &str = "SELECT name FROM skeletons WHERE id = ?1";

/// A skeleton's bones, parents first. A bone that no root leads to comes last, for the builder to
/// refuse.
const BONES: &str = "
    WITH RECURSIVE depths (bone, depth) AS (
        SELECT id, 0 FROM bones WHERE skeleton = ?1 AND parent IS NULL
        UNION ALL
        SELECT bones.id, depth + 1 FROM bones JOIN depths ON bones.parent = depths.bone
    )
    SELECT bones.id, bones.name, parents.name,
           bones.x, bones.y, bones.rotation, bones.scale_x, bones.scale_y
    FROM bones
    LEFT JOIN bones AS parents ON parents.id = bones.parent
    LEFT JOIN depths ON depths.bone = bones.id
    WHERE bones.skeleton = ?1
    ORDER BY depth NULLS LAST, bones.name";

/// A skeleton's slots, back to front.
const SLOTS: &str = "
    SELECT slots.id, slots.name, bones.name, r, g, b, a, hidden
    FROM slots JOIN bones ON bones.id = slots.bone
    WHERE slots.skeleton = ?1
    ORDER BY draw_order, slots.name";

const GROUPS: &str = "SELECT id, name FROM bone_groups WHERE skeleton = ?1 ORDER BY name";

const GROUP_BONES: &str = "
    SELECT bones.name
    FROM bone_group_bones JOIN bones ON bones.id = bone_group_bones.bone
    WHERE bone_group = ?1";

/// The skeleton with id `id` in `project`.
///
/// # Errors
///
/// If `project` has no such skeleton, or its rows are one that can't exist.
pub fn load_skeleton(project: &Connection, id: Uuid) -> Result<SkeletonTemplate, SkeletonSqlError> {
    let name: String = project.query_row(NAME, [id], |row| row.get(0))?;
    let skeleton = SkeletonTemplate::builder(&name).with_id(id);
    let skeleton = add_bones(project, id, skeleton)?;
    let skeleton = add_slots(project, id, skeleton)?;
    let skeleton = add_groups(project, id, skeleton)?;
    skeleton
        .build()
        .map_err(|source| SkeletonSqlError::Skeleton {
            skeleton: name,
            source,
        })
}

fn add_bones(
    project: &Connection,
    id: Uuid,
    mut skeleton: SkeletonBuilder,
) -> rusqlite::Result<SkeletonBuilder> {
    let mut bones = project.prepare(BONES)?;
    let mut bones = bones.query([id])?;
    while let Some(bone) = bones.next()? {
        let name: String = bone.get(1)?;
        let parent: Option<String> = bone.get(2)?;
        let setup = Transform2d {
            translation: Vec2::new(bone.get(3)?, bone.get(4)?),
            rotation: bone.get(5)?,
            scale: Vec2::new(bone.get(6)?, bone.get(7)?),
        };
        skeleton = skeleton.add_with_id(bone.get(0)?, &name, parent.as_deref(), setup);
    }
    Ok(skeleton)
}

fn add_slots(
    project: &Connection,
    id: Uuid,
    mut skeleton: SkeletonBuilder,
) -> rusqlite::Result<SkeletonBuilder> {
    let mut slots = project.prepare(SLOTS)?;
    let mut slots = slots.query([id])?;
    while let Some(slot) = slots.next()? {
        let (name, bone): (String, String) = (slot.get(1)?, slot.get(2)?);
        let tint = LinearRgba::new(slot.get(3)?, slot.get(4)?, slot.get(5)?, slot.get(6)?);
        skeleton = skeleton.add_slot_with_id(slot.get(0)?, &name, &bone, tint);
        if slot.get(7)? {
            skeleton = skeleton.hidden();
        }
    }
    Ok(skeleton)
}

fn add_groups(
    project: &Connection,
    id: Uuid,
    mut skeleton: SkeletonBuilder,
) -> rusqlite::Result<SkeletonBuilder> {
    let mut groups = project.prepare(GROUPS)?;
    let mut groups = groups.query([id])?;
    let mut group_bones = project.prepare(GROUP_BONES)?;
    while let Some(group) = groups.next()? {
        let (id, name): (Uuid, String) = (group.get(0)?, group.get(1)?);
        let mut builder = BoneGroup::builder(&name);
        let mut bones = group_bones.query([id])?;
        while let Some(bone) = bones.next()? {
            builder = builder.with_bone(&bone.get::<_, String>(0)?);
        }
        skeleton = skeleton.add_group(builder);
    }
    Ok(skeleton)
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_skeleton::SkeletonError;
    use tween2d_sql::open_project;

    use super::*;
    use crate::create_tables;

    const MAN: Uuid = Uuid::from_u128(1);

    /// A project with a man, his rows out of order, next to a dog with a bone of the same name.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        let id = |id| Uuid::from_u128(id).simple();
        let rows = format!(
            "INSERT INTO skeletons (id, name) VALUES (x'{man}', 'man'), (x'{dog}', 'dog');
             INSERT INTO bones (id, skeleton, parent, name, x, y, rotation, scale_x) VALUES
                 (x'{hand}', x'{man}', x'{arm}', 'a hand', 4, 0, 0, 1),
                 (x'{arm}', x'{man}', x'{hip}', 'arm', 10, -0.5, 1.5, 2),
                 (x'{hip}', x'{man}', NULL, 'hip', 0, 0, 0, 1);
             INSERT INTO bones (skeleton, name) VALUES (x'{dog}', 'hip');
             INSERT INTO slots (id, skeleton, bone, name, draw_order, r, a, hidden) VALUES
                 (x'{sword}', x'{man}', x'{hand}', 'sword', 7, 0.5, 0.25, 1),
                 (x'{body}', x'{man}', x'{hip}', 'body', 2, 1, 1, 0);
             INSERT INTO bone_groups (id, skeleton, name) VALUES (x'{upper}', x'{man}', 'upper');
             INSERT INTO bone_group_bones VALUES
                 (x'{upper}', x'{hand}'), (x'{upper}', x'{arm}');",
            man = MAN.simple(),
            hip = id(2),
            arm = id(3),
            hand = id(4),
            body = id(5),
            sword = id(6),
            upper = id(7),
            dog = id(8),
        );
        project.execute_batch(&rows).expect("the rows are valid");
        project
    }

    #[test]
    fn rows_in_any_order_load_as_the_skeleton_built_by_hand() {
        let at = |x, y| Transform2d::from_translation(Vec2::new(x, y));
        let arm = Transform2d {
            rotation: 1.5,
            scale: Vec2::new(2.0, 1.0),
            ..at(10.0, -0.5)
        };
        let id = Uuid::from_u128;
        let man = SkeletonTemplate::builder("man")
            .add_with_id(id(2), "hip", None, Transform2d::IDENTITY)
            .add_with_id(id(3), "arm", Some("hip"), arm)
            .add_with_id(id(4), "a hand", Some("arm"), at(4.0, 0.0))
            .add_slot_with_id(id(5), "body", "hip", LinearRgba::WHITE)
            .add_slot_with_id(
                id(6),
                "sword",
                "a hand",
                LinearRgba::new(0.5, 1.0, 1.0, 0.25),
            )
            .hidden()
            .add_group(BoneGroup::builder("upper").with_bone_and_below("arm"))
            .build()
            .unwrap();
        let loaded = load_skeleton(&project(), MAN).unwrap();
        assert_eq!((loaded.id(), loaded.name()), (MAN, "man"));
        assert_eq!(loaded.bones(), man.bones());
        assert_eq!(loaded.slots(), man.slots());
        assert_eq!(loaded.groups(), man.groups());
    }

    #[test]
    fn a_slot_goes_between_two_others() {
        let project = project();
        project
            .execute_batch(
                "INSERT INTO slots (skeleton, bone, name, draw_order)
                     SELECT skeleton, bone, 'belt', 8 FROM slots WHERE name = 'body';
                 UPDATE slots SET draw_order = draw_order + 1 WHERE draw_order >= 7;
                 INSERT INTO slots (skeleton, bone, name, draw_order)
                     SELECT skeleton, bone, 'cape', 7 FROM slots WHERE name = 'body';
                 -- in the same place as the body
                 INSERT INTO slots (skeleton, bone, name, draw_order)
                     SELECT skeleton, bone, 'badge', 2 FROM slots WHERE name = 'body';",
            )
            .unwrap();
        let man = load_skeleton(&project, MAN).unwrap();
        let slots: Vec<_> = man.slots().iter().map(|slot| &*slot.name).collect();
        assert_eq!(slots, ["badge", "body", "cape", "sword", "belt"]);
    }

    #[test]
    fn bones_in_a_circle_are_refused() {
        let project = project();
        let circle = "UPDATE bones SET parent = (SELECT id FROM bones WHERE name = 'a hand')
                      WHERE name = 'arm'";
        project.execute(circle, ()).unwrap();
        match load_skeleton(&project, MAN) {
            Err(SkeletonSqlError::Skeleton { source: error, .. }) => {
                assert_eq!(error, SkeletonError::UnknownParent("arm".into()));
            }
            other => panic!("{other:?}"),
        }
    }
}
