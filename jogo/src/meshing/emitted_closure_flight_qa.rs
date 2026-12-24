//! CPU replay only: real generation, insertion/relight, snapshots and mesh
//! functions. No GPU, window, gameplay ticks or simulated FPS.
use crate::{
    chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    generation::generate_chunk,
    meshing::{mask_is_resident, mesh_snapshot_sections, resident_mask, ChunkSnapshot},
    streaming::{ChunkStreamer, StreamConfig},
    world::World,
};
use std::{hint::black_box, time::Instant};

const RADIUS: i32 = 6;
const FLIGHT: [(i32, i32); 8] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (3, 1),
    (4, 2),
    (5, 2),
    (5, 3),
    (4, 4),
];

#[derive(Default)]
struct Samples {
    plan_us: Vec<u128>,
    insert_us: Vec<u128>,
    per_chunk_us: Vec<u128>,
    snap_new_us: Vec<u128>,
    snap_reference_us: Vec<u128>,
    mesh_us: Vec<u128>,
    enqueued: usize,
    retired: usize,
    peak_pending: usize,
    snapshots: usize,
    quads: usize,
    digest: u64,
    witnesses: Vec<(ChunkPos, ChunkSnapshot)>,
    closure: crate::world::emitted_closure_qa::Timing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrival {
    Normal,
    Reverse,
    Batch,
}

fn replay(seed: u64, mode: Arrival) -> (World, ChunkStreamer, Samples) {
    let mut world = World::new(seed);
    let mut stream = ChunkStreamer::new(StreamConfig {
        radius: RADIUS,
        unload_margin: 1,
        load_budget: 8,
    });
    let start = ChunkPos::new(-2, 3);
    assert_eq!(stream.prime(&mut world, start, RADIUS).len(), 169);
    // All chunks are newly generated at prime; establish the inductive
    // canonical baseline with the same arrival closure, not a periodic global repair.
    let initial=world.chunk_positions();let mut prime=crate::world::emitted_closure_qa::Timing::default();
    crate::world::emitted_closure_qa::close(&mut world,&initial,&mut prime);
    crate::world::emitted_closure_qa::oracle(&world);
    let mut out = Samples { digest: 0xcbf29ce484222325, ..Default::default() };
    for (waypoint, &(dx, dz)) in FLIGHT.iter().enumerate() {
        let center = start.offset(dx, dz);
        let ahead = if let Some(&(next_x, next_z)) = FLIGHT.get(waypoint + 1) {
            center.offset(2 * (next_x - dx), 2 * (next_z - dz))
        } else {
            center
        };
        // Fixed service cadence and worker-completion set, independent
        // of host speed. Two arrivals per sample give order coverage.
        let frames = if waypoint + 1 == FLIGHT.len() { 48 } else { 7 };
        for step in 0..frames {
            let at = Instant::now();
            stream.set_focus(ahead);
            let plan = stream.plan(&mut world, center, 2);
            let plan_us = at.elapsed().as_micros();
            out.retired += plan.unloaded.len();
            out.peak_pending = out.peak_pending.max(plan.pending);
            out.enqueued += plan.load_requests.len();
            assert!(
                plan.cancelled.is_empty(),
                "no cancelled workers in the fixed replay"
            );
            assert!(plan.loaded.is_empty(), "no edited chunks in the replay");
            let mut changes=plan.unloaded.clone();changes.extend_from_slice(&plan.load_requests);
            if plan.load_requests.is_empty() {
                crate::world::emitted_closure_qa::close(&mut world,&changes,&mut out.closure);
                continue;
            }
            out.plan_us.push(plan_us);
            let checkpoint = *plan
                .load_requests
                .iter()
                .min_by_key(|p| (p.x, p.z))
                .unwrap();
            // Precompute the worker payload off the timed insertion segment.
            let mut ready: Vec<_> = plan
                .load_requests
                .iter()
                .map(|&p| generate_chunk(seed, p))
                .collect();
            if mode == Arrival::Reverse {
                ready.reverse();
            }
            let t = Instant::now();
            if mode == Arrival::Batch {
                // Candidate uses the existing union-relight API. It is
                // not activated in the running game by this benchmark.
                for chunk in &ready {
                    assert!(!world.contains_chunk(chunk.pos));
                    assert!(stream.complete_load(chunk.pos));
                }
                world.insert_chunks_batch(ready);
            } else {
                for chunk in ready {
                    let pos = chunk.pos;
                    let it = Instant::now();
                    assert!(stream.complete_load(pos));
                    assert!(world.insert_generated_chunk(chunk));
                    out.per_chunk_us.push(it.elapsed().as_micros());
                }
            }
            out.insert_us.push(t.elapsed().as_micros());
            crate::world::emitted_closure_qa::close(&mut world,&changes,&mut out.closure);
            if seed==20261212 && [38,49].contains(&out.snapshots){crate::world::emitted_closure_qa::oracle(&world);}

            let chunk = world.chunk(checkpoint).unwrap();
            let reference = || {
                let mask = resident_mask(checkpoint, |p| world.contains_chunk(p));
                ChunkSnapshot::capture_tinted_resident(
                    chunk,
                    |p| world.get_block(p),
                    |p| world.get_light(p),
                    Some(seed),
                    |p| mask_is_resident(mask, checkpoint, p),
                )
            };
            let production = || ChunkSnapshot::capture_world(chunk, &world, Some(seed));
            let measure = |read: &dyn Fn() -> ChunkSnapshot| {
                let st = Instant::now();
                let snap = black_box(read());
                (snap, st.elapsed().as_micros())
            };
            let ((current, current_us), (prior, prior_us)) = if (waypoint + step) % 2 == 0 {
                (measure(&production), measure(&reference))
            } else {
                let a = measure(&reference);
                (measure(&production), a)
            };
            assert!(
                current == prior,
                "snapshot differs at {checkpoint:?}, seed {seed}"
            );
            out.snap_new_us.push(current_us);
            out.snap_reference_us.push(prior_us);
            let tm = Instant::now();
            let new_mesh = mesh_snapshot_sections(&current, &world.registry);
            out.mesh_us.push(tm.elapsed().as_micros());
            let old_mesh = mesh_snapshot_sections(&prior, &world.registry);
            assert!(
                new_mesh == old_mesh,
                "mesh differs at {checkpoint:?}, seed {seed}"
            );
            out.quads += new_mesh.iter().map(|m| m.quad_count()).sum::<usize>();
            let mut feed = |v: u32| {
                out.digest = (out.digest ^ u64::from(v)).wrapping_mul(0x100000001b3);
            };
            for mesh in &new_mesh {
                for (vertices, indices) in [(&mesh.vertices, &mesh.indices), (&mesh.transparent_vertices, &mesh.transparent_indices)] {
                    feed(vertices.len() as u32);
                    feed(indices.len() as u32);
                    for v in vertices {
                        for f in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv).chain(v.light) {
                            feed(f.to_bits());
                        }
                        feed(v.tile);
                    }
                    for &i in indices { feed(i); }
                }
            }
            out.snapshots += 1;
            out.witnesses.push((checkpoint, current));
        }
    }
    assert_eq!(stream.pending_count(), 0, "sufficient settle frames");
    assert!(out.retired >= 10 && out.enqueued >= 100 && out.snapshots >= 50);
    crate::world::emitted_closure_qa::oracle(&world);
    (world, stream, out)
}

fn stats(mut data: Vec<u128>) -> (u128, u128, u128) {
    data.sort_unstable();
    let n = data.len();
    (data[n / 2], data[(n * 95).div_ceil(100) - 1], data[n - 1])
}

#[test]
fn emitted_closure_original_flight_exact() {
    println!("MESH_VARIANTE B");
    let mut timing_veto=false;
    // Fixed route from forest/terrain seeds, 13x13 at load radius 6.
    // The final footprint also retains radius + unload margin residents.
    for seed in [61, 20261212] {
        let (a, sa, normal) = replay(seed, Arrival::Normal);
        let (b, sb, reverse) = replay(seed, Arrival::Reverse);
        let (c, sc, batch) = replay(seed, Arrival::Batch);
        let mut reports = Vec::new();
        for (label, candidate_world, candidate_stream, candidate) in
            [("reversa", b, sb, reverse), ("lote", c, sc, batch)]
        {
            assert_eq!(sa.active_positions(), candidate_stream.active_positions());
            assert_eq!(
                (normal.enqueued, normal.retired),
                (candidate.enqueued, candidate.retired)
            );
            let mut different_light = 0;
            let mut checked = 0;
            for p in sa.active_positions() {
                let ca = a.chunk(p).unwrap();
                let cb = candidate_world.chunk(p).unwrap();
                assert!(
                    ca.blocks() == cb.blocks(),
                    "{label} changed blocks at {p:?}"
                );
                if (0..WORLD_HEIGHT).any(|y| {
                    (0..CHUNK_SIZE)
                        .any(|z| (0..CHUNK_SIZE).any(|x| ca.light(x, y, z) != cb.light(x, y, z)))
                }) {
                    different_light += 1;
                }
                checked += 1;
            }
            assert_eq!(normal.witnesses.len(), candidate.witnesses.len());
            let different_during_replay = normal
                .witnesses
                .iter()
                .zip(&candidate.witnesses)
                .filter(|(a, b)| a != b)
                .count();
            println!("seed {seed}, {label}: {checked} chunks finais, luz divergente em {different_light}; snapshots divergentes durante replay {different_during_replay}");
            assert_eq!(
                different_light, 0,
                "seed {seed}: {label} altered final light"
            );
            assert_eq!(
                different_during_replay, 0,
                "seed {seed}: {label} altered sampled frames"
            );
            assert_eq!(normal.quads, candidate.quads);
            assert_eq!(normal.digest,candidate.digest);
            reports.push((label, candidate));
        }
        for (label, s) in std::iter::once(("normal", normal)).chain(reports) {
            println!(
                "{label}: {} chegadas, {} saídas, {} snapshots, {} quads, fila máxima {}",
                s.enqueued, s.retired, s.snapshots, s.quads, s.peak_pending
            );
            println!("MESH_HASH {seed} {label} {:016x}", s.digest);
            let combined:Vec<_>=s.closure.capture_us.iter().zip(&s.closure.commit_us).map(|(a,b)|a+b).collect();
            let (cp50,cp95,cmax)=stats(s.closure.capture_us.clone());
            let (pp50,pp95,pmax)=stats(s.closure.commit_us.clone());
            let (wp50,wp95,wmax)=stats(s.closure.worker_us.clone());
            let (fp50,fp95,fmax)=stats(combined);
            let veto=fp95>500||pp95>500;
            timing_veto|=veto;
            println!("EMITTED_CLOSURE_FLIGHT_TIMING seed={seed} order={label} groups={} max_group={} changed={} capture_us={cp50}/{cp95}/{cmax} publish_us={pp50}/{pp95}/{pmax} work_us={wp50}/{wp95}/{wmax} frame_sum_us={fp50}/{fp95}/{fmax} veto={} blocking_headless=1 stamped=1 retirement_fifo=1 cache_hits={} cache_misses={} cache_cap=64",s.closure.groups.len(),s.closure.groups.iter().max().unwrap(),s.closure.changed,u8::from(veto),s.closure.cache_hits,s.closure.cache_misses);
            for (name, data) in [
                ("plan", s.plan_us),
                ("insert_relight_2", s.insert_us),
                ("insert_per_chunk", s.per_chunk_us),
                ("snapshot_world", s.snap_new_us),
                ("snapshot_reference", s.snap_reference_us),
                ("mesh_worker_cpu", s.mesh_us),
            ] {
                let n = data.len();
                if n == 0 {
                    continue;
                }
                let (p50, p95, max) = stats(data);
                println!("{name}, {n} amostras: p50/p95/max {p50}/{p95}/{max} µs");
            }
        }
    }
    println!("EMITTED_CLOSURE_FLIGHT_EXACT_OK seeds=2 orders=3 frames38_49=1 oracle=1 blocks_sky_meta_equal=1 geometry=1 timing_veto={}",u8::from(timing_veto));
    assert!(!timing_veto,"headless capture+publish exceeds 0.5ms; no runtime promotion");
}
