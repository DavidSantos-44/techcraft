//! Medição CPU de geração em binário independente. Sem abrir jogo,
//! GPU, assets, save ou arquivos do jogador. O workflow executa uma
//! versão anterior e uma candidata na mesma máquina, alternadamente.
use jogo_voxel::{chunk::ChunkPos,generation::generate_chunk};
use std::{hint::black_box,time::Instant};

fn main(){
    let cases=[(61u64,0,0),(7,-1,-1),(10972397103727567392,21,-16)];
    for (seed,x,z) in cases {black_box(generate_chunk(seed,ChunkPos::new(x,z)));}
    let mut total_ns=0u128;let mut fingerprint=0xcbf29ce484222325u64;let mut count=0;
    for (seed,x,z) in cases {
        for dz in -1..=1 {for dx in -1..=1 {
            let start=Instant::now();
            let chunk=black_box(generate_chunk(seed,ChunkPos::new(x+dx,z+dz)));
            total_ns+=start.elapsed().as_nanos();
            count+=1;
            // Identidade exata das células fora do intervalo medido.
            for b in chunk.blocks() {fingerprint=(fingerprint^u64::from(b.0)).wrapping_mul(0x100000001b3);}
        }}
    }
    println!("SURFACE_GENERATION_OK chunks={count} ns={total_ns} digest={fingerprint:016x}");
}
