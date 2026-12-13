//! Prévia headless da vila v13 (PPM, sem janela/GPU): vista de cima
//! do plano real da vila mais perto do spawn (seed fixa) sobre o
//! terreno, com casas, praça/poço, plantação e curral cercados,
//! mercado, caminhos e lanternas; e elevação lateral do corte pelo
//! centro. Cores do registro de blocos (procedural) — nenhum arquivo
//! do David entra aqui.
//!
//! Uso: `cargo run --release --bin preview_vila -- [arquivo.ppm]`

use std::collections::HashMap;

use jogo_voxel::block::{BlockId, BlockRegistry, AIR, GRASS, WATER};
use jogo_voxel::generation::terrain_height;
use jogo_voxel::math::IVec3;
use jogo_voxel::village::village_plan;

const SEED: u64 = 20261212;
const SCALE: usize = 10;
const RADIUS: i32 = 36;

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "previa-vila-v13.ppm".to_string());
    let plan = (|| {
        for rz in -3..=3 {
            for rx in -3..=3 {
                if let Some(plan) = village_plan(SEED, (rx, rz)) {
                    return plan;
                }
            }
        }
        panic!("nenhuma vila perto do spawn");
    })();
    println!(
        "vila centro {:?} estilo {} casas {} pois {} baus {}",
        plan.center,
        plan.style.name(),
        plan.houses.len(),
        plan.pois.len(),
        plan.chests().len()
    );
    let registry = BlockRegistry::new();
    let map: HashMap<IVec3, BlockId> = plan.placements.iter().copied().collect();
    let (cx, cz) = (plan.center.x, plan.center.z);
    let size = (RADIUS * 2 + 1) as usize;
    // Vista de cima (topo) + elevação (embaixo, corte z = centro).
    let w = size * SCALE;
    let top_h = size * SCALE;
    let elev_h = 18 * SCALE;
    let h = top_h + elev_h;
    let mut px = vec![[24u8, 28, 36]; w * h];
    let put = |px: &mut Vec<[u8; 3]>, x: usize, y: usize, c: [u8; 3]| {
        if x < w && y < h {
            px[y * w + x] = c;
        }
    };
    let color = |id: BlockId, shade: f32| -> [u8; 3] {
        let c = registry.get(id).colors[0];
        [
            (c[0] * 255.0 * shade).min(255.0) as u8,
            (c[1] * 255.0 * shade).min(255.0) as u8,
            (c[2] * 255.0 * shade).min(255.0) as u8,
        ]
    };
    for dz in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            let (x, z) = (cx + dx, cz + dz);
            // Bloco mais alto do plano nesta coluna, senão terreno.
            let mut top: Option<(i32, BlockId)> = None;
            for y in (plan.center.y - 6)..=(plan.center.y + 14) {
                if let Some(block) = map.get(&IVec3::new(x, y, z)) {
                    if *block != AIR {
                        top = Some((y, *block));
                    }
                }
            }
            let (y, block) = match top {
                Some(v) => v,
                None => {
                    let th = terrain_height(SEED, x, z);
                    (th, if th < plan.center.y - 4 { WATER } else { GRASS })
                }
            };
            let shade = (0.72 + (y - plan.center.y) as f32 * 0.045).clamp(0.45, 1.15);
            let c = color(block, shade);
            let (sx, sy) = ((dx + RADIUS) as usize * SCALE, (dz + RADIUS) as usize * SCALE);
            for yy in 0..SCALE {
                for xx in 0..SCALE {
                    let edge = xx == 0 || yy == 0;
                    put(&mut px, sx + xx, sy + yy, if edge { [18, 20, 24] } else { c });
                }
            }
        }
    }
    // Elevação: corte pelo centro, blocos do plano + terreno.
    for dx in -RADIUS..=RADIUS {
        let x = cx + dx;
        let th = terrain_height(SEED, x, cz);
        for y in (plan.center.y - 4)..=(plan.center.y + 13) {
            let block = map
                .get(&IVec3::new(x, y, cz))
                .copied()
                .filter(|b| *b != AIR)
                .or(if y <= th { Some(GRASS) } else { None });
            if let Some(block) = block {
                let c = color(block, 0.9);
                let sx = (dx + RADIUS) as usize * SCALE;
                let sy = top_h + (plan.center.y + 13 - y) as usize * SCALE;
                for yy in 0..SCALE {
                    for xx in 0..SCALE {
                        put(&mut px, sx + xx, sy + yy, c);
                    }
                }
            }
        }
    }
    let mut data = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in px {
        data.extend_from_slice(&p);
    }
    std::fs::write(&out, data).expect("escrever PPM");
    println!("{out} {w}x{h}");
}
