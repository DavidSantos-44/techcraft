//! Laboratório visual da v9 (ícones próprios + item na mão), headless.
//!
//! Gera, na pasta de saída (argumento 1, padrão "."):
//! - `previa-icones-contato.ppm`: folha de contato dos ícones
//!   próprios (cor sobre fundo escuro, silhueta preta sobre claro,
//!   escala 1× no canto) + miniaturas isométricas das máquinas;
//! - `previa-viewmodel.ppm`: item na mão nas três categorias
//!   (plano extrudado, ferramenta handheld, bloco/modelo) em vários
//!   ângulos, rasterizado da malha extrudada real com depth buffer;
//! - `previa-icones-criativo.ppm`: grade criativa com os itens
//!   próprios ao lado dos vanilla (pacote externo se descoberto).
//!
//! Uso: `cargo run --release --bin preview_icones -- [pasta]`

use jogo_voxel::hud::{build_creative_ui, creative_layout, push_own_icon, push_text, HudVertex, SlotView};
use jogo_voxel::icones::{icone_plano_do_nome, maquina_do_nome, ICONES_PLANOS, MAQUINAS};
use jogo_voxel::item::ItemRegistry;
use jogo_voxel::viewmodel::{categoria, extrudar, pose, sprite_atlas, Categoria, Mascara, ESPESSURA};

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
    depth: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize, bg: [f32; 3]) -> Self {
        Self { w, h, px: vec![bg; w * h], depth: vec![f32::MAX; w * h] }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [f32; 3]) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.px[yy as usize * self.w + xx as usize] = color;
            }
        }
    }
    fn blend(&mut self, x: usize, y: usize, color: [f32; 4]) {
        let i = y * self.w + x;
        let a = color[3].clamp(0.0, 1.0);
        for c in 0..3 {
            self.px[i][c] = self.px[i][c] * (1.0 - a) + color[c] * a;
        }
    }
    /// Triângulos do HUD (NDC) dentro de um viewport em pixels.
    fn hud(&mut self, verts: &[HudVertex], vp: (i32, i32, i32, i32)) {
        let to_px = |p: [f32; 2]| {
            (
                vp.0 as f32 + (p[0] * 0.5 + 0.5) * vp.2 as f32,
                vp.1 as f32 + (0.5 - p[1] * 0.5) * vp.3 as f32,
            )
        };
        for tri in verts.chunks_exact(3) {
            let pts = [to_px(tri[0].position), to_px(tri[1].position), to_px(tri[2].position)];
            let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
                (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
            };
            let area = edge(pts[0], pts[1], pts[2]);
            if area.abs() < f32::EPSILON {
                continue;
            }
            let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
            let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil().min(self.w as f32 - 1.0) as i32;
            let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
            let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min(self.h as f32 - 1.0) as i32;
            for py in min_y..=max_y {
                for px in min_x..=max_x {
                    let c = (px as f32 + 0.5, py as f32 + 0.5);
                    let w0 = edge(pts[1], pts[2], c) / area;
                    let w1 = edge(pts[2], pts[0], c) / area;
                    let w2 = edge(pts[0], pts[1], c) / area;
                    if w0 >= -0.001 && w1 >= -0.001 && w2 >= -0.001 {
                        let color = [
                            tri[0].color[0] * w0 + tri[1].color[0] * w1 + tri[2].color[0] * w2,
                            tri[0].color[1] * w0 + tri[1].color[1] * w1 + tri[2].color[1] * w2,
                            tri[0].color[2] * w0 + tri[1].color[2] * w1 + tri[2].color[2] * w2,
                            tri[0].color[3] * w0 + tri[1].color[3] * w1 + tri[2].color[3] * w2,
                        ];
                        self.blend(px as usize, py as usize, color);
                    }
                }
            }
        }
    }
    fn write_ppm(&self, path: &std::path::Path) {
        let mut out = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
        for px in &self.px {
            for c in px {
                out.push((c.clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
        std::fs::write(path, out).expect("gravar previa");
        println!("previa: {} ({}x{})", path.display(), self.w, self.h);
    }
}


/// Texto do HUD num viewport em pixels, com aspecto correto.
fn texto(canvas: &mut Canvas, txt: &str, x: i32, y: i32, w: i32, h: i32, color: [f32; 4]) {
    let mut verts = Vec::new();
    let px_h = (w as f32 / (2.2 * h as f32 * txt.chars().count().max(1) as f32)).min(0.22);
    push_text(&mut verts, txt, -0.98, 0.92, px_h, w as f32 / h as f32, color);
    canvas.hud(&verts, (x, y, w, h));
}

fn contato(dir: &std::path::Path) {
    // Célula: cor 6× sobre escuro + silhueta 3× sobre claro + 1× + nome.
    let cols = 6usize;
    let flat = ICONES_PLANOS.len();
    let rows = flat.div_ceil(cols) + MAQUINAS.len().div_ceil(cols);
    let (cw, ch) = (210usize, 150usize);
    let mut canvas = Canvas::new(cols * cw, rows * ch, [0.10, 0.11, 0.14]);
    let cell = |canvas: &mut Canvas, idx: usize, nome: &str, pixels: &[[u8; 4]; 256], iso: bool| {
        let (cx, cy) = ((idx % cols) * cw, (idx / cols) * ch);
        canvas.rect(cx as i32 + 4, cy as i32 + 4, 104, 104, [0.16, 0.17, 0.21]);
        canvas.rect(cx as i32 + 112, cy as i32 + 4, 56, 56, [0.85, 0.85, 0.82]);
        if iso {
            // Miniatura isométrica real do HUD.
            let mut verts = Vec::new();
            push_own_icon(&mut verts, (-0.92, -0.92, 0.92, 0.92), nome);
            canvas.hud(&verts, (cx as i32 + 4, cy as i32 + 4, 104, 104));
        } else {
            for y in 0..16 {
                for x in 0..16 {
                    let px = pixels[y * 16 + x];
                    if px[3] >= 128 {
                        let c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
                        canvas.rect(cx as i32 + 8 + x as i32 * 6, cy as i32 + 8 + y as i32 * 6, 6, 6, c);
                        canvas.rect(cx as i32 + 116 + x as i32 * 3, cy as i32 + 8 + y as i32 * 3, 3, 3, [0.02, 0.02, 0.02]);
                        canvas.rect(cx as i32 + 180 + x as i32, cy as i32 + 8 + y as i32, 1, 1, c);
                    }
                }
            }
        }
        texto(canvas, nome, cx as i32 + 6, cy as i32 + 112, cw as i32 - 12, 30, [0.92, 0.93, 0.95, 1.0]);
    };
    for (i, icone) in ICONES_PLANOS.iter().enumerate() {
        let nome = nome_do_icone(icone.id);
        cell(&mut canvas, i, nome, &icone.pixels(), false);
    }
    let base = flat.div_ceil(cols) * cols;
    for (i, maquina) in MAQUINAS.iter().enumerate() {
        let nome = nome_da_maquina(maquina.id);
        let pixels = jogo_voxel::icones::machine_front_pixels(maquina);
        cell(&mut canvas, base + i, nome, &pixels, true);
    }
    canvas.write_ppm(&dir.join("previa-icones-contato.ppm"));
}

fn nome_do_icone(id: &str) -> &'static str {
    // Nome interno do item que usa o desenho (para a legenda e p/ iso).
    match id {
        "engrenagem" => "engrenagem",
        "engrenagem_grande" => "engrenagem grande",
        "eixo" => "eixo",
        "correia" => "correia transportadora",
        "roda_dagua" => "roda dagua",
        "manivela" => "manivela",
        "placa" => "placa de ferro",
        "placa_cobre" => "placa de cobre",
        "placa_ouro" => "placa de ouro",
        "bobina" => "fio de cobre",
        "conduite" => "conduite basico",
        "conduite_avancado" => "conduite avancado",
        "conduite_elite" => "conduite elite",
        "cabo" => "cabo de baixa voltagem",
        "cabo_mv" => "cabo de media voltagem",
        "cabo_hv" => "cabo de alta voltagem",
        "circuito" => "circuito basico",
        "celula_dados" => "celula de armazenamento 1k",
        "celula_4k" => "celula de armazenamento 4k",
        "celula_16k" => "celula de armazenamento 16k",
        "po" => "po de ferro",
        "po_cobre" => "po de cobre",
        _ => "po de ouro",
    }
}

fn nome_da_maquina(id: &str) -> &'static str {
    match id {
        "motor" => "motor eletrico",
        "gerador" => "gerador a carvao",
        "controlador" => "controlador de armazenamento",
        "terminal" => "terminal de armazenamento",
        "bateria" => "bateria",
        "triturador" => "triturador eletrico",
        "fornalha_eletrica" => "fornalha eletrica",
        "compressor" => "compressor",
        "drive" => "drive de celulas",
        "interface" => "interface de armazenamento",
        "cpu" => "cpu de crafting",
        "caixa_transmissao" => "caixa de transmissao",
        "moedor" => "moedor cinetico",
        "prensa" => "prensa mecanica",
        "misturador" => "misturador cinetico",
        _ => "serraria cinetica",
    }
}

/// Rasteriza a malha extrudada com textura nearest + depth, numa
/// célula, com rotação extra (yaw) para conferir espessura/verso.
fn desenha_extrudado(
    canvas: &mut Canvas,
    vp: (i32, i32, i32, i32),
    pixels: &[[u8; 4]; 256],
    cat: Categoria,
    yaw_extra: f32,
    pitch_extra: f32,
) {
    let p = pose(cat);
    let mascara = Mascara::de_pixels(pixels, 16);
    let malha = extrudar(&mascara, p.tamanho, ESPESSURA);
    let (pitch, yaw, roll) = (p.rot[0] + pitch_extra, p.rot[1] + yaw_extra, p.rot[2]);
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();
    let rotate = |v: [f32; 3]| {
        let v = [v[0] * cr - v[1] * sr, v[0] * sr + v[1] * cr, v[2]];
        let v = [v[0], v[1] * cp - v[2] * sp, v[1] * sp + v[2] * cp];
        [v[0] * cy + v[2] * sy, v[1], -v[0] * sy + v[2] * cy]
    };
    // Projeção perspectiva simples (fov 70, como o passe da mão),
    // centrada na célula; mira no centro para conferir invasão.
    let f = 1.0 / (35f32.to_radians()).tan();
    let project = |v: [f32; 3]| {
        let pos = [v[0] + p.pos[0] - 0.50, v[1] + p.pos[1] + 0.44, v[2] + p.pos[2]];
        let d = (-pos[2]).max(0.05);
        (
            vp.0 as f32 + (0.5 + pos[0] * f / d * 0.5) * vp.2 as f32,
            vp.1 as f32 + (0.5 - pos[1] * f / d * 0.5) * vp.3 as f32,
            d,
        )
    };
    for quad in &malha {
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let pts: Vec<(f32, f32, f32)> =
                tri.iter().map(|&i| project(rotate(quad.corners[i]))).collect();
            let uvs: Vec<[f32; 2]> = tri.iter().map(|&i| quad.uv[i]).collect();
            let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
                (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
            };
            let a2 = (pts[0].0, pts[0].1);
            let b2 = (pts[1].0, pts[1].1);
            let c2 = (pts[2].0, pts[2].1);
            let area = edge(a2, b2, c2);
            if area.abs() < f32::EPSILON {
                continue;
            }
            let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(vp.0 as f32) as i32;
            let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil().min((vp.0 + vp.2 - 1) as f32) as i32;
            let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(vp.1 as f32) as i32;
            let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min((vp.1 + vp.3 - 1) as f32) as i32;
            for py in min_y..=max_y {
                for px in min_x..=max_x {
                    let c = (px as f32 + 0.5, py as f32 + 0.5);
                    let w0 = edge(b2, c2, c) / area;
                    let w1 = edge(c2, a2, c) / area;
                    let w2 = edge(a2, b2, c) / area;
                    if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                        continue;
                    }
                    let d = pts[0].2 * w0 + pts[1].2 * w1 + pts[2].2 * w2;
                    let idx = py as usize * canvas.w + px as usize;
                    if d >= canvas.depth[idx] {
                        continue;
                    }
                    let u = uvs[0][0] * w0 + uvs[1][0] * w1 + uvs[2][0] * w2;
                    let v = uvs[0][1] * w0 + uvs[1][1] * w1 + uvs[2][1] * w2;
                    let tx = (u.clamp(0.0, 0.999) * 16.0) as usize;
                    let ty = (v.clamp(0.0, 0.999) * 16.0) as usize;
                    let tex = pixels[ty * 16 + tx];
                    if tex[3] < 128 {
                        continue;
                    }
                    canvas.depth[idx] = d;
                    canvas.px[idx] = [
                        tex[0] as f32 / 255.0 * quad.shade,
                        tex[1] as f32 / 255.0 * quad.shade,
                        tex[2] as f32 / 255.0 * quad.shade,
                    ];
                }
            }
        }
    }
}

fn viewmodel(dir: &std::path::Path) {
    let registry = ItemRegistry::new();
    let atlas = sprite_atlas();
    println!(
        "sprite atlas: {} itens, {} malhas geradas no carregamento, {} camadas",
        atlas.itens.len(),
        atlas.malhas_geradas,
        atlas.total_camadas()
    );
    // (nome, categoria esperada) — plano, ferramenta, bloco, UV_DEBUG.
    let casos: [(&str, &str); 6] = [
        ("engrenagem", "plano: engrenagem (furo)"),
        ("correia transportadora", "plano: correia (anel)"),
        ("picareta de diamante", "ferramenta: picareta"),
        ("espada de ferro", "ferramenta: espada"),
        ("tocha", "plano: tocha"),
        ("gerador a carvao", "bloco: gerador (frente)"),
    ];
    let angulos = [(0.0f32, 0.0f32, "repouso"), (0.9, 0.0, "lado"), (2.6, 0.3, "verso"), (-0.7, -0.5, "3/4 cima")];
    let (cw, ch) = (320usize, 300usize);
    let mut canvas = Canvas::new(cw * angulos.len(), ch * (casos.len() + 1), [0.35, 0.55, 0.80]);
    // Fundo: céu/grama simples + mira no centro de cada célula.
    for row in 0..=casos.len() {
        for col in 0..angulos.len() {
            let (x, y) = (col * cw, row * ch);
            canvas.rect(x as i32, (y + ch * 2 / 3) as i32, cw as i32, (ch / 3) as i32, [0.30, 0.55, 0.25]);
            canvas.rect((x + cw / 2 - 1) as i32, (y + ch / 2 - 10) as i32, 2, 20, [1.0, 1.0, 1.0]);
            canvas.rect((x + cw / 2 - 10) as i32, (y + ch / 2 - 1) as i32, 20, 2, [1.0, 1.0, 1.0]);
            texto(&mut canvas, angulos[col].2, x as i32 + 8, y as i32 + 6, 200, 30, [1.0, 1.0, 1.0, 1.0]);
        }
    }
    for (row, (nome, legenda)) in casos.iter().enumerate() {
        let def = registry.all().iter().find(|d| d.name == *nome).expect("item");
        let cat = categoria(def);
        let pixels = if let Some(image) = jogo_voxel::texpack::item_icon(nome) {
            // Sprite real do pacote do David (como no jogo).
            let img = image.first_frame();
            let mut out = [[0u8; 4]; 256];
            for y in 0..16u32 {
                for x in 0..16u32 {
                    out[(y * 16 + x) as usize] =
                        img.pixel(x * img.width / 16, y * img.height / 16);
                }
            }
            out
        } else if let Some(icone) = icone_plano_do_nome(nome) {
            icone.pixels()
        } else if let Some(maquina) = maquina_do_nome(nome) {
            jogo_voxel::icones::machine_front_pixels(maquina)
        } else {
            jogo_voxel::hud::icon_sprite_pixels(nome, def.color).unwrap_or([[0; 4]; 256])
        };
        for (col, (yaw, pitch, _)) in angulos.iter().enumerate() {
            let vp = ((col * cw) as i32, (row * ch) as i32, cw as i32, ch as i32);
            // Bloco na mão é cubo; aqui a frente extrudada mostra o
            // glifo — a miniatura 3D está na folha de contato.
            desenha_extrudado(&mut canvas, vp, &pixels, cat, *yaw, *pitch);
        }
        texto(&mut canvas, legenda, 8, (row * ch + ch - 36) as i32, 310, 30, [1.0, 1.0, 0.6, 1.0]);
    }
    // Linha UV_DEBUG.
    let row = casos.len();
    let pixels = jogo_voxel::icones::uv_debug_pixels();
    for (col, (yaw, pitch, _)) in angulos.iter().enumerate() {
        let vp = ((col * cw) as i32, (row * ch) as i32, cw as i32, ch as i32);
        desenha_extrudado(&mut canvas, vp, &pixels, Categoria::Plano, *yaw, *pitch);
    }
    texto(&mut canvas, "UV_DEBUG (diagnostico)", 8, (row * ch + ch - 36) as i32, 310, 30, [1.0, 1.0, 0.6, 1.0]);
    canvas.write_ppm(&dir.join("previa-viewmodel.ppm"));
}

fn criativo(dir: &std::path::Path) {
    // Grade criativa real (build_creative_ui) com itens próprios e
    // vanilla misturados; pacote externo entra se descoberto.
    let registry = ItemRegistry::new();
    let nomes = [
        "bloco de grama", "picareta de diamante", "engrenagem", "eixo", "correia transportadora",
        "roda dagua", "manivela", "placa de cobre", "fio de cobre", "conduite basico",
        "cabo de alta voltagem", "circuito basico", "celula de armazenamento 4k", "po de ouro",
        "gerador a carvao", "bateria", "triturador eletrico", "fornalha eletrica", "compressor",
        "controlador de armazenamento", "drive de celulas", "terminal de armazenamento",
        "interface de armazenamento", "cpu de crafting", "motor eletrico", "caixa de transmissao",
        "moedor cinetico", "prensa mecanica", "misturador cinetico", "serraria cinetica",
        "barra de ferro", "diamante", "maca", "bau", "cama", "tocha",
    ];
    let pagina: Vec<SlotView> = nomes
        .iter()
        .map(|nome| {
            let def = registry.all().iter().find(|d| d.name == *nome).expect("item");
            SlotView {
                color: Some([def.color[0], def.color[1], def.color[2], 1.0]),
                count: 64,
                icon: jogo_voxel::hud::classify_icon(jogo_voxel::hud::IconHints {
                    name: def.name,
                    places_block: def.places.is_some(),
                    tile: def.tile,
                    ..Default::default()
                }),
                tile: def.tile,
                name: Some(def.name),
                ..Default::default()
            }
        })
        .collect();
    let aspect = 1280.0 / 720.0;
    let layout = creative_layout(aspect);
    let inventory = [SlotView::default(); 36];
    let verts = build_creative_ui(aspect, &layout, &pagina, &inventory, None, (0.0, 0.0), "", false, 0, 1, None);
    let mut canvas = Canvas::new(1280, 720, [0.08, 0.09, 0.12]);
    canvas.hud(&verts, (0, 0, 1280, 720));
    canvas.write_ppm(&dir.join("previa-icones-criativo.ppm"));
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let dir = std::path::Path::new(&dir);
    contato(dir);
    viewmodel(dir);
    criativo(dir);
}
