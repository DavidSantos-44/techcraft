use std::{hint::black_box,time::Instant};
use jogo_voxel::{biome::biome_at,perf::ViewBiomeCache};
fn main(){
    for moving in [false,true] {
        let mut cache=ViewBiomeCache::default();
        let seed=10972397103727567392;
        let mut separate=[Vec::new(),Vec::new()];
        for frame in 0..1224 {
            let x=if moving {316+(frame%90) as i32} else {316};
            let z=-246;
            let old=||for _ in 0..6 {black_box(biome_at(black_box(seed),black_box(x),black_box(z)));};
            let mut new=||for _ in 0..6 {black_box(cache.query(black_box(seed),black_box(x),black_box(z)));};
            let mut ns=[0;2];
            let mut run = |mode| {
                let t=Instant::now();
                if mode==0 {old()}else{new()}
                ns[mode]=t.elapsed().as_nanos();
            };
            if frame%2==0 {run(0);run(1);} else {run(1);run(0);}
            if frame>=24 {for mode in 0..2 {separate[mode].push(ns[mode]);}}
        }
        for (mode,samples) in separate.iter_mut().enumerate(){
            samples.sort_unstable();
            println!("moving={moving} candidato={} n={} p50_ms={:.7} p95_ms={:.7}",
                mode==1,samples.len(),samples[599] as f64/1e6,samples[1139] as f64/1e6);
        }
    }
}
