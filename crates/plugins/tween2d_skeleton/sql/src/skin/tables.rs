//! The skin tables, written in `tables.sql`.

pub(crate) const TABLES: &str = include_str!("tables.sql");

// AI-generated tests.
#[cfg(test)]
mod tests {
    use rusqlite::{Connection, ErrorCode};
    use tween2d_sql::open_project;

    use crate::create_tables;

    /// A man and a woman, each with a hand slot and a skin that shows the same sword in it.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        project
            .execute_batch(
                "INSERT INTO skeletons (id, name) VALUES (x'01', 'man'), (x'02', 'woman');
                 INSERT INTO bones (id, skeleton, name)
                     VALUES (x'11', x'01', 'arm'), (x'12', x'02', 'arm');
                 INSERT INTO slots (id, skeleton, bone, name, draw_order)
                     VALUES (x'21', x'01', x'11', 'hand', 0), (x'22', x'02', x'12', 'hand', 0);
                 INSERT INTO images (id, name, png) VALUES (x'31', 'sword', x'89504E47');
                 INSERT INTO skins (id, skeleton, name)
                     VALUES (x'41', x'01', 'sword'), (x'42', x'02', 'sword');
                 INSERT INTO drawables (skin, slot, kind, image)
                     VALUES (x'41', x'21', 'image', x'31'), (x'42', x'22', 'image', x'31');",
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
    fn an_image_or_slot_in_use_stays() {
        let project = project();
        for table in ["images", "slots"] {
            let deleted = project.execute(&format!("DELETE FROM {table}"), ());
            assert_eq!(
                deleted.unwrap_err().sqlite_error_code(),
                Some(ErrorCode::ConstraintViolation),
                "{table}"
            );
        }
    }

    #[test]
    fn a_skin_shows_one_image_per_slot() {
        let twice = "INSERT INTO drawables (skin, slot, kind, image)
                     VALUES (x'41', x'21', 'image', x'31')";
        assert_eq!(
            project()
                .execute(twice, ())
                .unwrap_err()
                .sqlite_error_code(),
            Some(ErrorCode::ConstraintViolation)
        );
    }

    #[test]
    fn a_deleted_skeleton_leaves_the_images_and_the_other_s_skins() {
        let project = project();
        project
            .execute("DELETE FROM skeletons WHERE name = 'man'", ())
            .unwrap();
        for table in ["images", "skins", "drawables"] {
            assert_eq!(count(&project, table), 1, "{table}");
        }
    }

    #[test]
    fn a_deleted_skin_leaves_its_image() {
        let project = project();
        project.execute("DELETE FROM skins", ()).unwrap();
        assert_eq!(count(&project, "drawables"), 0);
        assert_eq!(count(&project, "images"), 1);
    }
}
