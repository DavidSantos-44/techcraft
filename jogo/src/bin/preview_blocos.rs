//! Prévia headless dos MODELOS DE BLOCO (v-modelos-bloco):
//! rasteriza em software a mesh real do meshing (quads bakeados do
//! arquivo do David, ou geometria própria sem arquivo) de frente,
//! de lado e em 3/4, para conferir forma/UV antes da entrega.
//!
//! Uso:
//!   DADOS_MINECRAFT=assets.zip TEXTURAS_MINECRAFT=assets.zip \
//!     cargo run --release --bin preview_blocos -- previa.ppm
//!   DADOS_MINECRAFT=nenhum TEXTURAS_MINECRAFT=nenhum \
//!     cargo run --release --bin preview_blocos -- previa-sem.ppm
//!
//! Grade: 4 blocos por linha, 3 vistas por bloco (frente | lado |
//! 3/4), na ordem impressa no stdout. PPM P6.

use jogo_voxel::block::*;
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::meshing::{mesh_chunk_with_models, Mesh};
use jogo_voxel::texture::{generate_atlas, TILE_SIZE};

const CELL_W: usize = 240;
const CELL_H: usize = 260;
const PER_ROW: usize = 4;

/// (rótulo, células (dx, dy, dz, bloco) relativas ao centro).
fn scene() -> Vec<(&'static str, Vec<(i32, i32, i32, BlockId)>)> {
    let one = |id: BlockId| vec![(0, 0, 0, id)];
    vec![
        ("escada madeira leste", one(stairs_block(false, 2))),
        ("escada pedra sul", one(stairs_block(true, 1))),
        ("laje madeira baixo", one(WOOD_SLAB_BOTTOM)),
        ("laje pedra cima", one(STONE_SLAB_TOP)),
        (
            "porta fechada sul",
            vec![(0, 0, 0, door_block(false, false, 1)), (0, 1, 0, door_block(true, false, 1))],
        ),
        (
            "porta aberta sul",
            vec![(0, 0, 0, door_block(false, true, 1)), (0, 1, 0, door_block(true, true, 1))],
        ),
        ("tocha", one(TORCH)),
        ("tocha redstone acesa", one(REDSTONE_TORCH_ON)),
        ("alavanca ligada", one(LEVER_ON)),
        ("botao pedra", one(BUTTON_OFF)),
        ("placa pressao", one(PRESSURE_PLATE)),
        (
            "fio redstone cruz",
            vec![
                (0, 0, 0, wire_block(15)),
                (1, 0, 0, wire_block(12)),
                (-1, 0, 0, wire_block(12)),
                (0, 0, 1, wire_block(12)),
                (0, 0, -1, wire_block(12)),
            ],
        ),
        ("pistao leste", one(piston_block(0, 2))),
        (
            "pistao estendido+ cabeca",
            vec![(0, 0, 0, piston_block(1, 2)), (1, 0, 0, piston_block(2, 2))],
        ),
        ("bancada", one(CRAFTING_TABLE)),
        ("fornalha", one(FURNACE)),
        ("estante", one(BOOKSHELF)),
        ("mesa encantamento", one(ENCHANTING_TABLE)),
        ("bigorna", one(ANVIL)),
        ("bigorna danificada", one(BlockId(ANVIL.0 + 2))),
        ("composteira", one(COMPOSTER)),
        ("rebolo", one(GRINDSTONE)),
        ("atril", one(LECTERN)),
        ("suporte pocoes", one(BREWING_STAND)),
        ("funil", one(HOPPER)),
        ("caldeirao", one(CAULDRON)),
        ("caldeirao agua", one(CAULDRON_WATER)),
        ("farol", one(BEACON)),
        (
            "terra arada+trigo",
            vec![(0, 0, 0, FARMLAND), (0, 1, 0, wheat_block(3))],
        ),
        ("cenoura madura", one(BlockId(CARROT_0.0 + 3))),
        ("muda carvalho", one(SAPLING)),
        ("grama alta", one(TALL_GRASS)),
        ("flor", one(FLOWER)),
        ("cana", one(SUGAR_CANE)),
        ("cacto", one(CACTUS)),
        ("camada neve", one(SNOW_LAYER)),
        ("caminho terra", one(DIRT_PATH)),
        ("ovo dragao", one(DRAGON_EGG)),
        ("flor coro", one(CHORUS_FLOWER)),
        ("moldura com olho", one(FINAL_FRAME_EYE)),
        ("portal x", one(PORTAL_X)),
        ("portal final 3x3", (-1..=1).flat_map(|dx|(-1..=1).map(move|dz|(dx,0,dz,FINAL_PORTAL))).collect()),
        ("passagem end", one(END_GATEWAY)),
        ("observador leste", one(BlockId(638))),
        ("observador ligado leste", one(BlockId(639))),
        ("toca-discos", one(BlockId(649))),
        ("gerador masmorra", one(BlockId(3610))),
        ("tijolos infestados", one(BlockId(3613))),
        ("sino vila", one(BlockId(3600))),
        ("caule melancia", one(BlockId(MELON_STEM_0.0 + 3))),
        ("bau fallback", one(CHEST)),
        (
            "cama fallback",
            vec![(0, 0, 0, bed_block(false, 1)), (0, 0, 1, bed_block(true, 1))],
        ),
        ("escada madeira norte", one(stairs_block(false, 0))),
        (
            "porta fechada leste",
            vec![(0, 0, 0, door_block(false, false, 2)), (0, 1, 0, door_block(true, false, 2))],
        ),
        ("pistao norte", one(piston_block(0, 0))),
        ("tocha redstone apagada", one(REDSTONE_TORCH_OFF)),
        ("alavanca desligada", one(LEVER_OFF)),
        ("verruga madura", one(BlockId(NETHER_WART_0.0 + 3))),
        ("fungo infernal", one(INFERNAL_FUNGUS)),
        ("arbusto morto", one(DEAD_BUSH)),
        // v12: cerca/muro conectados, portão, alçapão, lanterna, trilho.
        (
            "cerca linha+portao",
            vec![
                (-2, 0, 0, OAK_FENCE),
                (-1, 0, 0, OAK_FENCE),
                (0, 0, 0, gate_block(false, 2)),
                (1, 0, 0, OAK_FENCE),
                (2, 0, 0, OAK_FENCE),
            ],
        ),
        (
            "cerca canto",
            vec![
                (0, 0, -1, OAK_FENCE),
                (0, 0, 0, OAK_FENCE),
                (1, 0, 0, OAK_FENCE),
                (2, 0, 0, OAK_FENCE),
            ],
        ),
        ("portao aberto leste", one(gate_block(true, 2))),
        (
            "muro linha+canto",
            vec![
                (-2, 0, 0, COBBLESTONE_WALL),
                (-1, 0, 0, COBBLESTONE_WALL),
                (0, 0, 0, COBBLESTONE_WALL),
                (0, 0, 1, COBBLESTONE_WALL),
                (0, 0, 2, COBBLESTONE_WALL),
            ],
        ),
        ("alcapao fechado baixo", one(trapdoor_block(false, false, 0))),
        ("alcapao fechado cima", one(trapdoor_block(true, false, 0))),
        ("alcapao aberto norte", one(trapdoor_block(false, true, 0))),
        ("alcapao aberto leste", one(trapdoor_block(false, true, 2))),
        ("lanterna pe", one(LANTERN)),
        (
            "lanterna pendurada",
            vec![(0, 0, 0, LANTERN_HANGING), (0, 1, 0, PLANKS)],
        ),
        (
            "lanterna sobre cerca",
            vec![(0, 0, 0, OAK_FENCE), (0, 1, 0, LANTERN)],
        ),
        (
            "trilho reta+curva",
            vec![
                (-2, 0, 0, RAIL),
                (-1, 0, 0, RAIL),
                (0, 0, 0, RAIL),
                (0, 0, 1, RAIL),
                (0, 0, 2, RAIL),
            ],
        ),
        (
            "trilho curva espelho",
            vec![
                (0, 0, -2, RAIL),
                (0, 0, -1, RAIL),
                (0, 0, 0, RAIL),
                (-1, 0, 0, RAIL),
                (-2, 0, 0, RAIL),
            ],
        ),
    ]
}

/// Projeção ortográfica de rotação própria (sem espelho): devolve
/// (x de tela, y de tela para cima, profundidade para o observador).
/// Frente = câmera ao norte (-Z) olhando para +Z (leste fica à
/// esquerda, como no jogo); lado = câmera a leste (+X); 3/4 =
/// câmera a noroeste e acima. Com rotação própria, face da frente
/// (CCW vista de fora) tem área assinada negativa nas coordenadas
/// de imagem (y para baixo) — é o critério de descarte abaixo.
fn project(view: usize, p: [f32; 3]) -> (f32, f32, f32) {
    // Guinada ao redor de Y: frente 180°, lado -90°, 3/4 145°.
    let yaw = match view {
        0 => std::f32::consts::PI,
        1 => -std::f32::consts::FRAC_PI_2,
        _ => 145.0f32.to_radians(),
    };
    let (sy, cy) = yaw.sin_cos();
    let x = p[0] * cy + p[2] * sy;
    let z = -p[0] * sy + p[2] * cy;
    if view < 2 {
        return (x, p[1], z);
    }
    // Inclinação ao redor de X para ver o topo no 3/4.
    let (sp, cp) = 25.0f32.to_radians().sin_cos();
    (x, p[1] * cp - z * sp, p[1] * sp + z * cp)
}

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "previa-blocos.ppm".to_string());
    // Modelos: DADOS_MINECRAFT explícito (arquivo) ou nenhum.
    let models = match std::env::var("DADOS_MINECRAFT") {
        Ok(path) if !matches!(path.trim().to_ascii_lowercase().as_str(), "" | "nenhum" | "off") => {
            match jogo_voxel::vanilla_data::load_from_path(std::path::Path::new(&path)) {
                Ok(data) => {
                    println!(
                        "modelos: {}/{} convertidos, {} quads, {} arquivos; fallback: {}",
                        data.models.converted,
                        data.models.mapped,
                        data.models.quads_total,
                        data.models.files_read,
                        data.models.fallback_reasons.join("; ")
                    );
                    Some(data.models)
                }
                Err(error) => {
                    println!("modelos: nao carregou ({error}); geometria propria");
                    None
                }
            }
        }
        _ => {
            println!("modelos: sem arquivo; geometria propria");
            None
        }
    };
    let mut atlas = generate_atlas();
    let pack_tiles = jogo_voxel::texpack::apply_to_atlas(&mut atlas);
    println!("texturas: {pack_tiles} tiles do pacote externo");

    let registry = BlockRegistry::new();
    let blocks = scene();
    let rows = blocks.len().div_ceil(PER_ROW);
    let (w, h) = (PER_ROW * 3 * CELL_W, rows * CELL_H);
    let mut img = vec![[150u8, 200, 240]; w * h];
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

    for (i, (label, cells)) in blocks.iter().enumerate() {
        println!("linha {} coluna {}: {label}", i / PER_ROW, i % PER_ROW);
        let mut chunk = Chunk::new(ChunkPos::new(0, 0));
        for (dx, dy, dz, id) in cells {
            chunk.set(8 + dx, 64 + dy, 8 + dz, *id);
        }
        let mesh: Mesh = mesh_chunk_with_models(
            &chunk,
            &registry,
            |_| AIR,
            |_| (15, 0),
            models.as_ref(),
        );
        // Vértices opacos + translúcidos (translúcido por cima, sem
        // blend de verdade: alpha do vértice mistura com o fundo).
        let mut tris: Vec<([jogo_voxel::meshing::Vertex; 3], bool)> = Vec::new();
        for (vertices, indices, transparent) in [
            (&mesh.vertices, &mesh.indices, false),
            (&mesh.transparent_vertices, &mesh.transparent_indices, true),
        ] {
            for tri in indices.chunks_exact(3) {
                tris.push((
                    [
                        vertices[tri[0] as usize],
                        vertices[tri[1] as usize],
                        vertices[tri[2] as usize],
                    ],
                    transparent,
                ));
            }
        }
        // Limites para escala única nas 3 vistas (centro em 8.5,64,8.5).
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for view in 0..3 {
            for (tri, _) in &tris {
                for vertex in tri {
                    let p = [
                        vertex.position[0] - 8.5,
                        vertex.position[1] - 64.0,
                        vertex.position[2] - 8.5,
                    ];
                    let (x, y, _) = project(view, p);
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        if !min_x.is_finite() {
            continue;
        }
        let scale = ((CELL_W - 30) as f32 / (max_x - min_x).max(0.01))
            .min((CELL_H - 50) as f32 / (max_y - min_y).max(0.01));
        let row = i / PER_ROW;
        let col0 = (i % PER_ROW) * 3;
        for view in 0..3 {
            let ox = (col0 + view) * CELL_W;
            let oy = row * CELL_H;
            let ground_y = oy + CELL_H - 24;
            for y in ground_y..oy + CELL_H {
                for x in ox..ox + CELL_W {
                    img[y * w + x] = if (x / 12 + y / 12) % 2 == 0 {
                        [96, 160, 64]
                    } else {
                        [86, 148, 56]
                    };
                }
            }
            // Moldura da célula para separar os blocos.
            for x in ox..ox + CELL_W {
                img[oy * w + x] = [40, 60, 90];
            }
            for y in oy..oy + CELL_H {
                img[y * w + ox] = [40, 60, 90];
            }
            let cx = ox as f32 + CELL_W as f32 / 2.0 - (min_x + max_x) / 2.0 * scale;
            let base_y = ground_y as f32 + min_y * scale;
            // Opacos primeiro, translúcidos depois (ordenação simples).
            for transparent_pass in [false, true] {
                for (tri, transparent) in &tris {
                    if *transparent != transparent_pass {
                        continue;
                    }
                    let mut sx = [0f32; 3];
                    let mut sy = [0f32; 3];
                    let mut sd = [0f32; 3];
                    for (k, vertex) in tri.iter().enumerate() {
                        let p = [
                            vertex.position[0] - 8.5,
                            vertex.position[1] - 64.0,
                            vertex.position[2] - 8.5,
                        ];
                        let (x, y, d) = project(view, p);
                        sx[k] = cx + x * scale;
                        sy[k] = base_y - y * scale;
                        sd[k] = d;
                    }
                    let area = (sx[1] - sx[0]) * (sy[2] - sy[0])
                        - (sx[2] - sx[0]) * (sy[1] - sy[0]);
                    if area.abs() < 0.001 {
                        continue;
                    }
                    // Costas descartadas no passe opaco (igual à GPU):
                    // com a projeção de rotação própria, a face da
                    // frente tem área negativa em y de imagem para
                    // baixo; translúcido desenha os dois lados.
                    if !transparent_pass && area > 0.0 {
                        continue;
                    }
                    let x0 = sx.iter().fold(f32::INFINITY, |a, &b| a.min(b)).floor() as i32;
                    let x1 = sx.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b)).ceil() as i32;
                    let y0 = sy.iter().fold(f32::INFINITY, |a, &b| a.min(b)).floor() as i32;
                    let y1 = sy.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b)).ceil() as i32;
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
                            if !transparent_pass && d <= depth[idx] {
                                continue;
                            }
                            let u = (w0 * tri[0].uv[0] + w1 * tri[1].uv[0] + w2 * tri[2].uv[0])
                                .rem_euclid(1.0);
                            let v = (w0 * tri[0].uv[1] + w1 * tri[1].uv[1] + w2 * tri[2].uv[1])
                                .rem_euclid(1.0);
                            let tx = ((u * tile_px as f32) as usize).min(tile_px - 1);
                            let ty = ((v * tile_px as f32) as usize).min(tile_px - 1);
                            let tile = tri[0].tile as usize;
                            let data = &atlas[tile * tile_bytes + (ty * tile_px + tx) * 4..];
                            let tex_alpha = data[3] as f32 / 255.0;
                            let vertex_alpha = tri[0].color[3];
                            if tex_alpha * vertex_alpha < 0.5 && !transparent_pass {
                                continue;
                            }
                            if tex_alpha < 0.05 {
                                continue;
                            }
                            let shade = tri[0].color;
                            let blend = if transparent_pass {
                                (tex_alpha * vertex_alpha).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            for channel in 0..3 {
                                let lit = data[channel] as f32 * shade[channel];
                                img[idx][channel] = (lit * blend
                                    + img[idx][channel] as f32 * (1.0 - blend))
                                    .clamp(0.0, 255.0)
                                    as u8;
                            }
                            if !transparent_pass {
                                depth[idx] = d;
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
    std::fs::write(&out_path, out).expect("gravar previa de blocos");
    println!("previa: {out_path} ({w}x{h})");
}
