#![cfg(feature="qa-worldgen-write-profile")]
use jogo_voxel::{chunk::{ChunkPos,Chunk,WORLD_HEIGHT},generation::{generate_chunk,generate_chunk_write_profile}};
use std::{hint::black_box,time::Instant};
fn same(a:&Chunk,b:&Chunk){
    assert_eq!(a.pos,b.pos);assert_eq!(a.section_summaries(),b.section_summaries());
    for y in 0..WORLD_HEIGHT{for z in 0..16{for x in 0..16{
        assert_eq!(a.get(x,y,z),b.get(x,y,z));assert_eq!(a.light(x,y,z),b.light(x,y,z));
        assert_eq!(a.river_surface_current(x,y,z),b.river_surface_current(x,y,z));
    }}}
}
#[test]
#[ignore="profile only, real terrain writes; no optimization"]
fn terrain_write_profile(){
    for (label,seed,points) in [
      ("forest",7,[(-20,-25),(-15,-25),(-10,-25),(-20,-30),(-20,-35),(-15,-35),(-10,-35),(-15,-40)]),
      ("other",7,[(-5,0),(-5,5),(-10,10),(-5,10),(0,10),(10,-15),(15,-15),(15,-10)]),
      ("wet-river",0,[(-28,-17),(-27,-17),(-28,-18),(-27,-18),(0,0),(1,0),(0,1),(1,1)]),
    ]{
        let(mut full,mut sets,mut changed,mut air,mut aquifer,mut river,mut replay)=(0u128,0u64,0u64,0u64,0u64,0u64,0u64);
        for (x,z) in points{black_box(generate_chunk(seed,ChunkPos::new(x,z)));}
        for _ in 0..8{for (x,z) in points{
            let p=ChunkPos::new(x,z);
            let t=Instant::now();let a=generate_chunk(black_box(seed),black_box(p));full+=t.elapsed().as_nanos();
            let (b,q)=generate_chunk_write_profile(seed,p);same(&a,&b);
            sets+=q.sets;changed+=q.changed;air+=q.old_air;replay+=q.replay_ns;aquifer+=q.aquifer;river+=q.river;
        }}
        assert!(sets>=changed && changed>=air && air>0 && aquifer>0);
        println!("WORLDGEN_WRITE_PROFILE scene={label} chunks=64 sets={sets} changed={changed} changed_air={air} aquifer={aquifer} river={river} full_ns={full} replay_ns={replay} share_pct={:.3} air_pct={:.3}",100.*replay as f64/full as f64,100.*air as f64/changed as f64);
    }
}
