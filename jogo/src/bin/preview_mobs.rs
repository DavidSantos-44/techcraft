//! Folha de contato headless só dos tiles de mob (corpo/rosto/
//! membros), para conferir de olho se cada mob pegou a textura do
//! animal certo do pacote externo — aranha não pode sair com cara
//! de enderman. Sem pacote descoberto, mostra os procedurais.
//!
//! Uso: `TEXTURAS_MINECRAFT=textures.zip cargo run --release
//! --bin preview_mobs -- [saida.ppm]`
//! A legenda (linha = mob, colunas na ordem impressa) vai para o
//! stdout; a imagem é um PPM com grade escura e fundo xadrez.

use jogo_voxel::texture as tex;
use jogo_voxel::texture::{generate_atlas, TILE_SIZE};

const SCALE: usize = 3; // 64px -> 192px por tile
const GAP: usize = 6;

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "previa-mobs.ppm".to_string());
    let mut atlas = generate_atlas();
    let pack_tiles = jogo_voxel::texpack::apply_to_atlas(&mut atlas);
    println!("previa de mobs: {pack_tiles} tiles do pacote externo aplicados");

    // (mob, [(rótulo, tile)]) — corpo/rosto/membros na ordem em que
    // o modelo usa (ver mob_vertices em render/mod.rs).
    let rows: &[(&str, &[(&str, u16)])] = &[
        ("porco", &[("corpo", tex::TILE_PIG), ("rosto", tex::TILE_PIG_FACE)]),
        (
            "ovelha",
            &[
                ("corpo", tex::TILE_SHEEP_BODY),
                ("rosto", tex::TILE_SHEEP_FACE),
                ("perna", tex::TILE_SHEEP_LEG),
            ],
        ),
        (
            "zumbi",
            &[
                ("pele", tex::TILE_ZOMBIE_SKIN),
                ("rosto", tex::TILE_ZOMBIE_FACE),
                ("camisa", tex::TILE_ZOMBIE_SHIRT),
                ("calca", tex::TILE_ZOMBIE_PANTS),
            ],
        ),
        (
            "porco-zumbi",
            &[
                ("pele", tex::TILE_PIG_ZOMBIE),
                ("rosto", tex::TILE_PIG_ZOMBIE_FACE),
                ("torso", tex::TILE_PIG_ZOMBIE_TORSO),
                ("pernas", tex::TILE_PIG_ZOMBIE_LEGS),
            ],
        ),
        (
            "aldeao",
            &[
                ("pele", tex::TILE_VILLAGER_SKIN),
                ("rosto", tex::TILE_VILLAGER_FACE),
                ("tunica", tex::TILE_VILLAGER_ROBE),
                ("fazendeiro", tex::TILE_VILLAGER_FARMER),
                ("ferreiro", tex::TILE_VILLAGER_SMITH),
                ("bibliotecario", tex::TILE_VILLAGER_LIBRARIAN),
                ("clerigo", tex::TILE_VILLAGER_CLERIC),
                ("pernas", tex::TILE_VILLAGER_LEGS),
            ],
        ),
        ("golem", &[("corpo", tex::TILE_GOLEM), ("rosto", tex::TILE_GOLEM_FACE)]),
        (
            "enderman",
            &[("corpo", tex::TILE_ENDERMAN), ("rosto", tex::TILE_ENDERMAN_FACE)],
        ),
        ("blaze", &[("corpo", tex::TILE_BLAZE), ("rosto", tex::TILE_BLAZE_FACE)]),
        (
            "aranha",
            &[("corpo", tex::TILE_SPIDER), ("rosto", tex::TILE_SPIDER_FACE)],
        ),
        (
            "coelho",
            &[("corpo", tex::TILE_RABBIT), ("rosto", tex::TILE_RABBIT_FACE)],
        ),
        ("ghast", &[("corpo", tex::TILE_GHAST), ("rosto", tex::TILE_GHAST_FACE)]),
        (
            "wither-skeleton",
            &[
                ("corpo", tex::TILE_WITHER_SKELETON),
                ("rosto", tex::TILE_WITHER_SKELETON_FACE),
            ],
        ),
    ];
    for (mob, tiles) in rows {
        let labels: Vec<&str> = tiles.iter().map(|(label, _)| *label).collect();
        println!("{mob}: {}", labels.join(" | "));
    }

    let cols = rows.iter().map(|(_, tiles)| tiles.len()).max().unwrap_or(1);
    let tile = TILE_SIZE as usize;
    let cell = tile * SCALE + GAP;
    let (w, h) = (cols * cell + GAP, rows.len() * cell + GAP);
    let mut img = vec![[40u8, 40, 44]; w * h];
    for y in 0..h {
        for x in 0..w {
            if (x % cell) >= GAP && (y % cell) >= GAP {
                let checker = ((x / 16) + (y / 16)) % 2 == 0;
                img[y * w + x] = if checker { [200, 200, 200] } else { [150, 150, 150] };
            }
        }
    }
    let tile_bytes = tile * tile * 4;
    for (row, (_, tiles)) in rows.iter().enumerate() {
        for (col, (_, layer)) in tiles.iter().enumerate() {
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
                                img[py * w + px][c] = (bg[c] as f32 * (1.0 - alpha)
                                    + data[i + c] as f32 * alpha)
                                    as u8;
                            }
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
    std::fs::write(&out_path, out).expect("gravar previa de mobs");
    println!("previa: {out_path} ({w}x{h})");
}
