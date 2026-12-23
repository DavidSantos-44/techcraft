//! Prévia headless dos MODELOS dos mobs (geometria, não só tiles):
//! rasteriza em software as mesmas caixas de `mob_model::mob_parts`
//! que a casca desenha na GPU, de frente, de lado e em 3/4, com o
//! pacote externo se houver (`TEXTURAS_MINECRAFT=...`) ou com as
//! texturas procedurais. É a conferência visual das proporções
//! depois do feedback do David (2026-12-12: ovelha engolida pela lã,
//! coelho de orelhas gigantes).
//!
//! Uso: `TEXTURAS_MINECRAFT=textures.zip cargo run --release
//! --bin preview_modelos -- [saida.ppm]`
//! Grade: 2 mobs por linha, 5 vistas por mob (frente | lado | 3/4 |
//! trás | baixo), na ordem de `ALL_MOBS` impressa no stdout. PPM P6.
//!
//! O rasterizador imita a GPU: backface culling pela normal da face
//! (pipeline do mundo é CCW + cull de costas) e descarte de alfa
//! < 128. Sem culling a prévia escondia face com winding invertido
//! que sumia no jogo (feedback do David, 2026-12-12).

use jogo_voxel::mob_model::{mob_parts, model_bounds, part_faces, MobModelParams, ALL_MOBS};
use jogo_voxel::mobs::{mob_def, MobKind};
use jogo_voxel::texture::{generate_atlas, TILE_SIZE};
use jogo_voxel::village::Profession;

const CELL_W: usize = 300;
const CELL_H: usize = 320;
const VIEWS: usize = 5; // frente | lado | 3/4 | trás | baixo
const COLS: usize = 2 * VIEWS; // 2 mobs por linha
const ROWS: usize = ALL_MOBS.len().div_ceil(2);

fn params_for(kind: MobKind) -> MobModelParams {
    let mut p = MobModelParams::idle();
    match kind {
        // Braços esticados como no jogo.
        MobKind::Zombie | MobKind::Husk | MobKind::PigZombie => {
            p.pose.arm_l = 1.45;
            p.pose.arm_r = 1.45;
        }
        MobKind::WitherSkeleton => { p.pose.arm_l = 0.55; p.pose.arm_r = 0.55; }
        MobKind::Villager => p.profession = Some(Profession::Farmer),
        MobKind::Blaze | MobKind::Ghast => p.age = 0.4,
        _ => {}
    }
    p
}

/// Projeção ortográfica de uma vista: (x_tela, y_tela, profundidade).
/// Maior profundidade = mais perto da câmera.
fn project(view: usize, p: jogo_voxel::math::Vec3) -> (f32, f32, f32) {
    match view {
        // Frente: câmera em -Z, rosto virado para nós.
        0 => (p.x, p.y, -p.z),
        // Lado: câmera em +X, cabeça (-Z) à esquerda.
        1 => (p.z, p.y, p.x),
        // 3/4: gira o mob ~35° para ver frente + lateral.
        2 => {
            let (s, c) = (-0.62f32).sin_cos();
            let x = p.x * c + p.z * s;
            let z = -p.x * s + p.z * c;
            (x, p.y, -z)
        }
        // Trás: câmera em +Z (x espelhado, como olhar por trás).
        3 => (-p.x, p.y, p.z),
        // Baixo: câmera em -Y olhando para cima, cabeça (-Z) no
        // topo da célula. É a vista que pega fundo/barriga/sola.
        _ => (p.x, -p.z, -p.y),
    }
}

/// Backface culling igual ao da GPU: só desenha face cuja normal
/// aponta para a câmera da vista.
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
        .unwrap_or_else(|| "previa-modelos.ppm".to_string());
    let mut atlas = generate_atlas();
    let pack_tiles = jogo_voxel::texpack::apply_to_atlas(&mut atlas);
    println!("previa de modelos: {pack_tiles} tiles do pacote externo aplicados");
    for (i, kind) in ALL_MOBS.iter().enumerate() {
        let (bmin, bmax) = model_bounds(&mob_parts(*kind, &params_for(*kind)));
        println!(
            "linha {} {}: {} limites x[{:.2},{:.2}] y[{:.2},{:.2}] z[{:.2},{:.2}] hitbox {:.2}x{:.2}",
            i / 2,
            if i % 2 == 0 { "esq" } else { "dir" },
            mob_def(*kind).name,
            bmin.x, bmax.x, bmin.y, bmax.y, bmin.z, bmax.z,
            mob_def(*kind).half_width * 2.0,
            mob_def(*kind).height
        );
    }

    let (w, h) = (COLS * CELL_W, ROWS * CELL_H);
    // Fundo: céu claro em cima, grama embaixo (linha do chão por célula).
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

    for (i, kind) in ALL_MOBS.iter().enumerate() {
        let parts = mob_parts(*kind, &params_for(*kind));
        // Escala única por mob (as vistas comparam entre si),
        // limites por vista para centrar cada uma na célula.
        let mut bounds = [(f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY); VIEWS];
        for view in 0..VIEWS {
            for part in &parts {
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
            .map(|b| {
                ((CELL_W - 36) as f32 / (b.1 - b.0)).min((CELL_H - 56) as f32 / (b.3 - b.2))
            })
            .fold(f32::INFINITY, f32::min);
        let row = i / 2;
        let col0 = (i % 2) * VIEWS;
        for view in 0..VIEWS {
            let (min_x, max_x, min_y, max_y) = bounds[view];
            let ox = (col0 + view) * CELL_W;
            let oy = row * CELL_H;
            // Chão da célula (na vista de baixo não há chão).
            let ground_y = oy + CELL_H - 28;
            if view < 4 {
                for y in ground_y..oy + CELL_H {
                    for x in ox..ox + CELL_W {
                        img[y * w + x] = if (x / 12 + y / 12) % 2 == 0 {
                            [96, 160, 64]
                        } else {
                            [86, 148, 56]
                        };
                    }
                }
            }
            let cx = ox as f32 + CELL_W as f32 / 2.0 - (min_x + max_x) / 2.0 * scale;
            let base_y = if view < 4 {
                ground_y as f32 + min_y * scale
            } else {
                oy as f32 + CELL_H as f32 / 2.0 + (min_y + max_y) / 2.0 * scale
            };
            for part in &parts {
                for face in part_faces(part) {
                    if !visible(view, face.normal) {
                        continue;
                    }
                    // Dois triângulos da face, com o UV de folha dela.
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
    std::fs::write(&out_path, out).expect("gravar previa de modelos");
    println!("previa: {out_path} ({w}x{h})");
}
