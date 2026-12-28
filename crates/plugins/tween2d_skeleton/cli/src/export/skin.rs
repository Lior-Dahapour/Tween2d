//! Exports skins, with their images.

use std::path::Path;

use bevy_asset::{AssetId, Handle};
use bevy_image::Image;
use rusqlite::Connection;
use tween2d_skeleton::SkeletonTemplate;
use tween2d_skeleton_asset::save_skin;
use tween2d_skeleton_sql::{find_skeleton, find_skin, images_of, load_image, load_skin, skins_of};
use uuid::Uuid;

use super::{
    SkeletonExportError,
    files::{Files, image_from_skin, skeleton_from_part, write},
};

/// Writes the skin named `skin` of the skeleton named `skeleton` to `folder`, with its images.
///
/// # Errors
///
/// If `project` has no such skeleton or skin, or it can't be loaded or written.
pub fn export_skin(
    project: &Connection,
    skeleton: &str,
    skin: &str,
    folder: &Path,
) -> Result<(), SkeletonExportError> {
    let skeleton = find_skeleton(project, skeleton)?;
    let skin = find_skin(project, &skeleton, skin)?;
    write_skin(project, skin, &skeleton, &Files::new(folder))
}

/// Writes every skin of the skeleton named `skeleton` to `folder`, with their images.
///
/// # Errors
///
/// If `project` has no such skeleton, or a skin can't be loaded or written.
pub fn export_skins(
    project: &Connection,
    skeleton: &str,
    folder: &Path,
) -> Result<(), SkeletonExportError> {
    let skeleton = find_skeleton(project, skeleton)?;
    for skin in skins_of(project, &skeleton)? {
        write_skin(project, skin, &skeleton, &Files::new(folder))?;
    }
    Ok(())
}

fn write_skin(
    project: &Connection,
    id: Uuid,
    skeleton: &SkeletonTemplate,
    files: &Files,
) -> Result<(), SkeletonExportError> {
    for image in images_of(project, id)? {
        write(&files.image(image), &load_image(project, image)?)?;
    }
    // a handle only carries its image's id, for the path below: no image is loaded
    let skin = load_skin(project, id, skeleton, Handle::from)?;
    let image_path = |image: &Handle<Image>| match image.id() {
        AssetId::Uuid { uuid } => Some(image_from_skin(uuid)),
        AssetId::Index { .. } => None,
    };
    let skeleton_path = skeleton_from_part(skeleton.name());
    let bytes = save_skin(&skin, skeleton, &skeleton_path, image_path)?;
    write(&files.skin(skeleton.name(), skin.name()), &bytes)?;
    Ok(())
}
