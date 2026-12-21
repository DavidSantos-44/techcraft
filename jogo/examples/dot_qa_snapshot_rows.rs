//! Bancada descartável. Mede CPU no runner, nunca FPS ou fidelidade da GPU.
use jogo_voxel::{
    block::{AIR, GLOWSTONE, ICE, LAVA_FALLING, STONE, WATER_FLOWING},
    chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    dimension::Dimension,
    generation::generate_chunk_for,
    meshing::{mesh_snapshot_sections, ChunkSnapshot},
    world::World,
};
use std::{hint::black_box, time::Instant};

const N: u8 = 1 << 1;
const S: u8 = 1 << 6;
const MASKS: [u8; 7] = [0, N, S, N | S, 0xff, 0xa5, 0x5a];
const SEED: u64 = 20261217;

fn fixture(dimension: Dimension, center: ChunkPos) -> [Chunk; 9] {
    std::array::from_fn(|index| {
        let pos = center.offset(index as i32 % 3 - 1, index as i32 / 3 - 1);
        let mut c = generate_chunk_for(dimension, SEED, pos);
        for y in [0, 15, 16, 51, 99, WORLD_HEIGHT - 1] {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    if x != 0 && x != CHUNK_SIZE - 1 && z != 0 && z != CHUNK_SIZE - 1 { continue; }
                    let tag = x + 3*z + 5*y + 7*(index as i32);
                    c.set(x, y, z, match tag.rem_euclid(6) {
                        0 => WATER_FLOWING,
                        1 => LAVA_FALLING,
                        2 => ICE,
                        3 => GLOWSTONE,
                        4 => STONE,
                        _ => AIR,
                    });
                    let i = Chunk::cell_index(x, y, z);
                    c.sky_light_mut()[i] = tag.rem_euclid(16) as u8;
                    c.block_light_mut()[i] = (tag * 3 + 2).rem_euclid(16) as u8;
                }
            }
        }
        c
    })
}

fn world_from_mask(dimension: Dimension, chunks: &[Chunk; 9], mask: u8) -> World {
    let chunks = chunks.iter().enumerate().filter(|&(i, _)|
        i == 4 || mask & (1 << (if i < 4 { i } else { i - 1 })) != 0
    ).map(|(_, c)| c.clone()).collect();
    let mut w = World::spring_probe_from_chunks(SEED, chunks);
    w.dimension = dimension;
    w
}

fn tint(d: Dimension) -> Option<u64> { (d == Dimension::Overworld).then_some(SEED) }

fn capture(w: &World, center: ChunkPos, rows: bool) -> ChunkSnapshot {
    let chunk = w.chunk(center).unwrap();
    if rows { ChunkSnapshot::capture_world_rows(chunk, w, tint(w.dimension)) }
    else { ChunkSnapshot::capture_world(chunk, w, tint(w.dimension)) }
}

fn prove() {
    let mut meshed = 0;
    let mut quads = 0;
    for (dimension, center) in [
        (Dimension::Overworld, ChunkPos::new(-12, -5)),
        (Dimension::Infernal, ChunkPos::new(7, -9)),
        (Dimension::Final, ChunkPos::new(0, 0)),
    ] {
        let chunks = fixture(dimension, center);
        for mask in 0..=u8::MAX {
            let world = world_from_mask(dimension, &chunks, mask);
            let reference = capture(&world, center, false);
            let candidate = capture(&world, center, true);
            assert!(candidate == reference, "{dimension:?} máscara {mask:08b}");
            if MASKS.contains(&mask) {
                let expected = mesh_snapshot_sections(&reference, &world.registry);
                assert!(mesh_snapshot_sections(&candidate, &world.registry) == expected);
                quads += expected.iter().map(|m| m.quad_count()).sum::<usize>();
                meshed += 1;
            }
        }
        // Controle negativo: trocar presença norte/sul muda a amostra.
        let north = world_from_mask(dimension, &chunks, N);
        let south = world_from_mask(dimension, &chunks, S);
        assert!(capture(&north, center, false) != capture(&south, center, true));
    }
    assert_eq!(meshed, 21);
    assert!(quads > 0);
    println!("SNAPSHOT_ROWS_EQUAL_OK snapshots=768 meshes={meshed} negative=3 quads={quads}");
}

fn prove_natural_current() {
    let seed = 7;
    let center = ChunkPos::from_world(-127, 111);
    let mut world = World::new(seed);
    let positions: Vec<_> = (-1..=1).flat_map(|z| (-1..=1).map(move |x| center.offset(x, z))).collect();
    world.insert_chunks_batch(positions.iter().map(|&p|
        generate_chunk_for(Dimension::Overworld, seed, p)).collect());
    let mut marked_vertices = 0;
    for pos in &positions {
        let c = world.chunk(*pos).unwrap();
        let a = ChunkSnapshot::capture_world(c, &world, Some(seed));
        let b = ChunkSnapshot::capture_world_rows(c, &world, Some(seed));
        assert!(a == b);
        let mesh = mesh_snapshot_sections(&a, &world.registry);
        assert!(mesh_snapshot_sections(&b, &world.registry) == mesh);
        marked_vertices += mesh.iter().flat_map(|m| m.transparent_vertices.iter())
            .filter(|v| (v.tile >> 16) & 15 != 0).count();
    }
    assert!(marked_vertices > 0);
    println!("SNAPSHOT_ROWS_RIVER_OK chunks=9 marked_vertices={marked_vertices}");
}

fn nanos(w: &World, center: ChunkPos, bulk: bool) -> u64 {
    let t = Instant::now();
    let result = black_box(capture(black_box(w), center, bulk));
    let elapsed = t.elapsed().as_nanos() as u64;
    drop(result);
    elapsed
}

fn compare(name: &str, masks: &[u8]) {
    let center = ChunkPos::new(-12, -5);
    let dimension = Dimension::Overworld;
    let chunks = fixture(dimension, center);
    let worlds: Vec<_> = masks.iter().map(|&m| world_from_mask(dimension, &chunks, m)).collect();
    let mut direct = Vec::new();
    let mut bulk = Vec::new();
    for i in 0..448 {
        let w = &worlds[(i / 2) % worlds.len()];
        let (a, b) = if i % 2 == 0 {
            (nanos(w, center, false), nanos(w, center, true))
        } else {
            let b = nanos(w, center, true);
            (nanos(w, center, false), b)
        };
        if i >= 64 {
            direct.push(a);
            bulk.push(b);
        }
    }
    direct.sort_unstable();
    bulk.sort_unstable();
    let pct = |samples: &[u64], p: usize| samples[(samples.len() - 1) * p / 100];
    println!(
        "SNAPSHOT_ROWS_AB_OK mode={name} pairs={} old={} new={} old_p95={} new_p95={} unit=ns",
        direct.len(), pct(&direct, 50), pct(&bulk, 50), pct(&direct, 95), pct(&bulk, 95),
    );
}

fn main() {
    prove();
    prove_natural_current();
    if std::env::args().nth(1).as_deref() == Some("--only-equal") { return; }
    compare("full", &[0xff]);
    compare("streaming", &[0xff, N, S, 0x55, 0xaa, 0, N | S, 0xfd]);
    compare("no_rows", &[0, 0xff ^ (N | S)]);
}
