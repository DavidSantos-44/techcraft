use std::{hint::black_box,time::Instant};
use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk,meshing::{mesh_snapshot_sections,ChunkSnapshot},world::World};
fn main(){
    let seed=10972397103727567392;
    for (tag,x,z) in [("frio",-3592,-753),("oceano",-250,-380),("encosta",367,-225)] {
        let pos=ChunkPos::from_world(x,z);
        let mut w=World::new(seed);
        w.insert_chunks_batch((0..9).map(|i|generate_chunk(seed,pos.offset(i%3-1,i/3-1))).collect());
        let c=w.chunk(pos).unwrap();
        let capture=||ChunkSnapshot::capture_tinted(c,|p|w.get_block(p),|p|w.get_light(p),Some(seed));
        let s=capture();
        let mesh=||mesh_snapshot_sections(&s,&w.registry);
        let m=mesh();
        let q=m.iter().map(|v|v.quad_count()).sum::<usize>();
        let tq=m.iter().map(|v|v.transparent_indices.len()/6).sum::<usize>();
        let mut cap=Vec::new();
        let mut build=Vec::new();
        for i in 0..80 {
            let a=Instant::now(); let snap=black_box(capture()); let dt=a.elapsed().as_nanos(); drop(snap);
            let b=Instant::now(); let ms=black_box(mesh()); let mt=b.elapsed().as_nanos(); drop(ms);
            if i>=8 {cap.push(dt);build.push(mt);}
        }
        cap.sort_unstable();build.sort_unstable();
        println!("{tag} {x}/{z} q={q} transparentes={tq} n={} snapshot_ms p50={:.4} p95={:.4} mesh_ms p50={:.4} p95={:.4}",cap.len(),cap[36] as f64/1e6,cap[68] as f64/1e6,build[36] as f64/1e6,build[68] as f64/1e6);
    }
}
