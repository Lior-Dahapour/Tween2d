//! The skeleton tables, written in `tables.sql`.

pub(crate) const TABLES: &str = include_str!("tables.sql");

// AI-generated tests.
#[cfg(test)]
mod tests {
    use rusqlite::{Connection, ErrorCode};
    use tween2d_sql::open_project;

    use crate::create_tables;

    /// A man with a hip, an arm on it that holds a sword, and a head; the arm and the head are his
    /// upper body.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        project
            .execute_batch(
                "INSERT INTO skeletons (id, name) VALUES (x'01', 'man');
                 INSERT INTO bones (id, skeleton, parent, name) VALUES
                     (x'02', x'01', NULL, 'hip'),
                     (x'03', x'01', x'02', 'arm'),
                     (x'04', x'01', x'02', 'head');
                 INSERT INTO slots (skeleton, bone, name, draw_order)
                     VALUES (x'01', x'03', 'sword', 0);
                 INSERT INTO bone_groups (id, skeleton, name) VALUES (x'05', x'01', 'upper');
                 INSERT INTO bone_group_bones VALUES (x'05', x'03'), (x'05', x'04');",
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

    #[test]
    fn making_the_tables_again_keeps_what_is_in_them() {
        let project = project();
        create_tables(&project).unwrap();
        assert_eq!(count(&project, "bones"), 3);
    }

    #[test]
    fn a_new_row_gets_its_own_uuid() {
        let project = project();
        let id: [u8; 16] = project
            .query_row("SELECT id FROM slots", (), |row| row.get(0))
            .unwrap();
        assert_ne!(id, [0; 16]);
    }

    #[test]
    fn a_bone_with_a_slot_or_a_child_stays() {
        let project = project();
        for bone in ["arm", "hip"] {
            let deleted = project.execute("DELETE FROM bones WHERE name = ?1", [bone]);
            assert_eq!(
                deleted.unwrap_err().sqlite_error_code(),
                Some(ErrorCode::ConstraintViolation),
                "{bone}"
            );
        }
    }

    #[test]
    fn a_deleted_bone_leaves_its_groups() {
        let project = project();
        project
            .execute("DELETE FROM bones WHERE name = 'head'", ())
            .unwrap();
        assert_eq!(count(&project, "bone_group_bones"), 1);
    }

    #[test]
    fn a_deleted_skeleton_takes_all_it_has_with_it() {
        let project = project();
        project.execute("DELETE FROM skeletons", ()).unwrap();
        for table in ["bones", "slots", "bone_groups", "bone_group_bones"] {
            assert_eq!(count(&project, table), 0, "{table}");
        }
    }
}
