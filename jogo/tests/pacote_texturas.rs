//! Pacote de texturas externo local (`texpack`): decodificadores
//! próprios (inflate/PNG/ZIP), mapeamento, tingimento, fallback
//! procedural e aplicação no atlas.
//!
//! Todas as imagens daqui são geradas pelo próprio teste (ou
//! fixtures minúsculas geradas com PIL a partir de padrões nossos):
//! nenhum asset de terceiros entra no repositório.

use std::collections::HashSet;
use std::path::PathBuf;

use jogo_voxel::item::ItemRegistry;
use jogo_voxel::texture::{generate_atlas, variant_tile, TILE_BASE_COUNT, TILE_SIZE};
use jogo_voxel::texpack::{
    apply_pack_to_atlas, crc32, decode_png, discover_in, inflate, load_from_path, Image,
    ITEM_ICON_SPECS, TILE_SPECS,
};
use jogo_voxel::texture as tex;

// ---- fixtures geradas com PIL (padrões nossos, deflate de verdade) ----

/// RGBA 16×16: r=x*16, g=y*16, b=128, diagonal transparente.
const PNG_RGBA: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 16, 0, 0, 0, 16, 8, 6,
    0, 0, 0, 31, 243, 255, 97, 0, 0, 0, 91, 73, 68, 65, 84, 120, 218, 157, 204, 75, 14, 128, 48,
    12, 3, 209, 169, 212, 3, 228, 200, 220, 60, 108, 10, 162, 165, 159, 196, 150, 102, 233, 87,
    224, 194, 192, 13, 80, 170, 24, 14, 20, 192, 17, 86, 49, 104, 103, 9, 121, 0, 25, 249, 2, 18,
    50, 2, 105, 100, 6, 164, 144, 21, 16, 70, 118, 64, 8, 57, 1, 71, 36, 2, 108, 145, 40, 176,
    68, 50, 192, 20, 201, 2, 63, 68, 1, 58, 68, 5, 94, 228, 6, 196, 197, 32, 143, 160, 36, 239,
    25, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
/// Paleta 8×8: índice (x+y)%3, cores vermelho/verde/azul, alpha 255/128/0.
const PNG_PALETTE: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 8, 0, 0, 0, 8, 8, 3, 0,
    0, 0, 243, 209, 78, 185, 0, 0, 0, 9, 80, 76, 84, 69, 255, 0, 0, 0, 255, 0, 0, 0, 255, 45,
    74, 205, 138, 0, 0, 0, 3, 116, 82, 78, 83, 255, 128, 0, 127, 109, 104, 120, 0, 0, 0, 22, 73,
    68, 65, 84, 120, 218, 99, 96, 96, 100, 2, 35, 24, 205, 196, 0, 163, 25, 72, 145, 2, 0, 9, 42,
    0, 65, 159, 253, 115, 37, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
/// RGB 13×11 entrelaçado (Adam7): r=x*19, g=y*23, b=(x+y)*7 (mod 256).
const PNG_INTERLACED: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 13, 0, 0, 0, 11,
    8, 2, 0, 0, 1, 92, 215, 160, 160, 0, 0, 1, 103, 73, 68, 65, 84, 120, 218, 13, 202, 161, 206, 181,
    32, 0, 6, 224, 183, 125, 237, 20, 118, 70, 177, 185, 17, 12, 108, 54, 73, 38, 76, 210, 108, 178, 185, 217,
    108, 78, 130, 237, 52, 10, 59, 237, 43, 238, 107, 100, 110, 128, 228, 45, 48, 238, 193, 113, 29, 255, 255, 228,
    7, 0, 46, 116, 64, 236, 174, 184, 99, 68, 245, 96, 194, 24, 167, 39, 126, 1, 93, 141, 186, 187, 244, 244,
    232, 29, 12, 175, 3, 205, 141, 1, 76, 55, 135, 30, 110, 189, 130, 197, 225, 136, 235, 29, 63, 0, 127, 49,
    94, 141, 188, 57, 120, 119, 241, 225, 230, 211, 195, 87, 192, 53, 204, 117, 163, 27, 14, 55, 93, 110, 189, 221,
    254, 184, 255, 183, 12, 172, 76, 99, 89, 143, 178, 95, 229, 115, 151, 239, 83, 254, 64, 240, 35, 240, 94, 80,
    91, 180, 1, 125, 134, 2, 225, 111, 193, 235, 133, 183, 150, 247, 129, 171, 204, 103, 16, 93, 11, 221, 46, 186,
    183, 90, 5, 61, 103, 189, 129, 184, 86, 184, 126, 113, 202, 186, 57, 184, 45, 187, 19, 36, 246, 34, 170, 37,
    206, 54, 110, 33, 158, 57, 90, 144, 162, 68, 153, 151, 178, 217, 114, 134, 98, 115, 249, 5, 232, 15, 161, 47,
    70, 223, 130, 86, 35, 173, 23, 218, 28, 180, 181, 180, 187, 104, 31, 232, 112, 83, 149, 233, 244, 208, 25, 144,
    111, 34, 43, 38, 107, 33, 155, 81, 182, 139, 236, 14, 217, 91, 57, 92, 82, 5, 57, 221, 114, 206, 114, 125,
    228, 6, 152, 154, 152, 134, 153, 86, 152, 110, 52, 253, 98, 134, 195, 40, 107, 166, 203, 204, 193, 172, 183, 217,
    178, 217, 31, 115, 2, 190, 37, 190, 99, 190, 23, 126, 24, 189, 90, 252, 116, 248, 217, 250, 245, 242, 91, 240,
    251, 237, 207, 236, 63, 143, 183, 64, 234, 73, 26, 88, 82, 34, 77, 99, 154, 151, 180, 30, 105, 179, 105, 191,
    210, 25, 210, 231, 78, 54, 167, 239, 147, 126, 255, 1, 199, 60, 170, 239, 151, 161, 40, 165, 0, 0, 0, 0,
    73, 69, 78, 68, 174, 66, 96, 130,
];
/// Cinza 4×4: valor x*40+y*10.
const PNG_GRAY: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 4, 0, 0, 0, 4, 8, 0, 0,
    0, 0, 140, 154, 193, 162, 0, 0, 0, 19, 73, 68, 65, 84, 120, 218, 99, 100, 208, 208, 208, 96,
    226, 226, 226, 226, 66, 16, 0, 11, 224, 0, 248, 127, 111, 61, 140, 0, 0, 0, 0, 73, 69, 78, 68,
    174, 66, 96, 130,
];
/// Deflate cru (Huffman dinâmico) de "voxel-texturas-" × 200.
const RAW_DEFLATE: &[u8] = &[
    237, 199, 177, 9, 0, 32, 12, 0, 176, 139, 60, 202, 193, 77, 16, 180, 150, 158, 239, 27, 14,
    201, 150, 92, 53, 102, 139, 81, 113, 119, 63, 45, 85, 85, 85, 85, 85, 245, 191, 62,
];

#[test]
fn inflate_huffman_dinamico() {
    let out = inflate(RAW_DEFLATE).expect("inflate");
    assert_eq!(out, b"voxel-texturas-".repeat(200));
}

#[test]
fn png_rgba_paleta_cinza_e_entrelacado() {
    let rgba = decode_png(PNG_RGBA).expect("rgba");
    assert_eq!((rgba.width, rgba.height), (16, 16));
    assert_eq!(rgba.pixel(3, 5), [48, 80, 128, 255]);
    assert_eq!(rgba.pixel(7, 7)[3], 0, "diagonal transparente");

    let palette = decode_png(PNG_PALETTE).expect("paleta");
    assert_eq!(palette.pixel(0, 0), [255, 0, 0, 255]);
    assert_eq!(palette.pixel(1, 0), [0, 255, 0, 128]);
    assert_eq!(palette.pixel(2, 0), [0, 0, 255, 0]);

    let gray = decode_png(PNG_GRAY).expect("cinza");
    assert_eq!(gray.pixel(2, 3), [110, 110, 110, 255]);

    let interlaced = decode_png(PNG_INTERLACED).expect("entrelacado");
    assert_eq!((interlaced.width, interlaced.height), (13, 11));
    assert_eq!(interlaced.pixel(12, 10), [(12 * 19 % 256) as u8, (10 * 23 % 256) as u8, (22 * 7 % 256) as u8, 255]);
    assert_eq!(interlaced.pixel(0, 0), [0, 0, 0, 255]);
}

// ---- geradores de fixture do próprio teste ----

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Deflate só com blocos stored (válido, sem compressão).
fn deflate_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, chunk) in data.chunks(65535).enumerate() {
        let last = (index + 1) * 65535 >= data.len();
        out.push(if last { 1 } else { 0 });
        out.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
        out.extend_from_slice(&(!(chunk.len() as u16)).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    if data.is_empty() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    out
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out
}

/// PNG RGBA com filtro escolhido por linha (para testar os 5 filtros).
fn encode_png_rgba(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4], filters: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    let mut previous = vec![0u8; (width * 4) as usize];
    for y in 0..height {
        let mut row = Vec::new();
        for x in 0..width {
            row.extend_from_slice(&pixel(x, y));
        }
        let filter = filters[(y as usize) % filters.len()];
        raw.push(filter);
        for i in 0..row.len() {
            let left = if i >= 4 { row[i - 4] as i32 } else { 0 };
            let up = previous[i] as i32;
            let up_left = if i >= 4 { previous[i - 4] as i32 } else { 0 };
            let predictor = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => (left + up) / 2,
                _ => {
                    let p = left + up - up_left;
                    let (pa, pb, pc) = ((p - left).abs(), (p - up).abs(), (p - up_left).abs());
                    if pa <= pb && pa <= pc {
                        left
                    } else if pb <= pc {
                        up
                    } else {
                        up_left
                    }
                }
            };
            raw.push((row[i] as i32 - predictor) as u8);
        }
        previous = row;
    }
    let mut zlib = vec![0x78, 0x01];
    zlib.extend_from_slice(&deflate_stored(&raw));
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    png.extend(png_chunk(b"IHDR", &ihdr));
    png.extend(png_chunk(b"IDAT", &zlib));
    png.extend(png_chunk(b"IEND", &[]));
    png
}

fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    encode_png_rgba(width, height, |_, _| color, &[0])
}

/// ZIP mínimo: entradas stored (método 0) ou deflate (8).
fn encode_zip(entries: &[(&str, u16, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, method, data) in entries {
        let compressed = if *method == 8 { deflate_stored(data) } else { data.clone() };
        let offset = out.len() as u32;
        let crc = crc32(data);
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // versão
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // hora
        out.extend_from_slice(&0u16.to_le_bytes()); // data
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comentário
        central.extend_from_slice(&0u16.to_le_bytes()); // disco
        central.extend_from_slice(&0u16.to_le_bytes()); // attrs internos
        central.extend_from_slice(&0u32.to_le_bytes()); // attrs externos
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jogo-voxel-texpack-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("criar temp");
    dir
}

/// Pacote sintético completo o bastante para provar o caminho todo.
fn synthetic_pack_entries() -> Vec<(String, u16, Vec<u8>)> {
    let base = "assets/minecraft/textures";
    vec![
        // Topo da grama cinza (como no vanilla): tem que sair tingido.
        (format!("{base}/block/grass_block_top.png"), 8, solid_png(16, 16, [200, 200, 200, 255])),
        // Lateral: terra + overlay opaco só nas 4 linhas de cima.
        (format!("{base}/block/grass_block_side.png"), 0, solid_png(16, 16, [120, 80, 50, 255])),
        (
            format!("{base}/block/grass_block_side_overlay.png"),
            8,
            encode_png_rgba(16, 16, |_, y| if y < 4 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }, &[0]),
        ),
        // Folhas com furos de alpha.
        (
            format!("{base}/block/oak_leaves.png"),
            8,
            encode_png_rgba(16, 16, |x, y| if (x + y) % 5 == 0 { [0, 0, 0, 0] } else { [180, 180, 180, 255] }, &[0]),
        ),
        (format!("{base}/block/stone.png"), 8, solid_png(16, 16, [255, 0, 0, 255])),
        // Água animada 16×512: primeiro quadro cinza, resto magenta.
        (
            format!("{base}/block/water_still.png"),
            8,
            encode_png_rgba(16, 512, |_, y| if y < 16 { [200, 200, 200, 255] } else { [255, 0, 255, 255] }, &[0]),
        ),
        // PNG corrompido: vira aviso + fallback, nunca panic.
        (format!("{base}/block/dirt.png"), 0, b"isto nao e png".to_vec()),
        (
            format!("{base}/item/iron_pickaxe.png"),
            8,
            encode_png_rgba(16, 16, |x, y| if x == y { [10, 20, 30, 255] } else { [0, 0, 0, 0] }, &[0]),
        ),
        (format!("{base}/item/potion.png"), 8, solid_png(16, 16, [240, 240, 240, 255])),
        (format!("{base}/item/splash_potion.png"), 8, solid_png(16, 16, [240, 240, 240, 255])),
        (
            format!("{base}/item/potion_overlay.png"),
            8,
            encode_png_rgba(16, 16, |_, y| if y >= 8 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }, &[0]),
        ),
        // Piglin zumbificado mora em entity/piglin/, não entity/zombie/.
        (format!("{base}/entity/piglin/zombified_piglin.png"), 8, solid_png(64, 64, [1, 2, 3, 255])),
        // Folha 64×32 do wither skeleton: rosto em (8,8)..(16,16).
        (
            format!("{base}/entity/skeleton/wither_skeleton.png"),
            8,
            encode_png_rgba(
                64,
                32,
                |x, y| if (8..16).contains(&x) && (8..16).contains(&y) { [9, 9, 9, 255] } else { [200, 0, 0, 255] },
                &[0],
            ),
        ),
        (format!("{base}/gui/sprites/hud/heart/container.png"), 8, solid_png(9, 9, [40, 40, 40, 255])),
        (format!("{base}/gui/sprites/hud/heart/full.png"), 8, solid_png(9, 9, [255, 0, 0, 255])),
        (format!("{base}/gui/sprites/hud/heart/half.png"), 8, solid_png(9, 9, [200, 0, 0, 255])),
        (format!("{base}/gui/sprites/hud/food_empty.png"), 8, solid_png(9, 9, [40, 30, 20, 255])),
        (format!("{base}/gui/sprites/hud/food_full.png"), 8, solid_png(9, 9, [180, 110, 50, 255])),
        (format!("{base}/gui/sprites/hud/food_half.png"), 8, solid_png(9, 9, [150, 90, 40, 255])),
        (format!("{base}/gui/sprites/hud/air.png"), 8, solid_png(9, 9, [120, 200, 255, 255])),
        (format!("{base}/gui/sprites/hud/experience_bar_background.png"), 8, solid_png(182, 5, [30, 30, 30, 255])),
        (format!("{base}/gui/sprites/hud/experience_bar_progress.png"), 8, solid_png(182, 5, [80, 255, 60, 255])),
        // Arquivo fora do mapeamento: ignorado sem custo.
        (format!("{base}/block/nao_mapeado.png"), 0, solid_png(16, 16, [1, 2, 3, 255])),
    ]
}

#[test]
fn png_todos_os_filtros() {
    let png = encode_png_rgba(8, 5, |x, y| [(x * 30) as u8, (y * 50) as u8, ((x + y) * 17) as u8, 255], &[0, 1, 2, 3, 4]);
    let image = decode_png(&png).expect("filtros");
    assert_eq!(image.pixel(7, 4), [210, 200, 187, 255]);
    assert_eq!(image.pixel(0, 0), [0, 0, 0, 255]);
}

#[test]
fn jar_sintetico_mapeia_tinge_e_cai_para_procedural() {
    let dir = temp_dir("jar");
    let entries = synthetic_pack_entries();
    let zip_entries: Vec<(&str, u16, Vec<u8>)> =
        entries.iter().map(|(name, method, data)| (name.as_str(), *method, data.clone())).collect();
    let jar = dir.join("texturas-minecraft.jar");
    std::fs::write(&jar, encode_zip(&zip_entries)).expect("gravar jar");

    let pack = load_from_path(&jar).expect("carregar pacote");
    let report = &pack.report;
    assert!(report.tiles_loaded >= 5, "tiles: {report:?}");
    assert!(report.items_loaded >= 2, "itens: {report:?}");
    assert!(report.hud_loaded.contains(&"coracao-cheio"));
    assert!(report.hud_loaded.contains(&"xp-progresso"));
    // Faltante conhecido entra no relatório (fallback procedural).
    assert!(report.tiles_missing.iter().any(|name| name.contains("diamond_ore")));
    // PNG corrompido vira aviso, tile fica procedural.
    assert!(pack.tile(tex::TILE_DIRT).is_none());
    assert!(!report.warnings.is_empty(), "aviso do PNG corrompido");

    // Grama tingida: 200 * (0x91,0xbd,0x59)/255.
    let grass = pack.tile(tex::TILE_GRASS_TOP).expect("grama");
    assert_eq!((grass.width, grass.height), (TILE_SIZE, TILE_SIZE));
    assert_eq!(grass.pixel(0, 0), [(200 * 0x91 / 255) as u8, (200 * 0xbd / 255) as u8, (200 * 0x59 / 255) as u8, 255]);

    // Lateral: overlay tingido em cima, terra embaixo.
    let side = pack.tile(tex::TILE_GRASS_SIDE).expect("lateral");
    assert_eq!(side.pixel(0, 0), [0x91, 0xbd, 0x59, 255]);
    assert_eq!(side.pixel(0, 63), [120, 80, 50, 255]);

    // Folhas: alpha preservado (furo continua furo após escalar 4×).
    let leaves = pack.tile(tex::TILE_LEAVES).expect("folhas");
    assert_eq!(leaves.pixel(0, 0)[3], 0);
    assert_eq!(leaves.pixel(4, 0)[3], 255);

    // Água: primeiro quadro da tira, tingido de azul.
    let water = pack.tile(tex::TILE_WATER).expect("água");
    assert_eq!(water.pixel(0, 0), [(200 * 0x3f / 255) as u8, (200 * 0x76 / 255) as u8, (200 * 0xe4 / 255) as u8, 255]);

    // Ícones: ferramenta e poção (líquido tingido na metade de baixo).
    let pickaxe = pack.item_icon("picareta de ferro").expect("ícone picareta");
    assert_eq!((pickaxe.width, pickaxe.height), (16, 16));
    assert_eq!(pickaxe.pixel(5, 5), [10, 20, 30, 255]);
    let potion = pack.item_icon("pocao de cura").expect("ícone poção");
    assert_eq!(potion.pixel(0, 0), [240, 240, 240, 255]);
    assert_eq!(potion.pixel(0, 15), [0xf8, 0x24, 0x23, 255]);
    assert!(pack.item_icon("gerador a carvao").is_none(), "tech sem equivalente: procedural");
    // Poção arremessável usa o mesmo potion_overlay da comum
    // (não existe splash_potion_overlay no pacote): líquido tingido.
    let splash = pack.item_icon("pocao arremessavel de cura").expect("ícone splash");
    assert_eq!(splash.pixel(0, 15), [0xf8, 0x24, 0x23, 255]);
    assert_eq!(pack.tile(tex::TILE_PIG_ZOMBIE_FACE).expect("piglin").pixel(0, 0), [1, 2, 3, 255]);
    // Crânio de wither: recorte do rosto da folha 64×32, tile e ícone.
    assert_eq!(pack.tile(tex::TILE_WITHER_SKULL).expect("crânio tile").pixel(0, 0), [9, 9, 9, 255]);
    assert_eq!(pack.item_icon("cranio de wither").expect("crânio ícone").pixel(0, 0), [9, 9, 9, 255]);

    // Atlas: pedra do pacote substitui base + variantes; terra
    // (corrompida no pacote) continua a procedural.
    let mut atlas = generate_atlas();
    let procedural = atlas.clone();
    let applied = apply_pack_to_atlas(&pack, &mut atlas);
    assert_eq!(applied, report.tiles_loaded);
    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let layer = |atlas: &[u8], tile: u16| atlas[tile as usize * tile_bytes..(tile as usize + 1) * tile_bytes].to_vec();
    assert!(layer(&atlas, tex::TILE_STONE).chunks_exact(4).all(|p| p == [255, 0, 0, 255]));
    for variant in 1..4 {
        let variant_layer = variant_tile(tex::TILE_STONE, variant);
        assert_eq!(layer(&atlas, variant_layer), layer(&atlas, tex::TILE_STONE), "variante {variant}");
    }
    assert_eq!(layer(&atlas, tex::TILE_DIRT), layer(&procedural, tex::TILE_DIRT));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pasta_assets_e_pasta_do_pacote() {
    let dir = temp_dir("pasta");
    // Forma 1: pasta `assets/` solta.
    let assets = dir.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&assets).expect("mkdir");
    std::fs::write(assets.join("stone.png"), solid_png(16, 16, [9, 8, 7, 255])).expect("png");
    let pack = load_from_path(&dir.join("assets")).expect("pasta assets");
    assert_eq!(pack.tile(tex::TILE_STONE).expect("pedra").pixel(0, 0), [9, 8, 7, 255]);

    // Forma 2: pasta `texturas-minecraft/` com `assets/` dentro.
    let inner = dir.join("texturas-minecraft/assets/minecraft/textures/block");
    std::fs::create_dir_all(&inner).expect("mkdir");
    std::fs::write(inner.join("sand.png"), solid_png(16, 16, [6, 5, 4, 255])).expect("png");
    let pack = load_from_path(&dir.join("texturas-minecraft")).expect("pasta do pacote");
    assert_eq!(pack.tile(tex::TILE_SAND).expect("areia").pixel(0, 0), [6, 5, 4, 255]);

    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn zip_layouts_textures_minecraft_e_pasta_extra() {
    let dir = temp_dir("layouts-zip");
    // O formato do `textures.zip` do David (`textures/…` na raiz),
    // `minecraft/textures/…`, pasta extra por cima dos dois e do
    // layout canônico — tudo no mesmo zip.
    let entries: Vec<(&str, u16, Vec<u8>)> = vec![
        ("textures/block/stone.png", 8, solid_png(16, 16, [255, 0, 0, 255])),
        ("minecraft/textures/block/sand.png", 8, solid_png(16, 16, [0, 255, 0, 255])),
        ("MeuPack/textures/block/dirt.png", 8, solid_png(16, 16, [0, 0, 255, 255])),
        ("Outro/minecraft/textures/item/iron_pickaxe.png", 8, solid_png(16, 16, [10, 20, 30, 255])),
        (
            "Pack/assets/minecraft/textures/gui/sprites/hud/heart/full.png",
            8,
            solid_png(9, 9, [255, 0, 0, 255]),
        ),
        // Conflito de layout: o canônico vence o `textures/` mesmo
        // aparecendo antes no zip (prioridade, não ordem).
        ("assets/minecraft/textures/block/glass.png", 8, solid_png(16, 16, [0, 200, 0, 255])),
        ("textures/block/glass.png", 8, solid_png(16, 16, [200, 0, 0, 255])),
        // `mytextures/` não é layout: não pode virar alias.
        ("mytextures/block/bedrock.png", 8, solid_png(16, 16, [255, 0, 255, 255])),
    ];
    let zip = dir.join("textures.zip");
    std::fs::write(&zip, encode_zip(&entries)).expect("gravar zip");
    let pack = load_from_path(&zip).expect("carregar layouts");
    assert_eq!(pack.tile(tex::TILE_STONE).expect("pedra").pixel(0, 0), [255, 0, 0, 255]);
    assert_eq!(pack.tile(tex::TILE_SAND).expect("areia").pixel(0, 0), [0, 255, 0, 255]);
    assert_eq!(pack.tile(tex::TILE_DIRT).expect("terra").pixel(0, 0), [0, 0, 255, 255]);
    assert_eq!(pack.tile(tex::TILE_GLASS).expect("vidro").pixel(0, 0), [0, 200, 0, 255]);
    assert!(pack.tile(tex::TILE_BEDROCK).is_none(), "mytextures nao e layout");
    assert_eq!(pack.item_icon("picareta de ferro").expect("picareta").pixel(0, 0), [10, 20, 30, 255]);
    assert!(pack.report.hud_loaded.contains(&"coracao-cheio"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pasta_layouts_textures_minecraft_e_pasta_extra() {
    let dir = temp_dir("layouts-pasta");
    let write = |rel: &str, color: [u8; 4]| {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("pai")).expect("mkdir");
        std::fs::write(&path, solid_png(16, 16, color)).expect("png");
    };
    // Raiz com `textures/` dentro.
    write("raiz/textures/block/stone.png", [255, 0, 0, 255]);
    let pack = load_from_path(&dir.join("raiz")).expect("raiz textures");
    assert_eq!(pack.tile(tex::TILE_STONE).expect("pedra").pixel(0, 0), [255, 0, 0, 255]);
    // Pasta extra com `minecraft/textures/` dentro.
    write("extra/MeuPack/minecraft/textures/block/sand.png", [0, 255, 0, 255]);
    let pack = load_from_path(&dir.join("extra")).expect("extra minecraft");
    assert_eq!(pack.tile(tex::TILE_SAND).expect("areia").pixel(0, 0), [0, 255, 0, 255]);
    // A própria pasta `textures/` apontada direto.
    write("direta/textures/block/dirt.png", [0, 0, 255, 255]);
    let pack = load_from_path(&dir.join("direta/textures")).expect("pasta textures direta");
    assert_eq!(pack.tile(tex::TILE_DIRT).expect("terra").pixel(0, 0), [0, 0, 255, 255]);
    // Pasta extra com o layout canônico dentro.
    write("canonica/Pack/assets/minecraft/textures/block/glass.png", [0, 200, 200, 255]);
    let pack = load_from_path(&dir.join("canonica")).expect("extra canonica");
    assert_eq!(pack.tile(tex::TILE_GLASS).expect("vidro").pixel(0, 0), [0, 200, 200, 255]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn descoberta_textures_zip_e_prioridade_atual() {
    let dir = temp_dir("descoberta");
    std::fs::write(dir.join("textures.zip"), b"zip").expect("textures.zip");
    std::fs::create_dir_all(dir.join("textures")).expect("pasta textures");
    assert_eq!(discover_in(&[dir.clone()]), Some(dir.join("textures.zip")));
    // Nomes que já existiam continuam vencendo os novos.
    std::fs::create_dir_all(dir.join("assets")).expect("pasta assets");
    assert_eq!(discover_in(&[dir.clone()]), Some(dir.join("assets")));
    std::fs::write(dir.join("texturas-minecraft.zip"), b"zip").expect("zip antigo");
    assert_eq!(discover_in(&[dir.clone()]), Some(dir.join("texturas-minecraft.zip")));
    // Só a pasta `textures` também é descoberta.
    let only = temp_dir("descoberta-textures");
    std::fs::create_dir_all(only.join("textures")).expect("pasta textures");
    assert_eq!(discover_in(&[only.clone()]), Some(only.join("textures")));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&only);
}

#[test]
fn pacote_invalido_e_erro_sem_panic() {
    let dir = temp_dir("invalido");
    assert!(load_from_path(&dir.join("nao-existe.jar")).is_err());
    let empty = dir.join("vazio.zip");
    std::fs::write(&empty, encode_zip(&[])).expect("zip vazio");
    assert!(load_from_path(&empty).is_err());
    let garbage = dir.join("lixo.jar");
    std::fs::write(&garbage, b"nem zip nem nada").expect("lixo");
    assert!(load_from_path(&garbage).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escala_nearest_para_cima_e_media_para_baixo() {
    let small = Image { width: 2, height: 2, rgba: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0] };
    let big = small.scaled(64, 64);
    assert_eq!(big.pixel(0, 0), [255, 0, 0, 255]);
    assert_eq!(big.pixel(31, 0), [255, 0, 0, 255], "bloco exato, sem borrar");
    assert_eq!(big.pixel(32, 0), [0, 255, 0, 255]);

    // Resource pack 128 → ícone 16: média da caixa.
    let mut rgba = Vec::new();
    for _ in 0..128 * 128 {
        rgba.extend_from_slice(&[100, 150, 200, 255]);
    }
    let icon = Image { width: 128, height: 128, rgba }.scaled(16, 16);
    assert_eq!(icon.pixel(8, 8), [100, 150, 200, 255]);
}

#[test]
fn tabelas_de_mapeamento_sao_consistentes() {
    // Closed extension: 78 paths introduced by Muse after G25. Neither
    // arbitrary tiles in their ranges nor any other texture path is admitted.
    let muse_appended: [(u16, &str);78] = [
        (tex::TILE_COBWEB, "block/cobweb"),
        (tex::TILE_CONDUTOR_BASE, "block/conduit_base"),
        (tex::TILE_CONDUTOR_NUCLEO, "entity/conduit/open_eye"),
        (tex::TILE_PALE_OAK_LOG_SIDE, "block/pale_oak_log"),
        (tex::TILE_PALE_OAK_LOG_TOP, "block/pale_oak_log_top"),
        (tex::TILE_PALE_OAK_LEAVES, "block/pale_oak_leaves"),
        (tex::TILE_PALE_OAK_PLANKS, "block/pale_oak_planks"),
        (tex::TILE_PALE_MOSS, "block/pale_moss_block"),
        (tex::TILE_CREAKING_HEART, "block/creaking_heart"),
        (tex::TILE_PALE_STRIPPED_SIDE, "block/stripped_pale_oak_log"),
        (tex::TILE_PALE_STRIPPED_TOP, "block/stripped_pale_oak_log_top"),
        (tex::TILE_PALE_DOOR_BOTTOM, "block/pale_oak_door_bottom"),
        (tex::TILE_PALE_DOOR_TOP, "block/pale_oak_door_top"),
        (tex::TILE_PALE_TRAPDOOR, "block/pale_oak_trapdoor"),
        (tex::TILE_PALE_DOOR_ITEM, "item/pale_oak_door"),
        (tex::TILE_RESIN_CLUMP, "block/resin_clump"),
        (tex::TILE_RESIN_BRICKS, "block/resin_bricks"),
        (tex::TILE_RESIN_BLOCK, "block/resin_block"),
        (tex::TILE_RESIN_BRICK_ITEM, "item/resin_brick"),
        (tex::TILE_PALE_HANGING_MOSS, "block/pale_hanging_moss"),
        (tex::TILE_PALE_MOSS_CARPET, "block/pale_moss_carpet"),
        (tex::TILE_EYEBLOSSOM_CLOSED, "block/closed_eyeblossom"),
        (tex::TILE_EYEBLOSSOM_OPEN, "block/open_eyeblossom"),
        (tex::TILE_PALE_SAPLING, "block/pale_oak_sapling"),
        (tex::TILE_PALE_SIGN_ITEM, "item/pale_oak_sign"),
        (tex::TILE_ALLAY_BODY, "entity/allay/allay"),
        (tex::TILE_ALLAY_FACE, "entity/allay/allay"),
        (tex::TILE_ALLAY_WING, "entity/allay/allay"),
        (tex::TILE_AXOLOTL_BODY, "entity/axolotl/axolotl_lucy"),
        (tex::TILE_AXOLOTL_FACE, "entity/axolotl/axolotl_lucy"),
        (tex::TILE_GOAT_BODY, "entity/goat/goat"),
        (tex::TILE_GOAT_FACE, "entity/goat/goat"),
        (tex::TILE_TURTLE_BODY, "entity/turtle/big_sea_turtle"),
        (tex::TILE_DOLPHIN_BODY, "entity/dolphin"),
        (tex::TILE_DOLPHIN_BELLY, "entity/dolphin"),
        (tex::TILE_DOLPHIN_FACE, "entity/dolphin"),
        (tex::TILE_DOLPHIN_FIN, "entity/dolphin"),
        (tex::TILE_RAPOSA_CORPO, "entity/fox/fox"),
        (tex::TILE_RAPOSA_ROSTO, "entity/fox/fox"),
        (tex::TILE_RAPOSA_CAUDA, "entity/fox/fox"),
        (tex::TILE_RAPOSA_NEVE_CORPO, "entity/fox/snow_fox"),
        (tex::TILE_RAPOSA_NEVE_ROSTO, "entity/fox/snow_fox"),
        (tex::TILE_RAPOSA_NEVE_CAUDA, "entity/fox/snow_fox"),
        (tex::TILE_URSO_CORPO, "entity/polar_bear"),
        (tex::TILE_URSO_ROSTO, "entity/polar_bear"),
        (tex::TILE_URSO_PATA, "entity/polar_bear"),
        (tex::TILE_BAMBU_CAULE, "block/bamboo_stalk"),
        (tex::TILE_BAMBU_FOLHAS, "block/bamboo_large_leaves"),
        (tex::TILE_BAMBU_ITEM, "item/bamboo"),
        (tex::TILE_ANDAIME_LADO, "block/scaffolding_side"),
        (tex::TILE_ANDAIME_TOPO, "block/scaffolding_top"),
        (tex::TILE_BAMBU_TABUAS, "block/bamboo_planks"),
        (tex::TILE_BAMBU_MOSAICO, "block/bamboo_mosaic"),
        (tex::TILE_BAMBU_BLOCO, "block/bamboo_block"),
        (tex::TILE_PODZOL_TOPO, "block/podzol_top"),
        (tex::TILE_PANDA_CORPO, "entity/panda/panda"),
        (tex::TILE_PANDA_ROSTO, "entity/panda/panda"),
        (tex::TILE_PANDA_MARROM_CORPO, "entity/panda/brown_panda"),
        (tex::TILE_PANDA_MARROM_ROSTO, "entity/panda/brown_panda"),
        (tex::TILE_HOGLIN_CORPO, "entity/hoglin/hoglin"),
        (tex::TILE_HOGLIN_ROSTO, "entity/hoglin/hoglin"),
        (tex::TILE_ZOGLIN_CORPO, "entity/hoglin/zoglin"),
        (tex::TILE_ZOGLIN_ROSTO, "entity/hoglin/zoglin"),
        (tex::TILE_STRIDER_CORPO, "entity/strider/strider"),
        (tex::TILE_STRIDER_ROSTO, "entity/strider/strider"),
        (tex::TILE_FUNGO_DISTORCIDO, "block/warped_fungus"),
        (tex::TILE_VARA_FUNGO, "item/warped_fungus_on_a_stick"),
        (tex::TILE_MACHADO_OURO, "item/golden_axe"),
        (tex::TILE_FLECHA_ESPECTRAL, "item/spectral_arrow"),
        (tex::TILE_CARGA_FOGO, "item/fire_charge"),
        (tex::TILE_TIJOLO_NETHER, "item/nether_brick"),
        (tex::TILE_SINO, "entity/bell/bell_body"),
        (tex::TILE_DEVASTADOR_CORPO, "entity/ravager"),
        (tex::TILE_DEVASTADOR_ROSTO, "entity/ravager"),
        (tex::TILE_TURTLE_SHELL, "entity/turtle/big_sea_turtle"),
        (tex::TILE_TURTLE_FACE, "entity/turtle/big_sea_turtle"),
        (tex::TILE_TURTLE_POTION, "item/potion"),
        (tex::TILE_TURTLE_POTION_SPLASH, "item/splash_potion"),
    ];
    assert_eq!(muse_appended.iter().map(|(tile,_)| tile).collect::<HashSet<_>>().len(),78);
    for (tile,path) in muse_appended {
        assert_eq!(TILE_SPECS.iter().filter(|spec| spec.tile==tile&&spec.paths==[path]).count(),1,"mapeamento Muse ausente/duplicado: {tile} {path}");
    }
    for tile in [tex::TILE_TURTLE_POTION,tex::TILE_TURTLE_POTION_SPLASH] {
        let spec=TILE_SPECS.iter().find(|spec|spec.tile==tile).unwrap();
        assert_eq!((spec.overlay,spec.tint),(Some("item/potion_overlay"),Some([0x4d,0x8c,0x85])));
    }
    let mut tiles = HashSet::new();
    for spec in TILE_SPECS {
        // Modelos acrescentados depois do layout original têm
        // slots próprios após as variantes e folhas de entidades.
        let appended_model = (tex::TILE_DARK_OAK_LOG_TOP..=tex::TILE_SMOKER_TOP).contains(&spec.tile);
        let appended_palette=(tex::TILE_COLORED_WOOL_FIRST..=tex::TILE_DANDELION).contains(&spec.tile);
        let appended_observer=(tex::TILE_OBSERVER_FRONT..=tex::TILE_OBSERVER_TOP).contains(&spec.tile);
        #[cfg(feature="experimental-jukebox")]
        let appended_jukebox=(tex::TILE_JUKEBOX_SIDE..=tex::TILE_JUKEBOX_DISC_FIRST+jogo_voxel::jukebox::DISC_NAMES.len() as u16-1).contains(&spec.tile);
        #[cfg(not(feature="experimental-jukebox"))]
        let appended_jukebox=false;
        // Slots posteriores com contrato explícito. O redstone é
        // reconhecido no mapa declarativo, mas a resolução de arte
        // continua bloqueada se a sessão QA não o registrou.
        // Não liberalizar a faixa inteira.
        let appended_slime = spec.tile == tex::TILE_SLIME_BALL
            && spec.paths == ["item/slime_ball"];
        let fortaleza=match spec.tile {
            tex::TILE_PORTA_FERRO=>spec.paths==["block/iron_door_bottom"],
            tex::TILE_PORTA_FERRO_TOPO=>spec.paths==["block/iron_door_top"],
            _=>false,
        };
        let reserved_redstone=spec.tile==tex::TILE_REDSTONE_BLOCK
            && spec.paths==["block/redstone_block"];
        let appended_muse=muse_appended.iter().any(|&(tile,path)| spec.tile==tile&&spec.paths==[path]);
        #[cfg(feature="qa-vine-native")]
        let appended_vine=spec.tile==tex::TILE_VINE&&spec.paths==["block/vine"]&&spec.tint==Some([0x77,0xab,0x2f])&&spec.overlay.is_none();
        #[cfg(not(feature="qa-vine-native"))]
        let appended_vine=false;
        assert!((spec.tile as u32) < TILE_BASE_COUNT || appended_vine || appended_muse || fortaleza || reserved_redstone || appended_slime || appended_model || appended_palette || appended_observer || appended_jukebox || (tex::TILE_HONEY_BLOCK_TOP..=tex::TILE_WOLF_SHEET+2).contains(&spec.tile) || (tex::TILE_DROPPER_FRONT..=tex::TILE_DISPENSER_VERTICAL).contains(&spec.tile) || (tex::TILE_BARREL_TOP..=tex::TILE_NOTE_BLOCK).contains(&spec.tile),
            "tile não pertence a uma faixa importável: {}", spec.tile);
        assert!(tiles.insert(spec.tile), "tile duplicado no mapeamento: {}", spec.tile);
        assert!(!spec.paths.is_empty());
    }
    assert_eq!(jogo_voxel::texpack::tile_for_texture_path("block/redstone_block"),
        jogo_voxel::block::qa_redstone_block_enabled().then_some(tex::TILE_REDSTONE_BLOCK));
    assert!(TILE_SPECS.len() >= 140, "cobertura de tiles: {}", TILE_SPECS.len());
    let colors=(tex::TILE_COLORED_WOOL_FIRST..=tex::TILE_DANDELION)
        .filter(|tile|tiles.contains(tile)).count();
    assert_eq!(colors,16,"cada lâmina nova deve ter uma origem local exclusiva");
    assert_eq!((tex::TILE_OBSERVER_FRONT..=tex::TILE_OBSERVER_TOP).filter(|t|tiles.contains(t)).count(),5);
    #[cfg(feature="experimental-jukebox")]
    {
        assert_eq!(tex::TILE_JUKEBOX_SIDE,tex::TILE_WOLF_SHEET+3);
        let end=tex::TILE_JUKEBOX_DISC_FIRST+jogo_voxel::jukebox::DISC_NAMES.len() as u16-1;
        assert_eq!((tex::TILE_JUKEBOX_SIDE..=end).filter(|t|tiles.contains(t)).count(),21);
        assert_eq!(end+1,tex::TILE_DROPPER_FRONT);
    }


    // Todo nome de ícone existe de verdade no registro de itens
    // (pega erro de digitação no nome PT).
    let registry = ItemRegistry::new();
    let names: HashSet<&str> = registry.ids().filter_map(|id| registry.get(id)).map(|def| def.name).collect();
    let mut icon_names = HashSet::new();
    for spec in ITEM_ICON_SPECS {
        let redstone_scope_icon=spec.name=="bloco de redstone"
            && spec.paths==["block/redstone_block"] && spec.iso_top==Some("block/redstone_block")
            && spec.iso_height==1.0;
        if redstone_scope_icon {
            assert_eq!(names.contains(spec.name),jogo_voxel::block::qa_redstone_block_enabled());
        } else {
            assert!(names.contains(spec.name), "ícone p/ item inexistente: {}", spec.name);
        }
        assert!(icon_names.insert(spec.name), "ícone duplicado: {}", spec.name);
    }
    assert!(ITEM_ICON_SPECS.len() >= 140, "cobertura de ícones: {}", ITEM_ICON_SPECS.len());
}

/// Folha de entidade sintética: regiões retangulares com cor
/// própria sobre fundo escuro — prova que cada recorte cai na
/// região certa da caixa vanilla, sem nenhum asset real.
fn entity_sheet(
    width: u32,
    height: u32,
    regions: &[(u32, u32, u32, u32, [u8; 4])],
) -> Vec<u8> {
    let regions: Vec<(u32, u32, u32, u32, [u8; 4])> = regions.to_vec();
    encode_png_rgba(
        width,
        height,
        move |x, y| {
            for &(rx, ry, rw, rh, color) in &regions {
                if (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y) {
                    return color;
                }
            }
            [1, 1, 1, 255]
        },
        &[0],
    )
}

/// Folha de overlay sintética: transparente fora das regiões.
fn overlay_sheet(
    width: u32,
    height: u32,
    regions: &[(u32, u32, u32, u32, [u8; 4])],
) -> Vec<u8> {
    let regions: Vec<(u32, u32, u32, u32, [u8; 4])> = regions.to_vec();
    encode_png_rgba(
        width,
        height,
        move |x, y| {
            for &(rx, ry, rw, rh, color) in &regions {
                if (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y) {
                    return color;
                }
            }
            [0, 0, 0, 0]
        },
        &[0],
    )
}

#[test]
fn mobs_recortes_entity_e_overlays() {
    let dir = temp_dir("mobs");
    let base = "textures/entity";
    let c = |r: u8| [r, 0, 0, 255];
    let entries: Vec<(String, u16, Vec<u8>)> = vec![
        // Porco 64×32: lateral do corpo x rosto.
        (format!("{base}/pig/pig.png"), 8, entity_sheet(64, 32, &[(46, 16, 8, 14, c(10)), (8, 8, 8, 8, c(40))])),
        // Zumbi 64×64: lateral da cabeça, rosto, torso, perna.
        (
            format!("{base}/zombie/zombie.png"),
            8,
            entity_sheet(64, 64, &[(0, 8, 8, 8, c(11)), (8, 8, 8, 8, c(22)), (20, 20, 8, 12, c(33)), (4, 20, 4, 12, c(44))]),
        ),
        // Ovelha: corpo cinza + lã branca só na metade esquerda do
        // recorte (overlay composto com o mesmo recorte da base).
        (
            format!("{base}/sheep/sheep.png"),
            8,
            entity_sheet(64, 32, &[(8, 8, 8, 8, c(50)), (46, 16, 8, 14, [60, 60, 60, 255]), (4, 24, 4, 8, c(70))]),
        ),
        (format!("{base}/sheep/sheep_fur.png"), 8, overlay_sheet(64, 32, &[(46, 16, 4, 14, [240, 240, 240, 255])])),
        // Porco-zumbi: braço (pele), rosto, torso, pernas.
        (
            format!("{base}/piglin/zombified_piglin.png"),
            8,
            entity_sheet(64, 64, &[(44, 20, 4, 12, c(80)), (8, 8, 8, 8, c(90)), (20, 20, 8, 12, c(100)), (4, 20, 4, 12, c(110))]),
        ),
        // Aldeão base + tipo (overlay) + profissões (overlay do avental).
        (
            format!("{base}/villager/villager.png"),
            8,
            entity_sheet(64, 64, &[(8, 8, 8, 10, c(150)), (0, 8, 8, 10, c(120)), (22, 26, 8, 12, c(130)), (4, 26, 4, 12, c(140))]),
        ),
        (
            format!("{base}/villager/type/plains.png"),
            8,
            overlay_sheet(64, 64, &[(22, 26, 8, 6, c(161)), (4, 26, 4, 12, c(162)), (4, 47, 8, 15, c(160))]),
        ),
        (format!("{base}/villager/profession/farmer.png"), 8, overlay_sheet(64, 64, &[(4, 47, 8, 15, c(171))])),
        (format!("{base}/villager/profession/toolsmith.png"), 8, overlay_sheet(64, 64, &[(4, 47, 8, 15, c(172))])),
        (format!("{base}/villager/profession/librarian.png"), 8, overlay_sheet(64, 64, &[(4, 47, 8, 15, c(173))])),
        // Clérigo: avental só na metade esquerda — a direita mostra
        // a túnica do tipo por baixo.
        (format!("{base}/villager/profession/cleric.png"), 8, overlay_sheet(64, 64, &[(4, 47, 4, 15, c(170))])),
        // Golem 128×128: frente do torso x rosto.
        (
            format!("{base}/iron_golem/iron_golem.png"),
            8,
            entity_sheet(128, 128, &[(11, 51, 18, 12, c(180)), (8, 8, 8, 10, c(181))]),
        ),
        // Enderman: torso + rosto com olhos da folha emissiva.
        (
            format!("{base}/enderman/enderman.png"),
            8,
            entity_sheet(64, 32, &[(36, 20, 8, 12, c(190)), (8, 8, 8, 8, [10, 10, 10, 255])]),
        ),
        (format!("{base}/enderman/enderman_eyes.png"), 8, overlay_sheet(64, 32, &[(9, 11, 2, 1, [200, 0, 200, 255])])),
        // Blaze: lateral da cabeça x rosto.
        (format!("{base}/blaze.png"), 8, entity_sheet(64, 32, &[(0, 8, 8, 8, c(210)), (8, 8, 8, 8, c(211))])),
        // Aranha: topo do abdômen + rosto com olhos da folha de olhos.
        (
            format!("{base}/spider/spider.png"),
            8,
            entity_sheet(64, 32, &[(12, 12, 10, 12, c(220)), (40, 12, 8, 8, [30, 30, 30, 255])]),
        ),
        (format!("{base}/spider_eyes.png"), 8, overlay_sheet(64, 32, &[(42, 14, 2, 2, [255, 0, 0, 255])])),
        // Coelho marrom: lateral do corpo x frente da cabeça.
        (format!("{base}/rabbit/brown.png"), 8, entity_sheet(64, 32, &[(0, 18, 14, 6, c(230)), (36, 5, 7, 4, c(231))])),
        // Ghast: lateral x frente do cubo.
        (format!("{base}/ghast/ghast.png"), 8, entity_sheet(64, 32, &[(0, 16, 16, 16, c(240)), (16, 16, 16, 16, c(241))])),
        // Wither skeleton: braço (corpo opaco) x rosto.
        (
            format!("{base}/skeleton/wither_skeleton.png"),
            8,
            entity_sheet(64, 32, &[(40, 18, 8, 12, c(250)), (8, 8, 8, 8, c(251))]),
        ),
    ];
    let zip_entries: Vec<(&str, u16, Vec<u8>)> =
        entries.iter().map(|(name, method, data)| (name.as_str(), *method, data.clone())).collect();
    let zip = dir.join("textures.zip");
    std::fs::write(&zip, encode_zip(&zip_entries)).expect("gravar zip");
    let pack = load_from_path(&zip).expect("carregar pacote de mobs");
    assert!(pack.report.warnings.is_empty(), "avisos: {:?}", pack.report.warnings);

    let px = |tile: u16| pack.tile(tile).unwrap_or_else(|| panic!("tile {tile} sem mapeamento")).pixel(0, 0);
    // Corpo/cabeça/membros de cada mob caem na região certa.
    assert_eq!(px(tex::TILE_PIG), c(10));
    assert_eq!(px(tex::TILE_PIG_FACE), c(40));
    assert_eq!(px(tex::TILE_ZOMBIE_SKIN), c(11));
    assert_eq!(px(tex::TILE_ZOMBIE_FACE), c(22));
    assert_eq!(px(tex::TILE_ZOMBIE_SHIRT), c(33));
    assert_eq!(px(tex::TILE_ZOMBIE_PANTS), c(44));
    assert_eq!(px(tex::TILE_SHEEP_FACE), c(50));
    assert_eq!(px(tex::TILE_SHEEP_LEG), c(70));
    assert_eq!(px(tex::TILE_PIG_ZOMBIE), c(80));
    assert_eq!(px(tex::TILE_PIG_ZOMBIE_FACE), c(90));
    assert_eq!(px(tex::TILE_PIG_ZOMBIE_TORSO), c(100));
    assert_eq!(px(tex::TILE_PIG_ZOMBIE_LEGS), c(110));
    assert_eq!(px(tex::TILE_VILLAGER_FACE), c(150));
    assert_eq!(px(tex::TILE_VILLAGER_SKIN), c(120));
    assert_eq!(px(tex::TILE_GOLEM), c(180));
    assert_eq!(px(tex::TILE_GOLEM_FACE), c(181));
    assert_eq!(px(tex::TILE_ENDERMAN), c(190));
    assert_eq!(px(tex::TILE_BLAZE), c(210));
    assert_eq!(px(tex::TILE_BLAZE_FACE), c(211));
    assert_eq!(px(tex::TILE_SPIDER), c(220));
    assert_eq!(px(tex::TILE_RABBIT), c(230));
    assert_eq!(px(tex::TILE_RABBIT_FACE), c(231));
    assert_eq!(px(tex::TILE_GHAST), c(240));
    assert_eq!(px(tex::TILE_GHAST_FACE), c(241));
    assert_eq!(px(tex::TILE_WITHER_SKELETON), c(250));
    assert_eq!(px(tex::TILE_WITHER_SKELETON_FACE), c(251));

    // Overlays compostos no mesmo recorte (não a folha espremida):
    // lã cobre a esquerda do corpo da ovelha, o corpo aparece à direita.
    let sheep_body = pack.tile(tex::TILE_SHEEP_BODY).expect("corpo ovelha");
    assert_eq!(sheep_body.pixel(0, 0), [240, 240, 240, 255]);
    assert_eq!(sheep_body.pixel(63, 0), [60, 60, 60, 255]);
    // Túnica do aldeão: tipo por cima na metade superior, base embaixo;
    // pernas: overlay do tipo cobre a base.
    let robe = pack.tile(tex::TILE_VILLAGER_ROBE).expect("túnica");
    assert_eq!(robe.pixel(0, 0), c(161));
    assert_eq!(robe.pixel(0, 63), c(130));
    assert_eq!(px(tex::TILE_VILLAGER_LEGS), c(162));
    // Aventais de profissão sobre a túnica do tipo (antes o recorte
    // do torso na folha de profissão era todo transparente).
    assert_eq!(px(tex::TILE_VILLAGER_FARMER), c(171));
    assert_eq!(px(tex::TILE_VILLAGER_SMITH), c(172));
    assert_eq!(px(tex::TILE_VILLAGER_LIBRARIAN), c(173));
    let cleric = pack.tile(tex::TILE_VILLAGER_CLERIC).expect("clérigo");
    assert_eq!(cleric.pixel(0, 0), c(170));
    assert_eq!(cleric.pixel(63, 0), c(160), "direita do avental = túnica do tipo");
    // Olhos emissivos no lugar certo do rosto (recorte → tile 64).
    let enderman_face = pack.tile(tex::TILE_ENDERMAN_FACE).expect("rosto enderman");
    assert_eq!(enderman_face.pixel(0, 0), [10, 10, 10, 255]);
    assert_eq!(enderman_face.pixel(8, 32), [200, 0, 200, 255], "olho roxo do overlay");
    let spider_face = pack.tile(tex::TILE_SPIDER_FACE).expect("rosto aranha");
    assert_eq!(spider_face.pixel(0, 0), [30, 30, 30, 255]);
    assert_eq!(spider_face.pixel(16, 16), [255, 0, 0, 255], "olho vermelho do overlay");

    // Sem pacote, os tiles novos têm desenho procedural próprio e
    // distinto do mob que eles reusavam antes.
    let atlas = generate_atlas();
    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let layer = |tile: u16| &atlas[tile as usize * tile_bytes..(tile as usize + 1) * tile_bytes];
    for (new_tile, reused) in [
        (tex::TILE_SPIDER, tex::TILE_ENDERMAN),
        (tex::TILE_SPIDER_FACE, tex::TILE_SPIDER_EYE),
        (tex::TILE_RABBIT, tex::TILE_WOOL),
        (tex::TILE_RABBIT_FACE, tex::TILE_SHEEP_FACE),
        (tex::TILE_GHAST, tex::TILE_SNOW),
        (tex::TILE_GHAST_FACE, tex::TILE_GHAST_TEAR),
        (tex::TILE_ZOMBIE_FACE, tex::TILE_ZOMBIE_SKIN),
    ] {
        assert_ne!(layer(new_tile), layer(reused), "tile {new_tile} igual ao reusado {reused}");
        assert!(
            layer(new_tile).chunks_exact(4).all(|p| p[3] == 255),
            "tile {new_tile} procedural com furo de alpha"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vaca_pacote_local_carrega_folha_antiga_ou_temperada_e_icones() {
    use jogo_voxel::mob_model::EntitySheet;
    let dir = temp_dir("folha_vaca");
    let textures = dir.join("assets/minecraft/textures");
    let cow = textures.join("entity/cow");
    let items = textures.join("item");
    std::fs::create_dir_all(&cow).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    let classic = cow.join("cow.png");
    let modern = cow.join("temperate_cow.png");
    for (path, tint) in [(&modern, [13, 45, 61, 255]), (&classic, [37, 48, 59, 255])] {
        std::fs::write(path, solid_png(64, 32, tint)).unwrap();
        let pack = load_from_path(&dir).unwrap();
        assert_eq!(pack.sheet(EntitySheet::Cow).unwrap().pixel(11, 22), tint);
    }
    for (path, label) in [
        ("beef.png", "carne bovina crua"),
        ("cooked_beef.png", "bife"),
        ("milk_bucket.png", "balde de leite"),
    ] {
        std::fs::write(items.join(path), solid_png(16, 16, [3, 13, 31, 255])).unwrap();
        let pack = load_from_path(&dir).unwrap();
        assert_eq!(pack.item_icon(label).unwrap().pixel(7, 7), [3, 13, 31, 255]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn galinha_importa_folha_temperada_e_sem_assets_nao_falha() {
    use jogo_voxel::mob_model::EntitySheet;
    let dir = temp_dir("folha_galinha");
    let root = dir.join("assets/minecraft/textures");
    let chicken = root.join("entity/chicken");
    let items = root.join("item");
    std::fs::create_dir_all(&chicken).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    std::fs::write(items.join("egg.png"), solid_png(16, 16, [90, 130, 170, 255])).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert!(pack.sheet(EntitySheet::Chicken).is_none());
    assert_eq!(pack.item_icon("ovo").unwrap().pixel(8, 8), [90, 130, 170, 255]);
    for (name, rgb) in [("temperate_chicken", [22, 19, 36, 255]), ("chicken", [34, 56, 78, 255])] {
        std::fs::write(chicken.join(format!("{name}.png")), solid_png(64, 32, rgb)).unwrap();
        let pack = load_from_path(&dir).unwrap();
        assert_eq!(pack.sheet(EntitySheet::Chicken).unwrap().pixel(12, 14), rgb);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn esqueleto_e_flecha_importam_apenas_quando_arquivos_locais_existem() {
    use jogo_voxel::{mob_model::EntitySheet, texture::TILE_ARROW};
    let dir = temp_dir("esqueleto_runtime");
    let root = dir.join("assets/minecraft/textures");
    let skeleton = root.join("entity/skeleton");
    let items = root.join("item");
    std::fs::create_dir_all(&skeleton).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    let arrow_color = [19, 71, 83, 255];
    std::fs::write(items.join("arrow.png"), solid_png(16, 16, arrow_color)).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert!(pack.sheet(EntitySheet::Skeleton).is_none());
    assert_eq!(pack.tile(TILE_ARROW).unwrap().pixel(8, 8), arrow_color);
    assert_eq!(pack.item_icon("flecha").unwrap().pixel(8, 8), arrow_color);
    let skeleton_color = [197, 182, 173, 255];
    std::fs::write(skeleton.join("skeleton.png"), solid_png(64, 32, skeleton_color)).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert_eq!(pack.sheet(EntitySheet::Skeleton).unwrap().pixel(12, 14), skeleton_color);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn creeper_le_apenas_folha_local_opcional() {
    use jogo_voxel::mob_model::EntitySheet;
    let dir = temp_dir("creeper_runtime");
    let textures = dir.join("assets/minecraft/textures");
    let creeper = textures.join("entity/creeper");
    let items = textures.join("item");
    std::fs::create_dir_all(&creeper).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    std::fs::write(items.join("gunpowder.png"), solid_png(16, 16, [23, 22, 21, 255])).unwrap();
    assert!(load_from_path(&dir).unwrap().sheet(EntitySheet::Creeper).is_none());
    let color = [52, 113, 77, 255];
    std::fs::write(creeper.join("creeper.png"), solid_png(64, 32, color)).unwrap();
    assert_eq!(load_from_path(&dir).unwrap().sheet(EntitySheet::Creeper).unwrap().pixel(12, 14), color);
    std::fs::remove_dir_all(&dir).unwrap();
}


#[test]
fn arco_le_icone_e_sprite_somente_da_instalacao_disponivel() {
    use jogo_voxel::texture::TILE_BOW;
    let dir = temp_dir("arco_runtime");
    let items = dir.join("assets/minecraft/textures/item");
    std::fs::create_dir_all(&items).unwrap();
    let color = [135, 83, 41, 255];
    std::fs::write(items.join("bow.png"), solid_png(16, 16, color)).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert_eq!(pack.tile(TILE_BOW).unwrap().pixel(8, 8), color);
    assert_eq!(pack.item_icon("arco").unwrap().pixel(8, 8), color);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn batata_local_le_estagio_e_icone_sem_reindexar_atlas() {
    use jogo_voxel::texture::{TILE_BAKED_POTATO, TILE_POTATO_CROP_LAST};
    let dir = temp_dir("batata_runtime");
    let textures = dir.join("assets/minecraft/textures");
    let blocks = textures.join("block");
    let items = textures.join("item");
    std::fs::create_dir_all(&blocks).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    let crop = [22, 147, 12, 255];
    let item = [192, 104, 51, 255];
    std::fs::write(blocks.join("potatoes_stage3.png"), solid_png(16, 16, crop)).unwrap();
    std::fs::write(items.join("baked_potato.png"), solid_png(16, 16, item)).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert_eq!(pack.tile(TILE_POTATO_CROP_LAST).unwrap().pixel(8, 8), crop);
    assert_eq!(pack.tile(TILE_BAKED_POTATO).unwrap().pixel(8, 8), item);
    assert_eq!(pack.item_icon("batata assada").unwrap().pixel(8, 8), item);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cogumelo_e_ensopado_importam_textura_local_opcional() {
    use jogo_voxel::texture::{TILE_MUSHROOM_STEW, TILE_RED_MUSHROOM};
    let dir = temp_dir("cogumelos_runtime");
    let textures = dir.join("assets/minecraft/textures");
    let blocks = textures.join("block");
    let items = textures.join("item");
    std::fs::create_dir_all(&blocks).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    let crop = [150, 36, 19, 255];
    let stew = [194, 142, 61, 255];
    std::fs::write(blocks.join("red_mushroom.png"), solid_png(16, 16, crop)).unwrap();
    std::fs::write(items.join("mushroom_stew.png"), solid_png(16, 16, stew)).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert_eq!(pack.tile(TILE_RED_MUSHROOM).unwrap().pixel(8, 8), crop);
    assert_eq!(pack.tile(TILE_MUSHROOM_STEW).unwrap().pixel(8, 8), stew);
    assert_eq!(pack.item_icon("ensopado de cogumelos").unwrap().pixel(8, 8), stew);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bussola_importa_serie_local_completa_e_rejeita_serie_parcial() {
    use jogo_voxel::compass::{tile, FRAMES};
    let dir = temp_dir("bussola_runtime");
    let items = dir.join("assets/minecraft/textures/item");
    std::fs::create_dir_all(&items).unwrap();
    for i in 0..FRAMES {
        std::fs::write(items.join(format!("compass_{i:02}.png")), solid_png(16, 16, [i, 42, 76, 255])).unwrap();
    }
    let pack = load_from_path(&dir).unwrap();
    for i in 0..FRAMES {
        assert_eq!(pack.tile(tile(i)).unwrap().pixel(8, 8), [(i+16)%32, 42, 76, 255]);
    }
    std::fs::remove_file(items.join("compass_31.png")).unwrap();
    let pack = load_from_path(&dir).unwrap();
    assert!((0..FRAMES).all(|i| pack.tile(tile(i)).is_none()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn agua_local_preserva_32_quadros_e_nao_troca_atlas_legado() {
    let dir = temp_dir("agua-anim");
    let blocks = dir.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&blocks).unwrap();
    let strip = |flow| encode_png_rgba(4,128,|x,y| {
        let frame=(y/4) as u8;
        [50+frame*3,80+(y%4) as u8*7,if flow {195+x as u8} else {160+x as u8},170+frame]
    },&[0]);
    std::fs::write(blocks.join("water_flow.png"),strip(true)).unwrap();
    std::fs::write(blocks.join("water_still.png"),strip(false)).unwrap();
    let pack = jogo_voxel::texpack::load_from_path(&dir).unwrap();
    let mut atlas = tex::generate_atlas();
    assert_eq!(atlas.len(), (tex::atlas_layers()*tex::TILE_SIZE*tex::TILE_SIZE*4) as usize);
    let before = atlas.clone();
    jogo_voxel::texpack::apply_pack_to_atlas(&pack,&mut atlas);
    let stride = (tex::TILE_SIZE*tex::TILE_SIZE*4) as usize;
    assert_eq!(&before[..tex::TILE_WATER as usize*stride],&atlas[..tex::TILE_WATER as usize*stride]);
    for base in [tex::TILE_WATER_FLOW_BASE,tex::TILE_WATER_STILL_BASE] {
        for frame in 0..32 {
            let a = (base+frame) as usize*stride;
            assert_eq!(atlas[a+3],170+frame as u8);
            assert_ne!(&atlas[a..a+stride],&before[a..a+stride]);
        }
    }
    let flow = tex::TILE_WATER_FLOW_BASE as usize*stride;
    let still = tex::TILE_WATER_STILL_BASE as usize*stride;
    assert_ne!(&atlas[flow..flow+stride],&atlas[still..still+stride]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn faces_estendidas_alteram_so_os_proprios_slots() {
    let dir = temp_dir("atlas-faces-estendidas");
    let blocks = dir.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&blocks).unwrap();
    let colors = [[23, 55, 98, 255], [32, 75, 17, 255]];
    for (file,color) in [("smoker_side.png",colors[0]),("smoker_top.png",colors[1])] {
        std::fs::write(blocks.join(file),solid_png(16,16,color)).unwrap();
    }
    let pack=load_from_path(&dir).unwrap();
    let previous=generate_atlas();
    let mut atlas=previous.clone();
    assert_eq!(apply_pack_to_atlas(&pack,&mut atlas),4);
    let size=(TILE_SIZE*TILE_SIZE*4) as usize;
    let mut changed=0;
    for (i,(now,old)) in atlas.chunks_exact(size).zip(previous.chunks_exact(size)).enumerate() {
        match i as u16 {
            tex::TILE_SMOKER_SIDE | tex::TILE_SMOKER_FRONT => { assert!(now.chunks_exact(4).all(|p|p==colors[0])); changed+=1; }
            tex::TILE_SMOKER_TOP | tex::TILE_SMOKER_BOTTOM => { assert!(now.chunks_exact(4).all(|p|p==colors[1])); changed+=1; }
            _ => assert_eq!(now,old,"reserva ou camada não relacionada alterada em {i}"),
        }
    }
    assert_eq!(changed,4);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn padrao_b_carrega_java_local_sem_exigir_1211_e_preserva_os_controles() {
    use jogo_voxel::texpack::load_preferred;
    let root = temp_dir("instalacao-java");
    let versions = root.join("versions");
    let old = versions.join("1.21.1").join("1.21.1.jar");
    let actual = versions.join("1.21.8").join("1.21.8.jar");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::create_dir_all(actual.parent().unwrap()).unwrap();
    std::fs::write(&old, b"nao e um JAR").unwrap();
    let names = ["stone", "dirt", "grass_block_top", "grass_block_side", "sand",
                 "gravel", "oak_log", "oak_leaves", "water_still"]
        .map(|n| format!("assets/minecraft/textures/block/{n}.png"));
    let entries: Vec<_> = names.iter().map(|n| (n.as_str(), 0, PNG_RGBA.to_vec())).collect();
    std::fs::write(&actual, encode_zip(&entries)).unwrap();

    let roots = std::slice::from_ref(&root);
    let pack = load_preferred(None, &[], None, roots).unwrap().unwrap();
    assert_eq!(pack.report.source, actual.display().to_string());
    let mut atlas = generate_atlas();
    let initial = atlas.clone();
    apply_pack_to_atlas(&pack, &mut atlas);
    let bytes_per_tile = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let start = tex::TILE_STONE as usize * bytes_per_tile;
    assert_ne!(&atlas[start..start + bytes_per_tile], &initial[start..start + bytes_per_tile]);
    assert_eq!(atlas.len(), initial.len());

    assert!(load_preferred(Some("off"), &[], Some(&actual), roots).unwrap().is_none());
    assert!(load_preferred(None, &[], None, &[]).unwrap().is_none());
    let loose = root.join("pacote solto");
    std::fs::create_dir_all(&loose).unwrap();
    let zip = loose.join("textures.zip");
    std::fs::write(&zip, encode_zip(&entries[..1])).unwrap();
    let dirs = std::slice::from_ref(&loose);
    let pack = load_preferred(None, dirs, None, roots).unwrap().unwrap();
    assert_eq!(pack.report.source, zip.display().to_string());
    let pack = load_preferred(actual.to_str(), dirs, None, roots).unwrap().unwrap();
    assert_eq!(pack.report.source, actual.display().to_string());
    let pack = load_preferred(None, &[], Some(&actual), &[]).unwrap().unwrap();
    assert_eq!(pack.report.source, actual.display().to_string());
    // Um ZIP solto não passa por cima da escolha explícita do lançador.
    let pack = load_preferred(None, dirs, Some(&actual), &[]).unwrap().unwrap();
    assert_eq!(pack.report.source, actual.display().to_string());
    // TEXTURAS_MINECRAFT explícito ainda é decisão do jogador.
    let pack = load_preferred(zip.to_str(), dirs, Some(&actual), &[]).unwrap().unwrap();
    assert_eq!(pack.report.source, zip.display().to_string());
    std::fs::write(&old, encode_zip(&entries[..1])).unwrap();
    let pack = load_preferred(None, &[], None, roots).unwrap().unwrap();
    assert_eq!(pack.report.source, actual.display().to_string());

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn hud_java_barra_seletor_e_trilho_usam_assets_locais() {
    let dir = temp_dir("hud-barra-java");
    let jar = dir.join("HUD.jar");
    let bar = "assets/minecraft/textures/gui/sprites/hud/hotbar.png";
    let selector = "assets/minecraft/textures/gui/sprites/hud/hotbar_selection.png";
    let rail = "assets/minecraft/textures/block/rail.png";
    let gradient = |x, y| if x == 0 { [0, 0, 0, 0] } else if y > 18 {
        [19, 23, 27, 162]
    } else { [21, 25, 102, 255] };
    std::fs::write(&jar, encode_zip(&[
        (bar, 0, encode_png_rgba(182, 22, gradient, &[0])),
        (selector, 0, solid_png(24, 23, [170, 185, 200, 200])),
        (rail, 0, PNG_RGBA.to_vec()),
    ])).unwrap();
    let pack = load_from_path(&jar).unwrap();
    assert!(pack.item_icon("trilho").is_some());
    let hud = pack.hud();
    let baked = hud.hotbar.as_ref().unwrap();
    assert_eq!((baked.width, baked.height), (182, 22));
    assert_eq!(baked.rects.len(), 2);
    let selected = hud.hotbar_selection.as_ref().unwrap();
    assert_eq!((selected.width, selected.height), (24, 23));
    assert_eq!(selected.rects.len(), 1);
    let mut image = vec![[0; 4]; 182 * 22];
    for rect in &baked.rects {
        let [x0,y0,x1,y1] = rect.xyxy;
        for y in y0..y1 {
            for x in x0..x1 {
                assert_eq!(image[(y*182+x) as usize], [0;4]);
                image[(y*182+x) as usize] = rect.color;
            }
        }
    }
    for y in 0..22 {
        for x in 0..182 {
            assert_eq!(image[(y*182+x) as usize], gradient(x,y));
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inventario_java_recorta_o_painel_e_carrega_silhuetas_sem_asset_embutido() {
    let dir = temp_dir("hud-inventario-java");
    let base = dir.join("assets/minecraft/textures");
    std::fs::create_dir_all(base.join("gui/container")).unwrap();
    std::fs::create_dir_all(base.join("item")).unwrap();
    std::fs::write(base.join("gui/container/inventory.png"), solid_png(256, 256, [140, 128, 88, 255])).unwrap();
    std::fs::write(base.join("item/empty_armor_slot_shield.png"), solid_png(16, 16, [0, 12, 23, 255])).unwrap();
    let pack = load_from_path(&dir).unwrap();
    let panel = pack.hud().inventory_panel.as_ref().unwrap();
    assert_eq!((panel.width, panel.height), (176, 166));
    assert_eq!(panel.rects.len(), 1);
    assert_eq!(panel.rects[0].xyxy, [0, 0, 176, 166]);
    assert_eq!(panel.rects[0].color, [140, 128, 88, 255]);
    assert!(pack.hud().equipment_placeholders[0].is_none());
    assert!(pack.hud().equipment_placeholders[4].is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inventario_java_slots_da_textura_e_clique_coincidem() {
    use jogo_voxel::hud::{inventory_hit_test, java_inventory_layout, UiHit};
    for (w, h) in [(1280, 720), (1920, 1080), (3440, 1440), (650, 900)] {
        let l = java_inventory_layout(w, h);
        let center = |r: (f32, f32, f32, f32)| ((r.0+r.2)/2., (r.1+r.3)/2.);
        let sx = (l.panel.2 - l.panel.0) / 176.;
        let sy = (l.panel.3 - l.panel.1) / 166.;
        let at = |x: f32, y: f32| (l.panel.0 + x*sx, l.panel.3 - y*sy);
        assert_eq!(inventory_hit_test(&l, at(106., 26.)), Some(UiHit::Craft(0)));
        assert_eq!(inventory_hit_test(&l, at(162., 36.)), Some(UiHit::Output));
        assert_eq!(inventory_hit_test(&l, at(50., 34.)), None);
        assert_eq!(inventory_hit_test(&l, at(25., 91.)), None);
        for (i, rect) in l.inventory.iter().enumerate() {
            assert_eq!(inventory_hit_test(&l, center(*rect)), Some(UiHit::Inventory(i)));
            let size_px = ((rect.2 - rect.0)*w as f32 - (rect.3 - rect.1)*h as f32).abs();
            assert!(size_px < 0.001);
        }
        for (i, rect) in l.equipment.unwrap().into_iter().enumerate() {
            assert_eq!(inventory_hit_test(&l, center(rect)),
                Some(if i < 4 { UiHit::Armor(i) } else { UiHit::Offhand }));
        }
    }
}

#[test]
fn inventario_usa_fonte_local_e_cubo_separado_sem_mudar_os_icones_da_barra() {
    let dir = temp_dir("inventario-arte");
    let jar = dir.join("arte-local.jar");
    let glyph = encode_png_rgba(128,128,|x,y| {
        if x%8<5 && y%8<7 {[255;4]} else {[0;4]}
    }, &[0]);
    std::fs::write(&jar, encode_zip(&[
        ("assets/minecraft/font/include/default.json",0,
            br#"{"providers":[{"type":"bitmap","file":"minecraft:font/ascii.png","chars":["\u00e7\u00e3\u00e1\u00f3\u00e9"]}]}"#.to_vec()),
        ("assets/minecraft/textures/font/ascii.png",0,glyph),
        ("assets/minecraft/textures/block/sand.png",0,solid_png(16,16,[210,165,120,255])),
        ("assets/minecraft/textures/item/stick.png",0,PNG_RGBA.to_vec()),
    ])).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let font = &pack.hud().inventory_font;
    assert!("Fabricação0123456789".chars().all(|ch| font.contains_key(&ch)));
    assert!("Baú".chars().any(|ch| !font.contains_key(&ch))); // sem um glifo inventado para ú
    assert!("Derretimento rápido: é só começar".chars().all(|ch| font.contains_key(&ch)));
    assert_eq!(font[&' '].width,3);
    assert!(font[&' '].rects.is_empty());
    assert_eq!(font[&'ç'].width,5);
    assert_eq!(font[&'1'].height,8);
    let sand = pack.inventory_icon("areia").unwrap();
    assert_ne!(sand,pack.item_icon("areia").unwrap());
    assert_eq!((sand.width,sand.height),(16,16));
    assert_eq!(sand.pixel(8,2),[210,165,120,255]);
    assert_eq!(sand.pixel(0,0),[0;4]);
    assert_eq!(pack.inventory_icon("graveto"),pack.item_icon("graveto"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inventario_assa_o_modelo_local_herdado_e_mantem_o_icone_da_barra() {
    let dir = temp_dir("modelo-inventario");
    let jar = dir.join("modelos-locais.jar");
    let model = |s: &str| s.as_bytes().to_vec();
    let panel = ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[100;4]));
    let log = ("assets/minecraft/textures/block/oak_log.png",0,solid_png(16,16,[233,80,25,255]));
    let top = ("assets/minecraft/textures/block/oak_log_top.png",0,
        encode_png_rgba(16,16,|x,y| [40+x as u8,115+y as u8,200,255], &[0]));
    let sources = [
        panel,log,top,
        ("assets/minecraft/models/item/oak_log.json",0,model(r#"{"parent":"minecraft:block/oak_log"}"#)),
        ("assets/minecraft/models/block/oak_log.json",0,model(
            r##"{"parent":"block/test_column","textures":{"side":"minecraft:block/oak_log","end":"minecraft:block/oak_log_top"}}"##)),
        ("assets/minecraft/models/block/test_column.json",0,model(r##"
            {"parent":"block/test_gui","textures":{"bark":"#side","cap":"#end"},
             "elements":[{"from":[3,0,3],"to":[13,16,13],"shade":false,"faces":{
               "north":{"texture":"#bark"},"south":{"texture":"#bark"},
               "east":{"texture":"#bark"},"west":{"texture":"#bark"},
               "up":{"texture":"#cap","uv":[3,4,13,13],"rotation":90}
             }}]}
        "##)),
        ("assets/minecraft/models/block/test_gui.json",0,model(
            r#"{"display":{"gui":{"rotation":[30,225,0],"translation":[0,1,0],"scale":[0.625,0.625,0.625]}}}"#)),
        ("assets/minecraft/models/item/oak_fence.json",0,model(r#"{"parent":"block/../../nope"}"#)),
    ];
    std::fs::write(&jar,encode_zip(&sources)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    assert_eq!(pack.report.inventory_models_loaded,1);
    let sprite = pack.inventory_model_sprite("tronco").unwrap();
    assert_eq!((sprite.width,sprite.height),(32,32));
    assert!(sprite.rects.iter().any(|r| r.color == [233,80,25,255]));
    let caps: Vec<_> = sprite.rects.iter().filter(|r| r.color[2] == 200).collect();
    assert!(!caps.is_empty());
    assert!(caps.iter().all(|r| (43..53).contains(&r.color[0]) && (119..128).contains(&r.color[1])));
    assert!(sprite.rects.iter().map(|r|r.xyxy[2]-r.xyxy[0]).max().unwrap() < 20);
    assert_eq!(pack.item_icon("tronco").unwrap().width,16);
    assert!(pack.inventory_model_sprite("cerca de carvalho").is_none());
    let without_models = dir.join("somente_png.jar");
    std::fs::write(&without_models,encode_zip(&sources[..3])).unwrap();
    let texture_only = load_from_path(&without_models).unwrap();
    assert_eq!(texture_only.item_icon("tronco"),pack.item_icon("tronco"));
    assert_eq!(texture_only.inventory_model_sprite("tronco").unwrap().width,16);
    assert!(texture_only.report.inventory_placement_icons > 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn catalogo_criativo_desenha_purpur_e_vidro_locais_sem_substituir_barra() {
    use jogo_voxel::hud::{build_creative_ui_with_pack, creative_layout, SlotView};
    let dir = temp_dir("criativo-modelo");
    let jar = dir.join("pack-criativo.jar");
    let bytes = |s: &str| s.as_bytes().to_vec();
    let panel = ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[100;4]));
    let shade = [13,77,219,255];
    let glass = [211,38,207,105];
    let cube = r##"{"display":{"gui":{"rotation":[30,225,0],"scale":[0.625,0.625,0.625]}},
        "elements":[{"from":[0,0,0],"to":[16,16,16],"shade":false,
        "faces":{"north":{"texture":"#all"},"east":{"texture":"#all"},"up":{"texture":"#all"}}}]}"##;
    let sources = [
        panel,
        ("assets/minecraft/textures/block/purpur_block.png",0,solid_png(16,16,shade)),
        ("assets/minecraft/textures/block/magenta_stained_glass.png",0,solid_png(16,16,glass)),
        ("assets/minecraft/items/purpur_block.json",0,bytes(
            r#"{"model":{"type":"minecraft:model","model":"minecraft:block/purpur_block"}}"#)),
        ("assets/minecraft/models/item/magenta_stained_glass.json",0,bytes(
            r#"{"parent":"minecraft:block/magenta_stained_glass"}"#)),
        ("assets/minecraft/models/block/purpur_block.json",0,bytes(
            r#"{"parent":"block/test_cube","textures":{"all":"block/purpur_block"}}"#)),
        ("assets/minecraft/models/block/magenta_stained_glass.json",0,bytes(
            r#"{"parent":"block/test_cube","textures":{"all":"block/magenta_stained_glass"}}"#)),
        ("assets/minecraft/models/block/test_cube.json",0,bytes(cube)),
    ];
    std::fs::write(&jar,encode_zip(&sources)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    assert_eq!(pack.report.inventory_models_loaded,2);
    assert!(pack.report.inventory_models_missing.contains(&"cama"));
    assert!(pack.creative_model_sprite("vidro magenta").unwrap().rects.iter().any(|r| r.color == glass));
    assert!(pack.item_icon("bloco de purpur").is_none());
    let aspect = 16./9.;
    let layout = creative_layout(aspect);
    let purpur = SlotView { name:Some("bloco de purpur"), count:64, color:Some([0.3,0.5,0.4,1.]),
        ..SlotView::default() };
    let catalog = [purpur;45];
    let inventory = [purpur;36];
    let vertices = build_creative_ui_with_pack(aspect,&layout,&catalog,&inventory,Some(purpur),
        (0.9,0.9),"",false,0,1,None,Some(&pack));
    let color = shade.map(|v| v as f32/255.);
    let has_model = |rect: (f32,f32,f32,f32)| vertices.iter().any(|v| v.color == color
        && v.position[0]>rect.0 && v.position[0]<rect.2 && v.position[1]>rect.1 && v.position[1]<rect.3);
    assert!(has_model(layout.catalog[0]));
    assert!(has_model(layout.inventory[0]));
    assert!(has_model((0.86,0.84,0.94,0.96)));
    assert!(vertices.len()<262144);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn catalogo_do_nether_e_materiais_usa_assets_locais_inclusive_itens_especiais() {
    use jogo_voxel::hud::{build_creative_ui_with_pack, creative_catalog, creative_layout, IconKind, SlotView};
    let dir = temp_dir("criativo-itens");
    let jar = dir.join("pack-criativo.jar");
    let bytes = |s: &str| s.as_bytes().to_vec();
    let rod = [203,131,49,255];
    let fungus = [141,32,9,255];
    let needle = [67,219,36,255];
    let boat = [94,92,39,255];
    let bowl = [177,115,28,255];
    let oxide = [165,63,21,255];
    let sources = vec![
        ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[100;4])),
        ("assets/minecraft/models/item/handheld_rod.json",0,bytes(r#"{"parent":"minecraft:item/generated"}"#)),
        ("assets/minecraft/models/item/generated.json",0,bytes(r#"{"parent":"builtin/generated"}"#)),
        ("assets/minecraft/models/item/fishing_rod.json",0,bytes(
            r#"{"parent":"minecraft:item/handheld_rod","textures":{"layer0":"minecraft:item/fishing_rod"}}"#)),
        ("assets/minecraft/textures/item/fishing_rod.png",0,solid_png(16,16,rod)),
        ("assets/minecraft/models/item/crimson_fungus.json",0,bytes(
            r#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:block/crimson_fungus"}}"#)),
        ("assets/minecraft/textures/block/crimson_fungus.png",0,solid_png(16,16,fungus)),
        ("assets/minecraft/items/compass.json",0,bytes(
            r#"{"model":{"type":"minecraft:range_dispatch","property":"minecraft:compass"}}"#)),
        ("assets/minecraft/textures/item/oak_boat.png",0,solid_png(16,16,boat)),
        ("assets/minecraft/textures/item/bowl.png",0,solid_png(16,16,bowl)),
        ("assets/minecraft/textures/item/raw_copper.png",0,solid_png(16,16,oxide)),
        ("assets/minecraft/textures/entity/chest/normal.png",0,solid_png(64,64,[208,99,41,255])),
        ("assets/minecraft/textures/entity/bed/red.png",0,solid_png(64,64,[190,21,18,255])),
        ("assets/minecraft/textures/entity/shield_base_nopattern.png",0,solid_png(64,64,[118,78,39,255])),
    ];
    let compass_paths: Vec<_> = (0..32)
        .map(|i| format!("assets/minecraft/textures/item/compass_{i:02}.png")).collect();
    let mut sources = sources;
    sources.extend(compass_paths.iter().enumerate().map(|(i,path)| {
        let color = if i==23 { needle } else { [i as u8,41,86,255] };
        (path.as_str(),0,solid_png(16,16,color))
    }));
    std::fs::write(&jar,encode_zip(&sources)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let registry = jogo_voxel::item::ItemRegistry::new();
    let catalog = creative_catalog(&registry);
    let page = &catalog[45..90];
    let aspect = 16./9.;
    let layout = creative_layout(aspect);
    let slots: Vec<_> = page.iter().map(|id| {
        let def = registry.get(*id).unwrap();
        // A casca do jogo envia a fase em tile e não envia nome para a bússola.
        if *id == jogo_voxel::item::ITEM_COMPASS {
            SlotView { color:Some([0.82,0.86,0.88,1.]), count:1, tile:7,
                icon:IconKind::Compass, ..SlotView::default() }
        } else {
            SlotView { name:Some(def.name), color:Some([0.2,0.4,0.6,1.]), count:def.max_stack,
                ..SlotView::default() }
        }
    }).collect();
    let v = build_creative_ui_with_pack(aspect,&layout,&slots,&[SlotView::default();36],None,
        (0.,0.),"",false,1,3,None,Some(&pack));

    for (name, pixel) in [
        ("fungo infernal",fungus), ("bussola",needle), ("barco de carvalho",boat),
        ("tigela",bowl), ("cobre bruto",oxide),
    ] {
        let i = slots.iter().position(|slot| slot.name==Some(name)
            || (name=="bussola" && slot.icon==IconKind::Compass)).expect(name);
        let (x0,y0,x1,y1) = layout.catalog[i];
        let expected = pixel.map(|value| f32::from(value)/255.);
        assert!(v.iter().any(|v| v.color==expected && v.position[0]>x0
            && v.position[0]<x1 && v.position[1]>y0 && v.position[1]<y1),"{name}");
    }
    for (name, original) in [("bau",208),("cama",190),("escudo",118)] {
        let mesh = pack.creative_model_sprite(name).expect(name);
        let reds = mesh.rects.iter().map(|r| r.color[0]).collect::<std::collections::HashSet<_>>();
        assert!(reds.len()>=2 && reds.iter().all(|r| *r<=original),"{name}: {reds:?}");
    }
    assert!(pack.creative_model_sprite("vara de pesca").unwrap().rects.iter().any(|r| r.color==rod));
    // O HUD de jogo não recebe as imagens especiais nem redireciona itens existentes.
    assert!(pack.item_icon("escudo").is_none());
    assert_eq!(pack.inventory_compass_sprite(7).unwrap().rects[0].color,needle);
    assert_ne!(pack.inventory_compass_sprite(8).unwrap().rects[0].color,needle);
    assert_eq!(pack.item_icon("vara de pesca").unwrap().pixel(4,4),rod);
    assert!(v.len()<262144);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn retrato_do_inventario_usa_skin_local_e_segue_o_mouse_sem_invadir_a_grade() {
    use jogo_voxel::hud::{build_java_inventory_ui_with_pack, java_inventory_layout, SlotView};
    let dir = temp_dir("retrato-inventario");
    let jar = dir.join("local.jar");
    let colors = [202,37,173,255];
    let panel = ("assets/minecraft/textures/gui/container/inventory.png",0,
        solid_png(256,256,[100,100,100,255]));
    let skin = ("assets/minecraft/textures/entity/player/wide/steve.png",0,
        solid_png(64,64,colors));
    std::fs::write(&jar, encode_zip(&[panel.clone(),skin])).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let portrait = pack.hud().inventory_portrait.as_ref().expect("skin local lida");
    assert_eq!(portrait.sprite(0.,0.).height,70);
    assert_ne!(portrait.sprite(-2.,0.).rects,portrait.sprite(2.,0.).rects);
    assert_ne!(portrait.sprite(0.,-2.).rects,portrait.sprite(0.,2.).rects);
    assert_eq!(portrait.sprite(f32::NAN,0.).rects, portrait.sprite(0.,0.).rects);
    for (w,h) in [(1280,720),(400,300),(360,150)] {
        let layout = java_inventory_layout(w,h);
        let aspect = w as f32/h as f32;
        let (l,b,r,t) = layout.panel;
        let dx = (r-l)/176.;
        let dy = (t-b)/166.;
        let v = build_java_inventory_ui_with_pack(aspect,&layout,&[SlotView::default();36],
            &[SlotView::default();4],SlotView::default(),&[SlotView::default();5],
            None,(0.,0.),&pack).unwrap();
        let character: Vec<_> = v.iter().filter(|v| v.color[2] > 2.*v.color[1]).collect();
        assert!(character.len() > 60);
        assert!(character.iter().all(|v| {
            v.position[0]>=l+26.*dx-0.0001 && v.position[0]<=l+75.*dx+0.0001
                && v.position[1]>=t-78.*dy-0.0001 && v.position[1]<=t-8.*dy+0.0001
        }));
        assert!(v.len()<20000);
    }
    std::fs::write(&jar, encode_zip(&[panel])).unwrap();
    assert!(load_from_path(&jar).unwrap().hud().inventory_portrait.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn livro_de_receitas_le_painel_local_e_preserva_icones() {
    use jogo_voxel::hud::{java_inventory_layout, SlotView, recipe_book::*};
    let dir=temp_dir("painel-livro");
    let jar=dir.join("instalacao.jar");
    let local=[19,62,124,255];
    let icon=[241,72,35,255];
    let selected=[32,218,150,255];
    let filter=[138,27,195,255];
    let sources=[
        ("assets/minecraft/textures/gui/recipe_book.png",0,solid_png(256,256,local)),
        ("assets/minecraft/textures/gui/sprites/recipe_book/button.png",0,solid_png(20,18,icon)),
        ("assets/minecraft/textures/gui/sprites/recipe_book/tab_selected.png",0,solid_png(25,26,selected)),
        ("assets/minecraft/textures/gui/sprites/recipe_book/filter_enabled.png",0,solid_png(24,18,filter)),
    ];
    std::fs::write(&jar,encode_zip(&sources)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let (_,book)=recipe_book_layout(1280,&java_inventory_layout(1280,720),true);
    let mut v=vec![];
    push_book_toggle(&mut v,&book,16./9.,&pack);
    push_book_panel(&mut v,&book,16./9.,&pack,&[SlotView::default();3],0,2,(0.,0.),None,None,"",false);
    push_book_tabs(&mut v,&book,16./9.,&pack,[SlotView::default();5],None);
    for color in [local,icon,selected,filter] {
        assert!(v.iter().any(|v|v.color==color.map(|v|f32::from(v)/255.)));
    }
    assert!(v.len()<12000);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn painel_bancada_java_alinha_grade_3x3_sem_adicionar_retrato_ou_equipamento() {
    use jogo_voxel::hud::{build_java_inventory_ui_with_pack,java_crafting_layout,java_inventory_layout,inventory_hit_test,UiHit,SlotView};
    let dir=temp_dir("painel-bancada");
    let jar=dir.join("local.jar");
    let color=[232,29,62,255];
    let panel=("assets/minecraft/textures/gui/container/crafting_table.png",0,solid_png(256,256,color));
    std::fs::write(&jar,encode_zip(&[panel])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let layout=java_crafting_layout(1280,720);
    let center=|(l,b,r,t):(f32,f32,f32,f32)|((l+r)/2.,(b+t)/2.);
    assert_eq!(layout.craft.len(),9);
    assert!(layout.equipment.is_none());
    for (i,rect) in layout.craft.iter().enumerate() {
        assert_eq!(inventory_hit_test(&layout,center(*rect)),Some(UiHit::Craft(i)));
    }
    assert_eq!(inventory_hit_test(&layout,center(layout.output)),Some(UiHit::Output));
    assert_eq!(layout.inventory,java_inventory_layout(1280,720).inventory);
    let v=build_java_inventory_ui_with_pack(16./9.,&layout,&[SlotView::default();36],
        &[SlotView::default();9],SlotView::default(),&[SlotView::default();5],None,(0.8,0.8),&pack).unwrap();
    assert!(v.iter().any(|v|v.color==color.map(|v|f32::from(v)/255.)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn retrato_usa_camadas_ferro_locais_so_nas_pecas_equipadas() {
    use jogo_voxel::hud::{build_java_inventory_ui_with_pack, java_inventory_layout, SlotView};
    let dir=temp_dir("retrato-iron");
    let jar=dir.join("instalacao.jar");
    let files=[
        ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[100,100,100,255])),
        ("assets/minecraft/textures/entity/player/wide/steve.png",0,solid_png(64,64,[68,123,69,255])),
        ("assets/minecraft/textures/models/armor/iron_layer_1.png",0,solid_png(64,32,[244,19,12,255])),
        ("assets/minecraft/textures/entity/equipment/humanoid_leggings/iron.png",0,
            solid_png(64,32,[13,17,237,255])),
    ];
    std::fs::write(&jar,encode_zip(&files)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let layout=java_inventory_layout(1280,720);
    let mut eq=[SlotView::default();5];
    let render=|eq:&[SlotView;5]|build_java_inventory_ui_with_pack(16./9.,&layout,
        &[SlotView::default();36],&[SlotView::default();4],SlotView::default(),eq,None,(0.2,0.05),&pack).unwrap();
    let colors=|v:&[jogo_voxel::hud::HudVertex]| (
        v.iter().any(|v|v.color[0]>0.20 && v.color[0]>4.*v.color[1]),
        v.iter().any(|v|v.color[2]>0.20 && v.color[2]>4.*v.color[1]));
    assert_eq!(colors(&render(&eq)),(false,false));
    eq[0]=SlotView { name:Some("capacete de ferro"),color:Some([0.65,0.65,0.65,1.]),..Default::default() };
    assert_eq!(colors(&render(&eq)),(true,false));
    eq[2]=SlotView { name:Some("calca de ferro"),color:Some([0.65,0.65,0.65,1.]),..Default::default() };
    assert_eq!(colors(&render(&eq)),(true,true));
    eq[0]=SlotView::default();
    assert_eq!(colors(&render(&eq)),(false,true));
    let p=pack.hud().inventory_portrait.as_ref().unwrap();
    assert_ne!(p.iron_sprite(-2.,0.,2).unwrap().rects,p.iron_sprite(2.,0.,2).unwrap().rects);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fornalha_e_defumador_reusam_paineis_e_recortam_progresso_no_sentido_certo() {
    use jogo_voxel::furnace::FurnaceKind;
    use jogo_voxel::hud::{build_java_furnace_ui,java_furnace_layout,furnace_hit_test,FurnaceHit,SlotView};
    let dir=temp_dir("forno-java");
    let jar=dir.join("pack.jar");
    let oven=[77,45,27,255];
    let smoker=[49,35,74,255];
    let flame=[241,83,12,255];
    let arrow=[25,202,233,255];
    let entries=[
        ("assets/minecraft/textures/gui/container/furnace.png",0,solid_png(256,256,oven)),
        ("assets/minecraft/textures/gui/container/smoker.png",0,solid_png(256,256,smoker)),
        ("assets/minecraft/textures/gui/sprites/container/furnace/lit_progress.png",0,solid_png(14,14,flame)),
        ("assets/minecraft/textures/gui/sprites/container/furnace/burn_progress.png",0,solid_png(24,16,arrow)),
    ];
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let l=java_furnace_layout(1280,720);
    let center=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)*0.5,(y0+y1)*0.5);
    for (r,hit) in [(l.input,FurnaceHit::Input),(l.fuel,FurnaceHit::Fuel),(l.output,FurnaceHit::Output),
        (l.inventory[0],FurnaceHit::Inventory(0))]
    {
        assert_eq!(furnace_hit_test(&l,center(r)),Some(hit));
    }
    let item=SlotView::default();
    let view=|kind,burn,cook|build_java_furnace_ui(16./9.,&l,&[item;36],item,item,item,burn,cook,None,(0.9,0.9),&pack,kind).unwrap();
    let colors=|c:[u8;4]|c.map(|c|f32::from(c)/255.);
    let v=view(FurnaceKind::Furnace,0.5,0.5);
    assert!(v.iter().any(|x|x.color==colors(oven)));
    let flame_vertices:Vec<_>=v.iter().filter(|x|x.color==colors(flame)).collect();
    let arrow_vertices:Vec<_>=v.iter().filter(|x|x.color==colors(arrow)).collect();
    assert!(!flame_vertices.is_empty() && !arrow_vertices.is_empty());
    assert!(flame_vertices.iter().all(|x|x.position[1]>=l.flame.1-0.0001
        && x.position[1]<=(l.flame.1+l.flame.3)*0.5+0.0001));
    assert!(arrow_vertices.iter().all(|x|x.position[0]>=l.arrow.0-0.0001
        && x.position[0]<=(l.arrow.0+l.arrow.2)*0.5+0.0001));
    let v=view(FurnaceKind::Smoker,0.,0.);
    assert!(v.iter().any(|x|x.color==colors(smoker)));
    assert!(!v.iter().any(|x|x.color==colors(oven)||x.color==colors(flame)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn paineis_do_bau_java_recosturam_o_atlas_e_alinham_27_e_54_slots() {
    use jogo_voxel::hud::{build_java_chest_ui,java_chest_layout,chest_hit_test,ChestHit,SlotView};
    let dir=temp_dir("bau-painel-local");
    let jar=dir.join("pack.jar");
    let top=[93,76,32,255];
    let bottom=[33,89,162,255];
    let atlas=encode_png_rgba(256,256,|_,y| if y<126 { top } else { bottom },&[0]);
    std::fs::write(&jar,encode_zip(&[("assets/minecraft/textures/gui/container/generic_54.png",0,atlas)])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let item=SlotView::default();
    for (double,len,height) in [(false,27,168),(true,54,222)] {
        let l=java_chest_layout(1280,720,double);
        let art=pack.hud().chest_panels[usize::from(double)].as_ref().unwrap();
        assert_eq!((l.chest_len,art.height),(len,height));
        for (i,&(x0,y0,x1,y1)) in l.chest[..len].iter().enumerate() {
            assert_eq!(chest_hit_test(&l,((x0+x1)*0.5,(y0+y1)*0.5)),Some(ChestHit::Chest(i)));
        }
        for (i,&(x0,y0,x1,y1)) in l.inventory.iter().enumerate() {
            assert_eq!(chest_hit_test(&l,((x0+x1)*0.5,(y0+y1)*0.5)),Some(ChestHit::Inventory(i)));
        }
        let vertices=build_java_chest_ui(16./9.,&l,&[item;54],&[item;36],None,(0.9,0.9),&pack).unwrap();
        let seam=l.panel.3-(l.panel.3-l.panel.1)*(height-97) as f32/height as f32;
        let p=top.map(|v|f32::from(v)/255.);
        let q=bottom.map(|v|f32::from(v)/255.);
        assert!(vertices.iter().any(|v|v.color==p && v.position[1]>seam));
        assert!(vertices.iter().any(|v|v.color==q && v.position[1]<seam));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tooltip_do_item_cabe_nos_cantos_e_some_ao_arrastar() {
    use jogo_voxel::hud::{java_tooltip_rect,java_inventory_layout,build_java_inventory_ui_with_pack,SlotView};
    for mouse in [(0.99,0.99),(-0.99,-0.99),(0.,0.)] {
        let r=java_tooltip_rect(mouse,(0.012,0.017),200.).unwrap();
        assert!(r.0>=-1. && r.1>=-1. && r.2<=1. && r.3<=1.);
    }
    assert!(java_tooltip_rect((f32::NAN,0.),(0.01,0.02),15.).is_none());
    let dir=temp_dir("tooltip-item");
    let jar=dir.join("pack.jar");
    std::fs::write(&jar,encode_zip(&[("assets/minecraft/textures/gui/container/inventory.png",0,
        solid_png(256,256,[101,101,101,255]))])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let mut slots=[SlotView::default();36];
    slots[0]=SlotView { name:Some("graveto"),color:Some([0.6,0.5,0.4,1.]),count:3,..Default::default() };
    let layout=java_inventory_layout(1280,720);
    let (l,b,r,t)=layout.inventory[0];
    let mouse=((l+r)*0.5,(b+t)*0.5);
    let draw=|items:&[SlotView;36],cursor|build_java_inventory_ui_with_pack(16./9.,&layout,items,&[SlotView::default();4],
        SlotView::default(),&[SlotView::default();5],cursor,mouse,&pack).unwrap();
    let color=[0.23,0.09,0.34,1.];
    let normal=draw(&slots,None);
    assert!(normal.iter().any(|v|v.color==color));
    assert!(!draw(&slots,Some(slots[0])).iter().any(|v|v.color==color));
    let span=|vertices:&[jogo_voxel::hud::HudVertex]| {
        let xs=vertices.iter().filter(|v|v.color==color).map(|v|v.position[0]);
        xs.clone().fold(f32::NEG_INFINITY,f32::max)-xs.fold(f32::INFINITY,f32::min)
    };
    slots[0].custom_name=jogo_voxel::item::ItemName::new("Graveto de teste longo");
    assert!(span(&draw(&slots,None)) > span(&normal));
    slots[0].enchantments.set(jogo_voxel::enchant::Enchantment::Protection,2);
    let glyph=[0.68,0.68,0.68,1.];
    assert!(draw(&slots,None).iter().any(|v|v.color==glyph));
    assert!(!draw(&slots,Some(slots[0])).iter().any(|v|v.color==glyph));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn painel_da_bigorna_usa_arte_local_e_slots_correspondentes() {
    use jogo_voxel::hud::{anvil_hit_test, build_java_anvil_ui, java_anvil_layout, AnvilHit, SlotView};
    let dir = temp_dir("bigorna-painel-local");
    let jar = dir.join("pack.jar");
    let panel = [94,74,151,255];
    let field = [84,132,240,255];
    let error = [240,38,22,255];
    let entries = [
        ("assets/minecraft/textures/gui/container/anvil.png",0,solid_png(256,256,panel)),
        ("assets/minecraft/textures/gui/sprites/container/anvil/text_field.png",0,solid_png(110,16,field)),
        ("assets/minecraft/textures/gui/sprites/container/anvil/error.png",0,solid_png(28,21,error)),
    ];
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let empty = SlotView::default();
    let item = SlotView { color: Some([0.7,0.7,0.7,1.]), name:Some("espada de ferro"), ..empty };
    for (w,h) in [(1280,720),(640,960),(320,200)] {
        let l = java_anvil_layout(w,h);
        let center = |r:(f32,f32,f32,f32)| ((r.0+r.2)*0.5,(r.1+r.3)*0.5);
        for (r,hit) in [(l.left,AnvilHit::Left),(l.right,AnvilHit::Right),(l.output,AnvilHit::Output),
            (l.inventory[0],AnvilHit::Inventory(0)),(l.inventory[35],AnvilHit::Inventory(35))]
        {
            assert_eq!(anvil_hit_test(&l,center(r)),Some(hit));
            assert!(((r.2-r.0)*w as f32 - (r.3-r.1)*h as f32).abs() < 0.0001);
        }
        assert_eq!(anvil_hit_test(&l,center(l.name_field)),None);
        let ui = |out| build_java_anvil_ui(w as f32/h as f32,&l,&[empty;36],item,
            empty,out,"Elo",None,false,true,None,(0.99,0.99),&pack).unwrap();
        let colors = |c:[u8;4]| c.map(|v|f32::from(v)/255.);
        let invalid = ui(empty);
        assert!(invalid.iter().any(|v|v.color==colors(panel)));
        assert!(invalid.iter().any(|v|v.color==colors(field)));
        assert!(invalid.iter().any(|v|v.color==colors(error)));
        assert!(!ui(item).iter().any(|v|v.color==colors(error)));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn encantamento_java_alinha_opcoes_e_seleciona_os_tres_estados_da_arte() {
    use jogo_voxel::hud::{build_java_enchant_ui,enchant_hit_test,java_enchant_layout,
        EnchantHit,EnchantOptionView,SlotView};
    let dir=temp_dir("encantamento-painel-local");
    let jar=dir.join("pack.jar");
    let panel=[37,83,99,255];
    let disabled=[83,51,29,255];
    let enabled=[154,101,63,255];
    let hover=[193,157,112,255];
    let entries=[
        ("assets/minecraft/textures/gui/container/enchanting_table.png",0,solid_png(256,256,panel)),
        ("assets/minecraft/textures/gui/sprites/container/enchanting_table/enchantment_slot_disabled.png",0,solid_png(108,19,disabled)),
        ("assets/minecraft/textures/gui/sprites/container/enchanting_table/enchantment_slot.png",0,solid_png(108,19,enabled)),
        ("assets/minecraft/textures/gui/sprites/container/enchanting_table/enchantment_slot_highlighted.png",0,solid_png(108,19,hover)),
    ];
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    for (w,h) in [(1280,720),(540,900),(320,200)] {
        let l=java_enchant_layout(w,h);
        let mid=|r:(f32,f32,f32,f32)| ((r.0+r.2)/2.,(r.1+r.3)/2.);
        for (i,rect) in l.options.into_iter().enumerate() {
            assert_eq!(enchant_hit_test(&l,mid(rect)),Some(EnchantHit::Option(i)));
        }
        for (rect,expected) in [(l.item,EnchantHit::Item),(l.lapis,EnchantHit::Lapis),
            (l.inventory[0],EnchantHit::Inventory(0)),(l.inventory[35],EnchantHit::Inventory(35))]
        {
            assert_eq!(enchant_hit_test(&l,mid(rect)),Some(expected));
        }
        let opt=|affordable| Some(EnchantOptionView { label:"Afiada I".to_owned(),requirement:5,cost:1,affordable });
        let options=[opt(true),opt(true),opt(false)];
        let empty=SlotView::default();
        let v=build_java_enchant_ui(w as f32/h as f32,&l,&[empty;36],empty,empty,&options,None,mid(l.options[0]),&pack).unwrap();
        let colors=|c:[u8;4]| c.map(|v| f32::from(v)/255.);
        for c in [panel,disabled,enabled,hover] {
            assert!(v.iter().any(|x| x.color==colors(c)));
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn suporte_java_alinha_as_garrafas_e_desenha_progresso_de_cima_para_baixo() {
    use jogo_voxel::hud::{build_java_brewing_ui,brewing_hit_test,java_brewing_layout,BrewingHit,SlotView};
    let dir=temp_dir("suporte-painel-local");
    let jar=dir.join("pack.jar");
    let panel=[51,72,96,255];
    let progress=[211,224,217,255];
    let fuel=[224,111,24,255];
    let bubbles=[95,181,213,255];
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/gui/container/brewing_stand.png",0,solid_png(256,256,panel)),
        ("assets/minecraft/textures/gui/sprites/container/brewing_stand/brew_progress.png",0,solid_png(9,28,progress)),
        ("assets/minecraft/textures/gui/sprites/container/brewing_stand/fuel_length.png",0,solid_png(18,5,fuel)),
        ("assets/minecraft/textures/gui/sprites/container/brewing_stand/bubbles.png",0,solid_png(12,29,bubbles)),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let l=java_brewing_layout(1280,720);
    let center=|r:(f32,f32,f32,f32)| ((r.0+r.2)*0.5,(r.1+r.3)*0.5);
    for (r,hit) in [(l.ingredient,BrewingHit::Ingredient),(l.fuel,BrewingHit::Fuel),
        (l.inventory[35],BrewingHit::Inventory(35))]
    {
        assert_eq!(brewing_hit_test(&l,center(r)),Some(hit));
    }
    for (i,r) in l.bottles.iter().enumerate() {
        assert_eq!(brewing_hit_test(&l,center(*r)),Some(BrewingHit::Bottle(i)));
    }
    assert!(l.bottles[1].1<l.bottles[0].1);
    assert_eq!(l.bottles[2].1,l.bottles[0].1);
    let empty=SlotView::default();
    let draw=|ratio,remaining,n| build_java_brewing_ui(16./9.,&l,&[empty;36],empty,empty,
        [empty;3],ratio,remaining,n,None,(0.99,0.99),&pack).unwrap();
    let rgba=|c:[u8;4]| c.map(|n| f32::from(n)/255.);
    let live=draw(0.5,10.,10);
    for c in [panel,fuel,bubbles,progress] {
        assert!(live.iter().any(|v|v.color==rgba(c)));
    }
    let lowest=live.iter().filter(|v|v.color==rgba(progress))
        .map(|v|v.position[1]).reduce(f32::min).unwrap();
    assert!((lowest-(l.progress.1+l.progress.3)*0.5).abs()<0.0001);
    assert!(draw(0.,0.,0).iter().all(|v|![rgba(progress),rgba(fuel),rgba(bubbles)].contains(&v.color)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn icones_do_end_usam_folhas_locais_no_criativo_sem_trocar_a_barra() {
    use jogo_voxel::{
        hud::{build_creative_ui_with_pack, creative_catalog, creative_layout, SlotView},
        item::{ItemRegistry, ITEM_DRAGON_BREATH, ITEM_DRAGON_HEAD, ITEM_ENDER_CHEST, ITEM_SHULKER_BOX},
    };
    let dir = temp_dir("criativo-end-icones");
    let jar = dir.join("end-local.jar");
    // Cada fonte própria tem um canal de cor identificável; o renderer
    // sombreia as faces 3D, então os canais puros sobrevivem à projeção.
    let bottle = [199, 0, 177, 255];
    let head = [0, 0, 247, 255];
    let ender = [0, 240, 0, 255];
    let chest = [242, 0, 0, 255];
    let files = [
        ("assets/minecraft/textures/gui/container/inventory.png", 0, solid_png(256, 256, [90; 4])),
        ("assets/minecraft/textures/item/dragon_breath.png", 0, solid_png(16, 16, bottle)),
        ("assets/minecraft/textures/entity/enderdragon/dragon.png", 0, solid_png(256, 256, head)),
        ("assets/minecraft/textures/entity/chest/ender.png", 0, solid_png(64, 64, ender)),
        ("assets/minecraft/textures/entity/chest/normal.png", 0, solid_png(64, 64, chest)),
    ];
    std::fs::write(&jar, encode_zip(&files)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let registry = ItemRegistry::new();
    let ids = creative_catalog(&registry);
    assert!(!ids.contains(&ITEM_SHULKER_BOX)); // a caixa requer identidade, não nasce deste menu.
    let sentinels = [ITEM_DRAGON_BREATH, ITEM_DRAGON_HEAD, ITEM_ENDER_CHEST];
    assert!(sentinels.iter().all(|id| ids.contains(id)));
    let slots = sentinels.map(|id| {
        let item = registry.get(id).unwrap();
        SlotView { name: Some(item.name), count: 1, color: Some([0.4, 0.3, 0.2, 1.]),
            ..SlotView::default() }
    });
    let aspect = 16. / 9.;
    let layout = creative_layout(aspect);
    let vertices = build_creative_ui_with_pack(aspect, &layout, &slots, &[SlotView::default(); 36],
        None, (0., 0.), "", false, 0, 1, None, Some(&pack));
    let predicates: [fn([f32; 4]) -> bool; 3] = [
        |c| c == [199. / 255., 0., 177. / 255., 1.],
        |c| c[2] > 0.35 && c[0] == 0. && c[1] == 0. && c[3] == 1.,
        |c| c[1] > 0.35 && c[0] == 0. && c[2] == 0. && c[3] == 1.,
    ];
    for (i, pred) in predicates.into_iter().enumerate() {
        let name = slots[i].name.unwrap();
        assert!(pack.inventory_model_sprite(name).is_some(), "{name}: sem ícone local no inventário");
        let (x0, y0, x1, y1) = layout.catalog[i];
        assert!(vertices.iter().any(|v| pred(v.color) && v.position[0] > x0
            && v.position[0] < x1 && v.position[1] > y0 && v.position[1] < y1), "{name}");
    }
    assert!(pack.item_icon("bafo de dragão").is_none());
    assert!(pack.item_icon("cabeça de dragão").is_none());
    assert_eq!(pack.item_icon("baú do Ender").unwrap().pixel(5, 5), ender);
    assert_eq!(pack.item_icon("bau").unwrap().pixel(5, 5), chest);

    // Sem o PNG local, a UI continua usando o fallback anterior.
    std::fs::write(&jar, encode_zip(&files[..1])).unwrap();
    let empty = load_from_path(&jar).unwrap();
    for slot in slots {
        assert!(empty.inventory_model_sprite(slot.name.unwrap()).is_none());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn trocas_mantem_o_sprite_atual_nos_slots_e_no_mouse_sem_tocar_a_barra() {
    use jogo_voxel::hud::{build_trade_ui_with_pack, trade_layout, SlotView, TradeOfferView};
    let dir = temp_dir("trocas-icones-local");
    let marks = [211, 13, 177, 255];
    let jar = dir.join("local.jar");
    let data = encode_zip(&[
        ("assets/minecraft/textures/gui/container/inventory.png", 0, solid_png(256, 256, [91; 4])),
        ("assets/minecraft/textures/item/dragon_breath.png", 0, solid_png(16, 16, marks)),
    ]);
    std::fs::write(&jar, data).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let view = SlotView { name: Some("bafo de dragão"), count: 1, color: Some([0.2, 0.5, 0.4, 1.]), ..SlotView::default() };
    let offers = [TradeOfferView {
        cost: view, result: view, label:"Teste".into(), uses: 0, max_uses: 4, locked: false, affordable: true,
    }];
    let aspect = 16. / 9.;
    let layout = trade_layout(aspect);
    let mut inv = [SlotView::default(); 36];
    inv[3] = view;
    let mouse = (0.87, 0.84);
    let build = |p| build_trade_ui_with_pack(aspect, &layout, "Trocas", "", &offers, &inv, Some(view), mouse, p);
    let v = build(Some(&pack));
    let c = marks.map(|x| x as f32 / 255.);
    let has = |(x0,y0,x1,y1): (f32,f32,f32,f32)| v.iter().any(|v| v.color == c
        && v.position[0] > x0 && v.position[0] < x1 && v.position[1] > y0 && v.position[1] < y1);
    assert!(has(layout.cost[0]));
    assert!(has(layout.result[0]));
    assert!(has(layout.inventory[3]));
    assert!(has((0.84, 0.79, 0.90, 0.89)));
    assert!(build(None).iter().all(|v| v.color != c));
    assert!(pack.item_icon("bafo de dragão").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn merchant_scroll_local_art_baked_at_load_and_fallback(){
    use jogo_voxel::hud::{build_merchant_ui_with_pack,trade_layout,TradeSlotsView,SlotView};
    let dir=temp_dir("local-comercio-scroll");let jar=dir.join("local.jar");
    let enabled=[121,17,231,255];let disabled=[92,41,165,255];
    let files=[
        ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[91;4])),
        ("assets/minecraft/textures/gui/sprites/container/villager/scroller.png",0,solid_png(12,54,enabled)),
        ("assets/minecraft/textures/gui/sprites/container/villager/scroller_disabled.png",0,solid_png(6,27,disabled)),
    ];
    std::fs::write(&jar,encode_zip(&files)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    for sprite in &pack.hud().merchant_scroller{
        let sprite=sprite.as_ref().unwrap();assert_eq!((sprite.width,sprite.height),(6,27));
    }
    let layout=trade_layout(16./9.);let t=layout.scroll_track;
    let build=|p,total,offset|build_merchant_ui_with_pack(16./9.,&layout,"Trocas","",&[],&[SlotView::default();36],
        None,(0.,0.),p,TradeSlotsView{offer_total:total,scroll_offset:offset,..Default::default()});
    for (total,offset,color) in [(2,0,disabled),(10,3,enabled)]{
        let vertices=build(Some(&pack),total,offset);
        let c=color.map(|x|x as f32/255.);
        let matching:Vec<_>=vertices.iter().filter(|v|v.color==c).collect();
        assert!(!matching.is_empty());
        assert!(matching.iter().all(|v|v.position[0]>=t.0-0.0001&&v.position[0]<=t.2+0.0001
            &&v.position[1]>=t.1-0.0001&&v.position[1]<=t.3+0.0001));
        assert!(build(None,total,offset).iter().all(|v|v.color!=c));
    }
    std::fs::write(&jar,encode_zip(&files[..1])).unwrap();
    let absent=load_from_path(&jar).unwrap();assert!(absent.hud().merchant_scroller.iter().all(Option::is_none));
    std::fs::remove_dir_all(dir).unwrap();
    println!("MERCHANT_SCROLL_LOCAL_ART_OK loaded=2 enabled=1 disabled=1 missing=1");
}

#[test]
fn criativo_audita_todos_os_ids_e_resolve_modelos_sem_painel_pessoal() {
    use jogo_voxel::{
        hud::creative_catalog,
        item::{ItemRegistry, ITEM_BOW, ITEM_DRAGON_BREATH},
        texpack::CreativeIconArt::{LocalLegacy, LocalSprite, Procedural, TechCraft},
    };
    let dir = temp_dir("criativo-auditoria");
    let jar = dir.join("modelos-modernos-sem-painel.jar");
    let model = |s: &str| s.as_bytes().to_vec();
    let idle = [5, 180, 204, 255];
    let held = [200, 70, 20, 255];
    let files = [
        ("assets/minecraft/items/bow.json",0,model(r#"{"model":{"type":"minecraft:select",
            "property":"minecraft:display_context","fallback":{"type":"minecraft:model","model":"minecraft:item/held"},
            "cases":[{"when":["gui","ground"],"model":{"type":"minecraft:condition","property":"minecraft:using_item",
            "on_true":{"type":"minecraft:model","model":"minecraft:item/held"},
            "on_false":{"type":"minecraft:model","model":"minecraft:item/idle"}}}]}}"#)),
        ("assets/minecraft/models/item/generated.json",0,model(r#"{"parent":"builtin/generated"}"#)),
        ("assets/minecraft/models/item/held.json",0,model(r#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/held"}}"#)),
        ("assets/minecraft/models/item/idle.json",0,model(r#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/idle"}}"#)),
        ("assets/minecraft/textures/item/held.png",0,solid_png(16,16,held)),
        ("assets/minecraft/textures/item/idle.png",0,solid_png(16,16,idle)),
        ("assets/minecraft/textures/item/potion.png",0,solid_png(16,16,[0,0,0,0])),
        ("assets/minecraft/textures/item/splash_potion.png",0,solid_png(16,16,[0,0,0,0])),
        ("assets/minecraft/textures/item/lingering_potion.png",0,solid_png(16,16,[0,0,0,0])),
        ("assets/minecraft/textures/item/potion_overlay.png",0,solid_png(16,16,[255;4])),
        ("assets/minecraft/textures/block/sand.png",0,solid_png(16,16,[187,159,70,255])),
    ];
    std::fs::write(&jar,encode_zip(&files)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let registry = ItemRegistry::new();
    let catalog = creative_catalog(&registry);
    let audit = &pack.report.creative_icons;
    assert!(pack.hud().inventory_panel.is_none());
    assert_eq!(audit.iter().map(|entry| entry.id).collect::<Vec<_>>(), catalog);
    assert_eq!(audit.iter().find(|e| e.id == ITEM_BOW).unwrap().art, LocalSprite);
    assert_eq!(audit.iter().find(|e| e.id == ITEM_DRAGON_BREATH).unwrap().art, Procedural);
    assert!(audit.iter().any(|e| e.name == "areia" && e.art == LocalLegacy));
    assert!(audit.iter().any(|e| e.name == "gerador a carvao" && e.art == TechCraft));
    let bow = pack.creative_model_sprite("arco").unwrap();
    assert!(bow.rects.iter().all(|r| r.color == idle));
    assert!(pack.item_icon("arco").is_none(), "a barra continua no caminho anterior");
    let potions: Vec<_> = audit.iter().filter(|e| jogo_voxel::alchemy::is_potion(e.id)).collect();
    assert!(potions.len() > 50);
    assert!(potions.iter().all(|e| e.art == LocalSprite));
    assert_ne!(pack.creative_model_sprite("pocao de cura").unwrap().rects,
        pack.creative_model_sprite("pocao de velocidade").unwrap().rects);
    std::fs::remove_dir_all(dir).unwrap();
}


#[test]
fn modelos_e_atlas_concordam_nas_texturas_locais_adicionais() {
    use jogo_voxel::texpack::tile_for_texture_path;
    let root = temp_dir("textura-bijecao");
    let selected = [
        (tex::TILE_LADDER, "block/ladder"),
        (tex::TILE_PUMPKIN_TOP, "block/pumpkin_top"),
        (tex::TILE_DARK_OAK_LOG_TOP, "block/dark_oak_log_top"),
        (tex::TILE_DARK_OAK_LEAVES, "block/dark_oak_leaves"),
        (tex::TILE_POWERED_RAIL_ON, "block/powered_rail_on"),
    ];
    for &(id, reference) in &selected {
        assert_eq!(tile_for_texture_path(reference), Some(id));
        let file = root.join(format!("assets/minecraft/textures/{reference}.png"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, PNG_RGBA).unwrap();
    }
    let pack = load_from_path(&root).unwrap();
    let atlas_before = generate_atlas();
    let mut atlas = atlas_before.clone();
    apply_pack_to_atlas(&pack, &mut atlas);
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    for (id, key) in selected {
        let at = id as usize * bytes;
        assert_ne!(&atlas[at..at+bytes], &atlas_before[at..at+bytes], "{key}");
        assert_eq!(&atlas[at..at+4], &pack.tile(id).unwrap().pixel(0,0), "{key}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn png_de_blocos_preserva_forma_no_inventario_e_criativo_sem_mudar_barra() {
    use jogo_voxel::hud::{build_creative_ui_with_pack,build_java_inventory_ui_with_pack,
        creative_layout, java_inventory_layout,SlotView};
    let dir=temp_dir("formas-inventario");
    let jar=dir.join("sem-modelos.zip");
    let solid=|rgba| solid_png(16,16,rgba);
    let textures=[
        ("assets/minecraft/textures/gui/container/inventory.png",0,solid_png(256,256,[100;4])),
        ("assets/minecraft/textures/block/oak_planks.png",0,solid([29,234,73,255])),
        ("assets/minecraft/textures/block/cobblestone.png",0,solid([36,49,220,255])),
        ("assets/minecraft/textures/block/smooth_stone.png",0,solid([222,53,36,255])),
        ("assets/minecraft/textures/block/cauldron_side.png",0,solid([32,47,199,255])),
        ("assets/minecraft/textures/block/cauldron_top.png",0,solid([31,133,245,255])),
        ("assets/minecraft/textures/block/lantern.png",0,solid([235,211,47,255])),
        ("assets/minecraft/textures/block/glass.png",0,solid([235,47,211,177])),
        ("assets/minecraft/textures/block/grass_block_top.png",0,solid([255;4])),
        ("assets/minecraft/textures/block/grass_block_side.png",0,solid([139,88,59,255])),
        ("assets/minecraft/textures/block/grass_block_side_overlay.png",0,
            encode_png_rgba(16,16,|_,y| if y<3 {[255;4]} else {[0;4]}, &[0])),
    ];
    std::fs::write(&jar,encode_zip(&textures)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let height=|name| {
        let sprite=pack.inventory_model_sprite(name).unwrap();
        let min=sprite.rects.iter().map(|r|r.xyxy[1]).min().unwrap();
        let max=sprite.rects.iter().map(|r|r.xyxy[3]).max().unwrap();
        max-min
    };
    assert!(pack.report.inventory_placement_icons >= 10);
    let slab=pack.inventory_model_sprite("laje de madeira").unwrap();
    let stair=pack.inventory_model_sprite("escada de madeira").unwrap();
    assert_eq!(slab.width,16);
    assert_eq!(stair.width,16);
    assert!(height("escada de madeira")>height("laje de madeira"));
    assert_eq!(pack.item_icon("laje de madeira"),pack.item_icon("escada de madeira"),
        "somente o inventário/criativo mudou");
    let names=["tabuas","laje de madeira","escada de madeira","escada de pedra",
        "laje de pedra","cerca de carvalho","portao de carvalho","muro de pedregulho",
        "caldeirao","lanterna","vidro","bloco de grama"];
    for name in names { assert!(pack.creative_model_sprite(name).is_some(),"{name}"); }
    let pack_sprite=pack.inventory_model_sprite("vidro").unwrap();
    assert!(pack_sprite.rects.iter().any(|r| (1..255).contains(&r.color[3])));
    let grass=pack.inventory_model_sprite("bloco de grama").unwrap();
    assert!(grass.rects.iter().any(|r| r.color[1]>r.color[0] && r.color[1]>r.color[2]));
    assert!(grass.rects.iter().any(|r| r.color[0]>r.color[1] && r.color[1]>r.color[2]));
    let aspect=16./9.;
    let creative_layout=creative_layout(aspect);
    let inv_layout=java_inventory_layout(1280,720);
    let mut slots=[SlotView::default();36];
    slots[0]=SlotView {name:Some("escada de madeira"),color:Some([0.;4]),count:1,..SlotView::default()};
    let creative=build_creative_ui_with_pack(aspect,&creative_layout,&slots[..1],&slots,
        None,(0.,0.),"",false,0,1,None,Some(&pack));
    let inv=build_java_inventory_ui_with_pack(aspect,&inv_layout,&slots,&[SlotView::default();4],
        SlotView::default(),&[SlotView::default();5],None,(0.,0.),&pack).unwrap();
    for vertices in [creative,inv] {
        assert!(vertices.iter().any(|v| v.color[1]>0.55 && v.color[1]>v.color[0]*2.
            && v.color[1]>v.color[2]*2.));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn inventario_prefere_item_moderno_e_usa_blockstate_quando_item_ausente() {
    let dir=temp_dir("fallback-estado-inventario");
    let path=dir.join("estado.jar");
    let data=|s:&str| s.as_bytes().to_vec();
    let geometry=r##"{"display":{"gui":{"rotation":[30,225,0],"scale":[0.625,0.625,0.625]}},
      "elements":[{"from":[1,0,1],"to":[15,12,15],"shade":false,
      "faces":{"east":{"texture":"#wall"},"west":{"texture":"#wall"},
      "north":{"texture":"#front"},"south":{"texture":"#front"},"up":{"texture":"#top","tintindex":0}}}]}"##;
    let textures=[
        ("assets/minecraft/textures/block/test_blue.png",0,solid_png(16,16,[10,22,241,255])),
        ("assets/minecraft/textures/block/test_red.png",0,solid_png(16,16,[236,38,13,255])),
        ("assets/minecraft/textures/block/test_top.png",0,solid_png(16,16,[255;4])),
        ("assets/minecraft/models/block/test_model.json",0,data(geometry)),
        ("assets/minecraft/blockstates/furnace.json",0,data(
          r#"{"variants":{"facing=north,lit=false":{"model":"minecraft:block/test_world"}}}"#)),
        ("assets/minecraft/models/block/test_world.json",0,data(
          r#"{"parent":"block/test_model","textures":{"front":"block/test_red","wall":"block/test_blue","top":"block/test_top"}}"#)),
        ("assets/minecraft/items/grass_block.json",0,data(
          r#"{"model":{"type":"minecraft:model","model":"minecraft:block/test_gui"}}"#)),
        ("assets/minecraft/models/block/test_gui.json",0,data(
          r#"{"parent":"block/test_model","textures":{"front":"block/test_blue","wall":"block/test_red","top":"block/test_top"}}"#)),
    ];
    std::fs::write(&path,encode_zip(&textures)).unwrap();
    let pack=load_from_path(&path).unwrap();
    let grass=pack.inventory_model_sprite("bloco de grama").unwrap();
    assert!(grass.rects.iter().any(|r| r.color == [0x91,0xbd,0x59,255]),
        "overlay do legado não pode interditar o modelo moderno da grama");
    let furnace=pack.inventory_model_sprite("fornalha").unwrap();
    assert_eq!(furnace.width,16);
    assert!(furnace.rects.iter().any(|r|r.color==[236,38,13,255]));
    assert!(furnace.rects.iter().any(|r|r.color==[10,22,241,255]));
    assert!(pack.report.inventory_placement_icons>0);
    assert!(pack.item_icon("fornalha").is_none(),"não alterar a barra");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn laje_de_pedra_importa_lateral_exata_sem_mudar_topo_nem_barra_rapida() {
    let root = temp_dir("laje-de-pedra-faces");
    let dir = root.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&dir).unwrap();
    let top = [22,49,224,255];
    let side = [228,41,18,255];
    std::fs::write(dir.join("smooth_stone.png"),solid_png(16,16,top)).unwrap();
    let legacy = load_from_path(&root).unwrap();
    let stride = (TILE_SIZE*TILE_SIZE*4) as usize;
    let span = |tile: u16| (usize::from(tile)*stride)..((usize::from(tile)+1)*stride);
    let mut without_side = generate_atlas();
    assert_eq!(&without_side[span(tex::TILE_SMOOTH_STONE_SLAB_SIDE)],
               &without_side[span(tex::TILE_SMOOTH_STONE)]);
    apply_pack_to_atlas(&legacy,&mut without_side);
    assert_eq!(&without_side[span(tex::TILE_SMOOTH_STONE_SLAB_SIDE)],
               &without_side[span(tex::TILE_SMOOTH_STONE)]);
    std::fs::write(dir.join("smooth_stone_slab_side.png"),solid_png(16,16,side)).unwrap();
    let pack = load_from_path(&root).unwrap();
    let mut atlas = generate_atlas();
    apply_pack_to_atlas(&pack,&mut atlas);
    assert_eq!(without_side.len(),atlas.len());
    for (i,(a,b)) in atlas.chunks_exact(stride).zip(without_side.chunks_exact(stride)).enumerate() {
        if i==usize::from(tex::TILE_SMOOTH_STONE_SLAB_SIDE) {
            assert!(a.chunks_exact(4).all(|p|p==side));
        } else {
            assert_eq!(a,b,"camada alheia {i} alterada");
        }
    }
    assert_eq!(pack.item_icon("laje de pedra"),legacy.item_icon("laje de pedra"));
    for sprite in [pack.inventory_model_sprite("laje de pedra"),pack.creative_model_sprite("laje de pedra")] {
        let sprite = sprite.unwrap();
        assert!(sprite.rects.iter().any(|r|r.color[0] > r.color[2].saturating_add(40)));
        assert!(sprite.rects.iter().any(|r|r.color[2] > r.color[0].saturating_add(40)));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn defumador_com_texturas_locais_sem_json_tem_frente_e_fundo_distintos() {
    let root=temp_dir("defumador-faces");
    let dir=root.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&dir).unwrap();
    let colors=[[241,27,14,255],[15,21,239,255],[22,235,19,255],[229,226,15,255]];
    for (name,color) in ["smoker_front","smoker_side","smoker_top","smoker_bottom"].into_iter().zip(colors) {
        std::fs::write(dir.join(format!("{name}.png")),solid_png(16,16,color)).unwrap();
    }
    let pack=load_from_path(&root).unwrap();
    let mut atlas=generate_atlas();
    apply_pack_to_atlas(&pack,&mut atlas);
    let stride=(TILE_SIZE*TILE_SIZE*4) as usize;
    for (tile,color) in [tex::TILE_SMOKER_FRONT,tex::TILE_SMOKER_SIDE,tex::TILE_SMOKER_TOP,tex::TILE_SMOKER_BOTTOM].into_iter().zip(colors) {
        let start=usize::from(tile)*stride;
        assert!(atlas[start..start+stride].chunks_exact(4).all(|p|p==color));
    }
    for icon in [pack.inventory_model_sprite("defumador"),pack.creative_model_sprite("defumador")] {
        let icon=icon.unwrap();
        assert!(icon.rects.iter().any(|r|r.color[0]>130 && r.color[1]<55 && r.color[2]<55));
        assert!(icon.rects.iter().any(|r|r.color[2]>130 && r.color[0]<55 && r.color[1]<55));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sprite_local_da_porta_dropada_nao_altera_as_duas_faces_colocadas() {
    let dir = temp_dir("porta-dropada-exata");
    let base = dir.join("assets/minecraft/textures/item");
    std::fs::create_dir_all(&base).unwrap();
    // Fixture de 2 cores com alfa; não usa imagem do Java.
    let asset = encode_png_rgba(16, 16,
        |x,_| if (5..11).contains(&x) { [35,140,209,255] } else { [0;4] }, &[0]);
    std::fs::write(base.join("oak_door.png"), asset).unwrap();
    let pack = load_from_path(&dir).unwrap();
    let before = generate_atlas();
    let mut atlas = before.clone();
    apply_pack_to_atlas(&pack,&mut atlas);
    let stride = (TILE_SIZE*TILE_SIZE*4) as usize;
    let a = usize::from(tex::TILE_OAK_DOOR_DROP)*stride;
    assert_eq!(before[a+3],0);
    assert_eq!(before[a+(TILE_SIZE as usize/2)*4+3],255);
    assert_eq!(&atlas[..a],&before[..a],"porta colocada e materiais alheios são intocados");
    assert_eq!(atlas[a+3],0);
    assert_eq!(&atlas[a+(TILE_SIZE as usize/2)*4..a+(TILE_SIZE as usize/2)*4+4], &[35,140,209,255]);
    assert!(pack.item_icon("porta de madeira").is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn atlas_le_frentes_acesas_locais_sem_sobrescrever_apagadas() {
    let root = temp_dir("fornos-acesos");
    let base = root.join("assets/minecraft/textures/block");
    std::fs::create_dir_all(&base).unwrap();
    let fixtures = [
        ("furnace_front", tex::TILE_FURNACE, [11,51,83,255]),
        ("furnace_front_on", tex::TILE_FURNACE_LIT, [229,53,14,255]),
        ("smoker_front", tex::TILE_SMOKER_FRONT, [24,69,66,255]),
        ("smoker_front_on", tex::TILE_SMOKER_LIT, [211,88,11,255]),
    ];
    for (name, _, color) in fixtures {
        let png = encode_png_rgba(16, 32, |_, y| if y < 16 {color} else {[3,4,5,255]}, &[0]);
        std::fs::write(base.join(format!("{name}.png")), png).unwrap();
    }
    let pack = load_from_path(&root).unwrap();
    let mut atlas = generate_atlas();
    apply_pack_to_atlas(&pack, &mut atlas);
    let stride = (TILE_SIZE*TILE_SIZE*4) as usize;
    for (_, tile, color) in fixtures {
        let start = usize::from(tile)*stride;
        assert!(atlas[start..start+stride].chunks_exact(4).all(|p| p == color));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn inventario_preserva_cores_do_modelo_moderno_e_distingue_caixa_de_casco() {
    let dir = temp_dir("inventario-tintas-caixa");
    let jar = dir.join("sintetico.jar");
    let files = [
        ("assets/minecraft/items/bow.json",0,br#"{"model":{"type":"minecraft:select","property":"minecraft:trim_material",
            "fallback":{"type":"minecraft:model","model":"minecraft:item/color_fixture","tints":[{"type":"minecraft:constant","value":16711680},{"type":"minecraft:dye","default":[0,1,0]}]}}}"#.to_vec()),
        ("assets/minecraft/models/item/generated.json",0,br#"{"parent":"builtin/generated"}"#.to_vec()),
        ("assets/minecraft/models/item/color_fixture.json",0,br#"{"parent":"item/generated","textures":{"layer0":"item/synthetic_base","layer1":"item/synthetic_overlay"}}"#.to_vec()),
        ("assets/minecraft/textures/item/synthetic_base.png",0,solid_png(16,16,[255;4])),
        ("assets/minecraft/textures/item/synthetic_overlay.png",0,
            encode_png_rgba(16,16,|x,_| if x<8 {[255;4]} else {[0;4]},&[0])),
        ("assets/minecraft/textures/entity/shulker/shulker.png",0,solid_png(64,64,[190,42,210,255])),
        ("assets/minecraft/textures/item/shulker_shell.png",0,solid_png(16,16,[15,211,75,255])),
    ];
    std::fs::write(&jar,encode_zip(&files)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let bow = pack.inventory_model_sprite("arco").unwrap();
    assert!(bow.rects.iter().any(|r| r.color == [255,0,0,255]));
    assert!(bow.rects.iter().any(|r| r.color == [0,255,0,255]));
    let box_icon = pack.inventory_model_sprite("caixa de shulker").unwrap();
    assert_eq!((box_icon.width,box_icon.height),(32,32));
    assert!(box_icon.rects.len()>5);
    assert!(box_icon.rects.iter().all(|r| r.color[2] > r.color[0] && r.color[0] > r.color[1]));
    assert!(pack.item_icon("caixa de shulker").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cranio_no_inventario_renderiza_topo_e_faces_da_folha_local() {
    let dir = temp_dir("cranio-menu");
    let jar = dir.join("sintetico.jar");
    let sheet = encode_png_rgba(64,32, |_,y|
        if y<8 {[221,52,19,255]} else {[20,62,222,255]}, &[0]);
    let files = [("assets/minecraft/textures/entity/skeleton/wither_skeleton.png",0,sheet)];
    std::fs::write(&jar,encode_zip(&files)).unwrap();
    let pack = load_from_path(&jar).unwrap();
    let skull = pack.inventory_model_sprite("cranio de wither").unwrap();
    assert!(skull.rects.iter().any(|r| r.color[0] > r.color[2]));
    assert!(skull.rects.iter().any(|r| r.color[2] > r.color[0]));
    assert_eq!(skull.width,32);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fome_hud_le_tres_sprites_do_jar_local() {
    let dir=temp_dir("hud-fome-local");
    let jar=dir.join("fome.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/gui/sprites/hud/food_empty_hunger.png",0,solid_png(9,9,[22,40,11,255])),
        ("assets/minecraft/textures/gui/sprites/hud/food_full_hunger.png",0,solid_png(9,9,[33,200,44,255])),
        ("assets/minecraft/textures/gui/sprites/hud/food_half_hunger.png",0,solid_png(9,9,[55,150,66,255])),
        ("assets/minecraft/textures/gui/sprites/hud/food_full.png",0,solid_png(9,9,[210,140,70,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let hud=pack.hud();
    assert_eq!(hud.food_hunger_container.as_ref().unwrap().pixel(0,0),[22,40,11,255]);
    assert_eq!(hud.food_hunger_full.as_ref().unwrap().pixel(0,0),[33,200,44,255]);
    assert_eq!(hud.food_hunger_half.as_ref().unwrap().pixel(0,0),[55,150,66,255]);
    assert_eq!(hud.food_full.as_ref().unwrap().pixel(0,0),[210,140,70,255]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("HUNGER_HUD_LOCAL_OK sprites=3 healthy_preserved=1");
}

#[test]
fn absorcao_hud_le_os_dois_sprites_do_cliente_java() {
    let dir=temp_dir("hud-absorcao-local");
    let jar=dir.join("absorcao.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/gui/sprites/hud/heart/absorbing_full.png",0,solid_png(9,9,[240,180,10,255])),
        ("assets/minecraft/textures/gui/sprites/hud/heart/absorbing_half.png",0,solid_png(9,9,[200,140,20,255])),
        ("assets/minecraft/textures/gui/sprites/hud/heart/full.png",0,solid_png(9,9,[220,30,40,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let hud=pack.hud();
    assert_eq!(hud.heart_absorbing_full.as_ref().unwrap().pixel(0,0),[240,180,10,255]);
    assert_eq!(hud.heart_absorbing_half.as_ref().unwrap().pixel(0,0),[200,140,20,255]);
    assert_eq!(hud.heart_full.as_ref().unwrap().pixel(0,0),[220,30,40,255]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("ABSORPTION_HUD_LOCAL_OK sprites=2 healthy_preserved=1");
}

#[test]
fn moldura_usa_sprite_fundo_e_betula_locais(){
    let dir=temp_dir("moldura-local");
    let jar=dir.join("frame.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/item_frame.png",0,solid_png(16,16,[201,180,90,255])),
        ("assets/minecraft/textures/block/item_frame.png",0,solid_png(16,16,[100,55,20,255])),
        ("assets/minecraft/textures/block/birch_planks.png",0,solid_png(16,16,[222,202,140,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("moldura de item").unwrap().pixel(0,0),[201,180,90,255]);
    assert_eq!(pack.tile(tex::TILE_ITEM_FRAME_BACK).unwrap().pixel(0,0),[100,55,20,255]);
    assert_eq!(pack.tile(tex::TILE_ITEM_FRAME_WOOD).unwrap().pixel(0,0),[222,202,140,255]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("GENERAL_FRAME_LOCAL_ART_OK item=1 back=1 wood=1");
}

#[test]
fn armadura_e_status_hud_le_os_sete_sprites_locais() {
    let dir=temp_dir("hud-armadura-vida-local");
    let jar=dir.join("status.jar");
    let base="assets/minecraft/textures/gui/sprites/hud/";
    let entries=[
        ("armor_empty", [40,41,42,255]),("armor_half",[110,111,112,255]),("armor_full",[220,221,222,255]),
        ("heart/poisoned_full",[60,140,20,255]),("heart/poisoned_half",[50,120,15,255]),
        ("heart/withered_full",[20,30,40,255]),("heart/withered_half",[25,35,45,255])
    ];
    let names:Vec<_>=entries.iter().map(|(n,_)|format!("{base}{n}.png")).collect();
    let packed:Vec<_>=names.iter().zip(entries).map(|(n,(_,c))|(n.as_str(),0,solid_png(9,9,c))).collect();
    std::fs::write(&jar,encode_zip(&packed)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let h=pack.hud();
    let found=[&h.armor_empty,&h.armor_half,&h.armor_full,&h.heart_poisoned_full,&h.heart_poisoned_half,&h.heart_withered_full,&h.heart_withered_half];
    for (sprite,(_,color)) in found.into_iter().zip(entries) {assert_eq!(sprite.as_ref().unwrap().pixel(0,0),color);}
    std::fs::remove_dir_all(dir).unwrap();
    println!("ARMOR_STATUS_LOCAL_OK sprites=7");
}

#[test]
fn lulas_e_tintas_importam_as_quatro_folhas_locais_sem_deslocar_moldura(){
    use jogo_voxel::mob_model::EntitySheet;
    let dir=temp_dir("lulas-local");
    let jar=dir.join("squid.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/ink_sac.png",0,solid_png(16,16,[12,44,66,255])),
        ("assets/minecraft/textures/item/glow_ink_sac.png",0,solid_png(16,16,[80,210,190,255])),
        ("assets/minecraft/textures/entity/squid/squid.png",0,solid_png(64,32,[8,60,110,255])),
        ("assets/minecraft/textures/entity/squid/glow_squid.png",0,solid_png(64,32,[25,215,177,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("bolsa de tinta").unwrap().pixel(0,0),[12,44,66,255]);
    assert_eq!(pack.item_icon("bolsa de tinta brilhante").unwrap().pixel(0,0),[80,210,190,255]);
    assert_eq!(pack.sheet(EntitySheet::Squid).unwrap().pixel(0,0),[8,60,110,255]);
    assert_eq!(pack.sheet(EntitySheet::GlowSquid).unwrap().pixel(0,0),[25,215,177,255]);
    assert_eq!(tex::TILE_INK_SAC,tex::TILE_ITEM_FRAME_WOOD+1);
    assert_eq!(EntitySheet::Squid.layer(),tex::TILE_GLOW_INK_SAC+1);
    assert_eq!(EntitySheet::GlowSquid.layer(),EntitySheet::Squid.layer()+1);
    std::fs::remove_dir_all(dir).unwrap();
    println!("SQUID_LOCAL_ART_OK sheets=2 icons=2 prior_layers=1");
}

#[test]
fn glow_frame_importa_fundo_e_icone_local_preservando_quadro_normal(){
    let dir=temp_dir("glow-frame-local");
    let jar=dir.join("glow-frame.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/glow_item_frame.png",0,solid_png(16,16,[78,213,160,255])),
        ("assets/minecraft/textures/block/glow_item_frame.png",0,solid_png(16,16,[34,150,88,255])),
        ("assets/minecraft/textures/block/item_frame.png",0,solid_png(16,16,[95,40,20,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("moldura brilhante").unwrap().pixel(0,0),[78,213,160,255]);
    assert_eq!(pack.tile(tex::TILE_GLOW_FRAME_BACK).unwrap().pixel(0,0),[34,150,88,255]);
    assert_eq!(pack.tile(tex::TILE_ITEM_FRAME_BACK).unwrap().pixel(0,0),[95,40,20,255]);
    assert_eq!(tex::TILE_GLOW_ITEM_FRAME,tex::TILE_GLOW_SQUID_SHEET+1);
    std::fs::remove_dir_all(dir).unwrap();
    println!("GLOW_FRAME_LOCAL_ART_OK glow_item=1 glow_back=1 ordinary_back=1");
}

#[test]
fn efeitos_hud_le_sprites_originais_em_runtime() {
    use jogo_voxel::alchemy::EffectKind;
    let dir=temp_dir("efeitos-local");
    let jar=dir.join("efeitos.jar");
    let mut entries:Vec<(String,u16,Vec<u8>)>=EffectKind::ALL.iter().enumerate().map(|(n,k)|
        (format!("assets/minecraft/textures/mob_effect/{}.png",k.asset_key()),0,solid_png(18,18,[n as u8+1,23,45,255]))).collect();
    for (name,w,h,red) in [
        ("hud/effect_background",24,24,61),
        ("container/inventory/effect_background_large",120,32,62),
        ("container/inventory/effect_background_small",32,32,63),
    ] {
        entries.push((format!("assets/minecraft/textures/gui/sprites/{name}.png"),0,solid_png(w,h,[red,1,2,255])));
    }
    let packed:Vec<_>=entries.iter().map(|(path,mode,bytes)|(path.as_str(),*mode,bytes.clone())).collect();
    std::fs::write(&jar,encode_zip(&packed)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let h=pack.hud();
    for (n,icon) in h.effect_icons.iter().enumerate() {
        let mesh=icon.as_ref().unwrap();
        assert_eq!((mesh.width,mesh.height),(18,18));
        assert_eq!(mesh.rects[0].color,[n as u8+1,23,45,255]);
    }
    assert_eq!(h.effect_hud_background.as_ref().unwrap().rects[0].color[0],61);
    assert_eq!(h.effect_inventory_large.as_ref().unwrap().rects[0].color[0],62);
    assert_eq!(h.effect_inventory_small.as_ref().unwrap().rects[0].color[0],63);
    std::fs::remove_dir_all(dir).unwrap();
    println!("EFFECT_LOCAL_ART_OK icons=19 backgrounds=3");
}

#[test]
fn placa_importa_modelo_e_icone_local_sem_alterar_camadas_antigas(){
    use jogo_voxel::mob_model::EntitySheet;
    let dir=temp_dir("placa-local");let jar=dir.join("sign.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/oak_sign.png",0,solid_png(16,16,[144,96,64,255])),
        ("assets/minecraft/textures/entity/signs/oak.png",0,solid_png(64,32,[200,155,91,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("placa de carvalho").unwrap().pixel(0,0),[144,96,64,255]);
    assert_eq!(pack.sheet(EntitySheet::SignOak).unwrap().pixel(0,0),[200,155,91,255]);
    assert_eq!(tex::TILE_OAK_SIGN,tex::TILE_GLOW_FRAME_BACK+1);
    assert_eq!(tex::TILE_COLORED_WOOL_FIRST,tex::TILE_OAK_SIGN_SHEET+1);
    assert_eq!(EntitySheet::SignOak.layer(),tex::TILE_OAK_SIGN+1);
    std::fs::remove_dir_all(dir).unwrap();
    println!("SIGN_LOCAL_ART_OK item=1 sheet=1 append=1");
}

#[test]
fn las_corantes_e_flor_amarela_tem_arte_local_distinta() {
    use jogo_voxel::dye_palette::DyeColor;
    let dir=temp_dir("paleta-local");
    let jar=dir.join("paleta.jar");
    let mut entries=Vec::new();
    for (i,c) in DyeColor::ALL.into_iter().enumerate(){
        let a=c.art();
        entries.push((format!("assets/minecraft/textures/block/{}.png",a.block_id),0u16,solid_png(16,16,[i as u8+1,44,55,255])));
        entries.push((format!("assets/minecraft/textures/item/{}.png",a.dye_id),0u16,solid_png(16,16,[i as u8+1,88,99,255])));
    }
    entries.push(("assets/minecraft/textures/block/dandelion.png".into(),0,solid_png(16,16,[255,200,0,255])));
    let packed:Vec<_>=entries.iter().map(|(p,m,b)|(p.as_str(),*m,b.clone())).collect();
    std::fs::write(&jar,encode_zip(&packed)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    for (i,c) in DyeColor::ALL.into_iter().enumerate(){
        assert_eq!(pack.tile(c.tile()).unwrap().pixel(0,0),[i as u8+1,44,55,255]);
        assert_eq!(pack.item_icon(c.art().dye_name).unwrap().pixel(0,0),[i as u8+1,88,99,255]);
    }
    assert_eq!(pack.tile(tex::TILE_DANDELION).unwrap().pixel(0,0),[255,200,0,255]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("DYE_LOCAL_ART_OK wool=16 dye=16 flower=1");
}

#[test]
fn abelhas_importam_folhas_e_mel_local(){
    use jogo_voxel::mob_model::EntitySheet;
    let dir=temp_dir("abelhas-local");let jar=dir.join("bee.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/entity/bee/bee.png",0,solid_png(64,64,[230,176,40,255])),
        ("assets/minecraft/textures/entity/bee/bee_nectar.png",0,solid_png(64,64,[200,180,20,255])),
        ("assets/minecraft/textures/entity/bee/bee_angry.png",0,solid_png(64,64,[220,140,40,255])),
        ("assets/minecraft/textures/entity/bee/bee_angry_nectar.png",0,solid_png(64,64,[221,130,40,255])),
        ("assets/minecraft/textures/block/bee_nest_front_honey.png",0,solid_png(16,16,[210,160,70,255])),
        ("assets/minecraft/textures/item/honeycomb.png",0,solid_png(16,16,[245,175,48,255])),
        ("assets/minecraft/textures/item/honey_bottle.png",0,solid_png(16,16,[170,90,30,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.sheet(EntitySheet::Bee).unwrap().pixel(0,0),[230,176,40,255]);
    assert_eq!(pack.sheet(EntitySheet::BeeNectar).unwrap().pixel(0,0),[200,180,20,255]);
    assert_eq!(pack.sheet(EntitySheet::BeeAngry).unwrap().pixel(0,0),[220,140,40,255]);
    assert_eq!(pack.sheet(EntitySheet::BeeAngryNectar).unwrap().pixel(0,0),[221,130,40,255]);
    assert_eq!(pack.tile(tex::TILE_BEE_NEST_FULL).unwrap().pixel(0,0),[210,160,70,255]);
    assert_eq!(pack.item_icon("favo de mel").unwrap().pixel(0,0),[245,175,48,255]);
    assert_eq!(pack.item_icon("garrafa de mel").unwrap().pixel(0,0),[170,90,30,255]);
    std::fs::remove_dir_all(dir).unwrap();
    println!("BEES_QA_LOCAL_ART_OK sheets=4 icons=2 honey_front=1");
}

#[test]
fn observador_usa_cinco_camadas_locais_distintas() {
    assert_eq!(tex::TILE_OBSERVER_FRONT,jogo_voxel::mob_model::EntitySheet::BeeAngryNectar.layer()+1);
    let dir=temp_dir("observador-local");let jar=dir.join("observer.jar");
    let paths=["assets/minecraft/textures/block/observer_front.png",
        "assets/minecraft/textures/block/observer_back.png",
        "assets/minecraft/textures/block/observer_back_on.png",
        "assets/minecraft/textures/block/observer_side.png",
        "assets/minecraft/textures/block/observer_top.png"];
    let entries:Vec<_>=paths.iter().enumerate().map(|(i,&p)|(p,0u16,solid_png(16,16,[11+i as u8,77,199,255]))).collect();
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    for (i,tile) in (tex::TILE_OBSERVER_FRONT..=tex::TILE_OBSERVER_TOP).enumerate(){
        assert_eq!(pack.tile(tile).unwrap().pixel(0,0),[11+i as u8,77,199,255]);
    }
    let atlas=tex::generate_atlas();
    assert_eq!(atlas.len(),(tex::atlas_layers()*tex::TILE_SIZE*tex::TILE_SIZE*4)as usize);
    std::fs::remove_dir_all(dir).unwrap();
    println!("OBSERVER_LOCAL_ART_OK tiles=5 distinct=5 atlas=1");
}

#[test]
fn painting_catalog_local_tag_assets_e_atlas_sem_copiar_arte(){
    let root=temp_dir("painting-local");let jar=root.join("painting.jar");
    std::fs::write(&jar,encode_zip(&[
        ("data/minecraft/tags/painting_variant/placeable.json",0,br##"{"values":["minecraft:wide","#minecraft:other"]}"##.to_vec()),
        ("data/minecraft/tags/painting_variant/other.json",0,br#"{"values":["minecraft:small"]}"#.to_vec()),
        ("data/minecraft/painting_variant/small.json",0,br#"{"width":1,"height":1,"asset_id":"minecraft:small"}"#.to_vec()),
        ("data/minecraft/painting_variant/wide.json",0,br#"{"width":2,"height":1,"asset_id":"minecraft:wide"}"#.to_vec()),
        ("data/minecraft/painting_variant/unplaced.json",0,br#"{"width":1,"height":1,"asset_id":"minecraft:bad"}"#.to_vec()),
        ("assets/minecraft/textures/painting/small.png",0,solid_png(16,16,[19,82,113,255])),
        ("assets/minecraft/textures/painting/wide.png",0,solid_png(32,16,[172,81,48,255])),
        ("assets/minecraft/textures/painting/back.png",0,solid_png(16,16,[111,72,41,255])),
        ("assets/minecraft/textures/item/painting.png",0,solid_png(16,16,[34,63,92,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.paintings.variants.len(),2);
    assert_eq!(pack.paintings.slot("small"),Some(tex::TILE_PAINTING_FIRST));
    assert_eq!(pack.paintings.slot("wide"),Some(tex::TILE_PAINTING_FIRST+1));
    assert_eq!(pack.paintings.slot("unplaced"),None);
    assert!(pack.paintings.images.is_empty(),"bake mantém só uma cópia da arte");
    assert_eq!(pack.tile(tex::TILE_PAINTING_FIRST).unwrap().pixel(0,0),[19,82,113,255]);
    assert_eq!(pack.tile(tex::TILE_PAINTING_FIRST+1).unwrap().pixel(0,0),[172,81,48,255]);
    assert_eq!(pack.tile(tex::TILE_PAINTING_BACK).unwrap().pixel(0,0),[111,72,41,255]);
    assert_eq!(pack.item_icon("quadro").unwrap().pixel(0,0),[34,63,92,255]);
    let mut atlas=tex::generate_atlas();
    let old=atlas[..tex::TILE_PAINTING_FIRST as usize*(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize].to_vec();
    jogo_voxel::texpack::apply_pack_to_atlas(&pack,&mut atlas);
    assert_eq!(&atlas[..old.len()],old.as_slice());
    let layer=tex::TILE_PAINTING_FIRST as usize*(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    assert_eq!(&atlas[layer..layer+4],&[19,82,113,255]);
    // Tag inválido, ciclo ou asset inseguro não vira acesso a disco.
    for json in [br##"{"values":["#minecraft:placeable"]}"##.as_slice(),br#"{"values":["minecraft:../bad"]}"#.as_slice()]{
        assert!(jogo_voxel::painting::bake_from_local(|p|p.ends_with("placeable.json").then(||json.to_vec())).is_err());
    }
    std::fs::remove_dir_all(root).unwrap();
    println!("PAINTING_LOCAL_ART_OK variants=2 tag=1 back=1 item=1 prior_layers=1 rejected=2");
}

#[test]
fn advancement_local_loader_separa_receitas_e_avancos(){
    use jogo_voxel::advancement::{Event,Progress};
    let root=temp_dir("advancement-local");
    let jar=root.join("local.jar");
    let json=br#"{"display":{"title":{"translate":"advancements.qa.title"}},"criteria":{"start":{"trigger":"minecraft:tick"}}}"#;
    let recipe=br#"{"criteria":{"x":{"trigger":"minecraft:tick"}},"requirements":[["x"]],"rewards":{"recipes":["minecraft:stick"]}}"#;
    let lang=r#"{"advancements.qa.title":"Teste de avanço","advancements.qa.description":"Descrição própria","unrelated.test":"Não guardar"}"#.as_bytes();
    std::fs::write(&jar,encode_zip(&[
        ("data/minecraft/advancement/story/qa.json",0,json.to_vec()),
        ("data/minecraft/advancement/recipes/qa.json",0,recipe.to_vec()),
        ("data/other/advancement/story/alien.json",0,json.to_vec()),
        ("assets/minecraft/lang/pt_br.json",0,lang.to_vec()),
        ("assets/minecraft/textures/gui/sprites/toast/advancement.png",0,solid_png(160,32,[19,33,47,255])),
        ("assets/minecraft/textures/block/stone.png",0,solid_png(16,16,[45,50,55,255])),
    ])).unwrap();
    let folder=root.join("folder");
    for (path,bytes) in [("data/minecraft/advancement/story/qa.json",json.as_slice()),("data/minecraft/advancement/recipes/qa.json",recipe.as_slice()),("assets/minecraft/lang/pt_br.json",lang)]{
        let dst=folder.join(path);std::fs::create_dir_all(dst.parent().unwrap()).unwrap();std::fs::write(dst,bytes).unwrap();
    }
    for path in [&jar,&folder]{
        let data=jogo_voxel::vanilla_data::load_from_path(path).unwrap();
        assert_eq!(data.advancements.entries.len(),1);
        assert_eq!(data.recipe_discoveries.len(),1);
        assert_eq!(data.display_name(data.advancements.entries[0].title_key.as_deref().unwrap()),Some("Teste de avanço"));
        assert_eq!(data.display_name("advancements.qa.description"),Some("Descrição própria"));
        assert_eq!(data.display_name("unrelated.test"),None);
        let mut p=Progress::default();
        assert_eq!(p.observe(&data.advancements,Event::Tick)[0].id,"minecraft:story/qa");
        assert!(p.observe(&data.advancements,Event::Tick).is_empty());
    }
    let art=load_from_path(&jar).unwrap();
    let toast=art.hud().advancement_toast.as_ref().unwrap();
    assert_eq!((toast.width,toast.height),(160,32));
    assert_eq!(toast.rects[0].color,[19,33,47,255]);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_LOCAL_CATALOG_OK sources=2 vanilla=1 recipe=1 foreign=0 locale=2");
    println!("ADVANCEMENT_TOAST_LOCAL_ART_OK width=160 height=32 local=1");
}

#[test]
fn placa_suspensa_qa_arte_local_append(){
    use jogo_voxel::mob_model::EntitySheet;
    let dir=temp_dir("placa-suspensa-local");let jar=dir.join("hanging-sign.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/oak_hanging_sign.png",0,solid_png(16,16,[133,82,50,255])),
        ("assets/minecraft/textures/entity/signs/hanging/oak.png",0,solid_png(64,32,[190,145,81,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("placa suspensa de carvalho").unwrap().pixel(0,0),[133,82,50,255]);
    assert_eq!(pack.sheet(EntitySheet::HangingSignOak).unwrap().pixel(0,0),[190,145,81,255]);
    assert_eq!(tex::TILE_HANGING_OAK_ITEM,tex::TILE_STRIPPED_OAK_TOP+1);
    assert_eq!(EntitySheet::HangingSignOak.layer(),tex::TILE_HANGING_OAK_ITEM+1);
    assert_eq!(tex::generate_atlas().len(),(tex::atlas_layers()*tex::TILE_SIZE*tex::TILE_SIZE*4)as usize);
    std::fs::remove_dir_all(dir).unwrap();
    println!("HANGING_QA_ART_OK item=1 sheet=1 append=1");
}

#[test]
fn suporte_armadura_qa_local_sheet_and_item(){
    use jogo_voxel::mob_model::EntitySheet;
    let dir=temp_dir("suporte-armadura-local");let jar=dir.join("armor-stand.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/armor_stand.png",0,solid_png(16,16,[133,82,50,255])),
        ("assets/minecraft/textures/entity/armorstand/wood.png",0,solid_png(64,64,[190,145,81,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("suporte de armadura").unwrap().pixel(0,0),[133,82,50,255]);
    assert_eq!(pack.sheet(EntitySheet::ArmorStand).unwrap().pixel(0,0),[190,145,81,255]);
    assert_eq!(tex::TILE_ARMOR_STAND_ITEM,tex::TILE_HANGING_OAK_SHEET+1);
    assert_eq!(EntitySheet::ArmorStand.layer(),tex::TILE_ARMOR_STAND_ITEM+1);
    assert_eq!(tex::generate_atlas().len(),(tex::atlas_layers()*tex::TILE_SIZE*tex::TILE_SIZE*4)as usize);
    std::fs::remove_dir_all(dir).unwrap();
    println!("ARMOR_STAND_ART_QA_OK item=1 sheet=1 append=1");
}

#[test]
fn vaso_qa_arte_local_ingredientes(){
    let dir=temp_dir("vaso-flor-local");let jar=dir.join("pot.jar");
    std::fs::write(&jar,encode_zip(&[
        ("assets/minecraft/textures/item/flower_pot.png",0,solid_png(16,16,[140,80,40,255])),
        ("assets/minecraft/textures/item/clay_ball.png",0,solid_png(16,16,[160,170,180,255])),
        ("assets/minecraft/textures/item/brick.png",0,solid_png(16,16,[190,95,50,255])),
    ])).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.item_icon("vaso de flor").unwrap().pixel(0,0),[140,80,40,255]);
    assert_eq!(pack.item_icon("bola de argila").unwrap().pixel(0,0),[160,170,180,255]);
    assert_eq!(pack.item_icon("tijolo").unwrap().pixel(0,0),[190,95,50,255]);
    std::fs::remove_dir_all(dir).unwrap();println!("FLOWER_POT_ART_QA_OK icons=3");
}

#[test]
fn coguvaca_importa_duas_folhas_e_cogumelos_locais(){
    use jogo_voxel::{mob_model::EntitySheet,texture::{TILE_RED_MUSHROOM,TILE_BROWN_MUSHROOM}};
    let dir=temp_dir("mooshroom_local");
    let root=dir.join("assets/minecraft/textures");
    let entities=root.join("entity/cow");let blocks=root.join("block");
    std::fs::create_dir_all(&entities).unwrap();std::fs::create_dir_all(&blocks).unwrap();
    std::fs::write(entities.join("red_mooshroom.png"),solid_png(64,32,[175,34,40,255])).unwrap();
    std::fs::write(entities.join("brown_mooshroom.png"),solid_png(64,32,[115,64,32,255])).unwrap();
    std::fs::write(blocks.join("red_mushroom.png"),solid_png(16,16,[185,20,31,255])).unwrap();
    std::fs::write(blocks.join("brown_mushroom.png"),solid_png(16,16,[115,76,43,255])).unwrap();
    let pack=load_from_path(&dir).unwrap();
    assert_eq!(pack.sheet(EntitySheet::MooshroomRed).unwrap().pixel(11,22),[175,34,40,255]);
    assert_eq!(pack.sheet(EntitySheet::MooshroomBrown).unwrap().pixel(11,22),[115,64,32,255]);
    assert_eq!(pack.tile(TILE_RED_MUSHROOM).unwrap().pixel(8,8),[185,20,31,255]);
    assert_eq!(pack.tile(TILE_BROWN_MUSHROOM).unwrap().pixel(8,8),[115,76,43,255]);
    std::fs::remove_dir_all(&dir).unwrap();
    println!("MOOSHROOM_LOCAL_ART_OK sheets=2 mushroom_tiles_reused=2");
}

#[test]
fn advancement_screen_local_art_dimensions_and_labels(){
    let root=temp_dir("advance-screen-local");let jar=root.join("local.jar");
    let mut entries=Vec::new();
    let window=encode_png_rgba(256,256,|x,y|if x>=9&&x<243&&y>=18&&y<131{[0,0,0,0]}else{[61,57,53,255]},&[0]);
    entries.push(("assets/minecraft/textures/gui/advancements/window.png",0,window));
    for (i,path) in [
        "assets/minecraft/textures/gui/sprites/advancements/task_frame_unobtained.png",
        "assets/minecraft/textures/gui/sprites/advancements/task_frame_obtained.png",
        "assets/minecraft/textures/gui/sprites/advancements/goal_frame_unobtained.png",
        "assets/minecraft/textures/gui/sprites/advancements/goal_frame_obtained.png",
        "assets/minecraft/textures/gui/sprites/advancements/challenge_frame_unobtained.png",
        "assets/minecraft/textures/gui/sprites/advancements/challenge_frame_obtained.png",
    ].into_iter().enumerate(){entries.push((path,0,solid_png(26,26,[21+i as u8,80,120,255])));}
    for path in ["assets/minecraft/textures/gui/sprites/advancements/tab_above_left.png",
        "assets/minecraft/textures/gui/sprites/advancements/tab_above_left_selected.png"]{
        entries.push((path,0,solid_png(28,32,[11,58,76,255])));
    }
    entries.push(("assets/minecraft/textures/gui/advancements/backgrounds/stone.png",0,solid_png(16,16,[81,61,41,255])));
    entries.push(("assets/minecraft/lang/pt_br.json",0,r#"{"gui.advancements":"Avanços","advancements.empty":"Nada a mostrar","unrelated.key":"Não mapear"}"#.as_bytes().to_vec()));
    // Um catálogo de avanços local real contém regras além de rótulos.
    entries.push(("data/minecraft/advancement/story/qa.json",0,br#"{"display":{"title":{"translate":"advancements.qa.title"}},"criteria":{"start":{"trigger":"minecraft:tick"}}}"#.to_vec()));
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    let art=&pack.hud().advancement_screen;
    let win=art.window.as_ref().unwrap();assert_eq!((win.width,win.height),(252,140));
    assert!(win.rects.iter().all(|r|r.xyxy[2]<=252&&r.xyxy[3]<=140));
    assert!(!win.rects.iter().any(|r|r.xyxy[0]<=12&&r.xyxy[2]>12&&r.xyxy[1]<=22&&r.xyxy[3]>22));
    for i in 0..3{for j in 0..2{
        let m=art.frames[i][j].as_ref().unwrap();
        assert_eq!((m.width,m.height),(26,26));assert_eq!(m.rects[0].color,[21+(i*2+j)as u8,80,120,255]);
    }}
    assert_eq!(art.tabs[0][1].as_ref().unwrap().height,32);
    assert_eq!(art.background("minecraft:textures/gui/advancements/backgrounds/stone.png").unwrap().rects[0].color,[81,61,41,255]);
    assert!(art.background("minecraft:textures/../stone.png").is_none());
    let data=jogo_voxel::vanilla_data::load_from_path(&jar).unwrap();
    assert_eq!(data.display_name("gui.advancements"),Some("Avanços"));
    assert_eq!(data.display_name("advancements.empty"),Some("Nada a mostrar"));
    assert_eq!(data.display_name("unrelated.key"),None);
    std::fs::remove_dir_all(root).unwrap();
    println!("ADVANCEMENT_SCREEN_ART_OK window=252x140 hole=1 frames=6 tabs=2 background=1 labels=2");
}

#[test]
fn ejetor_dispensador_textura_local_quatro_laminas(){
    #[cfg(not(feature="experimental-jukebox"))]
    assert_eq!(tex::TILE_DROPPER_FRONT,tex::TILE_WOLF_SHEET+3);
    #[cfg(feature="experimental-jukebox")]
    assert_eq!(tex::TILE_DROPPER_FRONT,tex::TILE_JUKEBOX_DISC_FIRST+jogo_voxel::jukebox::DISC_NAMES.len() as u16);
    let dir=temp_dir("ejetor-local");let jar=dir.join("dropper.jar");
    let paths=["assets/minecraft/textures/block/dropper_front.png",
        "assets/minecraft/textures/block/dropper_front_vertical.png",
        "assets/minecraft/textures/block/dispenser_front.png",
        "assets/minecraft/textures/block/dispenser_front_vertical.png"];
    let entries:Vec<_>=paths.iter().enumerate().map(|(i,&p)|(p,0u16,solid_png(16,16,[41+i as u8,108,192,255]))).collect();
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    for (i,tile) in (tex::TILE_DROPPER_FRONT..=tex::TILE_DISPENSER_VERTICAL).enumerate(){
        assert_eq!(pack.tile(tile).unwrap().pixel(0,0),[41+i as u8,108,192,255]);
    }
    assert_eq!(tex::generate_atlas().len(),(tex::atlas_layers()*tex::TILE_SIZE*tex::TILE_SIZE*4)as usize);
    std::fs::remove_dir_all(dir).unwrap();println!("DROPPER_ART_OK tiles=4 distinct=4 atlas=1");
}

#[cfg(feature="experimental-jukebox")]
#[test]
fn jukebox_local_21_camadas_arte_sintetica_de_prova(){
    use jogo_voxel::jukebox::{DISC_NAMES,DISC_LABELS};
    let dir=temp_dir("jukebox-local");
    let jar=dir.join("jukebox-fixture.jar");
    let mut entries=vec![
        ("assets/minecraft/textures/block/jukebox_side.png".to_owned(),0u16,solid_png(16,16,[11,48,81,255])),
        ("assets/minecraft/textures/block/jukebox_top.png".to_owned(),0u16,solid_png(16,16,[21,58,91,255])),
    ];
    for (i,name) in DISC_NAMES.iter().enumerate(){
        entries.push((format!("assets/minecraft/textures/item/music_disc_{name}.png"),0,solid_png(16,16,[i as u8+1,55,222,255])));
    }
    let packed:Vec<_>=entries.iter().map(|(p,m,b)|(p.as_str(),*m,b.clone())).collect();
    std::fs::write(&jar,encode_zip(&packed)).unwrap();
    let pack=load_from_path(&jar).unwrap();
    assert_eq!(pack.tile(tex::TILE_JUKEBOX_SIDE).unwrap().pixel(0,0),[11,48,81,255]);
    assert_eq!(pack.tile(tex::TILE_JUKEBOX_TOP).unwrap().pixel(0,0),[21,58,91,255]);
    assert!(pack.item_icon("toca-discos").is_some());
    for (i,&label) in DISC_LABELS.iter().enumerate(){
        assert_eq!(pack.tile(tex::TILE_JUKEBOX_DISC_FIRST+i as u16).unwrap().pixel(0,0),[i as u8+1,55,222,255]);
        assert_eq!(pack.item_icon(label).unwrap().pixel(0,0),[i as u8+1,55,222,255]);
    }
    std::fs::remove_dir_all(dir).unwrap();
    println!("JUKEBOX_LOCAL_ART_OK block_tiles=2 disc_tiles=19 icons=19 fixture_only=1");
}

#[test]
fn advancement_unregistered_icon_uses_only_local_model_art(){
    let root=temp_dir("adv-unknown-art");let jar=root.join("local.jar");
    let mut entries=Vec::new();
    let rule=|id:&str|format!(r#"{{"display":{{"icon":{{"id":"{id}"}},"title":{{"translate":"advancements.qa.title"}}}},"criteria":{{"done":{{"trigger":"minecraft:tick"}}}}}}"#).into_bytes();
    entries.push(("data/minecraft/advancement/story/qa_a.json",0,rule("minecraft:qa_unregistered")));
    entries.push(("data/minecraft/advancement/story/qa_b.json",0,rule("minecraft:qa_missing")));
    entries.push(("data/minecraft/advancement/story/qa_c.json",0,rule("minecraft:../outside")));
    entries.push(("assets/minecraft/models/item/generated.json",0,br#"{"parent":"builtin/generated"}"#.to_vec()));
    entries.push(("assets/minecraft/models/item/qa_unregistered.json",0,br#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/qa_art"}}"#.to_vec()));
    entries.push(("assets/minecraft/textures/item/qa_art.png",0,solid_png(16,16,[51,120,213,255])));
    // A stray PNG without a real model must not be guessed as an icon.
    entries.push(("assets/minecraft/textures/item/qa_missing.png",0,solid_png(16,16,[230,19,2,255])));
    std::fs::write(&jar,encode_zip(&entries)).unwrap();
    let mut data=jogo_voxel::vanilla_data::load_from_path(&jar).unwrap();
    assert_eq!(data.advancements.entries.len(),3);assert!(data.advancements.entries.iter().all(|a|a.icon.is_none()));
    assert!(data.advancements.entries.iter().find(|a|a.id.ends_with("qa_c")).unwrap().icon_key.is_none());
    assert!(data.advancement_visual("minecraft:qa_unregistered").is_none());
    data.bake_advancement_visuals(&jar);
    let art=data.advancement_visual("minecraft:qa_unregistered").unwrap();
    assert_eq!((art.width,art.height),(16,16));assert!(!art.rects.is_empty());
    assert!(art.rects.iter().all(|r|r.color==[51,120,213,255]));
    assert!(data.advancement_visual("minecraft:qa_missing").is_none());assert!(data.advancement_visual("minecraft:../outside").is_none());
    assert!(data.advancements.entries.iter().all(|a|a.icon.is_none()),"visual-only não registra item");
    std::fs::remove_dir_all(root).unwrap();println!("ADVANCEMENT_UNREGISTERED_ICON_OK local_model=1 missing=1 traversal=1 registry_unchanged=1");
}

#[test]
fn chorus_overlay_java_inventory_16px_exact_no_asset(){
    use jogo_voxel::hud::{build_java_inventory_ui_with_pack,java_inventory_layout,SlotView,IconKind};
    let dir=temp_dir("chorus-overlay");
    let jar=dir.join("synthetic.zip");
    std::fs::write(&jar,encode_zip(&[("assets/minecraft/textures/gui/container/inventory.png",0,
        solid_png(256,256,[101,101,101,255]))])).unwrap();
    let pack=load_from_path(&jar).unwrap();let layout=java_inventory_layout(1280,720);
    let mut slots=[SlotView::default();36];
    slots[0]=SlotView::new(IconKind::Generic,[0.6,0.1,0.6,1.],2);
    slots[1]=SlotView::new(IconKind::Generic,[0.3,0.4,0.5,1.],2);
    let draw=|items:&[SlotView;36]|build_java_inventory_ui_with_pack(16./9.,&layout,items,&[SlotView::default();4],
        SlotView::default(),&[SlotView::default();5],None,(-0.99,-0.99),&pack).unwrap();
    let color=[1.,1.,1.,127./255.];
    let before=draw(&slots);assert!(!before.iter().any(|v|v.color==color));
    let r=layout.inventory[0];
    for rows in [16,8,1,0]{
        slots[0].cooldown_rows=rows;
        let mesh=draw(&slots);
        let overlay:Vec<_>=mesh.iter().filter(|v|v.color==color).copied().collect();
        if rows==0{assert_eq!(mesh,before);continue;}
        assert_eq!(overlay.len(),6);
        assert_eq!(overlay[0].position,[r.0,r.1]);
        assert_eq!(overlay[2].position,[r.2,r.1+(r.3-r.1)*f32::from(rows)/16.]);
        assert_eq!(mesh.into_iter().filter(|v|v.color!=color).collect::<Vec<_>>(),before);
    }
    std::fs::remove_dir_all(dir).unwrap();
    println!("CHORUS_OVERLAY_JAVA_INVENTORY_OK full=16 half=8 last=1 zero=0 others_unchanged=1");
}

#[cfg(feature="qa-recovery-native-items")]
#[test]
fn recovery_native_local_pages_are_imported_only_when_source_contributes(){
    use jogo_voxel::recovery_native as n;
    let dir=temp_dir("recovery-native-page-isolation");
    let blocks=dir.join("assets/minecraft/textures/block");
    let items=dir.join("assets/minecraft/textures/item");
    std::fs::create_dir_all(&blocks).unwrap();
    std::fs::create_dir_all(&items).unwrap();
    std::fs::write(blocks.join("smoker_side.png"),solid_png(16,16,[23,55,98,255])).unwrap();
    let procedural=generate_atlas();
    let stride=(TILE_SIZE*TILE_SIZE*4)as usize;
    let range=|id:u16|usize::from(id)*stride..(usize::from(id)+1)*stride;
    let pack=load_from_path(&dir).unwrap();
    assert!(pack.native_recovery_sprite(0).is_some());
    assert!(pack.native_echo_sprite().is_some());
    assert!((0..5u16).all(|i|pack.tile(n::START+i).is_none()));
    let before_count=pack.report.tiles_loaded;
    let mut base=procedural.clone();
    assert_eq!(apply_pack_to_atlas(&pack,&mut base),before_count);
    for i in 0..5u16{assert_eq!(base[range(n::START+i)],procedural[range(n::START+i)]);}
    // One local recovery frame and echo. Other compass pages stay exact.
    let compass=[8,123,211,255];let echo=[75,41,13,255];
    std::fs::write(items.join("recovery_compass_16.png"),solid_png(16,16,compass)).unwrap();
    std::fs::write(items.join("echo_shard.png"),solid_png(16,16,echo)).unwrap();
    let partial=load_from_path(&dir).unwrap();
    let(tile,x,y)=n::frame_cell(0);
    assert_eq!(partial.tile(tile).unwrap().pixel(x,y),compass);
    assert_eq!(partial.tile(n::echo_tile()).unwrap().pixel(0,0),echo);
    let(t1,x1,y1)=n::frame_cell(1);assert_eq!(t1,tile);
    assert_eq!(partial.tile(t1).unwrap().pixel(x1+7,y1+7),n::compass_image(1).pixel(7,7));
    assert_eq!(partial.report.tiles_loaded,before_count+2);
    let mut atlas=procedural.clone();
    assert_eq!(apply_pack_to_atlas(&partial,&mut atlas),before_count+2);
    for i in 0..5u16{
        let id=n::START+i;
        if id==tile||id==n::echo_tile(){assert_ne!(atlas[range(id)],base[range(id)]);}
        else{assert!(partial.tile(id).is_none());assert_eq!(atlas[range(id)],base[range(id)]);}
    }
    std::fs::remove_dir_all(dir).unwrap();
    println!("RECOVERY_NATIVE_LOCAL_PAGE_ISOLATION_OK absent=0 partial=2 fallback_frame=1 exact_other_pages=3");
}
