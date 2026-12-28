//! From rows to a [`DrawableMesh`].

use bevy_math::Vec2;
use rusqlite::Connection;
use tween2d_skeleton::{BONES_PER_VERTEX, DrawableMesh, MeshVertex, SkeletonTemplate};
use uuid::Uuid;

use crate::SkeletonSqlError;

/// A mesh's vertices in order, a row for each bone that pulls one, the strongest first. A vertex
/// without weights follows its slot's bone.
const VERTICES: &str = "
    SELECT number, mesh_vertices.x, mesh_vertices.y, u, v, bones.name, coalesce(weight, 1)
    FROM mesh_vertices
    JOIN drawables ON drawables.id = mesh_vertices.drawable
    JOIN slots ON slots.id = drawables.slot
    LEFT JOIN mesh_weights ON mesh_weights.drawable = mesh_vertices.drawable AND vertex = number
    JOIN bones ON bones.id = coalesce(mesh_weights.bone, slots.bone)
    WHERE mesh_vertices.drawable = ?1
    ORDER BY number, weight DESC, bones.name";

/// A mesh's triangles, in the same order every time. Their vertices are places in [`VERTICES`], not
/// numbers: a deleted vertex leaves a gap in the numbers.
const TRIANGLES: &str = "
    WITH places AS (
        SELECT number, row_number() OVER (ORDER BY number) - 1 AS place
        FROM mesh_vertices WHERE drawable = ?1
    )
    SELECT first.place, second.place, third.place
    FROM mesh_triangles
    JOIN places AS first ON first.number = a
    JOIN places AS second ON second.number = b
    JOIN places AS third ON third.number = c
    WHERE drawable = ?1
    ORDER BY a, b, c";

/// The mesh of the drawable with id `drawable`, which the skin named `skin` has in `slot`.
///
/// # Errors
///
/// If `project` can't be read, or a vertex follows a bone of another skeleton or more than
/// [`BONES_PER_VERTEX`] bones.
pub(super) fn load_mesh(
    project: &Connection,
    drawable: Uuid,
    skeleton: &SkeletonTemplate,
    skin: &str,
    slot: &str,
) -> Result<DrawableMesh, SkeletonSqlError> {
    let mut mesh = DrawableMesh::default();
    let mut vertices = project.prepare(VERTICES)?;
    let mut rows = vertices.query([drawable])?;
    let mut last = None;
    let mut bones = 0;
    while let Some(row) = rows.next()? {
        let number: u32 = row.get(0)?;
        let bone: String = row.get(5)?;
        // no such bone: it is another skeleton's
        let bone = skeleton
            .find_bone(&bone)
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        if last != Some(number) {
            last = Some(number);
            bones = 0;
            mesh.vertices.push(MeshVertex {
                position: Vec2::new(row.get(1)?, row.get(2)?),
                uv: Vec2::new(row.get(3)?, row.get(4)?),
                bones: [bone; BONES_PER_VERTEX],
                weights: [0.0; BONES_PER_VERTEX],
            });
        }
        if bones == BONES_PER_VERTEX {
            return Err(SkeletonSqlError::TooManyBones {
                skeleton: skeleton.name().into(),
                skin: skin.into(),
                slot: slot.into(),
                vertex: number,
            });
        }
        let vertex = mesh.vertices.last_mut().expect("its first row pushed it");
        vertex.bones[bones] = bone;
        vertex.weights[bones] = row.get(6)?;
        bones += 1;
    }

    let mut triangles = project.prepare(TRIANGLES)?;
    let triangles = triangles.query_map([drawable], |row| {
        Ok([row.get(0)?, row.get(1)?, row.get(2)?])
    })?;
    mesh.triangles = triangles.collect::<Result<_, _>>()?;
    Ok(mesh)
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_asset::Handle;
    use rusqlite::ErrorCode;
    use tween2d_skeleton::{Drawable, MeshError, SkinError, SkinTemplate};
    use tween2d_sql::open_project;

    use super::*;
    use crate::{create_tables, load_skeleton, load_skin};

    const MAN: Uuid = Uuid::from_u128(1);
    const SLEEVE: Uuid = Uuid::from_u128(2);
    const CLOTH: Uuid = Uuid::from_u128(3);

    /// A man with five bones and a sleeve on his arm, a mesh of three vertices: the first has no
    /// weights, the second follows the hand, the third both the hand and the arm.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        let rows = format!(
            "INSERT INTO skeletons (id, name) VALUES (x'{man}', 'man');
             INSERT INTO bones (skeleton, name)
                 SELECT x'{man}', column1
                 FROM (VALUES ('arm'), ('hand'), ('head'), ('hip'), ('leg'));
             INSERT INTO slots (skeleton, bone, name, draw_order)
                 SELECT skeleton, id, 'sleeve', 0 FROM bones WHERE name = 'arm';
             INSERT INTO images (id, name, png) VALUES (x'{cloth}', 'cloth', x'00');
             INSERT INTO skins (id, skeleton, name) VALUES (x'{sleeve}', x'{man}', 'sleeve');
             INSERT INTO drawables (skin, slot, kind, image)
                 SELECT x'{sleeve}', id, 'mesh', x'{cloth}' FROM slots;
             INSERT INTO mesh_vertices (drawable, number, x, y, u, v)
                 SELECT id, column1, column2, column3, column4, column5
                 FROM drawables, (VALUES (2, 0, 8, 0, 1), (0, 0, 0, 0, 0), (1, 6, 0, 1, 0));
             INSERT INTO mesh_triangles (drawable, a, b, c) SELECT id, 0, 1, 2 FROM drawables;",
            man = MAN.simple(),
            sleeve = SLEEVE.simple(),
            cloth = CLOTH.simple(),
        );
        project.execute_batch(&rows).expect("the rows are valid");
        for (vertex, bone, weight) in [(1, "hand", 1.0), (2, "arm", 0.25), (2, "hand", 0.75)] {
            pull(&project, vertex, bone, weight);
        }
        project
    }

    /// Makes `bone` pull the vertex numbered `vertex`.
    fn pull(project: &Connection, vertex: u32, bone: &str, weight: f32) {
        let weights = "INSERT INTO mesh_weights (drawable, vertex, bone, weight)
                       SELECT drawables.id, ?1, bones.id, ?3 FROM drawables, bones
                       WHERE name = ?2";
        project
            .execute(weights, (vertex, bone, weight))
            .expect("the row is valid");
    }

    fn load(project: &Connection) -> Result<SkinTemplate, SkeletonSqlError> {
        let man = load_skeleton(project, MAN)?;
        load_skin(project, SLEEVE, &man, Handle::from)
    }

    #[test]
    fn rows_load_as_the_mesh_built_by_hand() {
        let project = project();
        let man = load_skeleton(&project, MAN).unwrap();
        let [arm, hand] = ["arm", "hand"].map(|bone| man.find_bone(bone).unwrap());
        let vertex = |x, y, u, v, bones, weights| MeshVertex {
            position: Vec2::new(x, y),
            uv: Vec2::new(u, v),
            bones,
            weights,
        };
        let mesh = DrawableMesh {
            vertices: vec![
                // no weights: the slot's bone
                vertex(0.0, 0.0, 0.0, 0.0, [arm; 4], [1.0, 0.0, 0.0, 0.0]),
                vertex(6.0, 0.0, 1.0, 0.0, [hand; 4], [1.0, 0.0, 0.0, 0.0]),
                vertex(
                    0.0,
                    8.0,
                    0.0,
                    1.0,
                    [hand, arm, hand, hand],
                    [0.75, 0.25, 0.0, 0.0],
                ),
            ],
            triangles: vec![[0, 1, 2]],
        };
        let sleeve = SkinTemplate::builder("sleeve", &man)
            .add_mesh("sleeve", CLOTH.into(), mesh)
            .build()
            .unwrap();
        assert_eq!(load(&project).unwrap().drawables(), sleeve.drawables());
    }

    #[test]
    fn a_vertex_follows_four_bones_at_most() {
        let project = project();
        project.execute("DELETE FROM mesh_weights", ()).unwrap();
        for bone in ["arm", "hand", "head", "hip"] {
            pull(&project, 1, bone, 0.25);
        }
        load(&project).unwrap();
        pull(&project, 1, "leg", 0.0);
        assert_eq!(
            load(&project).unwrap_err().to_string(),
            r#"skin "sleeve" of "man": vertex 1 in slot "sleeve" follows more than 4 bones"#
        );
    }

    #[test]
    fn a_mesh_without_its_rows_is_refused() {
        let project = project();
        project.execute("DELETE FROM mesh_triangles", ()).unwrap();
        assert!(matches!(
            load(&project),
            Err(SkeletonSqlError::Skin {
                source: SkinError::BadMesh {
                    error: MeshError::NoTriangles,
                    ..
                },
                ..
            })
        ));
    }

    #[test]
    fn a_bone_or_vertex_in_use_stays() {
        let project = project();
        for used in [
            "bones WHERE name = 'hand'",
            "mesh_vertices WHERE number = 0",
        ] {
            let deleted = project.execute(&format!("DELETE FROM {used}"), ());
            assert_eq!(
                deleted.unwrap_err().sqlite_error_code(),
                Some(ErrorCode::ConstraintViolation),
                "{used}"
            );
        }
    }

    #[test]
    fn a_gap_in_the_numbers_keeps_the_triangles() {
        let project = project();
        project
            .execute_batch(
                "INSERT INTO mesh_vertices (drawable, number, x, y, u, v)
                     SELECT id, 7, 6, 8, 1, 1 FROM drawables;
                 UPDATE mesh_triangles SET a = 0, b = 7, c = 2;
                 DELETE FROM mesh_vertices WHERE number = 1;",
            )
            .unwrap();
        let sleeve = load(&project).unwrap();
        let Drawable::Mesh { mesh, .. } = &sleeve.drawables()[0].drawable else {
            panic!("{sleeve:?}");
        };
        let [corners] = mesh.triangles[..] else {
            panic!("{mesh:?}");
        };
        assert_eq!(
            corners.map(|vertex| mesh.vertices[usize::from(vertex)].position),
            [Vec2::ZERO, Vec2::new(6.0, 8.0), Vec2::new(0.0, 8.0)]
        );
    }

    #[test]
    fn a_deleted_skin_takes_its_meshes_with_it() {
        let project = project();
        project.execute("DELETE FROM skins", ()).unwrap();
        for table in ["mesh_vertices", "mesh_weights", "mesh_triangles"] {
            let count = format!("SELECT count(*) FROM {table}");
            let count: i64 = project.query_row(&count, (), |row| row.get(0)).unwrap();
            assert_eq!(count, 0, "{table}");
        }
    }
}
