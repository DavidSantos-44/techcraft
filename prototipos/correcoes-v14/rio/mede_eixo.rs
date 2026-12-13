#![allow(dead_code)]
mod biome;
mod eixo;
mod generation {
    pub use crate::geography::{terrain_height, water_body_at, SEA_LEVEL};
}
mod geography;

use geography::*;
use std::{collections::HashMap, time::Instant};
// Fingerprint FNV-1a dos bits de cada ponto, sem depender de formatação float.
fn assinatura(pontos: &[[f32; 3]]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for p in pontos {
        for x in p {
            for byte in x.to_bits().to_le_bytes() {
                h = (h ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}
fn main() {
    let por_curso = std::env::args().any(|x| x == "--cursos");
    if por_curso {
        println!("seed,basin_x,basin_z,id,pontos,assinatura,colunas");
    }
    let mut lotes = Vec::new();
    let (mut elos, mut subidas, mut lacunas, mut quedas, mut conflitos, mut cursos) =
        (0, 0, 0, 0, 0, 0);
    let mut max_colunas = 0;
    for seed in 0..16 {
        let mut ocupacao = HashMap::new();
        for rio in rivers_near(seed, 0, 0)
            .into_iter()
            .filter(|p| p.mouth == RiverMouth::Sea)
        {
            let pontos: Vec<_> = rio.points.iter().map(|p| [p.x, p.z, p.level]).collect();
            let inicio = Instant::now();
            let colunas = eixo::rasterizar(&pontos).unwrap();
            lotes.push(inicio.elapsed().as_nanos());
            if por_curso {
                let (bx, bz, id) = rio.id;
                println!(
                    "{seed},{bx},{bz},{id},{},{:016x},{}",
                    pontos.len(),
                    assinatura(&pontos),
                    colunas.len()
                );
            }
            cursos += 1;
            max_colunas = max_colunas.max(colunas.len());
            for &c in &colunas {
                if let Some(&(id, y)) = ocupacao.get(&(c.x, c.z)) {
                    if id != rio.id && c.y != y {
                        conflitos += 1;
                    }
                } else {
                    ocupacao.insert((c.x, c.z), (rio.id, c.y));
                }
            }
            for e in colunas.windows(2) {
                let (a, b) = (e[0], e[1]);
                elos += 1;
                if a.y < b.y {
                    subidas += 1;
                }
                if (a.x - b.x).abs() + (a.z - b.z).abs() != 1 {
                    lacunas += 1;
                }
                if let Some((base, topo)) = eixo::queda(a, b) {
                    assert_eq!((base, topo), (b.y + 1, a.y));
                    quedas += 1;
                }
            }
        }
    }
    lotes.sort_unstable();
    if !por_curso {
        println!("cursos={cursos} elos={elos} subidas={subidas} lacunas={lacunas} elos_com_queda={quedas} sobreposicoes_com_y_distinto={conflitos}");
        println!(
            "P50={:.4}ms P99={:.4}ms max_colunas={max_colunas} bytes_coluna={}",
            lotes[lotes.len() / 2] as f64 / 1e6,
            lotes[(lotes.len() * 99).div_ceil(100) - 1] as f64 / 1e6,
            std::mem::size_of::<eixo::Coluna>()
        );
    }
    assert_eq!((subidas, lacunas), (0, 0));
}
