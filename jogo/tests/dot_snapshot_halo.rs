#![cfg(feature="qa-snapshot-halo")]
use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk,meshing::ChunkSnapshot,world::World};
use std::{hint::black_box,time::Instant};
fn scene()->World {
    let seed=7;let mut w=World::new(seed);
    let center=ChunkPos::new(-15,-35);
    let chunks=(-2..=2).flat_map(|z|(-2..=2).map(move|x|generate_chunk(seed,center.offset(x,z)))).collect();
    w.insert_chunks_batch(chunks);w
}
fn positions(resident:bool)->Vec<ChunkPos>{
    let center=ChunkPos::new(-15,-35);
    if resident {(-1..=1).flat_map(|z|(-1..=1).map(move|x|center.offset(x,z))).collect()}
    else {(-2..=2).map(|x|center.offset(x,-2)).chain([-2,2].into_iter().map(|x|center.offset(x,0))).collect()}
}
#[test]
#[ignore="profile baseline snapshot full worker, release"]
fn snapshot_profile_before(){
    let world=scene();
    for resident in [true,false]{
        let cp=positions(resident);
        let mut totals=[0u128;6];
        let mut count=0;
        for _ in 0..40 {for &p in &cp{
            let chunk=world.chunk(p).unwrap();
            let t=Instant::now();
            let (snap,profile)=ChunkSnapshot::capture_world_profile_qa(black_box(chunk),&world,Some(7));
            totals[0]+=t.elapsed().as_nanos();
            totals[1]+=profile.resolve_ns as u128;totals[2]+=profile.allocate_ns as u128;
            totals[3]+=profile.interior_ns as u128;totals[4]+=profile.halo_ns as u128;totals[5]+=profile.metadata_ns as u128;
            assert!(snap==ChunkSnapshot::capture_world(chunk,&world,Some(7)));
            assert_eq!(profile.resident_neighbors==8,resident);
            black_box(snap);count+=1;
        }}
        let pct=100.*totals[4] as f64/totals[0] as f64;
        println!("SNAPSHOT_PROFILE resident={resident} n={count} total_ns={} resolve_ns={} allocate_ns={} interior_ns={} halo_ns={} metadata_ns={} halo_pct={pct:.3} halo_cells_per_capture=17408",
            totals[0],totals[1],totals[2],totals[3],totals[4],totals[5]);
    }
}

fn vertices_equal(a:&jogo_voxel::meshing::Vertex,b:&jogo_voxel::meshing::Vertex)->bool{
    a.position.map(f32::to_bits)==b.position.map(f32::to_bits)&&
    a.normal.map(f32::to_bits)==b.normal.map(f32::to_bits)&&
    a.color.map(f32::to_bits)==b.color.map(f32::to_bits)&&
    a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&
    a.tile==b.tile&&a.light.map(f32::to_bits)==b.light.map(f32::to_bits)
}
fn exact_mesh(a:&ChunkSnapshot,b:&ChunkSnapshot,w:&World)->usize{
    use jogo_voxel::meshing::mesh_snapshot_sections;
    let a=mesh_snapshot_sections(a,&w.registry);let b=mesh_snapshot_sections(b,&w.registry);
    assert_eq!(a.len(),b.len());
    let mut count=0;
    for (x,y) in a.iter().zip(&b){
        assert_eq!(x.indices,y.indices);assert_eq!(x.transparent_indices,y.transparent_indices);
        assert_eq!(x.vertices.len(),y.vertices.len());assert_eq!(x.transparent_vertices.len(),y.transparent_vertices.len());
        assert!(x.vertices.iter().zip(&y.vertices).all(|(v,w)|vertices_equal(v,w)));
        assert!(x.transparent_vertices.iter().zip(&y.transparent_vertices).all(|(v,w)|vertices_equal(v,w)));
        count+=x.vertices.len()+x.transparent_vertices.len();
    }
    count
}
fn check(world:&World,p:ChunkPos,tint:Option<u64>)->(ChunkSnapshot,ChunkSnapshot){
    let c=world.chunk(p).unwrap();
    let a=ChunkSnapshot::capture_world_halo_qa(c,world,tint,false);
    let b=ChunkSnapshot::capture_world_halo_qa(c,world,tint,true);
    assert!(a==b,"snapshot changed {p:?}");
    let env=std::env::var("TECHCRAFT_PERF_SNAPSHOT_HALO").as_deref()==Ok("1");
    assert!(&ChunkSnapshot::capture_world(c,world,tint)==if env{&b}else{&a});
    (a,b)
}

#[test]
fn snapshot_halo_exact_real_and_missing(){
    let w=scene();let mut vertices=0;let mut snapshots=0;
    for resident in [true,false]{
        for p in positions(resident) {
            let (a,b)=check(&w,p,Some(7));
            vertices+=exact_mesh(&a,&b,&w);snapshots+=1;
        }
    }
    println!("SNAPSHOT_HALO_EXACT snapshots={snapshots} vertices={vertices} cells_per_snapshot={} ordered_mesh=1",18*18*256);
}

#[test]
fn snapshot_halo_all_channels_and_missing_orientations(){
    use jogo_voxel::{block::{BlockId,AIR,STONE,WATER,LAVA,LEAVES},chunk::{Chunk,CHUNK_SIZE,WORLD_HEIGHT},dimension::Dimension};
    let center=ChunkPos::new(-7,11);let mut captures=0;
    let ids=[AIR,STONE,WATER,LAVA,LEAVES,BlockId(900),BlockId(65000)];
    for dim in [Dimension::Overworld,Dimension::Infernal,Dimension::Final]{
        let mut w=World::new_dimension(7,dim);
        let all:Vec<_>=(-1..=1).flat_map(|z|(-1..=1).map(move|x|center.offset(x,z))).collect();
        w.insert_chunks_batch(all.iter().copied().map(Chunk::new).collect());
        for (index,&p) in all.iter().enumerate(){
            let c=w.ensure_chunk(p);
            for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
                if x==0||x==15||z==0||z==15 {c.set(x,y,z,ids[(index*3+x as usize+z as usize*5+y as usize*3)%ids.len()]);}
            }}}
            for (i,v) in c.sky_light_mut().iter_mut().enumerate(){*v=((i+index*7)%16) as u8;}
            for (i,v) in c.block_light_mut().iter_mut().enumerate(){*v=((i*3+index*11)%16) as u8;}
        }
        let (a,_)=check(&w,center,None);
        let (ox,oz)=center.origin();
        for y in 0..WORLD_HEIGHT{for z in -1..=16{for x in -1..=16{
            if x>=0&&x<16&&z>=0&&z<16{continue;}
            assert_eq!(a.block_local(x,y,z),w.get_block(jogo_voxel::math::IVec3::new(ox+x,y,oz+z)));
        }}}
        captures+=1;
        for &p in all.iter().filter(|&&p|p!=center){
            let old=w.remove_chunk(p).unwrap();
            check(&w,center,None);captures+=1;
            w.insert_chunk(old);
        }
        for &p in all.iter().filter(|&&p|p!=center){w.remove_chunk(p);}
        check(&w,center,None);captures+=1;
    }
    println!("SNAPSHOT_HALO_ORIENTATIONS captures={captures} dimensions=3 full=3 missing=27 high_ids=1 all_y=256");
}

fn time_capture(world:&World,pos:&[ChunkPos],direct:bool)->f64{
    let start=Instant::now();
    for _ in 0..12{for &p in pos{
        let chunk=world.chunk(p).unwrap();
        black_box(ChunkSnapshot::capture_world_halo_qa(black_box(chunk),world,Some(7),direct));
    }}
    start.elapsed().as_secs_f64()*1000.
}
fn percentiles(mut v:Vec<f64>)->(f64,f64){
    v.sort_by(|a,b|a.partial_cmp(b).unwrap());(v[v.len()/2],v[(v.len()*95/100).min(v.len()-1)])
}
#[test]
#[ignore="paired release snapshot full capture, 24 AB"]
fn snapshot_worker_ab(){
    let w=scene();
    for resident in [true,false]{
        let pos=positions(resident);
        for &p in &pos{check(&w,p,Some(7));}
        for _ in 0..4{time_capture(&w,&pos,false);time_capture(&w,&pos,true);}
        let mut a=Vec::new();let mut b=Vec::new();
        for i in 0..24{
            if i%2==0 {a.push(time_capture(&w,&pos,false));b.push(time_capture(&w,&pos,true));}
            else {b.push(time_capture(&w,&pos,true));a.push(time_capture(&w,&pos,false));}
        }
        let (p50a,p95a)=percentiles(a);let (p50b,p95b)=percentiles(b);
        println!("SNAPSHOT_HALO_AB resident={resident} chunks={} captures_per_sample={} samples=24 p50_ms={p50a:.6}/{p50b:.6} p95_ms={p95a:.6}/{p95b:.6} gain_pct={:.3}",pos.len(),pos.len()*12,100.*(1.-p50b/p50a));
    }
}
