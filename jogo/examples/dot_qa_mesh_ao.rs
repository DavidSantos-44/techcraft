use jogo_voxel::{
    block::{AIR, GLASS, GLOWSTONE, LEAVES, STONE, TORCH, WATER},
    chunk::ChunkPos,
    fluid::FluidSystem,
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    meshing::{mesh_snapshot_sections_reuse_ao, mesh_snapshot_sections_with_models, ChunkSnapshot, Mesh, Vertex},
    world::World,
};
use std::{hint::black_box, time::Instant};

fn same_bits(a: &Vertex, b: &Vertex) -> bool {
    a.position.map(f32::to_bits) == b.position.map(f32::to_bits)
        && a.normal.map(f32::to_bits) == b.normal.map(f32::to_bits)
        && a.color.map(f32::to_bits) == b.color.map(f32::to_bits)
        && a.uv.map(f32::to_bits) == b.uv.map(f32::to_bits)
        && a.tile == b.tile
        && a.light.map(f32::to_bits) == b.light.map(f32::to_bits)
}

fn same_meshes(a: &[Mesh], b: &[Mesh]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.indices == b.indices && a.transparent_indices == b.transparent_indices
                && a.vertices.len() == b.vertices.len()
                && a.transparent_vertices.len() == b.transparent_vertices.len()
                && a.vertices.iter().zip(&b.vertices).all(|(x, y)| same_bits(x, y))
                && a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(x, y)| same_bits(x, y))
        })
}

fn main() {
    let seed = 17;
    let chunks: Vec<_> = (-1..=2).flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x,z))).collect();
    let centers = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    world.insert_chunks_batch(chunks.iter().map(|&p| generate_chunk(seed, p)).collect());
    let mut snapshots = Vec::new();
    let capture = |world: &World, out: &mut Vec<ChunkSnapshot>| {
        out.extend(centers.iter().map(|&p| ChunkSnapshot::capture_world(
            world.chunk(p).unwrap(), world, Some(seed),
        )));
    };
    capture(&world, &mut snapshots);
    let base = (8..=27).flat_map(|x| (4..=8).map(move |z| terrain_height(seed,x,z))).max().unwrap() + 12;
    for x in 8..=27 {
        for z in 4..=8 {
            let y = base - (x - 10i32).div_euclid(2).clamp(0, 8);
            world.set_block_quiet(IVec3::new(x, y, z), STONE);
            for h in y+1..=base+4 {
                let id = if z == 4 || z == 8 { STONE } else { AIR };
                world.set_block_quiet(IVec3::new(x, h, z), id);
            }
        }
    }
    let lamp = IVec3::new(15, base+1, 10);
    for x in 13..=19 {
        let id = [STONE, GLASS, LEAVES][(x as usize) % 3];
        world.set_block_quiet(IVec3::new(x, base, 10), id);
        world.set_block_quiet(IVec3::new(x, base, 11), STONE);
    }
    world.set_block_quiet(lamp, GLOWSTONE);
    world.set_block_quiet(IVec3::new(17, base+1, 11), TORCH);
    world.relight_positions(&chunks);
    capture(&world, &mut snapshots);
    let source = IVec3::new(10, base+1, 6);
    world.set_block(source, WATER);
    let mut fluid = FluidSystem::new();
    fluid.notify(source);
    let mut moves = 0;
    for step in 1..=160 {
        if step == 81 { world.set_block(lamp, AIR); }
        moves += fluid.tick(&mut world, 0.05).len();
        let _ = fluid.process_light_units(&mut world, Some(centers[0]), 2);
        if [10, 40, 80, 120, 160].contains(&step) { capture(&world, &mut snapshots); }
    }
    assert!(moves > 0);
    let registry = &world.registry;
    let mut quad_total = 0;
    let mut translucent = 0;
    let mut minimum = usize::MAX;
    for chunk in &snapshots {
        let a = mesh_snapshot_sections_with_models(chunk, registry, None);
        let b = mesh_snapshot_sections_reuse_ao(chunk, registry, None);
        assert!(same_meshes(&a, &b), "mudou vértice, atributo ou índice");
        let quads = a.iter().map(Mesh::quad_count).sum::<usize>();
        assert!(quads > 0);
        quad_total += quads;
        minimum = minimum.min(quads);
        translucent += a.iter().map(|m| m.transparent_indices.len()).sum::<usize>();
    }
    assert!(translucent > 0);
    println!("MESH_AO_EQUAL_OK snapshots={} quads={quad_total} min_quads={minimum} edits={moves} transparent_indices={translucent}", snapshots.len());
    fn timed(f: impl FnOnce()) -> u128 {
        let t = Instant::now();
        f();
        t.elapsed().as_micros()
    }
    let baseline = || {
        for chunk in &snapshots {
            black_box(mesh_snapshot_sections_with_models(black_box(chunk), registry, None));
        }
    };
    let candidate = || {
        for chunk in &snapshots {
            black_box(mesh_snapshot_sections_reuse_ao(black_box(chunk), registry, None));
        }
    };
    let (mut old, mut new) = (Vec::new(), Vec::new());
    baseline();
    candidate();
    for round in 0..24 {
        let (a, b) = if round % 2 == 0 {
            let a = timed(baseline);
            (a, timed(candidate))
        } else {
            let b = timed(candidate);
            (timed(baseline), b)
        };
        old.push(a);
        new.push(b);
    }
    old.sort_unstable();
    new.sort_unstable();
    println!("MESH_AO_CPU repeats=24 old_p50_us={} new_p50_us={} old_p95_us={} new_p95_us={}",
        old[11], new[11], old[22], new[22]);
}
