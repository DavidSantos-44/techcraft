use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk,meshing::{mesh_snapshot_sections,ChunkSnapshot},world::World};
use std::{hint::black_box,time::Instant};
fn main() {
  for (label, seed, center) in [
    ("mar",0,ChunkPos::new(-64,-64)),
    ("gelo",10972397103727567392,ChunkPos::new(-16,-24)),
    ("cascata",10972397103727567392,ChunkPos::new(23,-15)),
    ("aquifero",0,ChunkPos::new(10,3)),
  ]{
    let mut world=World::new(seed);
    let coords:Vec<_>=(-2..=2).flat_map(|z|(-2..=2).map(move |x|center.offset(x,z))).collect();
    world.insert_chunks_batch(coords.iter().map(|&p|generate_chunk(seed,p)).collect());
    let inner:Vec<_>=coords.into_iter().filter(|p|p.chebyshev(center)<=1).collect();
    let snaps:Vec<_>=inner.iter().map(|p|ChunkSnapshot::capture_world(world.chunk(*p).unwrap(),&world,Some(seed))).collect();
    let (mut times,mut tris,mut liquid_vertices)=(Vec::new(),0,0);
    for rep in 0..30 {
      for snap in &snaps {
        let t=Instant::now();
        let m=mesh_snapshot_sections(black_box(snap),&world.registry);
        let us=t.elapsed().as_nanos() as f64/1000.;
        if rep>=5 {times.push(us);}
        if rep==0 {
          for mesh in &m {tris+=(mesh.indices.len()+mesh.transparent_indices.len())/3; liquid_vertices+=mesh.transparent_vertices.len();}
        }
        black_box(&m);
      }
    }
    times.sort_unstable_by(f64::total_cmp);
    let p=|v:usize|times[(times.len()*v).div_ceil(100)-1];
    println!("{label} n={} p50_us={:.1} p95_us={:.1} p99_us={:.1} tris={tris} transparent_vertices={liquid_vertices}",times.len(),p(50),p(95),p(99));
  }
}
