//! Folha de contato headless de todos os tiles do atlas (sem janela/GPU):
//! cada tile 64×64 ampliado com nearest sobre fundo xadrez (para o
//! alpha aparecer), com grade escura entre tiles, num PPM.
//!
//! Layout: primeiro os tiles-base (ordem dos índices TILE_*,
//! esquerda->direita, cima->baixo); depois a seção de variantes, onde
//! cada tile de `VARIANT_TILES` aparece com as 4 variantes lado a lado
//! (base, 1, 2, 3), 4 tiles por linha.
//!
//! Uso: `cargo run --release --bin preview_texturas -- [saida.ppm]`
//! Sem argumento, grava `previa-texturas.ppm` na pasta atual.
//! Se houver pacote externo descoberto (ou `TEXTURAS_MINECRAFT`
//! apontando para ele, ex. o `textures.zip` do David), a folha sai
//! com as texturas do pacote aplicadas sobre o atlas procedural.

use jogo_voxel::texture::{
    generate_atlas, variant_tile, TILE_BASE_COUNT, TILE_COUNT, TILE_LEAVES, TILE_SIZE,
    VARIANT_TILES,
};

const COLS: usize = 16;
const SCALE: usize = 2; // 64px -> 128px por tile
const GAP: usize = 4;

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "previa-texturas.ppm".to_string());
    let mut atlas = generate_atlas();
    let pack_tiles = jogo_voxel::texpack::apply_to_atlas(&mut atlas);
    if pack_tiles > 0 {
        println!("previa com pacote externo: {pack_tiles} tiles substituidos");
    }
    let tile = TILE_SIZE as usize;
    let cell = tile * SCALE + GAP;

    // Células na ordem de leitura: tiles-base, depois variantes 0..3
    // de cada tile repetido (lado a lado p/ comparar o desenho).
    let mut cells: Vec<u16> = (0..TILE_BASE_COUNT as u16).collect();
    for variant_tile_id in VARIANT_TILES {
        for hash in 0..4u32 {
            cells.push(variant_tile(*variant_tile_id, hash));
        }
    }
    let rows = cells.len().div_ceil(COLS);
    let (w, h) = (COLS * cell + GAP, rows * cell + GAP);

    // Fundo xadrez cinza (alpha visível) + grade escura nos vãos.
    let mut img = vec![[40u8, 40, 44]; w * h];
    for y in 0..h {
        for x in 0..w {
            let in_cell_x = (x % cell) >= GAP;
            let in_cell_y = (y % cell) >= GAP;
            if in_cell_x && in_cell_y {
                let checker = ((x / 16) + (y / 16)) % 2 == 0;
                img[y * w + x] = if checker { [200, 200, 200] } else { [150, 150, 150] };
            }
        }
    }

    let tile_bytes = tile * tile * 4;
    for (index, layer) in cells.iter().enumerate() {
        let (col, row) = (index % COLS, index / COLS);
        let (ox, oy) = (GAP + col * cell, GAP + row * cell);
        let data = &atlas[*layer as usize * tile_bytes..(*layer as usize + 1) * tile_bytes];
        for y in 0..tile {
            for x in 0..tile {
                let i = (y * tile + x) * 4;
                let alpha = data[i + 3] as f32 / 255.0;
                if alpha <= 0.0 {
                    continue;
                }
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let px = ox + x * SCALE + dx;
                        let py = oy + y * SCALE + dy;
                        let bg = img[py * w + px];
                        for c in 0..3 {
                            img[py * w + px][c] =
                                (bg[c] as f32 * (1.0 - alpha) + data[i + c] as f32 * alpha) as u8;
                        }
                    }
                }
            }
        }
    }

    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in &img {
        out.extend_from_slice(px);
    }
    std::fs::write(&out_path, out).expect("gravar folha de contato");

    // Estatística rápida para conferência no terminal.
    let leaves = &atlas[TILE_LEAVES as usize * tile_bytes..(TILE_LEAVES as usize + 1) * tile_bytes];
    let holes = leaves.chunks_exact(4).filter(|p| p[3] == 0).count();
    println!(
        "previa: {out_path} ({w}x{h}, {TILE_BASE_COUNT} tiles-base + {} variantes = {TILE_COUNT} camadas {TILE_SIZE}x{TILE_SIZE}, folhas com {:.1}% de furos)",
        VARIANT_TILES.len() * 3,
        holes as f32 / (tile * tile) as f32 * 100.0
    );
}
