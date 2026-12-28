//! `.t2skin`: a [`SkinTemplate`] in a file, next to the paths of its skeleton and images.

use bevy_asset::{AssetLoader, AssetPath, Handle, LoadContext, RenderAssetUsages, io::Reader};
use bevy_image::{Image, ImageLoaderSettings};
use bevy_math::Vec2;
use bevy_reflect::TypePath;
use serde::{Deserialize, Serialize};
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BONES_PER_VERTEX, BoneId, Drawable, DrawableMesh, MeshVertex, SkeletonTemplate, SkinTemplate,
};
use uuid::Uuid;

use crate::{SkeletonFileError, file::Kind};

const KIND: Kind = Kind {
    extension: "t2skin",
    mark: *b"T2SN",
    version: 2,
};

/// What a `.t2skin` holds. A change here needs a new version in [`KIND`].
#[derive(Serialize, Deserialize)]
struct SkinFile<'a> {
    id: [u8; 16],
    name: &'a str,
    /// The path of its `.t2skel`, from this file's folder.
    skeleton: &'a str,
    /// Names for the vertices' bone numbers: the skeleton may have changed since.
    #[serde(borrow)]
    bones: Vec<&'a str>,
    drawables: Vec<DrawableFile<'a>>,
}

#[derive(Serialize, Deserialize)]
struct DrawableFile<'a> {
    slot: &'a str,
    /// The image's path, from this file's folder.
    image: String,
    shape: ShapeFile,
}

/// What the image is drawn on.
#[derive(Serialize, Deserialize)]
enum ShapeFile {
    /// Nothing: the image itself, placed on its slot's bone.
    Image {
        translation: [f32; 2],
        rotation: f32,
        scale: [f32; 2],
    },
    Mesh {
        vertices: Vec<VertexFile>,
        triangles: Vec<[u16; 3]>,
    },
}

#[derive(Serialize, Deserialize)]
struct VertexFile {
    position: [f32; 2],
    uv: [f32; 2],
    /// Indices into [`SkinFile::bones`].
    bones: [u16; BONES_PER_VERTEX],
    weights: [f32; BONES_PER_VERTEX],
}

/// The bytes of a `.t2skin` file that holds `skin`, made for `skeleton`, whose own file is at
/// `skeleton_path`; `image_path` gives the path of each image.
///
/// Paths start from the folder the `.t2skin` will be in, such as `../human.t2skel`; from the asset
/// folder if they start with `/`.
///
/// # Errors
///
/// If `skin` was made for another skeleton, or one of its images has no path.
pub fn save_skin(
    skin: &SkinTemplate,
    skeleton: &SkeletonTemplate,
    skeleton_path: &AssetPath,
    image_path: impl Fn(&Handle<Image>) -> Option<AssetPath<'static>>,
) -> Result<Vec<u8>, SkeletonFileError> {
    if skin.skeleton() != skeleton.id() {
        return Err(SkeletonFileError::WrongSkeleton);
    }
    let drawables = skin.drawables().iter().map(|drawn| {
        let slot = skeleton.slot(drawn.slot).name.as_str();
        let image = image_path(drawn.drawable.image());
        let image = image.ok_or_else(|| SkeletonFileError::ImageWithoutPath(slot.into()))?;
        Ok(DrawableFile {
            slot,
            image: image.to_string(),
            shape: shape_file(&drawn.drawable),
        })
    });
    Ok(KIND.save(&SkinFile {
        id: skin.id().into_bytes(),
        name: skin.name(),
        skeleton: &skeleton_path.to_string(),
        bones: skeleton.bones().iter().map(|bone| &*bone.name).collect(),
        drawables: drawables.collect::<Result<_, SkeletonFileError>>()?,
    }))
}

fn shape_file(drawable: &Drawable) -> ShapeFile {
    match drawable {
        Drawable::Image { placement, .. } => ShapeFile::Image {
            translation: placement.translation.to_array(),
            rotation: placement.rotation,
            scale: placement.scale.to_array(),
        },
        Drawable::Mesh { mesh, .. } => {
            let vertices = mesh.vertices.iter().map(|vertex| VertexFile {
                position: vertex.position.to_array(),
                uv: vertex.uv.to_array(),
                bones: vertex.bones.map(|bone| {
                    u16::try_from(bone.index()).expect("a skeleton holds at most 65,536 bones")
                }),
                weights: vertex.weights,
            });
            ShapeFile::Mesh {
                vertices: vertices.collect(),
                triangles: mesh.triangles.clone(),
            }
        }
    }
}

/// The skin in `file`, fitted to `skeleton`; `load_image` starts loading the image at a path.
fn build_skin(
    file: SkinFile,
    skeleton: &SkeletonTemplate,
    mut load_image: impl FnMut(&str) -> Result<Handle<Image>, SkeletonFileError>,
) -> Result<SkinTemplate, SkeletonFileError> {
    let bones: Vec<_> = file
        .bones
        .iter()
        .map(|name| (*name, skeleton.find_bone(name)))
        .collect();
    let mut skin = SkinTemplate::builder(file.name, skeleton).with_id(Uuid::from_bytes(file.id));
    for DrawableFile { slot, image, shape } in file.drawables {
        let image = load_image(&image)?;
        skin = match shape {
            ShapeFile::Image {
                translation,
                rotation,
                scale,
            } => {
                let placement = Transform2d {
                    translation: Vec2::from(translation),
                    rotation,
                    scale: Vec2::from(scale),
                };
                skin.add_image(slot, image, placement)
            }
            ShapeFile::Mesh {
                vertices,
                triangles,
            } => {
                let vertices = vertices.iter().map(|vertex| build_vertex(vertex, &bones));
                let vertices = vertices.collect::<Result<_, _>>()?;
                let mesh = DrawableMesh {
                    vertices,
                    triangles,
                };
                skin.add_mesh(slot, image, mesh)
            }
        };
    }
    Ok(skin.build()?)
}

/// `vertex` with its bones as they are numbered now; `bones` are the file's, by their old number.
fn build_vertex(
    vertex: &VertexFile,
    bones: &[(&str, Option<BoneId>)],
) -> Result<MeshVertex, SkeletonFileError> {
    let mut ids = [None; BONES_PER_VERTEX];
    for ((id, &bone), &weight) in ids.iter_mut().zip(&vertex.bones).zip(&vertex.weights) {
        // a place left over, filled below
        if weight == 0.0 {
            continue;
        }
        let (name, found) = bones
            .get(usize::from(bone))
            .ok_or(SkeletonFileError::Damaged)?;
        let found = found.ok_or_else(|| SkeletonFileError::UnknownBone((*name).into()))?;
        *id = Some(found);
    }
    let any = ids.iter().flatten().next().copied();
    let any = any.ok_or(SkeletonFileError::Damaged)?;
    Ok(MeshVertex {
        position: Vec2::from(vertex.position),
        uv: Vec2::from(vertex.uv),
        bones: ids.map(|id| id.unwrap_or(any)),
        weights: vertex.weights,
    })
}

/// Loads a [`SkinTemplate`] from a `.t2skin` file, and its images with it.
///
/// Its images load for Tween2d alone: to draw one with a Bevy sprite too, use a copy of its file.
#[derive(Debug, Default, TypePath)]
pub struct SkinLoader;

impl AssetLoader for SkinLoader {
    type Asset = SkinTemplate;
    type Settings = ();
    type Error = SkeletonFileError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        context: &mut LoadContext<'_>,
    ) -> Result<SkinTemplate, SkeletonFileError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let file: SkinFile = KIND.load(&bytes)?;
        let skeleton = context.path().resolve_embed_str(file.skeleton)?;
        let skeleton = context
            .load_builder()
            .load_value::<SkeletonTemplate>(skeleton)
            .await
            .map_err(Box::new)?;
        build_skin(file, skeleton.get(), |path| {
            let path = context.path().resolve_embed_str(path)?;
            let image = context.load_builder();
            // Tween2d uploads it: Bevy's own copy on the GPU would be a second one
            let image = image.with_settings(|settings: &mut ImageLoaderSettings| {
                settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
            });
            Ok(image.load(path))
        })
    }

    fn extensions(&self) -> &[&str] {
        &[KIND.extension]
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_color::LinearRgba;
    use tween2d_skeleton::SkinError;

    use super::*;

    /// A skeleton with `bones`, all roots, and a slot `body` on the first.
    fn rig(bones: &[&str]) -> SkeletonTemplate {
        let mut rig = SkeletonTemplate::builder("rig");
        for bone in bones {
            rig = rig.add(bone, None, Transform2d::IDENTITY);
        }
        rig.add_slot("body", bones[0], LinearRgba::WHITE)
            .build()
            .expect("the rig is valid")
    }

    fn vertex(bones: [u16; 4], weights: [f32; 4]) -> VertexFile {
        VertexFile {
            position: [1.0, 2.0],
            uv: [0.5, 1.0],
            bones,
            weights,
        }
    }

    /// A skin saved when the bones were `hip`, `tail` and `arm`, with one triangle on `body`.
    fn file(vertex: impl Fn() -> VertexFile) -> SkinFile<'static> {
        SkinFile {
            id: [1; 16],
            name: "shirt",
            skeleton: "rig.t2skel",
            bones: vec!["hip", "tail", "arm"],
            drawables: vec![DrawableFile {
                slot: "body",
                image: "shirt.png".into(),
                shape: ShapeFile::Mesh {
                    vertices: vec![vertex(), vertex(), vertex()],
                    triangles: vec![[0, 1, 2]],
                },
            }],
        }
    }

    fn build(file: SkinFile, rig: &SkeletonTemplate) -> Result<SkinTemplate, SkeletonFileError> {
        build_skin(file, rig, |_| Ok(Handle::default()))
    }

    #[test]
    fn a_mesh_follows_its_bones_by_name_when_their_order_changed() {
        let on_arm = || vertex([2, 0, 1, 1], [0.75, 0.25, 0.0, 0.0]);
        // the tail is gone, but nothing here was pulled by it
        let rig = rig(&["head", "arm", "hip"]);
        let skin = build(file(on_arm), &rig).expect("it fits");
        let Drawable::Mesh { mesh, .. } = &skin.drawables()[0].drawable else {
            panic!("it was a mesh");
        };
        let names = mesh.vertices[0].bones.map(|bone| &*rig.bone(bone).name);
        assert_eq!(names[..2], ["arm", "hip"]);
        assert_eq!(mesh.vertices[0].weights, [0.75, 0.25, 0.0, 0.0]);
    }

    #[test]
    fn a_skin_that_doesn_t_fit_is_refused() {
        let on_tail = || vertex([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        match build(file(on_tail), &rig(&["hip", "arm"])) {
            Err(SkeletonFileError::UnknownBone(name)) => assert_eq!(name, "tail"),
            other => panic!("{other:?}"),
        }

        let full = rig(&["hip", "tail", "arm"]);
        let past_the_names = || vertex([3, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        let past = build(file(past_the_names), &full);
        assert!(matches!(past, Err(SkeletonFileError::Damaged)));

        let mut hat = file(on_tail);
        hat.drawables[0].slot = "hat";
        match build(hat, &full) {
            Err(SkeletonFileError::Skin(error)) => {
                assert_eq!(error, SkinError::UnknownSlot("hat".into()));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_damaged_byte_never_panics() {
        let rig = rig(&["hip", "tail", "arm"]);
        let bytes = KIND.save(&file(|| vertex([0, 1, 2, 0], [0.5, 0.25, 0.25, 0.0])));
        for index in 0..bytes.len() {
            assert!(KIND.load::<SkinFile>(&bytes[..index]).is_err());
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut damaged = bytes.clone();
                damaged[index] = value;
                // a number or a letter may still be valid; only a panic is wrong
                if let Ok(file) = KIND.load(&damaged) {
                    let _ = build(file, &rig);
                }
            }
        }
    }

    /// If this fails, files already saved can't be read any more: give [`KIND`] a new version.
    #[test]
    fn version_2_is_these_bytes() {
        let mut skin = file(|| vertex([2, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
        skin.bones = vec!["hip"];
        let ShapeFile::Mesh { vertices, .. } = &mut skin.drawables[0].shape else {
            panic!("it is a mesh");
        };
        vertices.truncate(1);
        skin.drawables.push(DrawableFile {
            slot: "a",
            image: "b".into(),
            shape: ShapeFile::Image {
                translation: [0.0; 2],
                rotation: 0.0,
                scale: [1.0; 2],
            },
        });
        let [half, one, two] = [[0, 0, 0, 0x3f], [0, 0, 0x80, 0x3f], [0, 0, 0, 0x40]];
        let expected = [
            &b"T2SN\x02\x00"[..],
            &[1; 16],
            b"\x05shirt\x0arig.t2skel",
            // the bone names, then two drawables
            b"\x01\x03hip",
            &[2],
            // a mesh: one vertex, one triangle
            b"\x04body\x09shirt.png\x01",
            &[1],
            &one,
            &two,
            &half,
            &one,
            &[2, 0, 0, 0],
            &one,
            &[0; 12],
            &[1, 0, 1, 2],
            // an image: no move, no turn, scale 1
            b"\x01a\x01b\x00",
            &[0; 12],
            &one,
            &one,
        ];
        assert_eq!(KIND.save(&skin), expected.concat());
    }
}
