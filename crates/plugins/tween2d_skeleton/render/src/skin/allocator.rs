//! [`SkeletonAllocator`]: where each skeleton lives on the GPU.

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    resource::Resource,
};
use bevy_render::{
    render_resource::{Buffer, BufferUsages},
    renderer::{RenderDevice, RenderQueue},
};
use tween2d_render::RangeAllocator;

use super::{
    SkeletonTicket, SkeletonUploads, SkeletonVertex, SlotRow, geometry::TrianglePair,
    ticket::SkeletonTickets,
};

/// Where a skeleton lives on the GPU; stays the same until it is uploaded again or freed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkeletonRanges {
    /// Its ticket: leads to its bones.
    pub ticket: SkeletonTicket,
    /// Its first row.
    pub first_row: u32,
    /// Its first vertex, which its triangles count from.
    pub first_vertex: u32,
    /// Its first triangle.
    pub first_triangle: u32,
    /// How many triangles it has.
    pub triangle_count: u32,
}

/// The buffers a skeleton lives in.
#[derive(Debug, Clone, Copy)]
pub struct SkeletonBuffers<'a> {
    /// Its [`SkeletonVertex`]es.
    pub vertices: &'a Buffer,
    /// Its triangles, three `u16` each.
    pub triangles: &'a Buffer,
    /// Its [`SlotRow`]s.
    pub rows: &'a Buffer,
}

/// Every skeleton's vertices, triangles and slot rows, kept on the GPU until they change.
#[derive(Resource, Debug)]
pub struct SkeletonAllocator {
    vertices: RangeAllocator<SkeletonVertex>,
    triangles: RangeAllocator<TrianglePair>,
    rows: RangeAllocator<SlotRow>,
    ranges: EntityHashMap<SkeletonRanges>,
    tickets: SkeletonTickets,
}

impl SkeletonAllocator {
    /// An empty allocator.
    pub fn new(device: &RenderDevice) -> Self {
        Self {
            vertices: RangeAllocator::new(device, BufferUsages::VERTEX),
            triangles: RangeAllocator::new(device, BufferUsages::INDEX),
            rows: RangeAllocator::new(device, BufferUsages::STORAGE),
            ranges: EntityHashMap::default(),
            tickets: SkeletonTickets::default(),
        }
    }

    /// Puts the changed skeletons on the GPU, each in place of what it had; one without triangles
    /// is freed.
    ///
    /// It fills in the tickets and moves the row numbers right in `uploads`: clear them after.
    pub fn insert(
        &mut self,
        uploads: &mut SkeletonUploads,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) {
        let SkeletonUploads {
            changed,
            geometry,
            rows,
            ..
        } = uploads;
        let empty = changed.iter().filter(|upload| upload.triangles.is_empty());
        self.free(empty.map(|upload| upload.entity));
        let drawn = changed.iter().filter(|upload| !upload.triangles.is_empty());

        // rows first: the vertices point at them
        for upload in drawn.clone() {
            let ticket = match self.ranges.get(&upload.entity) {
                Some(ranges) => ranges.ticket,
                None => self.tickets.take(),
            };
            for row in &mut rows[upload.rows.clone()] {
                row.ticket = ticket;
            }
            self.ranges.insert(
                upload.entity,
                SkeletonRanges {
                    ticket,
                    triangle_count: upload.triangles.len() as u32,
                    // filled in below, once all three are inserted
                    first_row: 0,
                    first_vertex: 0,
                    first_triangle: 0,
                },
            );
        }
        let new_rows = drawn
            .clone()
            .map(|upload| (upload.entity, &rows[upload.rows.clone()]));
        self.rows.insert(new_rows, device, queue);

        for upload in drawn.clone() {
            let first_row = start(&self.rows, upload.entity);
            for vertex in geometry.vertices_mut(upload.vertices.clone()) {
                vertex.row += first_row;
            }
        }
        let vertices = drawn
            .clone()
            .map(|upload| (upload.entity, &geometry.vertices()[upload.vertices.clone()]));
        self.vertices.insert(vertices, device, queue);
        let triangles = drawn
            .clone()
            .map(|upload| (upload.entity, geometry.pairs(upload.triangles.clone())));
        self.triangles.insert(triangles, device, queue);

        for upload in drawn {
            let ranges = self.ranges.get_mut(&upload.entity).expect("added above");
            ranges.first_row = start(&self.rows, upload.entity);
            ranges.first_vertex = start(&self.vertices, upload.entity);
            ranges.first_triangle = start(&self.triangles, upload.entity) * 2;
        }
    }

    /// Gives back all that `skeletons` have; one that isn't there is skipped.
    pub fn free(&mut self, skeletons: impl Iterator<Item = Entity> + Clone) {
        self.vertices.free(skeletons.clone());
        self.triangles.free(skeletons.clone());
        self.rows.free(skeletons.clone());
        for entity in skeletons {
            if let Some(ranges) = self.ranges.remove(&entity) {
                self.tickets.give_back(ranges.ticket);
            }
        }
    }

    /// Where `skeleton` lives; `None` if it draws nothing.
    ///
    /// A hash lookup: fine once per skeleton each frame, not per bone or vertex.
    pub fn ranges(&self, skeleton: Entity) -> Option<SkeletonRanges> {
        self.ranges.get(&skeleton).copied()
    }

    /// How many lines a table with a line per ticket has.
    pub fn ticket_count(&self) -> usize {
        self.tickets.count()
    }

    /// Every buffer of [`SlotRow`]s: one, until it reaches this GPU's limit.
    pub fn row_buffers(&self) -> impl Iterator<Item = &Buffer> {
        self.rows.buffers()
    }

    /// The buffers `skeleton` lives in: the same for everyone, until one reaches this GPU's limit.
    pub fn buffers(&self, skeleton: Entity) -> Option<SkeletonBuffers<'_>> {
        Some(SkeletonBuffers {
            vertices: self.vertices.get(skeleton)?.0,
            triangles: self.triangles.get(skeleton)?.0,
            rows: self.rows.get(skeleton)?.0,
        })
    }
}

/// Where `entity`, just inserted, starts.
fn start<T: bytemuck::Pod>(ranges: &RangeAllocator<T>, entity: Entity) -> u32 {
    let (_, start) = ranges
        .get(entity)
        .expect("a skeleton that draws has vertices, triangles and rows");
    start
}
