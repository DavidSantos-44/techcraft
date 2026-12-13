//! Sonda offline de faces de minério expostas no subsolo da v12.
use jogo_voxel::{
    block::*,
    chunk::{Chunk, ChunkPos, CHUNK_SIZE},
    generation::{generate_chunk, terrain_height},
};
use std::collections::HashMap;

const N: usize = 8;
const DIR: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];
const MIN: [i32; 3] = [20, 48, 0];
const MAX: [i32; 3] = [228, 176, 128];

#[derive(Default)]
struct Faixa {
    host: u64,
    faces: u64,
    faces_agua: u64,
    bloco: [u64; 3],
    exposto: [u64; 3],
    faces_ore: [u64; 3],
}
fn ore(id: BlockId) -> Option<usize> {
    match id {
        COAL_ORE | DEEPSLATE_COAL_ORE => Some(0),
        COPPER_ORE | DEEPSLATE_COPPER_ORE => Some(1),
        LAPIS_ORE | DEEPSLATE_LAPIS_ORE => Some(2),
        _ => None,
    }
}
fn host(id: BlockId) -> bool {
    ore(id).is_some()
        || matches!(
            id,
            STONE
                | DEEPSLATE
                | MOSSY_COBBLESTONE
                | IRON_ORE
                | DEEPSLATE_IRON_ORE
                | GOLD_ORE
                | DEEPSLATE_GOLD_ORE
                | REDSTONE_ORE
                | DEEPSLATE_REDSTONE_ORE
                | DIAMOND_ORE
                | DEEPSLATE_DIAMOND_ORE
                | EMERALD_ORE
                | DEEPSLATE_EMERALD_ORE
        )
}
fn bloco(m: &HashMap<(i32, i32), Chunk>, x: i32, y: i32, z: i32) -> BlockId {
    let k = (x.div_euclid(CHUNK_SIZE), z.div_euclid(CHUNK_SIZE));
    m[&k].get(x.rem_euclid(CHUNK_SIZE), y, z.rem_euclid(CHUNK_SIZE))
}
fn main() {
    let mut faixa: [Faixa; N] = std::array::from_fn(|_| Faixa::default());
    let mut fora = [0u64; 3];
    let mut minas = [(0.0, 0, 0, 0, 0u64, 0u64); 3];
    let clock = std::time::Instant::now();
    for seed in 0..16u64 {
        // Amostra fixa em 16 mundos; bloco principal 4x4, halo real de 1 chunk.
        let mut m = HashMap::new();
        for z in -3..3 {
            for x in -3..3 {
                m.insert((x, z), generate_chunk(seed, ChunkPos::new(x, z)));
            }
        }
        for zc in -2..2 {
            for xc in -2..2 {
                let mut cf = 0u64;
                let mut of = [0u64; 3];
                for z in zc * 16..(zc + 1) * 16 {
                    for x in xc * 16..(xc + 1) * 16 {
                        let h = terrain_height(seed, x, z);
                        for y in 5..=(h - 8).min(255) {
                            let id = bloco(&m, x, y, z);
                            if !host(id) {
                                continue;
                            }
                            let b = &mut faixa[(y / 32) as usize];
                            b.host += 1;
                            let mut f = 0;
                            for (dx, dy, dz) in DIR {
                                let vizinho = bloco(&m, x + dx, y + dy, z + dz);
                                f += u64::from(vizinho.is_air());
                                b.faces_agua += u64::from(matches!(
                                    fluid_info(vizinho),
                                    Some((FluidKind::Water, _, _))
                                ));
                            }
                            b.faces += f;
                            cf += f;
                            if let Some(k) = ore(id) {
                                b.bloco[k] += 1;
                                b.exposto[k] += u64::from(f > 0);
                                b.faces_ore[k] += f;
                                of[k] += f;
                                if !(MIN[k]..=MAX[k]).contains(&y) {
                                    fora[k] += 1;
                                }
                            }
                        }
                    }
                }
                if cf >= 500 {
                    for k in 0..3 {
                        let p = of[k] as f64 / cf as f64;
                        if p > minas[k].0 {
                            minas[k] = (p, seed, xc, zc, of[k], cf);
                        }
                    }
                }
            }
        }
    }
    println!("y_min,y_max,host,faces_rocha,carvao_blocos,cobre_blocos,lapis_blocos,carvao_blocos_expostos,cobre_blocos_expostos,lapis_blocos_expostos,carvao_faces,cobre_faces,lapis_faces,faces_rocha_agua");
    for (i, b) in faixa.iter().enumerate() {
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            i as i32 * 32 - 64,
            i as i32 * 32 - 33,
            b.host,
            b.faces,
            b.bloco[0],
            b.bloco[1],
            b.bloco[2],
            b.exposto[0],
            b.exposto[1],
            b.exposto[2],
            b.faces_ore[0],
            b.faces_ore[1],
            b.faces_ore[2],
            b.faces_agua
        );
    }
    eprintln!(
        "fora={fora:?} picos_por_chunk={minas:?} tempo={:.3}s",
        clock.elapsed().as_secs_f64()
    );
}
