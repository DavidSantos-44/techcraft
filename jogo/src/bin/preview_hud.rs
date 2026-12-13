//! Prévia headless do HUD detalhado (sem janela/GPU): rasteriza os
//! vértices puros de `hud` num PPM 1280x720 para conferência visual
//! dos ícones/molduras/corações — mesmo padrão do `preview_ui.rs`.
//!
//! Uso: `cargo run --release --bin preview_hud -- [pasta-de-saida]`
//! Com pacote externo descoberto (ou `TEXTURAS_MINECRAFT`), os
//! ícones nomeados e os sprites de status saem do pacote.
//! Gera `previa-hud.ppm` (survival completo + inventário embutido)
//! e `previa-hud-inventario.ppm` (inventário em tela cheia).

use jogo_voxel::hud::{
    build_air_hud, build_effect_hud, build_inventory_ui_timed, build_survival_hud_timed,
    inventory_layout, push_text, EffectView, HudVertex, IconKind, SlotView,
};

const W: usize = 1280;
const H: usize = 720;

fn rasterize(verts: &[HudVertex]) -> Vec<[f32; 3]> {
    // Fundo: gradiente céu->grama imitando o mundo atrás do HUD.
    let mut img = vec![[0.0f32; 3]; W * H];
    for y in 0..H {
        let t = y as f32 / H as f32;
        let color = if t < 0.62 {
            [0.35 + 0.25 * t, 0.62 - 0.08 * t, 0.92 - 0.25 * t]
        } else {
            [0.30, 0.58 - 0.35 * (t - 0.62), 0.24]
        };
        for x in 0..W {
            img[y * W + x] = color;
        }
    }
    let to_px = |p: [f32; 2]| {
        (
            (p[0] * 0.5 + 0.5) * W as f32,
            (0.5 - p[1] * 0.5) * H as f32,
        )
    };
    for tri in verts.chunks_exact(3) {
        let pts: [(f32, f32); 3] = [to_px(tri[0].position), to_px(tri[1].position), to_px(tri[2].position)];
        let color = tri[0].color;
        let alpha = color[3].clamp(0.0, 1.0);
        if alpha <= 0.0 {
            continue;
        }
        let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
        let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil().min(W as f32 - 1.0) as i32;
        let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
        let max_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().min(H as f32 - 1.0) as i32;
        let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
            (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
        };
        let area = edge(pts[0], pts[1], pts[2]);
        if area.abs() < f32::EPSILON {
            continue;
        }
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let c = (px as f32 + 0.5, py as f32 + 0.5);
                let w0 = edge(pts[1], pts[2], c) / area;
                let w1 = edge(pts[2], pts[0], c) / area;
                let w2 = edge(pts[0], pts[1], c) / area;
                if w0 >= -0.000001 && w1 >= -0.000001 && w2 >= -0.000001 {
                    let idx = py as usize * W + px as usize;
                    for c in 0..3 {
                        img[idx][c] = img[idx][c] * (1.0 - alpha) + color[c] * alpha;
                    }
                }
            }
        }
    }
    img
}

fn write_ppm(path: &std::path::Path, img: &[[f32; 3]]) {
    let mut out = format!("P6\n{W} {H}\n255\n").into_bytes();
    for px in img {
        for c in px {
            out.push((c.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    std::fs::write(path, out).expect("gravar previa");
    println!("previa: {}", path.display());
}

fn slot(icon: IconKind, color: [f32; 3], count: u8) -> SlotView {
    SlotView {
        color: Some([color[0], color[1], color[2], 1.0]),
        count,
        icon,
        ..Default::default()
    }
}

/// Itens variados para encher inventário/hotbar da prévia.
fn sample_items() -> Vec<SlotView> {
    let mut grass = slot(IconKind::Block, [0.55, 0.38, 0.22], 64);
    grass.accent = Some([0.35, 0.75, 0.30, 1.0]);
    grass.tile = 3;
    let mut stone = slot(IconKind::Block, [0.52, 0.52, 0.55], 48);
    stone.tile = 9;
    let mut planks = slot(IconKind::Block, [0.72, 0.56, 0.34], 32);
    planks.tile = 17;
    let mut pickaxe = slot(IconKind::Pickaxe, [0.45, 0.92, 0.94], 1);
    pickaxe.durability_frac = Some(0.72);
    pickaxe.enchanted = true;
    let mut sword = slot(IconKind::Sword, [0.90, 0.90, 0.94], 1);
    sword.durability_frac = Some(0.35);
    let mut axe = slot(IconKind::Axe, [0.62, 0.48, 0.28], 1);
    axe.durability_frac = Some(0.9);
    let mut items = vec![
        grass,
        pickaxe,
        sword,
        slot(IconKind::Apple, [0.88, 0.18, 0.16], 12),
        slot(IconKind::Ingot, [0.85, 0.85, 0.88], 24),
        slot(IconKind::Potion, [0.92, 0.30, 0.42], 3),
        stone,
        slot(IconKind::Bread, [0.82, 0.62, 0.34], 8),
        slot(IconKind::Gem, [0.45, 0.92, 0.94], 5),
        axe,
        slot(IconKind::Shovel, [0.52, 0.52, 0.55], 1),
        slot(IconKind::Hoe, [0.85, 0.85, 0.88], 1),
        slot(IconKind::Meat, [0.78, 0.36, 0.34], 6),
        slot(IconKind::Drumstick, [0.85, 0.52, 0.22], 4),
        slot(IconKind::Carrot, [0.95, 0.52, 0.14], 16),
        slot(IconKind::Ingot, [0.99, 0.84, 0.25], 9),
        slot(IconKind::Dust, [0.92, 0.16, 0.14], 40),
        slot(IconKind::Stick, [0.55, 0.42, 0.25], 64),
        slot(IconKind::Nugget, [0.99, 0.84, 0.25], 18),
        slot(IconKind::Chunk, [0.20, 0.20, 0.22], 30),
        slot(IconKind::Bucket, [0.30, 0.55, 0.95], 1),
        slot(IconKind::Book, [0.62, 0.30, 0.24], 2),
        slot(IconKind::Helmet, [0.85, 0.85, 0.88], 1),
        slot(IconKind::Chestplate, [0.85, 0.85, 0.88], 1),
        slot(IconKind::Leggings, [0.85, 0.85, 0.88], 1),
        slot(IconKind::Boots, [0.85, 0.85, 0.88], 1),
        slot(IconKind::Bow, [0.62, 0.48, 0.28], 1),
        slot(IconKind::Arrow, [0.80, 0.80, 0.82], 64),
        planks,
        slot(IconKind::Egg, [0.92, 0.86, 0.72], 7),
        slot(IconKind::Bone, [0.92, 0.90, 0.82], 11),
        slot(IconKind::Paper, [0.94, 0.92, 0.84], 20),
        slot(IconKind::Plant, [0.40, 0.72, 0.32], 14),
        slot(IconKind::Cell, [0.35, 0.75, 0.98], 1),
        slot(IconKind::Generic, [0.72, 0.42, 0.98], 1),
        slot(IconKind::Potion, [0.35, 0.75, 0.98], 2),
    ];
    // Nomes PT na mesma ordem: chave do ícone do pacote externo
    // (`texpack`). Sem pacote, o HUD cai no ícone procedural.
    let names: [Option<&str>; 36] = [
        Some("bloco de grama"),
        Some("picareta de diamante"),
        Some("espada de ferro"),
        Some("maca"),
        Some("barra de ferro"),
        Some("pocao de cura"),
        Some("pedra"),
        Some("pao"),
        Some("diamante"),
        Some("machado de ferro"),
        Some("pa de ferro"),
        Some("enxada de ferro"),
        Some("porco assado"),
        Some("carneiro assado"),
        Some("cenoura"),
        Some("barra de ouro"),
        Some("po de redstone"),
        Some("graveto"),
        Some("pepita de ouro"),
        Some("carvao"),
        Some("balde de agua"),
        Some("livro"),
        Some("capacete de ferro"),
        Some("peitoral de ferro"),
        Some("calca de ferro"),
        Some("botas de ferro"),
        None, // arco: sem mapeamento, procedural
        None, // flecha: idem
        Some("tabuas"),
        None, // ovo: idem
        Some("osso"),
        Some("papel"),
        Some("muda"),
        None, // célula tech: desenho nosso
        None, // genérico
        Some("pocao de velocidade"),
    ];
    for (item, name) in items.iter_mut().zip(names) {
        item.name = name;
    }
    items
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).expect("criar pasta de saida");
    let aspect = W as f32 / H as f32;
    let items = sample_items();

    // --- survival: hotbar variada, vida/fome pela metade, XP, ar,
    // efeitos, mira e inventário embutido no canto superior direito.
    let mut hotbar = [SlotView::default(); 9];
    hotbar.copy_from_slice(&items[..9]);
    let mut verts = build_survival_hud_timed(
        aspect, 1, hotbar, 13.0, 11.0, Some(0.55), false, 0.68, 17, 1.25,
    );
    verts.extend(build_air_hud(aspect, 13.0));
    verts.extend(build_effect_hud(
        aspect,
        &[
            EffectView { color: [0.85, 0.35, 0.55], amplifier: 1, remaining_secs: 74.0, name: "regeneracao" },
            EffectView { color: [0.45, 0.75, 0.98], amplifier: 0, remaining_secs: 42.0, name: "respiracao aquatica" },
        ],
        true,
    ));
    push_text(&mut verts, "HUD survival: icones, coracoes, fome, XP, ar", -0.97, 0.94, 0.013, aspect, [1.0, 1.0, 1.0, 0.95]);

    // Inventário reduzido embutido (escala/translação dos vértices).
    let layout = inventory_layout(aspect, 3, 3);
    let mut inventory = [SlotView::default(); 36];
    inventory.copy_from_slice(&items[..36]);
    let craft: Vec<SlotView> = items[9..18].to_vec();
    let inv = build_inventory_ui_timed(
        aspect,
        &layout,
        &inventory,
        &craft,
        items[2],
        Some(items[5]),
        (0.18, 0.05),
        1.25,
    );
    let (scale, dx, dy) = (0.68, 0.48, 0.22);
    verts.extend(inv.into_iter().skip(6).map(|mut v| { // pula o fundo escurecido de tela cheia
        v.position = [v.position[0] * scale + dx, v.position[1] * scale + dy];
        v
    }));
    println!("previa-hud: {} vertices", verts.len());
    write_ppm(&dir.join("previa-hud.ppm"), &rasterize(&verts));

    // --- inventário em tela cheia (detalhe dos slots/ícones).
    let mut verts = build_inventory_ui_timed(
        aspect,
        &layout,
        &inventory,
        &craft,
        items[1],
        Some(items[3]),
        (0.22, -0.08),
        1.25,
    );
    push_text(&mut verts, "Inventario: icones detalhados por item", -0.97, 0.97, 0.013, aspect, [1.0, 1.0, 1.0, 0.95]);
    println!("previa-hud-inventario: {} vertices", verts.len());
    write_ppm(&dir.join("previa-hud-inventario.ppm"), &rasterize(&verts));
}
