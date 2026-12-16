use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk,meshing::{mesh_snapshot_sections,ChunkSnapshot},world::World};
fn main() {
  for (label, seed, center) in [
    ("mar",0,ChunkPos::new(-64,-64)),
    ("gelo",10972397103727567392,ChunkPos::new(-16,-24)),
    ("cascata",10972397103727567392,ChunkPos::new(23,-15)),
    ("aquifero",0,ChunkPos::new(10,3)),
  ]{
    let mut w=World::new(seed);
    let coords:Vec<_>=(-2..=2).flat_map(|z|(-2..=2).map(move |x|center.offset(x,z))).collect();
    w.insert_chunks_batch(coords.iter().map(|&p|generate_chunk(seed,p)).collect());
    let mut hash=0xcbf29ce484222325u64;
    let mut add=|v:u32|hash=(hash^u64::from(v)).wrapping_mul(0x100000001b3);
    for p in coords.into_iter().filter(|p|p.chebyshev(center)<=1) {
      let s=ChunkSnapshot::capture_world(w.chunk(p).unwrap(),&w,Some(seed));
      for m in mesh_snapshot_sections(&s,&w.registry) {
        for (vs,is) in [(m.vertices,m.indices),(m.transparent_vertices,m.transparent_indices)] {
          add(vs.len() as u32);add(is.len() as u32);
          for v in vs {
            for f in v.position.into_iter().chain(v.normal).chain(v.uv).chain(v.color).chain(v.light) {add(f.to_bits());}
            add(v.tile);
          }
          for i in is {add(i);}
        }
      }
    }
    println!("{label} {hash:016x}");
  }
}
