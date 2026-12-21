//! Bancada de meshing sobre edição e relight reais do World.
//! Não mede captura, streaming do App, GPU ou FPS.
use jogo_voxel::{
    block::{BlockRegistry, AIR, GLOWSTONE, STONE, WATER},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    meshing::{mesh_snapshot_sections, ChunkSnapshot, Mesh, OwnedSectionBase},
    world::World,
};
use std::{hint::black_box, sync::Arc, time::Instant};

const MIN_REUSE: usize = 8;
const SEEDS: [u64; 3] = [17, 41, 1021];

#[derive(Clone, Copy)]
enum Cause { Cold, Edit, Neighbor }
type View = Arc<ChunkSnapshot>;

fn capture(world: &World, points: &[ChunkPos; 3]) -> [View; 3] {
    points.map(|p| Arc::new(ChunkSnapshot::capture_world(
        world.chunk(p).unwrap(), world, Some(world.seed),
    )))
}

fn sequence(seed: u64) -> (Arc<BlockRegistry>, Vec<(Cause, [View; 3])>) {
    let points = [ChunkPos::new(-1, 0), ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let neighbor = ChunkPos::new(2, 0);
    let mut world = World::new(seed);
    world.insert_chunks_batch(points.iter().map(|&p| generate_chunk(seed, p)).collect());
    let y = (terrain_height(seed, 15, 8).max(terrain_height(seed, 16, 8)) + 8)
        .max(terrain_height(seed, 31, 8) + 8)
        .max(terrain_height(seed, 32, 8) + 8);
    for x in 11..=20 {
        for z in 5..=11 {
            world.set_block_quiet(IVec3::new(x, y - 1, z), STONE);
            world.set_block_quiet(IVec3::new(x, y, z), AIR);
        }
    }
    world.relight_positions(&points);
    let mut out = vec![(Cause::Cold, capture(&world, &points))];
    let edit = IVec3::new(15, y, 8);
    let lit_neighbor = IVec3::new(16, y, 8);
    let base_light = world.get_light(lit_neighbor).1;
    for block in [STONE, WATER, GLOWSTONE, AIR, GLOWSTONE, AIR] {
        world.set_block(edit, block);
        let light = world.get_light(lit_neighbor).1;
        if block == GLOWSTONE { assert!(light > base_light); }
        if block == AIR { assert_eq!(light, base_light); }
        out.push((Cause::Edit, capture(&world, &points)));
    }

    // Fluxo na fronteira espelhada muda quando o vizinho chega e sai.
    let boundary = IVec3::new(31, y, 8);
    world.set_block(boundary, WATER);
    out.push((Cause::Edit, capture(&world, &points)));
    // O gerador pode pôr água também do outro lado da borda. A janela
    // de ar torna o controle determinístico sem alterar o resto do chunk.
    let mut arriving = generate_chunk(seed, neighbor);
    for z in 7..=9 {
        for dy in -1..=1 {
            arriving.set(0, y + dy, z, AIR);
        }
    }
    assert!(world.insert_generated_chunk(arriving));
    assert_eq!(world.get_block(IVec3::new(32, y, 8)), AIR);
    out.push((Cause::Neighbor, capture(&world, &points)));
    assert!(world.remove_chunk(neighbor).is_some());
    out.push((Cause::Neighbor, capture(&world, &points)));

    for block in [STONE, GLOWSTONE, AIR] {
        world.set_block(edit, block);
        out.push((Cause::Edit, capture(&world, &points)));
    }
    (Arc::new(world.registry.clone()), out)
}

// No jogo o motivo deve vir do produtor da invalidação; aqui os motivos
// são conhecidos pela bancada. Chegada/saída sempre derruba a base.
#[derive(Default)]
struct Choice {
    base: Option<OwnedSectionBase>,
    edits: u8,
    meshes: Vec<Mesh>,
}
impl Choice {
    // 0 completo, 1 aquisição de base, 2 parcial, 3 recusa exata.
    fn update(&mut self, why: Cause, view: &View, registry: &Arc<BlockRegistry>) -> usize {
        if !matches!(why, Cause::Edit) {
            self.base = None;
            self.edits = 0;
            self.meshes = mesh_snapshot_sections(view, registry);
            return 0;
        }
        self.edits = self.edits.saturating_add(1);
        if let Some(base) = &self.base {
            if !base.can_reuse_at_least(view, registry, None, 1, MIN_REUSE) {
                self.base = None;
                self.edits = 0;
                self.meshes = mesh_snapshot_sections(view, registry);
                return 3;
            }
            let (next, delta) = OwnedSectionBase::build(
                Arc::clone(view), Arc::clone(registry), None, 1, Some(base),
            );
            for (mesh, replacement) in self.meshes.iter_mut().zip(delta) {
                if let Some(replacement) = replacement { *mesh = replacement; }
            }
            self.base = Some(next);
            return 2;
        }
        if self.edits >= 2 {
            let (next, meshes) = OwnedSectionBase::build(
                Arc::clone(view), Arc::clone(registry), None, 1, None,
            );
            self.meshes = meshes.into_iter().map(Option::unwrap).collect();
            self.base = Some(next);
            return 1;
        }
        self.meshes = mesh_snapshot_sections(view, registry);
        0
    }
}

fn exact(a: &Mesh, b: &Mesh) -> bool {
    let vertex_bits = |a: &jogo_voxel::meshing::Vertex, b: &jogo_voxel::meshing::Vertex| {
        a.position.map(f32::to_bits) == b.position.map(f32::to_bits)
            && a.normal.map(f32::to_bits) == b.normal.map(f32::to_bits)
            && a.color.map(f32::to_bits) == b.color.map(f32::to_bits)
            && a.uv.map(f32::to_bits) == b.uv.map(f32::to_bits)
            && a.tile == b.tile
            && a.light.map(f32::to_bits) == b.light.map(f32::to_bits)
    };
    a.indices == b.indices && a.transparent_indices == b.transparent_indices
        && a.vertices.len() == b.vertices.len()
        && a.transparent_vertices.len() == b.transparent_vertices.len()
        && a.vertices.iter().zip(&b.vertices).all(|(a,b)| vertex_bits(a,b))
        && a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(a,b)| vertex_bits(a,b))
}

fn main() {
    for seed in SEEDS {
        let (registry, frames) = sequence(seed);
        let mut state: [Choice; 3] = std::array::from_fn(|_| Choice::default());
        let mut counts = [0; 4];
        let mut topology = 0;
        let mut changed_halo = 0;
        for (i, (why, parts)) in frames.iter().enumerate() {
            for (j, view) in parts.iter().enumerate() {
                let reference = mesh_snapshot_sections(view, &registry);
                if j == 2 && matches!(why, Cause::Neighbor) {
                    let old = &state[j].meshes;
                    assert!(old.iter().zip(&reference).any(|(a,b)| !exact(a,b)));
                    changed_halo += 1;
                }
                let mode = state[j].update(*why, view, &registry);
                counts[mode] += 1;
                if matches!(why, Cause::Neighbor) {
                    assert_eq!(mode, 0);
                    assert!(state[j].base.is_none());
                    topology += 1;
                }
                if i == 1 || i == 10 { assert_eq!(mode, 0); }
                assert_eq!(reference.len(), state[j].meshes.len());
                assert!(reference.iter().zip(&state[j].meshes).all(|(a,b)| exact(a,b)));
            }
        }
        assert!(counts[1] >= 6 && counts[2] >= 12 && topology == 6);
        println!("MESH_TRACE_REAL_OK seed={seed} cases={} warm={} partial={} fallback={} topology={topology} changed_halo={changed_halo}",
            frames.len()*3, counts[1], counts[2], counts[3]);
        let mut original = Vec::new();
        let mut gated = Vec::new();
        let plain = || {
            let start = Instant::now();
            let mut state: [Vec<Mesh>; 3] = std::array::from_fn(|_| Vec::new());
            for (_, parts) in &frames {
                for (meshes, view) in state.iter_mut().zip(parts) {
                    *meshes = black_box(mesh_snapshot_sections(view, &registry));
                }
            }
            drop(black_box(state));
            start.elapsed().as_nanos()
        };
        let chosen = || {
            let start = Instant::now();
            let mut state: [Choice; 3] = std::array::from_fn(|_| Choice::default());
            for (why, parts) in &frames {
                for (choice, view) in state.iter_mut().zip(parts) {
                    black_box(choice.update(*why, view, &registry));
                }
            }
            drop(black_box(state));
            start.elapsed().as_nanos()
        };
        for i in 0..16 {
            if i%2 == 0 {
                original.push(plain());
                gated.push(chosen());
            } else {
                gated.push(chosen());
                original.push(plain());
            }
        }
        original.sort_unstable();
        gated.sort_unstable();
        println!("MESH_TRACE_REAL_CPU seed={seed} full_p50_ns={} gated_p50_ns={} full_p95_ns={} gated_p95_ns={}",
            original[7], gated[7], original[15], gated[15]);
    }
}
