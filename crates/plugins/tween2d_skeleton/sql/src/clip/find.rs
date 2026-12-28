//! Finds a skeleton's clips.

use rusqlite::{Connection, OptionalExtension};
use tween2d_skeleton::SkeletonTemplate;
use uuid::Uuid;

use crate::SkeletonSqlError;

/// A skeleton's clip names, in order.
const NAMES: &str = "SELECT name FROM clips WHERE skeleton = ?1 ORDER BY name";

/// The id of a skeleton's clip with this name.
const CLIP: &str = "SELECT id FROM clips WHERE skeleton = ?1 AND name = ?2";

/// The names of every clip of `skeleton` in `project`.
///
/// # Errors
///
/// If `project` can't be read.
pub fn clip_names(
    project: &Connection,
    skeleton: &SkeletonTemplate,
) -> Result<Vec<String>, SkeletonSqlError> {
    let mut names = project.prepare(NAMES)?;
    let names = names.query_map([skeleton.id()], |row| row.get(0))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// The id of the clip of `skeleton` named `name` in `project`.
///
/// # Errors
///
/// If `skeleton` has no such clip.
pub fn find_clip(
    project: &Connection,
    skeleton: &SkeletonTemplate,
    name: &str,
) -> Result<Uuid, SkeletonSqlError> {
    let id = project.query_row(CLIP, (skeleton.id(), name), |row| row.get(0));
    id.optional()?.ok_or_else(|| SkeletonSqlError::UnknownClip {
        skeleton: skeleton.name().into(),
        clip: name.into(),
    })
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use tween2d_sql::open_project;

    use super::*;
    use crate::{create_tables, load_skeleton};

    const MAN: Uuid = Uuid::from_u128(1);
    const WOMAN: Uuid = Uuid::from_u128(2);
    const WALK: Uuid = Uuid::from_u128(3);

    /// A man with a walk and a run, a woman with a walk.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        let rows = format!(
            "INSERT INTO skeletons (id, name) VALUES (x'{man}', 'man'), (x'{woman}', 'woman');
             INSERT INTO bones (skeleton, name) VALUES (x'{man}', 'hip'), (x'{woman}', 'hip');
             INSERT INTO clips (id, skeleton, name) VALUES (x'{walk}', x'{man}', 'walk');
             INSERT INTO clips (skeleton, name) VALUES (x'{man}', 'run'), (x'{woman}', 'walk');",
            man = MAN.simple(),
            woman = WOMAN.simple(),
            walk = WALK.simple(),
        );
        project.execute_batch(&rows).expect("the rows are valid");
        project
    }

    #[test]
    fn a_skeleton_has_only_its_own_clips_by_name() {
        let project = project();
        let man = load_skeleton(&project, MAN).unwrap();
        assert_eq!(clip_names(&project, &man).unwrap(), ["run", "walk"]);
        assert_eq!(find_clip(&project, &man, "walk").unwrap(), WALK);
    }

    #[test]
    fn a_clip_of_another_skeleton_isn_t_found() {
        let project = project();
        let woman = load_skeleton(&project, WOMAN).unwrap();
        let run = find_clip(&project, &woman, "run").unwrap_err();
        assert_eq!(
            run.to_string(),
            r#"skeleton "woman" has no clip named "run""#
        );
    }
}
