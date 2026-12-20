//! Perfil CPU de travessia de chunks. Sem janela, GPU, saves ou métricas de FPS.
//! A cada passo lógico, usa o planejador do jogo e recebe até um chunk;
//! a geração e a malha rodam inline apenas para cronometrá-las em separado.

use jogo_voxel::{
    chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    generation::{find_dry_spawn, generate_chunk},
    meshing::{mesh_snapshot_sections, ChunkSnapshot, Mesh},
    occlusion::connectivity_with_summaries,
    streaming::{ChunkStreamer, StreamConfig},
    world::World,
};
use std::{collections::{BTreeSet, VecDeque}, hint::black_box, time::Instant};

const STEPS_PER_LEG: usize = 8;
const IN_FLIGHT: usize = 12;
const DEADLINE: usize = 1_000;

#[derive(Default)]
struct Timings {
    plan: Vec<u128>,
    generation: Vec<u128>,
    insertion: Vec<u128>,
    snapshot: Vec<u128>,
    mesh: Vec<u128>,
    connectivity: Vec<u128>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    steps: usize,
    generated: usize,
    inserted: usize,
    cancelled: usize,
    discarded: usize,
    unloaded: usize,
    snapshots: usize,
    quads: usize,
    final_active: usize,
    peak_active: usize,
    peak_pending: usize,
    fingerprint: u64,
    mesh_fingerprint: Option<u64>,
}

fn track<T>(samples: &mut Vec<u128>, action: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = action();
    samples.push(start.elapsed().as_nanos());
    result
}

fn enqueue(queue: &mut BTreeSet<(i32, i32)>, pos: ChunkPos) {
    for (dx, dz) in [(0,0),(1,0),(-1,0),(0,1),(0,-1)] {
        queue.insert((pos.x+dx, pos.z+dz));
    }
}

fn route(origin: ChunkPos) -> Vec<(ChunkPos, ChunkPos)> {
    let offsets = [(0,0),(1,0),(2,0),(3,0),(4,1),(4,2),(3,3),(2,3),(1,2),(0,1),(0,0)];
    offsets.iter().enumerate().map(|(i,&(x,z))| {
        let (nx,nz)=offsets.get(i+1).copied().unwrap_or((x,z));
        (origin.offset(x,z),origin.offset(x+2*(nx-x),z+2*(nz-z)))
    }).collect()
}

// Só no modo de auditoria: a medição normal não toca nos buffers
// novamente depois do meshing.
fn fold_mesh(hash: &mut u64, pos: ChunkPos, meshes: &[Mesh]) {
    let mut push = |word: u32| *hash = (*hash ^ u64::from(word)).wrapping_mul(0x100000001b3);
    push(pos.x as u32);
    push(pos.z as u32);
    for mesh in meshes {
        for (vertices, indices) in [(&mesh.vertices, &mesh.indices),
                                   (&mesh.transparent_vertices, &mesh.transparent_indices)] {
            push(vertices.len() as u32);
            push(indices.len() as u32);
            for v in vertices {
                for f in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv).chain(v.light) {
                    push(f.to_bits());
                }
                push(v.tile);
            }
            for &i in indices {
                push(i);
            }
        }
    }
}

fn profile(seed: u64, radius: i32, audit_mesh: bool) -> Result<(Counts, Timings), String> {
    let (x,_,z) = find_dry_spawn(seed).ok_or("seed sem spawn seco")?;
    let origin=ChunkPos::from_world(x,z);
    let itinerary=route(origin);
    let mut world=World::new(seed);
    let mut streamer=ChunkStreamer::new(StreamConfig {radius,unload_margin:1,load_budget:2});
    let mut arrivals:VecDeque<(usize,Chunk)>=VecDeque::new();
    let mut mesh_queue=BTreeSet::new();
    let mut now=0;
    let mut counts=Counts {
        mesh_fingerprint: audit_mesh.then_some(0xcbf29ce484222325),
        ..Counts::default()
    };

    let step = |center:ChunkPos, focus:ChunkPos, moving:bool,
        now:&mut usize,counts:&mut Counts, times:&mut Timings,world:&mut World,
        streamer:&mut ChunkStreamer,arrivals:&mut VecDeque<(usize,Chunk)>,
        mesh_queue:&mut BTreeSet<(i32,i32)>| {
        *now+=1;
        let plan=track(&mut times.plan,|| {
            streamer.set_focus(focus);
            streamer.plan(world,center,IN_FLIGHT.saturating_sub(arrivals.len()).min(2))
        });
        if moving {
            counts.steps+=1;
            counts.cancelled+=plan.cancelled.len();
            counts.unloaded+=plan.unloaded.len();
            counts.peak_pending=counts.peak_pending.max(plan.pending);
        }
        for pos in plan.unloaded { mesh_queue.remove(&(pos.x,pos.z)); }
        for pos in plan.loaded { enqueue(mesh_queue,pos); }
        for pos in plan.load_requests {
            let chunk=track(&mut times.generation,|| generate_chunk(seed,pos));
            if moving { counts.generated+=1; }
            arrivals.push_back((*now+2,chunk));
        }
        if arrivals.front().is_some_and(|(ready,_)| *ready<=*now) {
            let (_,chunk)=arrivals.pop_front().unwrap();
            let pos=chunk.pos;
            if streamer.complete_load(pos) {
                let inserted=track(&mut times.insertion,|| world.insert_generated_chunk(chunk));
                assert!(inserted,"uma geração não deve substituir chunk residente");
                enqueue(mesh_queue,pos);
                if moving { counts.inserted+=1; }
            } else if moving { counts.discarded+=1; }
        }

        while let Some((x,z))=mesh_queue.iter().copied().min_by_key(|&(x,z)| {
            let pos=ChunkPos::new(x,z);
            (2*pos.dist2(center)+pos.dist2(focus),x,z)
        }) {
            mesh_queue.remove(&(x,z));
            let pos=ChunkPos::new(x,z);
            if !streamer.is_active(pos) { continue; }
            let chunk=world.chunk(pos).expect("chunk ativo residente");
            let snap=track(&mut times.snapshot,|| ChunkSnapshot::capture_world(chunk,world,Some(seed)));
            // Mesmo mesher base e cálculo de conectividade do worker,
            // sem modelos externos nem custo da GPU.
            let sections=track(&mut times.mesh,|| mesh_snapshot_sections(&snap,&world.registry));
            let connectivity=track(&mut times.connectivity,|| connectivity_with_summaries(
                &|x,y,z|snap.block_local(x,y,z),&world.registry,snap.section_summaries()));
            black_box(connectivity);
            let quads=sections.iter().map(|s|s.quad_count()).sum::<usize>();
            if moving {
                counts.snapshots+=1;
                counts.quads+=quads;
                if let Some(hash) = &mut counts.mesh_fingerprint { fold_mesh(hash, pos, &sections); }
            }
            break;
        }
        if moving { counts.peak_active=counts.peak_active.max(streamer.active_count()); }
    };
    let mut warm=Timings::default();
    loop {
        step(origin,origin,false,&mut now,&mut counts,&mut warm,&mut world,
            &mut streamer,&mut arrivals,&mut mesh_queue);
        if streamer.pending_count()==0 && arrivals.is_empty() && mesh_queue.is_empty() { break; }
        if now>=DEADLINE { return Err("aquecimento não drenou".into()); }
    }
    assert_eq!(streamer.active_count(),((2*radius+1)*(2*radius+1)) as usize);

    let mut measured=Timings::default();
    for &(center,focus) in &itinerary {
        for _ in 0..STEPS_PER_LEG {
            step(center,focus,true,&mut now,&mut counts,&mut measured,&mut world,
                &mut streamer,&mut arrivals,&mut mesh_queue);
        }
    }
    let measurement_end=now;
    while streamer.pending_count()!=0 || !arrivals.is_empty() || !mesh_queue.is_empty() {
        step(origin,origin,true,&mut now,&mut counts,&mut measured,&mut world,
            &mut streamer,&mut arrivals,&mut mesh_queue);
        if now-measurement_end>=DEADLINE { return Err("final da travessia não drenou".into()); }
    }
    counts.final_active=streamer.active_count();

    let mut active:Vec<_>=streamer.active_positions().into_iter().collect();
    active.sort_unstable_by_key(|p|(p.x,p.z));
    let mut hash=0xcbf29ce484222325u64;
    for pos in active {
        let chunk=world.chunk(pos).expect("ativo no final");
        for word in [pos.x as u64,pos.z as u64].into_iter()
            .chain((0..WORLD_HEIGHT).flat_map(|y|(0..CHUNK_SIZE).flat_map(move |z|(0..CHUNK_SIZE).map(move |x| {
                let b=chunk.get(x,y,z);
                let (sky,block)=chunk.light(x,y,z);
                u64::from(b.0) | (u64::from(sky)<<16) | (u64::from(block)<<24)
            })))) {
            hash=(hash^word).wrapping_mul(0x100000001b3);
        }
    }
    counts.fingerprint=hash;
    assert_eq!(counts.generated,counts.inserted+counts.discarded);
    assert_eq!(counts.steps,measured.plan.len());
    assert_eq!(counts.inserted,measured.insertion.len());
    assert_eq!(counts.snapshots,measured.snapshot.len());
    assert_eq!(counts.snapshots,measured.mesh.len());
    assert_eq!(counts.snapshots,measured.connectivity.len());
    Ok((counts,measured))
}

fn report(name:&str, samples:&mut [u128]) {
    if samples.is_empty() { println!("TRAVESSIA_CPU etapa={name} n=0"); return; }
    samples.sort_unstable();
    let get=|p:usize|samples[(samples.len()*p).div_ceil(100)-1] as f64 / 1000.;
    println!("TRAVESSIA_CPU etapa={name} n={} p50_us={:.1} p95_us={:.1} p99_us={:.1} max_us={:.1}",
        samples.len(),get(50),get(95),get(99),get(100));
}

fn main() -> Result<(), String> {
    let mut args=std::env::args().skip(1);
    let seed=args.next().map(|v|v.parse::<u64>()).transpose().map_err(|_|"seed inválida")?.unwrap_or(20261217);
    let radius=args.next().map(|v|v.parse::<i32>()).transpose().map_err(|_|"raio inválido")?.unwrap_or(6);
    let audit = match args.next().as_deref() {
        Some("--malha-exata") => true,
        None => false,
        _ => return Err("use [seed] [raio de 1 a 8] [--malha-exata]".into()),
    };
    if !(1..=8).contains(&radius) || args.next().is_some() { return Err("use [seed] [raio de 1 a 8] [--malha-exata]".into()); }
    let (counts,mut times)=profile(seed,radius,audit)?;
    println!("TRAVESSIA_OK seed={seed} raio={radius} {counts:?}");
    report("plano",&mut times.plan);
    report("geracao",&mut times.generation);
    report("insercao_e_luz",&mut times.insertion);
    report("snapshot",&mut times.snapshot);
    report("malha",&mut times.mesh);
    report("conectividade",&mut times.connectivity);
    println!("CPU isolada por unidade; sem GPU, sem FPS, sem callbacks do App.");
    Ok(())
}

#[test]
fn travessia_repetivel_sem_perder_chunks_ou_reordenar_resultado() {
    let (a,_)=profile(20261217,1,true).unwrap();
    let (b,_)=profile(20261217,1,true).unwrap();
    assert_eq!(a,b);
    assert!(a.inserted>0 && a.unloaded>0 && a.snapshots>0 && a.quads>0);
    assert!(a.final_active>=9);
    assert!(a.peak_pending<=32);
    println!("TRAVESSIA_TESTE_OK {} insercoes; resumo {:x}",a.inserted,a.fingerprint);
}
