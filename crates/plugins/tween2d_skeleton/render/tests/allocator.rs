//! [`SkeletonAllocator`]: following the numbers from triangle to row, as the GPU does, ends at
//! what each skeleton asked to draw.
//!
//! AI-generated tests.

use bevy_asset::Handle;
use bevy_color::LinearRgba;
use bevy_ecs::entity::Entity;
use bevy_math::Vec2;
use tween2d_core::Transform2d;
use tween2d_skeleton::{
    BONES_PER_VERTEX, Drawable, DrawableMesh, MeshVertex, SkeletonTemplate, SkinDrawable, SlotId,
};
use tween2d_skeleton_render::{
    SkeletonAllocator, SkeletonTicket, SkeletonUploads, SkeletonVertex, SlotRow,
};
use tween2d_test_gpu::Gpu;

/// One corner of a drawn triangle: its position and its row's image and tint.
type Corner = ([f32; 2], u32, [f32; 4]);

/// A skeleton's data, and what the GPU should end up drawing from it.
struct Character {
    entity: Entity,
    shown: Vec<(SkinDrawable, SlotRow)>,
    vertex_count: usize,
    drawn: Vec<[Corner; 3]>,
}

impl Character {
    /// One with a mesh of `triangles[slot]` triangles on each slot; `seed` makes its data its own.
    fn new(index: u32, seed: u32, triangles: [u16; 2]) -> Self {
        let rig = rig();
        let mut character = Self {
            entity: Entity::from_raw_u32(index).expect("a small index"),
            shown: Vec::new(),
            vertex_count: 0,
            drawn: Vec::new(),
        };
        for (slot, count) in triangles.into_iter().enumerate() {
            let image = seed * 10 + slot as u32;
            let tint = [seed as f32, slot as f32, 0.5, 1.0];
            let row = SlotRow {
                ticket: SkeletonTicket::UNSET,
                image,
                slot: slot as u32,
                tint,
            };
            let position = |v: u16| Vec2::new(image as f32, f32::from(v));
            let corners = |t: u16| [t, t + 1, t + 2];
            let hip = rig.find_bone("hip").expect("in the rig");
            let vertex = |v| MeshVertex {
                position: position(v),
                uv: Vec2::ZERO,
                bones: [hip; BONES_PER_VERTEX],
                weights: [1.0, 0.0, 0.0, 0.0],
            };
            let mesh = DrawableMesh {
                vertices: (0..count + 2).map(vertex).collect(),
                triangles: (0..count).map(corners).collect(),
            };
            let drawable = Drawable::Mesh {
                image: Handle::default(),
                mesh,
            };
            let slot = slot_id(&rig, slot);
            character.vertex_count += usize::from(count + 2);
            character.shown.push((SkinDrawable { slot, drawable }, row));
            let drawn = |t| corners(t).map(|v| (position(v).to_array(), image, tint));
            character.drawn.extend((0..count).map(drawn));
        }
        character
    }
}

fn rig() -> SkeletonTemplate {
    SkeletonTemplate::builder("rig")
        .add("hip", None, Transform2d::IDENTITY)
        .add_slot("0", "hip", LinearRgba::WHITE)
        .add_slot("1", "hip", LinearRgba::WHITE)
        .build()
        .expect("the rig is valid")
}

fn slot_id(rig: &SkeletonTemplate, index: usize) -> SlotId {
    rig.find_slot(&index.to_string()).expect("in the rig")
}

fn insert(gpu: &Gpu, skeletons: &mut SkeletonAllocator, characters: &[&Character]) {
    let rig = rig();
    let mut uploads = SkeletonUploads::default();
    for character in characters {
        let shown = character.shown.iter();
        let shown = shown.map(|(drawable, row)| (drawable, Vec2::ZERO, *row));
        uploads.add(character.entity, &rig, shown);
    }
    skeletons.insert(&mut uploads, &gpu.device, &gpu.queue);
}

/// Checks what the GPU would draw for `character`, reading only the buffers and its ranges.
fn assert_drawn(gpu: &Gpu, skeletons: &SkeletonAllocator, character: &Character) {
    let ranges = skeletons.ranges(character.entity).expect("it draws");
    let buffers = skeletons.buffers(character.entity).expect("it draws");
    let first_index = ranges.first_triangle * 3;
    // read in words of 4 bytes, as the GPU copies
    let words = (ranges.triangle_count as usize * 3).div_ceil(2);
    assert!(first_index.is_multiple_of(2));
    let words: Vec<[u16; 2]> = gpu.read(buffers.triangles, first_index / 2, words);
    let indices = words.concat();
    let vertex_count = character.vertex_count;
    let vertices: Vec<SkeletonVertex> =
        gpu.read(buffers.vertices, ranges.first_vertex, vertex_count);
    let corner = |index: &u16| -> Corner {
        let vertex = vertices[usize::from(*index)];
        let [row] = gpu.read::<SlotRow>(buffers.rows, vertex.row, 1)[..] else {
            panic!("one row");
        };
        assert_eq!(row.ticket, ranges.ticket, "a row of another skeleton");
        (vertex.position, row.image, row.tint)
    };
    let drawn: Vec<[Corner; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .take(ranges.triangle_count as usize)
        .map(|corners| corners.each_ref().map(corner))
        .collect();
    assert_eq!(drawn, character.drawn);
}

fn every_skeleton_draws_its_own(gpu: &Gpu) {
    let mut skeletons = SkeletonAllocator::new(&gpu.device);
    // odd and even triangle counts: they are stored in pairs
    let crowd = [
        Character::new(1, 1, [3, 4]),
        Character::new(2, 2, [1, 1]),
        Character::new(3, 3, [5, 2]),
    ];
    insert(gpu, &mut skeletons, &crowd.each_ref());
    crowd.iter().for_each(|c| assert_drawn(gpu, &skeletons, c));
}

fn new_equipment_replaces_only_its_own(gpu: &Gpu) {
    let mut skeletons = SkeletonAllocator::new(&gpu.device);
    let (hero, guard) = (Character::new(1, 1, [3, 4]), Character::new(2, 2, [6, 1]));
    insert(gpu, &mut skeletons, &[&hero, &guard]);
    let ticket = skeletons.ranges(hero.entity).expect("it draws").ticket;

    let armored = Character::new(1, 3, [40, 9]);
    insert(gpu, &mut skeletons, &[&armored]);
    assert_drawn(gpu, &skeletons, &armored);
    assert_drawn(gpu, &skeletons, &guard);
    let now = skeletons.ranges(hero.entity).expect("it draws").ticket;
    assert_eq!(now, ticket);
}

fn a_freed_skeleton_s_ticket_goes_to_the_next(gpu: &Gpu) {
    let mut skeletons = SkeletonAllocator::new(&gpu.device);
    let [hero, bear, guard] = [1, 2, 3].map(|i| Character::new(i, i, [2, 3]));
    insert(gpu, &mut skeletons, &[&hero, &bear, &guard]);
    let ticket = |skeletons: &SkeletonAllocator, character: &Character| {
        let ranges = skeletons.ranges(character.entity);
        ranges.expect("it draws").ticket
    };
    let bears = ticket(&skeletons, &bear);
    // twice: the second time it isn't there
    for _ in 0..2 {
        skeletons.free([bear.entity].into_iter());
        assert_eq!(skeletons.ranges(bear.entity), None);
        assert!(skeletons.buffers(bear.entity).is_none());
    }

    let (player, next) = (Character::new(4, 4, [2, 3]), Character::new(5, 5, [2, 3]));
    insert(gpu, &mut skeletons, &[&player, &next]);
    assert_eq!(ticket(&skeletons, &player), bears);
    let everyone = [&hero, &guard, &player, &next];
    let mut tickets = everyone.map(|c| ticket(&skeletons, c).index());
    tickets.sort_unstable();
    assert_eq!(tickets, [0, 1, 2, 3]);
    everyone
        .iter()
        .for_each(|c| assert_drawn(gpu, &skeletons, c));
}

fn a_skeleton_with_nothing_to_draw_has_no_place(gpu: &Gpu) {
    let mut skeletons = SkeletonAllocator::new(&gpu.device);
    let (hero, guard) = (Character::new(1, 1, [2, 3]), Character::new(2, 2, [2, 3]));
    insert(gpu, &mut skeletons, &[&hero, &guard]);
    let mut bare = Character::new(1, 1, [1, 1]);
    bare.shown.clear();
    insert(gpu, &mut skeletons, &[&bare]);
    assert_eq!(skeletons.ranges(hero.entity), None);
    assert_drawn(gpu, &skeletons, &guard);
}

fn a_crowd_that_makes_the_buffers_grow_moves_nobody(gpu: &Gpu) {
    let mut skeletons = SkeletonAllocator::new(&gpu.device);
    let hero = Character::new(1, 1, [7, 8]);
    insert(gpu, &mut skeletons, &[&hero]);
    let ranges = skeletons.ranges(hero.entity);
    let small = skeletons.buffers(hero.entity).expect("it draws").vertices;
    let small = small.id();

    // 60 * 1000 vertices of 36 bytes: over twice the 1 MiB a buffer starts with
    let crowd: Vec<_> = (2..62).map(|i| Character::new(i, i, [500, 496])).collect();
    insert(gpu, &mut skeletons, &crowd.iter().collect::<Vec<_>>());
    let big = skeletons.buffers(hero.entity).expect("it draws").vertices;
    assert_ne!(big.id(), small, "the test must make it grow");
    assert_eq!(skeletons.ranges(hero.entity), ranges);
    assert_drawn(gpu, &skeletons, &hero);
    assert_drawn(gpu, &skeletons, crowd.last().expect("a crowd"));
}

/// Every check.
const CHECKS: [fn(&Gpu); 5] = [
    every_skeleton_draws_its_own,
    new_equipment_replaces_only_its_own,
    a_freed_skeleton_s_ticket_goes_to_the_next,
    a_skeleton_with_nothing_to_draw_has_no_place,
    a_crowd_that_makes_the_buffers_grow_moves_nobody,
];

#[test]
fn on_a_fake_gpu() {
    let gpu = Gpu::fake();
    CHECKS.iter().for_each(|check| check(&gpu));
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_skeleton_render -- --ignored"]
fn on_the_real_gpu() {
    let gpu = Gpu::real();
    CHECKS.iter().for_each(|check| check(&gpu));
}
