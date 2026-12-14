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
fn orcamento_total_nao_deixa_insercao_vetar_as_outras_filas() {
    use jogo_voxel::streaming::{FrameBudget, StreamQueue, STREAM_EST_FLOOR_MS};
    // Inserção roda primeiro e fura o total (passo indivisível 3,5 ms):
    // upload e snapshot elegíveis ainda têm a unidade garantida.
    let mut b = FrameBudget::new([true, true, true], STREAM_EST_FLOOR_MS);
    assert!(b.allow_at(StreamQueue::Insert, 0.0));
    b.spend(StreamQueue::Insert, 3.5);
    assert!(b.allow_at(StreamQueue::Upload, 3.5), "upload não pode ser vetado");
    assert!(b.allow_at(StreamQueue::Snapshot, 3.5), "snapshot não pode ser vetado");
    // Mas unidade extra da inserção não fura a reserva das outras.
    assert!(!b.allow_at(StreamQueue::Insert, 3.5));
    b.spend(StreamQueue::Upload, 0.4);
    assert!(!b.allow_at(StreamQueue::Upload, 3.9), "extra de upload furaria a reserva do snapshot/total");
    // Fila não elegível nunca anda.
    let b2 = FrameBudget::new([true, false, false], STREAM_EST_FLOOR_MS);
    assert!(!b2.allow_at(StreamQueue::Upload, 0.0));
}

#[test]
fn tres_filas_ocupadas_120_frames_todas_avancam() {
    use jogo_voxel::streaming::{FrameBudget, StreamQueue, StreamScheduler, STREAM_QUEUES};
    // Custos medidos na VM (ms/unidade): inserção+relight, upload, snapshot.
    let cost = [3.5f32, 0.4, 1.3];
    let frames = 120usize;
    let mut sched = StreamScheduler::new();
    let mut advances = [0usize; 3];
    let mut last_served = [0usize; 3];
    let mut gaps: [Vec<usize>; 3] = Default::default();
    let mut frame_ms: Vec<f32> = Vec::new();
    for frame in 1..=frames {
        let eligible = [true, true, true]; // três filas sempre ocupadas
        let order = sched.begin_frame(eligible);
        let mut budget = FrameBudget::new(eligible, sched.est_ms());
        let mut elapsed = 0.0f32;
        let mut served = [false; 3];
        for queue in order {
            let q = queue as usize;
            while budget.allow_at(queue, elapsed) {
                elapsed += cost[q];
                budget.spend(queue, cost[q]);
                advances[q] += 1;
                served[q] = true;
                // Teto de contagem do jogo (insert_budget/upload_budget/in-flight)
                if budget.units(queue) >= 4 { break; }
            }
        }
        for q in 0..3 {
            if served[q] {
                gaps[q].push(frame - last_served[q]);
                last_served[q] = frame;
            }
        }
        frame_ms.push(elapsed);
        sched.end_frame(eligible, served, &budget);
    }
    let pct = |v: &mut Vec<f32>, p: f32| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() as f32 * p) as usize).min(v.len() - 1)] };
    for q in STREAM_QUEUES {
        let i = q as usize;
        let mut g: Vec<f32> = gaps[i].iter().map(|&x| x as f32).collect();
        let p95 = pct(&mut g, 0.95);
        let max = g.iter().cloned().fold(0.0f32, f32::max);
        println!("fila {q:?}: avancos={} em {frames} frames, latencia p95={p95:.0} frame(s), max={max:.0}, pior passo indivisivel={:.1} ms",
            advances[i], sched.worst_ms()[i]);
        assert!(advances[i] >= frames, "fila {q:?} avancou {} < {frames}", advances[i]);
        assert!(max <= 1.0, "fila {q:?} esperou {max} frames");
    }
    let fm = frame_ms.clone();
    println!("streaming/frame: p50={:.1} ms p95={:.1} ms max={:.1} ms (antes: insercao vetava upload em 40/48 frames)",
        pct(&mut fm.clone(), 0.50), pct(&mut fm.clone(), 0.95), fm.iter().cloned().fold(0.0f32, f32::max));
    // Pior passo indivisível medido/reportado por fila.
    assert_eq!(sched.worst_ms(), cost);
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
