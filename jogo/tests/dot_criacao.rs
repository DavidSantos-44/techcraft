use jogo_voxel::block::{AIR, FENCE_GATE_CLOSED, FENCE_GATE_OPEN, STONE};
use jogo_voxel::breeding::{
    accepts_food, age, feed, tick, AnimalAge, COOLDOWN_TICKS, COURTSHIP_TICKS, GROW_TICKS,
    LOVE_TICKS,
};
use jogo_voxel::item::{ITEM_CARROT, ITEM_FLOWER, ITEM_GOLDEN_CARROT, ITEM_WHEAT};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{Mob, MobKind};
use jogo_voxel::world::World;

fn mob(kind: MobKind, x: f32, id: u64) -> Mob {
    Mob::new(kind, Vec3::new(x, 80.0, 8.5), id)
}

fn world() -> World {
    let mut world = World::new(7);
    // Make a resident, otherwise empty chunk with a ledge at Y=79.
    world.set_block_quiet(IVec3::new(8, 79, 8), STONE);
    world
}

#[test]
fn foods_exact_and_ecology_excluded() {
    assert!(accepts_food(MobKind::Sheep, ITEM_WHEAT));
    assert!(accepts_food(MobKind::Pig, ITEM_CARROT));
    assert!(accepts_food(MobKind::Rabbit, ITEM_CARROT));
    assert!(accepts_food(MobKind::Rabbit, ITEM_GOLDEN_CARROT));
    assert!(!accepts_food(MobKind::Rabbit, ITEM_FLOWER));
    assert!(!accepts_food(MobKind::Pig, ITEM_GOLDEN_CARROT));
    assert!(!accepts_food(MobKind::Zombie, ITEM_WHEAT));
    let mut m = mob(MobKind::Sheep, 8.5, 1);
    assert!(!feed(&mut m, ITEM_CARROT, 1));
    assert_eq!(age(&m, 1), AnimalAge::Adult);
    m.eco_id = Some(3);
    assert!(!feed(&mut m, ITEM_WHEAT, 1));
    m.eco_id = None;
    m.health = 0.0;
    assert!(!feed(&mut m, ITEM_WHEAT, 1));
}

#[test]
fn singleton_mixed_species_and_love_expiry() {
    let world = world();
    let mut mobs = vec![
        mob(MobKind::Pig, 7.5, 1),
        mob(MobKind::Sheep, 8.0, 3),
        mob(MobKind::Pig, 8.5, 5),
    ];
    assert!(feed(&mut mobs[0], ITEM_CARROT, 0));
    assert!(!feed(&mut mobs[0], ITEM_CARROT, 1));
    assert!(feed(&mut mobs[1], ITEM_WHEAT, 0));
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS), 0);
    assert!(feed(&mut mobs[2], ITEM_CARROT, LOVE_TICKS));
    assert_eq!(age(&mobs[0], LOVE_TICKS), AnimalAge::Adult);
    assert_eq!(tick(&mut mobs, &world, LOVE_TICKS + COURTSHIP_TICKS), 0);
}

#[test]
fn single_child_locks_parents_until_cooldown_and_baby_until_maturity() {
    let world = world();
    let mut mobs = vec![
        mob(MobKind::Pig, 7.5, 1),
        mob(MobKind::Pig, 8.0, 3),
        mob(MobKind::Pig, 8.5, 5),
    ];
    for m in &mut mobs {
        assert!(feed(m, ITEM_CARROT, 0));
    }
    let birth = COURTSHIP_TICKS;
    assert_eq!(tick(&mut mobs, &world, birth - 1), 0);
    assert_eq!(tick(&mut mobs, &world, birth), 1);
    assert_eq!(tick(&mut mobs, &world, birth), 0);
    assert_eq!(mobs.len(), 4);
    assert_eq!(mobs[3].kind, MobKind::Pig);
    assert!(!mobs[..3].iter().any(|m| m.id == mobs[3].id));
    assert_eq!(
        age(&mobs[2], birth),
        AnimalAge::InLove { until: LOVE_TICKS }
    );
    assert!(!feed(&mut mobs[0], ITEM_CARROT, birth + COOLDOWN_TICKS - 1));
    assert!(feed(&mut mobs[0], ITEM_CARROT, birth + COOLDOWN_TICKS));
    assert!(!feed(&mut mobs[3], ITEM_CARROT, birth + GROW_TICKS - 1));
    assert!(feed(&mut mobs[3], ITEM_CARROT, birth + GROW_TICKS));
}

#[test]
fn distance_wall_and_closed_gate_prevent_pairing() {
    let mut world = world();
    let mut mobs = vec![mob(MobKind::Rabbit, 7.5, 1), mob(MobKind::Rabbit, 10.5, 3)];
    assert!(feed(&mut mobs[0], ITEM_CARROT, 0));
    assert!(feed(&mut mobs[1], ITEM_GOLDEN_CARROT, 0));
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS), 0);
    mobs[1].pos.x = 9.5;
    let obstacle = IVec3::new(8, 80, 8);
    world.set_block_quiet(obstacle, STONE);
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS + 1), 0);
    world.set_block_quiet(obstacle, FENCE_GATE_CLOSED);
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS + 2), 0);
    world.set_block_quiet(obstacle, FENCE_GATE_OPEN);
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS + 3), 1);
    assert_eq!(mobs.len(), 3);
    world.set_block_quiet(obstacle, AIR);
}

#[test]
fn unloaded_neighbor_is_not_empty_and_dead_parent_does_not_match() {
    let mut world = world();
    let mut mobs = vec![mob(MobKind::Sheep, 15.5, 1), mob(MobKind::Sheep, 16.5, 3)];
    for m in &mut mobs {
        assert!(feed(m, ITEM_WHEAT, 0));
    }
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS), 0);
    world.set_block_quiet(IVec3::new(16, 79, 8), STONE);
    mobs[1].health = 0.0;
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS + 1), 0);
    mobs[1].health = 2.0;
    assert_eq!(tick(&mut mobs, &world, COURTSHIP_TICKS + 2), 1);
}

#[test]
fn measure_idle_and_active_corrals() {
    use std::hint::black_box;
    use std::time::Instant;
    let world = world();
    let mut mobs: Vec<_> = (0..256)
        .map(|i| mob(MobKind::Pig, 7.5, i * 2 + 1))
        .collect();
    let idle_start = Instant::now();
    for now in 0..10_000 {
        assert_eq!(black_box(tick(black_box(&mut mobs), &world, now)), 0);
    }
    let idle_ns = idle_start.elapsed().as_nanos() / 10_000;
    // Pair 32 animals plus 224 unrelated bystanders. Reuse vector storage.
    let mut fed = mobs.clone();
    for m in fed.iter_mut().take(32) {
        assert!(feed(m, ITEM_CARROT, 0));
    }
    mobs.reserve(32);
    let mut active_ns = Vec::with_capacity(500);
    for _ in 0..500 {
        mobs.clear();
        mobs.extend_from_slice(&fed);
        let start = Instant::now();
        assert_eq!(
            black_box(tick(black_box(&mut mobs), &world, COURTSHIP_TICKS)),
            16
        );
        active_ns.push(start.elapsed().as_nanos());
    }
    active_ns.sort_unstable();
    println!(
        "state={} B, Mob={} B, idle 256 avg={} ns, 32/256 ready p50={} ns p95={} ns max={} ns",
        std::mem::size_of::<AnimalAge>(),
        std::mem::size_of::<Mob>(),
        idle_ns,
        active_ns[250],
        active_ns[475],
        active_ns[499],
    );
}
