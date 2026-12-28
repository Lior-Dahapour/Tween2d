//! Loads a clip from its rows.

use bevy_math::Vec2;
use rusqlite::Connection;
use tween2d_skeleton::{KeyCurve, SkeletonCurve, SkeletonTemplate};
use uuid::Uuid;

use crate::SkeletonSqlError;

/// The clip's name and its layer's group, if it is one of the skeleton's clips.
const CLIP: &str = "SELECT clips.name, bone_groups.name FROM clips
                    LEFT JOIN bone_groups ON bone_groups.id = clips.layer
                    WHERE clips.id = ?1 AND clips.skeleton = ?2";

/// Each timeline of the clip, with the name of its bone or slot.
const TIMELINES: &str = "SELECT kind, coalesce(bones.name, slots.name), keys FROM timelines
                         LEFT JOIN bones ON bones.id = timelines.bone
                         LEFT JOIN slots ON slots.id = timelines.slot
                         WHERE clip = ?1";

/// The clip `id` in `project`, fitted to `skeleton`.
///
/// # Errors
///
/// If the clip isn't one of `skeleton`'s, its keys can't be read, or they don't fit `skeleton`.
pub fn load_clip(
    project: &Connection,
    id: Uuid,
    skeleton: &SkeletonTemplate,
) -> Result<SkeletonCurve, SkeletonSqlError> {
    let (name, layer): (String, Option<String>) =
        project.query_row(CLIP, (id, skeleton.id()), |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    let mut curve = SkeletonCurve::builder(skeleton);
    if let Some(group) = &layer {
        curve = curve.layer(group);
    }

    let mut timelines = project.prepare(TIMELINES)?;
    let mut rows = timelines.query([id])?;
    while let Some(row) = rows.next()? {
        let (kind, target, keys): (String, String, String) =
            (row.get(0)?, row.get(1)?, row.get(2)?);
        let bad = |source| SkeletonSqlError::BadKeys {
            skeleton: skeleton.name().into(),
            clip: name.clone(),
            bone_or_slot: target.clone(),
            source,
        };
        curve = match kind.as_str() {
            "turn" => {
                let keys: Vec<(f32, f32, KeyCurve)> = serde_json::from_str(&keys).map_err(bad)?;
                curve.rotate(&target, keys)
            }
            "move" => {
                let keys: Vec<(f32, Vec2, KeyCurve)> = serde_json::from_str(&keys).map_err(bad)?;
                curve.translate(&target, keys)
            }
            // the table allows only the three
            _ => {
                let keys: Vec<(f32, bool)> = serde_json::from_str(&keys).map_err(bad)?;
                curve.show(&target, keys)
            }
        };
    }
    curve.build().map_err(|source| SkeletonSqlError::Curve {
        skeleton: skeleton.name().into(),
        clip: name,
        source,
    })
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_curve::{EaseFunction, JumpAt};
    use tween2d_sql::open_project;

    use super::*;
    use crate::{create_tables, load_skeleton};

    const MAN: Uuid = Uuid::from_u128(1);
    const WOMAN: Uuid = Uuid::from_u128(2);
    const ATTACK: Uuid = Uuid::from_u128(3);

    /// A man whose upper body is his arm, which holds a sword, and an attack on it: the arm turns,
    /// the hip moves, the sword shows; and a woman without clips.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        let rows = format!(
            "INSERT INTO skeletons (id, name) VALUES (x'{man}', 'man'), (x'{woman}', 'woman');
             INSERT INTO bones (skeleton, name) VALUES (x'{man}', 'hip');
             INSERT INTO bones (skeleton, parent, name)
                 SELECT skeleton, id, 'arm' FROM bones WHERE name = 'hip';
             INSERT INTO slots (skeleton, bone, name, draw_order)
                 SELECT skeleton, id, 'sword', 0 FROM bones WHERE name = 'arm';
             INSERT INTO bone_groups (skeleton, name) VALUES (x'{man}', 'upper');
             INSERT INTO bone_group_bones
                 SELECT bone_groups.id, bones.id FROM bone_groups, bones WHERE bones.name = 'arm';
             INSERT INTO clips (id, skeleton, name, layer)
                 SELECT x'{attack}', skeleton, 'attack', id FROM bone_groups;",
            man = MAN.simple(),
            woman = WOMAN.simple(),
            attack = ATTACK.simple(),
        );
        project.execute_batch(&rows).expect("the rows are valid");
        for (kind, bone_or_slot, keys) in [
            (
                "turn",
                "arm",
                r#"[[0, 0, {"Bezier": [[0.25, 0.1], [0.25, 1.0]]}], [0.5, 1.2, {"Ease": "Linear"}]]"#,
            ),
            (
                "move",
                "hip",
                r#"[[0, [0, 0], {"Ease": {"Steps": [1, "End"]}}], [0.4, [0, 32.5124], {"Ease": "Linear"}]]"#,
            ),
            ("show", "sword", "[[0, true], [0.5, false]]"),
        ] {
            project
                .execute(
                    "INSERT INTO timelines (clip, kind, bone, slot, keys) VALUES (?1, ?2,
                         (SELECT id FROM bones WHERE name = ?3 AND ?2 != 'show'),
                         (SELECT id FROM slots WHERE name = ?3 AND ?2 = 'show'), ?4)",
                    (ATTACK, kind, bone_or_slot, keys),
                )
                .expect("the row is valid");
        }
        project
    }

    #[test]
    fn rows_load_as_the_clip_built_by_hand() {
        let project = project();
        let man = load_skeleton(&project, MAN).unwrap();
        let line = KeyCurve::Ease(EaseFunction::Linear);
        let bezier = KeyCurve::Bezier(Vec2::new(0.25, 0.1), Vec2::new(0.25, 1.0));
        let step = KeyCurve::Ease(EaseFunction::Steps(1, JumpAt::End));
        let attack = SkeletonCurve::builder(&man)
            .layer("upper")
            .rotate("arm", [(0.0, 0.0, bezier), (0.5, 1.2, line)])
            .translate(
                "hip",
                [
                    (0.0, Vec2::ZERO, step),
                    (0.4, Vec2::new(0.0, 32.5124), line),
                ],
            )
            .show("sword", [(0.0, true), (0.5, false)])
            .build()
            .unwrap();

        let loaded = load_clip(&project, ATTACK, &man).unwrap();
        assert_eq!(loaded.skeleton(), MAN);
        assert_eq!(loaded.layer(), attack.layer());
        let turns = |clip: &SkeletonCurve| -> Vec<_> {
            clip.rotations()
                .map(|(bone, keys)| (bone, keys.collect::<Vec<_>>()))
                .collect()
        };
        let moves = |clip: &SkeletonCurve| -> Vec<_> {
            clip.translations()
                .map(|(bone, keys)| (bone, keys.collect::<Vec<_>>()))
                .collect()
        };
        let shows = |clip: &SkeletonCurve| -> Vec<_> {
            clip.shown_slots()
                .map(|(slot, keys)| (slot, keys.to_vec()))
                .collect()
        };
        assert_eq!(turns(&loaded), turns(&attack));
        assert_eq!(moves(&loaded), moves(&attack));
        assert_eq!(shows(&loaded), shows(&attack));
    }

    #[test]
    fn a_clip_of_another_skeleton_is_refused() {
        let project = project();
        let woman = load_skeleton(&project, WOMAN).unwrap();
        let refused = load_clip(&project, ATTACK, &woman);
        assert!(matches!(refused, Err(SkeletonSqlError::Sql(_))));
    }

    #[test]
    fn keys_that_don_t_fit_name_the_clip_and_its_skeleton() {
        let project = project();
        project
            .execute("UPDATE timelines SET keys = '[]' WHERE kind = 'turn'", ())
            .unwrap();
        let man = load_skeleton(&project, MAN).unwrap();
        assert_eq!(
            load_clip(&project, ATTACK, &man).unwrap_err().to_string(),
            r#"clip "attack" of "man": bone "arm" has no keys"#
        );
    }

    #[test]
    fn broken_keys_name_the_clip_and_the_bone() {
        let project = project();
        project
            .execute(
                "UPDATE timelines SET keys = '[[0, 0.5]]' WHERE kind = 'turn'",
                (),
            )
            .unwrap();
        let man = load_skeleton(&project, MAN).unwrap();
        let error = load_clip(&project, ATTACK, &man).unwrap_err();
        assert!(
            matches!(&error, SkeletonSqlError::BadKeys { clip, bone_or_slot, .. }
            if clip == "attack" && bone_or_slot == "arm"),
            "{error}"
        );
    }
}
