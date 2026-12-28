//! [`SkeletonUploads`]: skeletons that show something new, on their way to the render world.

use core::ops::Range;

use bevy_asset::Assets;
use bevy_ecs::{
    entity::Entity,
    lifecycle::RemovedComponents,
    query::Changed,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use bevy_log::warn;
use bevy_math::Vec2;
use tween2d_render::GpuImages;
use tween2d_skeleton::{Skeleton, SkeletonDrawables, SkeletonTemplate, SkinDrawable, SkinTemplate};

use super::{SkeletonGeometry, SkeletonVertex, SlotRow};
use crate::BoneBounds;

/// Which part of [`SkeletonUploads`]' lists is one skeleton's: all it draws now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonUpload {
    /// The skeleton.
    pub entity: Entity,
    /// Its vertices.
    pub vertices: Range<usize>,
    /// Its triangles; empty if it draws nothing.
    pub triangles: Range<usize>,
    /// Its rows.
    pub rows: Range<usize>,
}

/// What changed this frame, for the render world: one set of lists shared by every skeleton, so
/// it stops allocating once grown.
#[derive(Resource, Debug, Default)]
pub struct SkeletonUploads {
    /// Skeletons that are gone; comes before [`changed`](Self::changed).
    pub removed: Vec<Entity>,
    /// Skeletons that show something new, each once.
    pub changed: Vec<SkeletonUpload>,
    /// Their vertices and triangles; a vertex counts rows from its skeleton's first one.
    pub geometry: SkeletonGeometry,
    /// Their rows, one per slot that shows something; the allocator fills in the tickets.
    pub rows: Vec<SlotRow>,
}

impl SkeletonUploads {
    /// Adds `entity`, showing `drawables` bottom to top, each with its image's size and its row.
    ///
    /// One that is refused is skipped with a warning. Returns its vertices.
    pub fn add<'a>(
        &mut self,
        entity: Entity,
        template: &SkeletonTemplate,
        drawables: impl Iterator<Item = (&'a SkinDrawable, Vec2, SlotRow)>,
    ) -> &[SkeletonVertex] {
        self.geometry.start_skeleton();
        let first_vertex = self.geometry.vertices().len();
        let first_triangle = self.geometry.triangles().len();
        let first_row = self.rows.len();
        for (SkinDrawable { slot, drawable }, size, slot_row) in drawables {
            let row = (self.rows.len() - first_row) as u32;
            if let Err(error) = self.geometry.push(drawable, size, *slot, template, row) {
                let slot = &template.slot(*slot).name;
                warn!(
                    "{:?} can't show its slot {slot:?}: {error}",
                    template.name()
                );
                continue;
            }
            self.rows.push(slot_row);
        }
        self.changed.push(SkeletonUpload {
            entity,
            vertices: first_vertex..self.geometry.vertices().len(),
            triangles: first_triangle..self.geometry.triangles().len(),
            rows: first_row..self.rows.len(),
        });
        self.geometry.end_skeleton();
        &self.geometry.vertices()[first_vertex..]
    }

    /// Whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.changed.is_empty()
    }

    /// Empties it and keeps its memory.
    pub fn clear(&mut self) {
        self.removed.clear();
        self.changed.clear();
        self.geometry.clear();
        self.rows.clear();
    }
}

/// Adds each skeleton that shows something new to the uploads and makes its [`BoneBounds`]; on
/// quiet frames it does nothing.
pub fn build_skeleton_uploads(
    mut removed: RemovedComponents<SkeletonDrawables>,
    mut changed: Query<
        (Entity, &Skeleton, &SkeletonDrawables, &mut BoneBounds),
        Changed<SkeletonDrawables>,
    >,
    templates: Res<Assets<SkeletonTemplate>>,
    skins: Res<Assets<SkinTemplate>>,
    gpu_images: Res<GpuImages>,
    mut uploads: ResMut<SkeletonUploads>,
) {
    for entity in removed.read() {
        uploads.removed.push(entity);
    }
    for (entity, skeleton, drawables, mut bounds) in &mut changed {
        let Some(template) = templates.get(skeleton.template()) else {
            continue;
        };
        let shown = drawables.shown(&skins).filter_map(|shown| {
            // none if it was refused when its skin loaded, which warned about it
            let image = gpu_images.slot(shown.drawable.image().id())?;
            let place = gpu_images.placement(image).expect("a slot in use");
            let row = SlotRow::new(image, shown.slot, template.slot(shown.slot).tint);
            Some((shown, place.size.as_vec2(), row))
        });
        let vertices = uploads.add(entity, template, shown);
        bounds.set(vertices, template);
    }
}

// AI-generated tests.
#[cfg(test)]
mod tests {
    use bevy_asset::Handle;
    use tween2d_core::Transform2d;
    use tween2d_skeleton::{BONES_PER_VERTEX, Drawable, DrawableMesh, MeshVertex};

    use super::*;
    use crate::SkeletonTicket;

    /// Adds skeleton `index`, showing one mesh of `vertices` vertices and one triangle.
    fn add_mesh(uploads: &mut SkeletonUploads, index: u32, vertices: usize) {
        let template = SkeletonTemplate::builder("rig")
            .add("hip", None, Transform2d::IDENTITY)
            .add_slot("body", "hip", bevy_color::LinearRgba::WHITE)
            .build()
            .expect("the rig is valid");
        let vertex = MeshVertex {
            position: Vec2::ZERO,
            uv: Vec2::ZERO,
            bones: [template.find_bone("hip").expect("in the rig"); BONES_PER_VERTEX],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let mesh = DrawableMesh {
            vertices: vec![vertex; vertices],
            triangles: vec![[0, 1, 2]],
        };
        let shown = SkinDrawable {
            slot: template.find_slot("body").expect("in the rig"),
            drawable: Drawable::Mesh {
                image: Handle::default(),
                mesh,
            },
        };
        let row = SlotRow {
            ticket: SkeletonTicket::UNSET,
            image: index,
            slot: 0,
            tint: [1.0; 4],
        };
        let entity = Entity::from_raw_u32(index).expect("a small index");
        uploads.add(entity, &template, [(&shown, Vec2::ZERO, row)].into_iter());
    }

    #[test]
    fn the_vertex_limit_is_each_skeleton_s_own() {
        let mut uploads = SkeletonUploads::default();
        add_mesh(&mut uploads, 1, 40_000);
        add_mesh(&mut uploads, 2, 40_000);
        add_mesh(&mut uploads, 3, 70_000);
        let counts: Vec<_> = uploads.changed.iter().map(|u| u.vertices.len()).collect();
        assert_eq!(counts, [40_000, 40_000, 0]);
        assert_eq!(uploads.rows.len(), 2, "a refused drawable has no row");
        // each counts from its own first vertex
        for upload in &uploads.changed[..2] {
            let triangles = &uploads.geometry.triangles()[upload.triangles.clone()];
            assert_eq!(triangles, [[0, 1, 2]]);
        }
    }

    #[test]
    fn cleared_lists_are_filled_again_without_growing() {
        let mut uploads = SkeletonUploads::default();
        add_mesh(&mut uploads, 1, 100);
        add_mesh(&mut uploads, 2, 100);
        let changed = uploads.changed.clone();
        let place = uploads.geometry.vertices().as_ptr();

        uploads.clear();
        assert!(uploads.changed.is_empty() && uploads.rows.is_empty());
        add_mesh(&mut uploads, 1, 100);
        add_mesh(&mut uploads, 2, 100);
        assert_eq!(uploads.changed, changed);
        assert_eq!(uploads.geometry.vertices().as_ptr(), place);
    }
}
