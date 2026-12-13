//! Prévia headless das correções de worldgen (2026-12-13): mapa de
//! relevo+água ao redor de rio/lago/vila e perfil de corte do vale,
//! para conferir visualmente que não há parede vertical na borda da
//! várzea nem vila em fenda. Saída PPM em stdout (redirecionar).

use jogo_voxel::generation::{terrain_height, SEA_LEVEL};
use jogo_voxel::geography::river_at;
use jogo_voxel::village::village_center;

fn main() {
    let seed = 20261212u64;
    // Centro: a vila perto do spawn conhecida do diagnóstico.
    let center = village_center(seed, (0, 0))
        .or_else(|| village_center(seed, (1, 0)))
        .map(|c| (c.x, c.z))
        .unwrap_or((53, 75));
    let (cx, cz) = center;
    let size = 384i32;
    let (mut img, w, h) = (Vec::new(), size as usize, size as usize);
    for dz in -size / 2..size / 2 {
        for dx in -size / 2..size / 2 {
            let (x, z) = (cx + dx, cz + dz);
            let height = terrain_height(seed, x, z);
            let river = river_at(seed, x, z);
            let in_water = river.map(|r| r.in_channel()).unwrap_or(false)
                || height < SEA_LEVEL;
            // Sombreamento por inclinação (relevo legível sem textura).
            let slope = (terrain_height(seed, x + 1, z) - height)
                + (terrain_height(seed, x, z + 1) - height);
            let shade = (1.0 + slope as f32 * 0.18).clamp(0.45, 1.35);
            let base = if in_water {
                [46.0, 92.0, 190.0]
            } else if height > SEA_LEVEL + 34 {
                [205.0, 205.0, 210.0]
            } else if height > SEA_LEVEL + 16 {
                [128.0, 116.0, 96.0]
            } else {
                [86.0, 152.0, 70.0]
            };
            // Marcador da vila: anel vermelho no raio dela.
            let d2 = dx * dx + dz * dz;
            let px = if (33 * 33..=35 * 35).contains(&d2) {
                [230, 40, 40]
            } else {
                [
                    (base[0] * shade).min(255.0) as u8,
                    (base[1] * shade).min(255.0) as u8,
                    (base[2] * shade).min(255.0) as u8,
                ]
            };
            img.extend_from_slice(&px);
        }
    }
    eprintln!("vila em ({cx},{cz}), mapa {size}x{size}");
    print!("P6\n{w} {h}\n255\n");
    use std::io::Write;
    std::io::stdout().write_all(&img).unwrap();
}
