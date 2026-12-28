//! From rows to a [`SkinTemplate`].

use bevy_asset::Handle;
use bevy_image::Image;
use bevy_math::Vec2;
use rusqlite::Connection;
use tween2d_core::Transform2d;
use tween2d_skeleton::{SkeletonTemplate, SkinTemplate};
use uuid::Uuid;

use super::mesh::load_mesh;
use crate::SkeletonSqlError;

/// The name of a skeleton's skin.
const NAME: &str = "SELECT name FROM skins WHERE id = ?1 AND skeleton = ?2";

/// A skin's drawables, back to front.
const DRAWABLES: &str = "
    SELECT drawables.id, slots.name, kind, image, x, y, rotation, scale_x, scale_y
    FROM drawables JOIN slots ON slots.id = drawables.slot
    WHERE skin = ?1
    ORDER BY draw_order, slots.name";

/// The skin with id `id` in `project`, for `skeleton`; `image` gives the image with an id.
///
/// # Errors
///
/// If `project` has no such skin for `skeleton`, or its rows are one that doesn't fit it.
pub fn load_skin(
    project: &Connection,
    id: Uuid,
    skeleton: &SkeletonTemplate,
    image: impl Fn(Uuid) -> Handle<Image>,
) -> Result<SkinTemplate, SkeletonSqlError> {
    let name: String = project.query_row(NAME, [id, skeleton.id()], |row| row.get(0))?;
    let mut skin = SkinTemplate::builder(&name, skeleton).with_id(id);
    let mut drawables = project.prepare(DRAWABLES)?;
    let mut drawables = drawables.query([id])?;
    while let Some(drawable) = drawables.next()? {
        let (slot, kind): (String, String) = (drawable.get(1)?, drawable.get(2)?);
        let image = image(drawable.get(3)?);
        skin = if kind == "mesh" {
            let mesh = load_mesh(project, drawable.get(0)?, skeleton, &name, &slot)?;
            skin.add_mesh(&slot, image, mesh)
        } else {
            let placement = Transform2d {
                translation: Vec2::new(drawable.get(4)?, drawable.get(5)?),
                rotation: drawable.get(6)?,
                scale: Vec2::new(drawable.get(7)?, drawable.get(8)?),
            };
            skin.add_image(&slot, image, placement)
        };
    }
    skin.build().map_err(|source| SkeletonSqlError::Skin {
        skeleton: skeleton.name().into(),
        skin: name,
        source,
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
    const KNIGHT: Uuid = Uuid::from_u128(3);
    const SWORD: Uuid = Uuid::from_u128(4);
    const ARMOR: Uuid = Uuid::from_u128(5);

    /// A man with a knight skin, its front image added first and an empty slot between the two; and
    /// a woman without skins.
    fn project() -> Connection {
        let project = open_project(":memory:").expect("in memory");
        create_tables(&project).expect("a new project");
        let rows = format!(
            "INSERT INTO skeletons (id, name) VALUES (x'{man}', 'man'), (x'{woman}', 'woman');
             INSERT INTO bones (skeleton, name) VALUES (x'{man}', 'arm');
             INSERT INTO slots (skeleton, bone, name, draw_order)
                 SELECT skeleton, bones.id, column1, column2
                 FROM bones, (VALUES ('body', 0), ('belt', 1), ('hand', 2));
             INSERT INTO images (id, name, png)
                 VALUES (x'{sword}', 'sword', x'00'), (x'{armor}', 'armor', x'00');
             INSERT INTO skins (id, skeleton, name) VALUES (x'{knight}', x'{man}', 'knight');
             INSERT INTO drawables (skin, slot, kind, image, x, y, rotation, scale_x, scale_y)
                 SELECT x'{knight}', id, 'image', x'{sword}', 4, -1, 1.5, 2, 3
                 FROM slots WHERE name = 'hand';
             INSERT INTO drawables (skin, slot, kind, image)
                 SELECT x'{knight}', id, 'image', x'{armor}' FROM slots WHERE name = 'body';",
            man = MAN.simple(),
            woman = WOMAN.simple(),
            knight = KNIGHT.simple(),
            sword = SWORD.simple(),
            armor = ARMOR.simple(),
        );
        project.execute_batch(&rows).expect("the rows are valid");
        project
    }

    #[test]
    fn rows_load_as_the_skin_built_by_hand() {
        let project = project();
        let man = load_skeleton(&project, MAN).unwrap();
        let held = Transform2d {
            translation: Vec2::new(4.0, -1.0),
            rotation: 1.5,
            scale: Vec2::new(2.0, 3.0),
        };
        let knight = SkinTemplate::builder("knight", &man)
            .add_image("body", ARMOR.into(), Transform2d::IDENTITY)
            .add_image("hand", SWORD.into(), held)
            .build()
            .unwrap();
        let loaded = load_skin(&project, KNIGHT, &man, Handle::from).unwrap();
        assert_eq!((loaded.id(), loaded.name()), (KNIGHT, "knight"));
        assert_eq!(loaded.skeleton(), MAN);
        assert_eq!(loaded.drawables(), knight.drawables());
    }

    #[test]
    fn a_skin_of_another_skeleton_is_refused() {
        let project = project();
        let woman = load_skeleton(&project, WOMAN).unwrap();
        let refused = load_skin(&project, KNIGHT, &woman, Handle::from);
        assert!(matches!(refused, Err(SkeletonSqlError::Sql(_))));
    }
}
