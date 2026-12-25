#![cfg(feature="qa-cave-column-cache")]
use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk_cave_cache};
use std::{hint::black_box,time::Instant};
fn quantile(v:&mut[f64],p:f64)->f64{v.sort_by(f64::total_cmp);v[((v.len()-1) as f64*p).ceil() as usize]}
#[test]
#[ignore="single release A/B actual generate_chunk; no GPU"]
fn cave_cache_ab(){
    for (label,seed,points) in [
      ("forest",7,[(-20,-25),(-15,-25),(-10,-25),(-20,-30),(-20,-35),(-15,-35),(-10,-35),(-15,-40)]),
      ("other",7,[(-5,0),(-5,5),(-10,10),(-5,10),(0,10),(10,-15),(15,-15),(15,-10)]),
      ("wet-river",0,[(-28,-17),(-27,-17),(-28,-18),(-27,-18),(0,0),(1,0),(0,1),(1,1)]),
    ]{
        let time=|cached:bool|{
            let t=Instant::now();
            for (x,z) in points{black_box(generate_chunk_cave_cache(black_box(seed),black_box(ChunkPos::new(x,z)),cached));}
            t.elapsed().as_secs_f64()*1000.
        };
        for _ in 0..4{time(false);time(true);}
        let mut a=Vec::new();let mut b=Vec::new();
        for i in 0..24{
            if i%2==0{a.push(time(false));b.push(time(true));}else{b.push(time(true));a.push(time(false));}
        }
        let (a50,b50,a95,b95)=(quantile(&mut a,0.5),quantile(&mut b,0.5),quantile(&mut a,0.95),quantile(&mut b,0.95));
        println!("CAVE_CACHE_AB scene={label} pairs=24 chunks=8 p50_a={a50:.6} p50_b={b50:.6} p95_a={a95:.6} p95_b={b95:.6} gain50={:.3} gain95={:.3}",100.*(1.-b50/a50),100.*(1.-b95/a95));
    }
}

