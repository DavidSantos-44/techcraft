use jogo_voxel::{block::is_water,chunk::ChunkPos,fluid::FluidSystem,generation::generate_chunk,math::IVec3,world::World};
use std::collections::{HashSet,VecDeque};
fn snapshot(w:&World,stage:&str, seed:u64) {
    let mut water=HashSet::new();
    for z in -243..=-219 {for x in 367..=391 {for y in 146..=220 {
        let p=IVec3::new(x,y,z);
        if is_water(w.get_block(p)) {water.insert((x,y,z));}
    }}}
    let blocks=water.len();
    let columns=water.iter().map(|&(x,_,z)|(x,z)).collect::<HashSet<_>>().len();
    let mut components=Vec::new();
    while let Some(&(x,y,z))=water.iter().next() {
        water.remove(&(x,y,z));
        let mut q=VecDeque::from([(x,y,z)]);
        let mut count=0; let mut footprint=HashSet::new(); let (mut min,mut max)=(y,y);
        while let Some((x,y,z))=q.pop_front() {
            count+=1; min=min.min(y); max=max.max(y); footprint.insert((x,z));
            for (dx,dy,dz) in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)] {
                let next=(x+dx,y+dy,z+dz);
                if water.remove(&next) {q.push_back(next);}
            }
        }
        if count <= 2 { println!("rio {:?}", jogo_voxel::geography::river_at(seed,x,z)); println!("componente curta {x} {y} {z} vizinhos {:?}",[(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)].map(|(a,b,c)|w.get_block(IVec3::new(x+a,y+b,z+c)))); }
        components.push((count,footprint.len(),min,max));
    }
    components.sort_unstable_by(|a,b|b.cmp(a));
    if std::env::var_os("JAVA_WATER_VERIFY").is_some() {
        assert_eq!(components, vec![(167, 59, 146, 180)], "{stage}: mudou a conexão da cascata");
    }
    println!("{stage}: {blocks} blocos, {columns} colunas, maiores componentes {:?}, ponto={:?}",&components[..components.len().min(6)],w.get_block(IVec3::new(381,176,-239)));
}
fn main() {
    let seed=10972397103727567392; let center=ChunkPos::from_world(379,-231);
    let mut coords:Vec<_>=(-2..=2).flat_map(|z|(-2..=2).map(move|x|center.offset(x,z))).collect();
    coords.sort_by_key(|&p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut w=World::new(seed);
    w.insert_chunks_batch(coords[..9].iter().map(|&p|generate_chunk(seed,p)).collect());
    let mut f=FluidSystem::new();
    for p in coords[9..].iter().copied() { w.insert_chunk(generate_chunk(seed,p)); f.notify_chunk_border(&w,p); }
    snapshot(&w,"inicial",seed);
    for _ in 0..1400 { if f.pending()==0 {break;} f.tick(&mut w,0.05); }
    snapshot(&w,"estável",seed);
}
