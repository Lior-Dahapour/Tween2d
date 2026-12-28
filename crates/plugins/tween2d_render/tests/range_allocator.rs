//! [`RangeAllocator`]: each entity's data stays its own, read back from the buffer.
//!
//! Every test runs on wgpu's fake GPU; the ignored one runs them all on the real one.
//!
//! AI-generated tests.

use bevy_ecs::entity::Entity;
use bevy_render::render_resource::BufferUsages;
use tween2d_render::RangeAllocator;
use tween2d_test_gpu::Gpu;

/// 12 bytes, so a range's start in items is not its start in bytes or words.
type Item = [u32; 3];

fn allocator(gpu: &Gpu) -> RangeAllocator<Item> {
    RangeAllocator::new(&gpu.device, BufferUsages::VERTEX)
}

fn insert(gpu: &Gpu, ranges: &mut RangeAllocator<Item>, items: &[(Entity, Vec<Item>)]) {
    let items = items
        .iter()
        .map(|(entity, data)| (*entity, data.as_slice()));
    ranges.insert(items, &gpu.device, &gpu.queue);
}

/// Checks `entity`'s range starts with `data`, read back from the GPU.
fn assert_holds(gpu: &Gpu, ranges: &RangeAllocator<Item>, entity: Entity, data: &[Item]) {
    let (buffer, start) = ranges.get(entity).expect("it has a range");
    assert_eq!(
        gpu.read::<Item>(buffer, start, data.len()),
        data,
        "{entity}"
    );
}

fn entity(index: u32) -> Entity {
    Entity::from_raw_u32(index).expect("a small index")
}

/// `count` items only `seed` has.
fn data(seed: u32, count: u32) -> Vec<Item> {
    (0..count).map(|i| [seed, i, seed ^ i]).collect()
}

fn each_entity_reads_back_its_own_data(gpu: &Gpu) {
    let mut ranges = allocator(gpu);
    let items = [(entity(1), data(1, 54)), (entity(2), data(2, 7))];
    insert(gpu, &mut ranges, &items);
    for (entity, data) in &items {
        assert_holds(gpu, &ranges, *entity, data);
    }
}

fn a_freed_range_is_used_again(gpu: &Gpu) {
    let mut ranges = allocator(gpu);
    let [hero, bear, guard, player] = [1, 2, 3, 4].map(entity);
    insert(
        gpu,
        &mut ranges,
        &[
            (hero, data(1, 50)),
            (bear, data(2, 100)),
            (guard, data(3, 50)),
        ],
    );
    let (_, bears) = ranges.get(bear).expect("it has a range");
    ranges.free([bear].into_iter());
    assert!(ranges.get(bear).is_none());

    insert(gpu, &mut ranges, &[(player, data(4, 100))]);
    assert_eq!(ranges.get(player).expect("it has a range").1, bears);
    assert_holds(gpu, &ranges, hero, &data(1, 50));
    assert_holds(gpu, &ranges, guard, &data(3, 50));
    assert_holds(gpu, &ranges, player, &data(4, 100));
}

fn new_data_replaces_the_old_and_leaves_the_others(gpu: &Gpu) {
    let mut ranges = allocator(gpu);
    let [hero, guard] = [1, 2].map(entity);
    insert(
        gpu,
        &mut ranges,
        &[(hero, data(1, 50)), (guard, data(2, 50))],
    );
    for (seed, count) in [(3, 80), (4, 10), (5, 50)] {
        insert(gpu, &mut ranges, &[(hero, data(seed, count))]);
        assert_holds(gpu, &ranges, hero, &data(seed, count));
        assert_holds(gpu, &ranges, guard, &data(2, 50));
    }
    insert(gpu, &mut ranges, &[(hero, Vec::new())]);
    assert!(ranges.get(hero).is_none());
    assert_holds(gpu, &ranges, guard, &data(2, 50));
}

fn growing_keeps_every_range_and_its_data(gpu: &Gpu) {
    let mut ranges = allocator(gpu);
    let hero = entity(1);
    insert(gpu, &mut ranges, &[(hero, data(1, 54))]);
    let (small, start) = ranges.get(hero).expect("it has a range");
    let small = small.id();

    // 40 * 5000 items of 12 bytes: over twice the 1 MiB a buffer starts with
    let crowd: Vec<_> = (2..42).map(|i| (entity(i), data(i, 5000))).collect();
    insert(gpu, &mut ranges, &crowd);

    let (big, start_now) = ranges.get(hero).expect("it has a range");
    assert_ne!(big.id(), small, "the test must make it grow");
    assert_eq!(start_now, start);
    assert_holds(gpu, &ranges, hero, &data(1, 54));
    for (entity, data) in &crowd {
        assert_holds(gpu, &ranges, *entity, data);
    }
}

/// Every check, by name.
const CHECKS: [fn(&Gpu); 4] = [
    each_entity_reads_back_its_own_data,
    a_freed_range_is_used_again,
    new_data_replaces_the_old_and_leaves_the_others,
    growing_keeps_every_range_and_its_data,
];

#[test]
fn on_a_fake_gpu() {
    let gpu = Gpu::fake();
    CHECKS.iter().for_each(|check| check(&gpu));
}

#[test]
#[ignore = "needs a GPU: cargo test -p tween2d_render -- --ignored"]
fn on_the_real_gpu() {
    let gpu = Gpu::real();
    CHECKS.iter().for_each(|check| check(&gpu));
}
