//! Prévia headless dos CHEFES (dragão do vazio e wither): rasteriza
//! em software as mesmas caixas de `mob_model::dragon_parts` /
//! `wither_parts` que a casca desenha na GPU, de frente, de lado e
//! em 3/4, com o pacote externo se houver (`TEXTURAS_MINECRAFT=...`)
//! ou com as folhas procedurais. Conferência visual das proporções
//! e dos UVs de folha antes da entrega (2026-12-12).
//!
//! Uso: `TEXTURAS_MINECRAFT=textures.zip cargo run --release
//! --bin preview_chefes -- [saida.ppm]`
//! Grade: 3 linhas (dragão | wither | wither armadura/carregando)
//! × 5 vistas (frente | lado | 3/4 | trás | baixo). PPM P6.
//!
//! O rasterizador imita a GPU: backface culling pela normal da
//! face (CCW + cull de costas) e descarte de alfa < 128, para
//! face com winding invertido não passar escondida na prévia.

use jogo_voxel::mob_model::{
    dragon_parts, model_bounds, part_faces, wither_parts, EntitySheet, MobPart,
};
use jogo_voxel::texture::{generate_atlas, TILE_SIZE};

const CELL_W: usize = 460;
const CELL_H: usize = 380;
const VIEWS: usize = 5; // frente | lado | 3/4 | trás | baixo

fn project(view: usize, p: jogo_voxel::math::Vec3) -> (f32, f32, f32) {
    match view {
        // Frente: câmera em -Z.
        0 => (p.x, p.y, -p.z),
        // Lado: câmera em +X, cabeça (-Z) à esquerda.
        1 => (p.z, p.y, p.x),
        // 3/4: gira ~35° para ver frente + lateral.
        2 => {
            let (s, c) = (-0.62f32).sin_cos();
            let x = p.x * c + p.z * s;
            let z = -p.x * s + p.z * c;
            (x, p.y, -z)
        }
        // Trás: câmera em +Z (x espelhado).
        3 => (-p.x, p.y, p.z),
        // Baixo: câmera em -Y olhando para cima, cabeça no topo.
        _ => (p.x, -p.z, -p.y),
    }
}

/// Backface culling igual ao da GPU: só face voltada p/ a câmera.
fn visible(view: usize, n: jogo_voxel::math::Vec3) -> bool {
    match view {
        0 => n.z < 0.0,
        1 => n.x > 0.0,
        2 => {
            let (s, c) = (-0.62f32).sin_cos();
            -n.x * s + n.z * c < 0.0
        }
        3 => n.z > 0.0,
        _ => n.y < 0.0,
    }
}

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "previa-chefes.ppm".to_string());
    let mut atlas = generate_atlas();
    let pack_tiles = jogo_voxel::texpack::apply_to_atlas(&mut atlas);
    println!("previa de chefes: {pack_tiles} tiles do pacote externo aplicados");

    // Dragão com asas no meio da batida; wither flutuando; terceira
    // linha mistura armadura (frente/lado) e invulnerável (3/4) só
    // para conferir as três folhas numa prévia.
    let rows: Vec<(&str, Vec<MobPart>)> = vec![
        ("dragao", dragon_parts(0.12)),
        ("wither", wither_parts(0.8, EntitySheet::WitherBoss)),
        ("wither-armadura", wither_parts(0.8, EntitySheet::WitherArmor)),
    ];
    for (name, parts) in &rows {
        let (bmin, bmax) = model_bounds(parts);
        println!(
            "{name}: {} pecas limites x[{:.2},{:.2}] y[{:.2},{:.2}] z[{:.2},{:.2}]",
            parts.len(),
            bmin.x, bmax.x, bmin.y, bmax.y, bmin.z, bmax.z
        );
    }

    let (w, h) = (VIEWS * CELL_W, rows.len() * CELL_H);
    let mut img = vec![[135u8, 190, 235]; w * h];
    let mut depth = vec![f32::NEG_INFINITY; w * h];
    for y in 0..h {
        let t = (y % CELL_H) as f32 / CELL_H as f32;
        let sky = [
            (150.0 - 40.0 * t) as u8,
            (200.0 - 30.0 * t) as u8,
            (240.0 - 20.0 * t) as u8,
        ];
        for x in 0..w {
            img[y * w + x] = sky;
        }
    }
    let tile_px = TILE_SIZE as usize;
    let tile_bytes = tile_px * tile_px * 4;

    for (row, (_name, parts)) in rows.iter().enumerate() {
        // Escala única por chefe nas vistas, limites por vista
        // para centrar cada uma na célula.
        let mut bounds = [(f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY); VIEWS];
        for view in 0..VIEWS {
            for part in parts {
                for c in part.corners() {
                    let (x, y, _) = project(view, c);
                    let b = &mut bounds[view];
                    b.0 = b.0.min(x);
                    b.1 = b.1.max(x);
                    b.2 = b.2.min(y);
                    b.3 = b.3.max(y);
                }
            }
        }
        let scale = bounds
            .iter()
            .map(|b| ((CELL_W - 36) as f32 / (b.1 - b.0)).min((CELL_H - 56) as f32 / (b.3 - b.2)))
            .fold(f32::INFINITY, f32::min);
        for view in 0..VIEWS {
            let (min_x, max_x, min_y, max_y) = bounds[view];
            let ox = view * CELL_W;
            let oy = row * CELL_H;
            let ground_y = oy + CELL_H - 28;
            for y in if view < 4 { ground_y } else { oy + CELL_H }..oy + CELL_H {
                for x in ox..ox + CELL_W {
                    img[y * w + x] = if (x / 12 + y / 12) % 2 == 0 {
                        [96, 160, 64]
                    } else {
                        [86, 148, 56]
                    };
                }
            }
            let cx = ox as f32 + CELL_W as f32 / 2.0 - (min_x + max_x) / 2.0 * scale;
            let base_y = oy as f32 + CELL_H as f32 / 2.0 + (min_y + max_y) / 2.0 * scale;
            for part in parts {
                for face in part_faces(part) {
                    if !visible(view, face.normal) {
                        continue;
                    }
                    let uvs = face.uvs;
                    for tri in [[0usize, 1, 2], [0, 2, 3]] {
                        let mut sx = [0f32; 3];
                        let mut sy = [0f32; 3];
                        let mut sd = [0f32; 3];
                        let mut su = [0f32; 3];
                        let mut sv = [0f32; 3];
                        for (k, &idx) in tri.iter().enumerate() {
                            let (x, y, d) = project(view, face.corners[idx]);
                            sx[k] = cx + x * scale;
                            sy[k] = base_y - y * scale;
                            sd[k] = d;
                            su[k] = uvs[idx][0];
                            sv[k] = uvs[idx][1];
                        }
                        let x0 = sx.iter().fold(f32::INFINITY, |a, &b| a.min(b)).floor() as i32;
                        let x1 = sx.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b)).ceil() as i32;
                        let y0 = sy.iter().fold(f32::INFINITY, |a, &b| a.min(b)).floor() as i32;
                        let y1 = sy.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b)).ceil() as i32;
                        let area = (sx[1] - sx[0]) * (sy[2] - sy[0])
                            - (sx[2] - sx[0]) * (sy[1] - sy[0]);
                        if area.abs() < 0.001 {
                            continue;
                        }
                        for py in y0.max(oy as i32)..y1.min((oy + CELL_H) as i32) {
                            for px in x0.max(ox as i32)..x1.min((ox + CELL_W) as i32) {
                                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                                let w0 = ((sx[1] - fx) * (sy[2] - fy)
                                    - (sx[2] - fx) * (sy[1] - fy))
                                    / area;
                                let w1 = ((sx[2] - fx) * (sy[0] - fy)
                                    - (sx[0] - fx) * (sy[2] - fy))
                                    / area;
                                let w2 = 1.0 - w0 - w1;
                                if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                                    continue;
                                }
                                let d = w0 * sd[0] + w1 * sd[1] + w2 * sd[2];
                                let idx = py as usize * w + px as usize;
                                if d <= depth[idx] {
                                    continue;
                                }
                                let u = (w0 * su[0] + w1 * su[1] + w2 * su[2]).clamp(0.0, 0.999);
                                let v = (w0 * sv[0] + w1 * sv[1] + w2 * sv[2]).clamp(0.0, 0.999);
                                let tx = (u * tile_px as f32) as usize;
                                let ty = (v * tile_px as f32) as usize;
                                let data = &atlas[face.tile as usize * tile_bytes
                                    + (ty * tile_px + tx) * 4..];
                                if data[3] < 128 {
                                    continue;
                                }
                                depth[idx] = d;
                                img[idx] = [
                                    (data[0] as f32 * face.shade) as u8,
                                    (data[1] as f32 * face.shade) as u8,
                                    (data[2] as f32 * face.shade) as u8,
                                ];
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
    std::fs::write(&out_path, out).expect("gravar previa de chefes");
    println!("previa: {out_path} ({w}x{h})");
}
