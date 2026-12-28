//! The clip tables, written in `tables.sql`.

pub(crate) const TABLES: &str = include_str!("tables.sql");

// AI-generated tests.
#[cfg(test)]
mod tests {
    use rusqlite::{Connection, ErrorCode};
    use tween2d_sql::open_project;

    use crate::create_tables;

    /// A man with an arm that holds a sword, his upper body as a group, and an attack on it that
    /// turns the arm and shows the sword.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        project
            .execute_batch(
                r#"INSERT INTO skeletons (id, name) VALUES (x'01', 'man');
                 INSERT INTO bones (id, skeleton, name) VALUES (x'02', x'01', 'arm');
                 INSERT INTO slots (id, skeleton, bone, name, draw_order)
                     VALUES (x'03', x'01', x'02', 'sword', 0);
                 INSERT INTO bone_groups (id, skeleton, name) VALUES (x'04', x'01', 'upper');
                 INSERT INTO clips (id, skeleton, name, layer)
                     VALUES (x'05', x'01', 'attack', x'04');
                 INSERT INTO timelines (clip, kind, bone, slot, keys) VALUES
                     (x'05', 'turn', x'02', NULL, '[[0, 0, {"Ease": "Linear"}], [0.5, 1.2, {"Ease": "Linear"}]]'),
                     (x'05', 'show', NULL, x'03', '[[0, true]]');"#,
            )
            .expect("the rows are valid");
        project
    }

    fn count(project: &Connection, table: &str) -> i64 {
        let count = format!("SELECT count(*) FROM {table}");
        project
            .query_row(&count, (), |row| row.get(0))
            .expect("the table is there")
    }

    fn refused(project: &Connection, kind: &str, bone: &str, slot: &str) -> bool {
        let timeline = format!(
            "INSERT INTO timelines (clip, kind, bone, slot, keys)
             VALUES (x'05', '{kind}', {bone}, {slot}, '[]')"
        );
        project
            .execute(&timeline, ())
            .unwrap_err()
            .sqlite_error_code()
            == Some(ErrorCode::ConstraintViolation)
    }

    #[test]
    fn a_clip_has_one_timeline_per_bone_or_slot_of_each_kind() {
        let project = project();
        assert!(refused(&project, "turn", "x'02'", "NULL"));
        assert!(refused(&project, "show", "NULL", "x'03'"));
        let moved =
            "INSERT INTO timelines (clip, kind, bone, keys) VALUES (x'05', 'move', x'02', '[]')";
        project.execute(moved, ()).unwrap();
    }

    #[test]
    fn a_turn_or_move_needs_a_bone_and_a_show_a_slot() {
        let project = project();
        project.execute("DELETE FROM timelines", ()).unwrap();
        for (kind, bone, slot) in [
            ("turn", "NULL", "x'03'"),
            ("move", "NULL", "NULL"),
            ("move", "x'02'", "x'03'"),
            ("show", "x'02'", "NULL"),
            ("show", "x'02'", "x'03'"),
            ("scale", "x'02'", "NULL"),
        ] {
            assert!(refused(&project, kind, bone, slot), "{kind} {bone} {slot}");
        }
    }

    #[test]
    fn a_deleted_bone_or_slot_takes_its_timeline_with_it() {
        let project = project();
        project.execute("DELETE FROM slots", ()).unwrap();
        assert_eq!(count(&project, "timelines"), 1);
        project.execute("DELETE FROM bones", ()).unwrap();
        assert_eq!(count(&project, "timelines"), 0);
        assert_eq!(count(&project, "clips"), 1);
    }

    #[test]
    fn a_group_a_clip_is_a_layer_on_stays() {
        let deleted = project().execute("DELETE FROM bone_groups", ());
        assert_eq!(
            deleted.unwrap_err().sqlite_error_code(),
            Some(ErrorCode::ConstraintViolation)
        );
    }

    #[test]
    fn a_deleted_skeleton_takes_its_clips_with_it() {
        let project = project();
        project.execute("DELETE FROM skeletons", ()).unwrap();
        for table in ["clips", "timelines"] {
            assert_eq!(count(&project, table), 0, "{table}");
        }
    }
}
