//! A/B de malha incluindo a primeira malha com rastreio.
//! Captura do snapshot, fila, upload, conectividade e FPS não são medidos.
use jogo_voxel::{
    block::{BlockRegistry, AIR, GLOWSTONE, STONE, WATER},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    meshing::{mesh_snapshot_sections, ChunkSnapshot, Mesh, OwnedSectionBase, Vertex},
    world::World,
};
use std::{hint::black_box, sync::Arc, time::Instant};

const ROUNDS: usize = 30;
const WARM: usize = 12;
const MIN_REUSE: usize = 8;
type Views = Vec<Arc<ChunkSnapshot>>;

fn same_vertex(a: &Vertex, b: &Vertex) -> bool {
    a.position.map(f32::to_bits) == b.position.map(f32::to_bits)
        && a.normal.map(f32::to_bits) == b.normal.map(f32::to_bits)
        && a.color.map(f32::to_bits) == b.color.map(f32::to_bits)
        && a.uv.map(f32::to_bits) == b.uv.map(f32::to_bits)
        && a.tile == b.tile
        && a.light.map(f32::to_bits) == b.light.map(f32::to_bits)
}

fn eq(a: &Mesh, b: &Mesh) -> bool {
    a.indices == b.indices
        && a.transparent_indices == b.transparent_indices
        && a.vertices.len() == b.vertices.len()
        && a.transparent_vertices.len() == b.transparent_vertices.len()
        && a.vertices
            .iter()
            .zip(&b.vertices)
            .all(|(a, b)| same_vertex(a, b))
        && a.transparent_vertices
            .iter()
            .zip(&b.transparent_vertices)
            .all(|(a, b)| same_vertex(a, b))
}

fn scenes(seed: u64, wide: bool) -> (Arc<BlockRegistry>, Views) {
    let cp = ChunkPos::new(0, 0);
    let neighbors: Vec<_> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, z)))
        .collect();
    let mut world = World::new(seed);
    world.insert_chunks_batch(neighbors.iter().map(|&p| generate_chunk(seed, p)).collect());
    let top = terrain_height(seed, 8, 8) + 9;
    // Cenário controlado de 1 seção ou de toda a altura habitada.
    let ys: Vec<_> = if wide {
        (1..22).map(|section| section * 16 + 6).collect()
    } else {
        vec![top]
    };
    for &y in &ys {
        for x in 6..=10 {
            for z in 6..=10 {
                world.set_block_quiet(IVec3::new(x, y - 1, z), STONE);
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    let mut snapshots = Vec::new();
    for round in 0..=WARM {
        for &y in &ys {
            let material = [STONE, WATER, GLOWSTONE, AIR][round % 4];
            world.set_block_quiet(IVec3::new(8, y, 8), material);
        }
        world.relight_positions(&neighbors);
        snapshots.push(Arc::new(ChunkSnapshot::capture_world(
            world.chunk(cp).unwrap(),
            &world,
            Some(seed),
        )));
    }
    (Arc::new(world.registry.clone()), snapshots)
}

fn validity(snapshots: &[Arc<ChunkSnapshot>], registry: &Arc<BlockRegistry>) -> (usize, usize) {
    let mut basis = None;
    let mut full = Vec::new();
    let mut changed = 0;
    let mut reused = 0;
    for snapshot in snapshots {
        let (next, delta) = OwnedSectionBase::build(
            Arc::clone(snapshot),
            Arc::clone(registry),
            None,
            1,
            basis.as_ref(),
        );
        if basis.is_none() {
            full = delta.into_iter().map(Option::unwrap).collect();
        } else {
            for (effective, replacement) in full.iter_mut().zip(delta) {
                if let Some(mesh) = replacement {
                    changed += 1;
                    *effective = mesh;
                } else {
                    reused += 1;
                }
            }
        }
        basis = Some(next);
        let reference = mesh_snapshot_sections(snapshot, registry);
        assert_eq!(reference.len(), full.len());
        assert!(reference.iter().zip(&full).all(|(a, b)| eq(a, b)));
        assert_eq!(
            full.iter().map(Mesh::quad_count).sum::<usize>(),
            basis.as_ref().unwrap().total_quads()
        );
    }
    (changed, reused)
}

// Bancada de decisão após uma base já pronta, não política do jogo.
fn warm_gate(snapshots: &Views, registry: &Arc<BlockRegistry>, localized: bool) {
    let (basis, first) = OwnedSectionBase::build(
        Arc::clone(&snapshots[0]), Arc::clone(registry), None, 1, None,
    );
    let initial: Vec<_> = first.into_iter().map(Option::unwrap).collect();
    assert!(!basis.can_reuse_at_least(&snapshots[0], registry, None, 2, 1));
    assert!(!basis.can_reuse_at_least(&snapshots[0], &Arc::new((**registry).clone()), None, 1, 1));
    assert!(!basis.can_reuse_at_least(&snapshots[0], registry, None, 1, usize::MAX));

    let next = &snapshots[1];
    let partial = basis.can_reuse_at_least(next, registry, None, 1, MIN_REUSE);
    assert_eq!(localized, partial);
    let oracle = mesh_snapshot_sections(next, registry);
    let (_, delta) = OwnedSectionBase::build(
        Arc::clone(next), Arc::clone(registry), None, 1, Some(&basis),
    );
    assert_eq!(partial, delta.iter().filter(|m| m.is_none()).count() >= MIN_REUSE);
    assert!(oracle.iter().zip(delta.iter().zip(&initial)).all(|(a, (b, c))| eq(a, b.as_ref().unwrap_or(c))));

    let basic = || {
        let now = Instant::now();
        black_box(mesh_snapshot_sections(black_box(next), registry));
        now.elapsed().as_nanos()
    };
    let selective = || {
        let now = Instant::now();
        let next = black_box(next);
        if basis.can_reuse_at_least(next, registry, None, 1, MIN_REUSE) {
            black_box(OwnedSectionBase::build(
                Arc::clone(next), Arc::clone(registry), None, 1, Some(&basis),
            ));
        } else {
            black_box(mesh_snapshot_sections(next, registry));
        }
        now.elapsed().as_nanos()
    };
    let (mut full, mut gated) = (Vec::with_capacity(ROUNDS), Vec::with_capacity(ROUNDS));
    for round in 0..ROUNDS {
        if round % 2 == 0 {
            full.push(basic());
            gated.push(selective());
        } else {
            gated.push(selective());
            full.push(basic());
        }
    }
    full.sort_unstable();
    gated.sort_unstable();
    let scene = if localized { "localizada" } else { "vertical" };
    println!("MESH_GATE_WARM scene={scene} partial={} full_p50_ns={} gated_p50_ns={} full_p95_ns={} gated_p95_ns={}",
        usize::from(partial), full[14], gated[14], full[28], gated[28]);
}

fn timing(snapshots: &[Arc<ChunkSnapshot>], registry: &Arc<BlockRegistry>, edits: usize) {
    let snapshots = &snapshots[..=edits];
    let complete = || {
        let now = Instant::now();
        for view in snapshots {
            black_box(mesh_snapshot_sections(black_box(view), registry));
        }
        now.elapsed().as_nanos()
    };
    let traced = || {
        let now = Instant::now();
        let mut basis = None;
        for view in snapshots {
            let (next, sections) = OwnedSectionBase::build(
                Arc::clone(black_box(view)),
                Arc::clone(registry),
                None,
                1,
                basis.as_ref(),
            );
            black_box(sections);
            basis = Some(next);
        }
        black_box(basis);
        now.elapsed().as_nanos()
    };
    complete();
    traced();
    let (mut full, mut partial) = (Vec::with_capacity(ROUNDS), Vec::with_capacity(ROUNDS));
    for round in 0..ROUNDS {
        if round % 2 == 0 {
            full.push(complete());
            partial.push(traced());
        } else {
            partial.push(traced());
            full.push(complete());
        }
    }
    full.sort_unstable();
    partial.sort_unstable();
    println!(
        "MESH_COLD_CPU edits={edits} full_p50_ns={} trace_p50_ns={} full_p95_ns={} trace_p95_ns={}",
        full[14], partial[14], full[28], partial[28]
    );
}

fn main() {
    for (wide, label) in [(false, "localizada"), (true, "vertical")] {
        let (registry, snapshots) = scenes(17, wide);
        let (changed, reused) = validity(&snapshots, &registry);
        assert!(changed != 0 && (wide || reused > changed));
        println!(
            "MESH_COLD_ORACLE scene={label} snapshots={} changed={changed} reused={reused}",
            snapshots.len()
        );
        warm_gate(&snapshots, &registry, !wide);
        for edits in [0, 1, 4, WARM] {
            timing(&snapshots, &registry, edits);
        }
    }
}
