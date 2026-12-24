//! A/B de CPU headless: balde em encosta atravessando fronteira de chunk.
use jogo_voxel::{
    block::{STONE, WATER}, chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    fluid::FluidSystem, math::IVec3, meshing::{mesh_snapshot_sections, ChunkSnapshot}, world::World,
};
use std::time::Instant;

fn terrain(c: ChunkPos, steep: bool) -> Chunk {
    let mut chunk = Chunk::new(c);
    for z in 0..16 {
        for x in 0..16 {
            let wx = c.x * 16 + x;
            let steps = (wx - 10).div_euclid(if steep { 2 } else { 4 }).clamp(0, 14);
            let y = 98 - steps;
            for gy in 0..=y { chunk.set(x, gy, z, STONE); }
            if z == 4 || z == 8 {
                for gy in y+1..=101 { chunk.set(x, gy, z, STONE); }
            }
        }
    }
    chunk
}

fn report(name: &str, mut xs: Vec<f64>) {
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    if n > 0 { println!("{name:18} n={n:5} p50={:.4} p95={:.4} worst={:.4} ms", xs[(n-1)/2], xs[(n*95).div_ceil(100)-1], xs[n-1]); }
}

fn main() {
    let compare = std::env::args().nth(2).is_some_and(|x| x == "verify");
    let repetitions = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(12);
    let center = ChunkPos::new(0,0);
    let coords: Vec<_> = (0..3).flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x,z))).collect();
    for steep in [false,true] {
      for missing in [false,true] {
        let coords: Vec<_> = coords.iter().copied().filter(|p| !missing || p.z == 0).collect();
        let mut ticks = vec![]; let mut units = vec![]; let mut snapshots = vec![]; let mut meshes = vec![]; let mut fast_snapshots = vec![];
        let mut expected = None;
        for rep in 0..=repetitions {
            let mut w = World::new(17);
            w.insert_chunks_batch(coords.iter().map(|&c| terrain(c,steep)).collect());
            let source = IVec3::new(11,99,6);
            let mut f = FluidSystem::new();
            let mut checksum = 0u64; let mut edits=0; let mut phases=0; let mut remesh=0;
            w.set_block(source, WATER);
            f.notify(source);
            for tick in 0..230 {
                if tick == 125 { w.set_block(source, jogo_voxel::block::AIR); f.notify(source); }
                let start = Instant::now();
                let changed = f.tick(&mut w, 0.05);
                if rep != 0 && !changed.is_empty() { ticks.push(start.elapsed().as_secs_f64()*1000.); }
                edits += changed.len();
                for _ in 0..4 {
                    if f.light_backlog() == 0 { break; }
                    let start = Instant::now();
                    let relit = f.process_light_units(&mut w, Some(center), 1);
                    if rep != 0 { units.push(start.elapsed().as_secs_f64()*1000.); }
                    phases += 1;
                    // Sonda headless de captura e meshing só no chunk central quando notificado.
                    if relit.contains(&center) {
                        let old = || {
                            let mask = jogo_voxel::meshing::resident_mask(center, |p| w.chunk(p).is_some());
                            ChunkSnapshot::capture_tinted_resident(w.chunk(center).unwrap(),
                                |p| w.get_block(p), |p| w.get_light(p), Some(17),
                                |p| jogo_voxel::meshing::mask_is_resident(mask,center,p))
                        };
                        let fast = || ChunkSnapshot::capture_world(w.chunk(center).unwrap(), &w, Some(17));
                        let mut measure = |is_fast: bool| {
                            let start=Instant::now();
                            let s = if is_fast { fast() } else { old() };
                            if rep != 0 {
                                let samples = if is_fast { &mut fast_snapshots } else { &mut snapshots };
                                samples.push(start.elapsed().as_secs_f64()*1000.);
                            }
                            s
                        };
                        let (a,b) = if (tick+rep)%2==0 { (measure(false),measure(true)) } else {
                            let b=measure(true); (measure(false),b)
                        };
                        assert!(a == b, "halo diferente no tick {tick}");
                        let start=Instant::now();
                        let m=mesh_snapshot_sections(&a,&w.registry);
                        if rep != 0 { meshes.push(start.elapsed().as_secs_f64()*1000.); }
                        if compare {
                            assert_eq!(m, mesh_snapshot_sections(&b,&w.registry));
                        }
                        checksum = checksum.wrapping_mul(1099511628211).wrapping_add(m.iter().map(|m| m.quad_count() as u64).sum());
                        remesh+=1;
                    }
                }
                // Captura etapa dinâmica (inclui visibilidade de luz intermediária),
                // coordenadas estáveis e mesmos caminhos para ambos builds.
                for p in changed {
                    let (s,b)=w.get_light(p);
                    checksum=checksum.wrapping_mul(1099511628211).wrapping_add(u64::from(s)*16+u64::from(b)+u64::from(w.get_block(p).0));
                }
                if tick == 120 || tick == 229 {
                    for c in &coords {
                        let chunk=w.chunk(*c).unwrap();
                        for y in 0..WORLD_HEIGHT { for z in 0..CHUNK_SIZE { for x in 0..CHUNK_SIZE {
                            let (s,b)=chunk.light(x,y,z);
                            checksum=checksum.wrapping_mul(1099511628211).wrapping_add(u64::from(s)*16+u64::from(b)+u64::from(chunk.get(x,y,z).0));
                        }}}
                    }
                }
            }
            assert!(edits>0 && phases>0 && remesh>0);
            let output=(checksum,edits,phases,remesh,f.pending(),f.light_backlog());
            assert_eq!(*expected.get_or_insert(output),output);
        }
        println!("steep={steep} missing={missing} fingerprint={expected:?}");
        report("fluid tick (edits)",ticks); report("relight 1 unit",units);
        report("snapshot A",snapshots); report("snapshot B",fast_snapshots); report("mesh center",meshes);
      }
    }
}
