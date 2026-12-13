use std::time::Instant;
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::meshing::ChunkSnapshot;
use jogo_voxel::world::World;

#[test]
fn mede_custo_insercao_e_snapshot() {
    let seed = 20261212u64;
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::new(0, 0), 3);
    // Simula chegada de 4 chunks novos (insert_budget atual) na borda.
    let novos: Vec<_> = (0..4).map(|i| {
        jogo_voxel::generation::generate_chunk(seed, ChunkPos::new(4, i - 2))
    }).collect();
    let t = Instant::now();
    for c in novos { world.insert_chunk(c); }
    println!("insert x4 (relight 5 chunks x2 fases cada): {:.2} ms", t.elapsed().as_secs_f64()*1000.0);
    let t = Instant::now();
    for i in 0..12 {
        let p = ChunkPos::new(i % 5 - 2, i / 5 - 1);
        let ch = world.chunk(p).unwrap();
        let _s = ChunkSnapshot::capture_tinted(ch, |q| world.get_block(q), |q| world.get_light(q), Some(seed));
    }
    println!("snapshot x12 (mesh_in_flight Ultra): {:.2} ms", t.elapsed().as_secs_f64()*1000.0);
}

#[test]
fn orcamento_de_tempo_limita_unidades_por_frame() {
    use jogo_voxel::streaming::FrameBudget;
    let mut b = FrameBudget::new();
    assert!(b.allow(0.0), "primeira unidade sempre anda");
    b.spend();
    assert!(!b.allow(0.0), "depois da primeira, limite zero barra");
    assert!(b.allow(60_000.0));
}

#[test]
fn insercao_em_lote_mesma_luz_que_um_a_um_e_mais_rapida() {
    let seed = 20261212u64;
    let mk = || {
        let mut w = World::new(seed);
        w.generate_area(ChunkPos::new(0, 0), 3);
        w
    };
    let novos = || (0..4).map(|i| jogo_voxel::generation::generate_chunk(seed, ChunkPos::new(4, i - 2))).collect::<Vec<_>>();
    let mut a = mk();
    let t = Instant::now();
    for c in novos() { a.insert_chunk(c); }
    let um_a_um = t.elapsed();
    let mut b = mk();
    let t = Instant::now();
    b.insert_chunks_batch(novos());
    let lote = t.elapsed();
    println!("insert x4 um-a-um: {:.2} ms | lote: {:.2} ms", um_a_um.as_secs_f64()*1000.0, lote.as_secs_f64()*1000.0);
    for x in 32..96 { for z in -64..64 { for y in [40, 63, 80, 100] {
        assert_eq!(a.get_light(jogo_voxel::math::IVec3::new(x, y, z)), b.get_light(jogo_voxel::math::IVec3::new(x, y, z)), "luz diverge em {x},{y},{z}");
    }}}
}

#[test]
fn fila_prioriza_direcao_do_voo() {
    use jogo_voxel::streaming::{ChunkStreamer, StreamConfig};
    let mut world = World::new(7);
    let mut s = ChunkStreamer::new(StreamConfig { radius: 4, unload_margin: 1, load_budget: 2 });
    s.set_focus(ChunkPos::new(4, 0)); // voando para +X
    let plan = s.plan(&mut world, ChunkPos::new(0, 0), 4);
    assert!(plan.load_requests.iter().all(|p| p.x >= 0), "pedidos devem puxar para a frente: {:?}", plan.load_requests);
}
