//! Prévia headless das telas de menu (sem janela/GPU): rasteriza os
//! vértices puros de `shell`/`hud` num PPM para conferência visual do
//! layout — foi assim que o erro da foto das Configurações (título e
//! linhas sobrepostos) virou teste em vez de chute.
//!
//! O fundo imita o panorama do mundo que o jogo renderiza atrás das
//! telas de título (céu, sol/lua, morros e terreno em blocos), em
//! versão diurna clara — o pior caso de legibilidade — e noturna,
//! para conferir que a vinheta translúcida do menu funciona nos dois.
//!
//! Uso: `cargo run --release --bin preview_ui -- [pasta-de-saida]`
//! Gera em 1280x720: `previa-titulo.ppm`, `previa-titulo-noite.ppm`,
//! `previa-configuracoes.ppm`, `previa-pausa.ppm`, `previa-morte.ppm`
//! e `previa-fonte.ppm`; mais `previa-titulo-ultrawide.ppm`
//! (1680x720, com hover) e `previa-titulo-4x3.ppm` (960x720).

use jogo_voxel::hud::{
    build_creative_ui, build_inventory_ui, build_trade_ui, classify_icon, creative_catalog,
    creative_filter, creative_layout, creative_page_range, creative_pages, inventory_layout,
    push_rect, push_text, trade_layout, ArmorKindHint, HudVertex, IconHints, IconKind, SlotView,
    ToolKindHint, TradeOfferView,
};
use jogo_voxel::item::ItemRegistry;
use jogo_voxel::shell::{
    build_create_screen, build_death_screen, build_loading_screen, build_menu_screen,
    build_settings_screen, build_title_screen, build_worlds_screen, confirm_delete_buttons,
    create_buttons, death_buttons, error_buttons, pause_buttons, settings_buttons, title_buttons,
    title_buttons_with_update,
    worlds_buttons, SettingId, Settings, WorldRowView,
};

/// Hash determinístico simples (textura de blocos/estrelas da prévia).
fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Panorama falso atrás do menu: céu com sol (ou lua/estrelas à
/// noite), nuvens em blocos, morros distantes e terreno voxel em
/// degraus com grama/terra e algumas árvores. `night` troca a paleta.
fn panorama(w: usize, h: usize, night: bool) -> Vec<[f32; 3]> {
    let mut img = vec![[0.0f32; 3]; w * h];
    let horizon = h as f32 * 0.58;
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            // Céu: gradiente até o horizonte.
            let sky_t = (y as f32 / horizon).clamp(0.0, 1.0);
            let mut color = if night {
                mix([0.015, 0.03, 0.09], [0.10, 0.16, 0.30], sky_t)
            } else {
                mix([0.30, 0.58, 0.92], [0.78, 0.88, 0.96], sky_t.powf(1.4))
            };
            // Sol (dia) / lua (noite) com halo, canto superior direito.
            let (sx, sy) = (w as f32 * 0.82, h as f32 * 0.16);
            let dist = ((x as f32 - sx).powi(2) + (y as f32 - sy).powi(2)).sqrt();
            let radius = h as f32 * if night { 0.045 } else { 0.055 };
            if dist < radius * 4.5 {
                let glow = (1.0 - dist / (radius * 4.5)).powf(2.0);
                let glow_color = if night {
                    [0.55, 0.65, 0.85]
                } else {
                    [1.0, 0.92, 0.70]
                };
                color = mix(color, glow_color, glow * if night { 0.35 } else { 0.55 });
            }
            if dist < radius {
                color = if night {
                    [0.88, 0.92, 0.98]
                } else {
                    [1.0, 0.97, 0.85]
                };
            }
            // Estrelas à noite (só no céu).
            if night && (y as f32) < horizon && hash2(x as i32 / 3, y as i32 / 3) % 211 == 0 {
                color = mix(color, [0.9, 0.95, 1.0], 0.8);
            }
            // Nuvens em blocos (retângulos chapados com textura leve).
            let cloud = |cx: f32, cy: f32, cw: f32, ch: f32| {
                (fx - cx).abs() < cw && (fy - cy).abs() < ch
            };
            if cloud(0.18, 0.14, 0.13, 0.028)
                || cloud(0.24, 0.105, 0.08, 0.024)
                || cloud(0.62, 0.09, 0.10, 0.024)
                || cloud(0.90, 0.30, 0.11, 0.026)
                || cloud(0.05, 0.34, 0.09, 0.024)
            {
                let shade = 0.92 + 0.08 * ((hash2(x as i32 / 24, y as i32 / 24) % 5) as f32 / 4.0);
                let base = if night {
                    [0.16, 0.20, 0.30]
                } else {
                    [0.97, 0.98, 1.0]
                };
                color = [base[0] * shade, base[1] * shade, base[2] * shade];
            }
            // Morros distantes (silhueta ondulada em dois planos).
            let hill_far = horizon - h as f32 * 0.10
                - (fx * 9.0).sin() * h as f32 * 0.035
                - (fx * 23.0 + 1.7).sin() * h as f32 * 0.016;
            let hill_near = horizon - h as f32 * 0.015
                - (fx * 6.0 + 0.8).sin() * h as f32 * 0.045
                - (fx * 17.0).sin() * h as f32 * 0.014;
            if (y as f32) > hill_far {
                color = if night {
                    [0.05, 0.10, 0.13]
                } else {
                    [0.36, 0.58, 0.52]
                };
            }
            if (y as f32) > hill_near {
                color = if night {
                    [0.04, 0.09, 0.07]
                } else {
                    [0.30, 0.62, 0.34]
                };
            }
            // Terreno em degraus de bloco no primeiro plano: topo de
            // grama, lateral de terra com ruído, escurecendo com a
            // profundidade (perspectiva barata, cara de voxel).
            let ground_top = horizon + h as f32 * 0.10
                + ((fx * 7.0 + 0.4).sin() * 0.5 + 0.5) * h as f32 * 0.05;
            if (y as f32) > ground_top {
                let depth = ((y as f32 - ground_top) / (h as f32 - ground_top)).clamp(0.0, 1.0);
                let block = (h as f32 * 0.055).max(8.0);
                let bx = (x as f32 / block) as i32;
                let by = ((y as f32 - ground_top) / block) as i32;
                let noise = (hash2(bx * 7 + by, by * 13 - bx) % 9) as f32 / 8.0;
                let grass = if night {
                    [0.07, 0.20, 0.09]
                } else {
                    [0.32, 0.72, 0.28]
                };
                let dirt = if night {
                    [0.13, 0.09, 0.06]
                } else {
                    [0.48, 0.34, 0.20]
                };
                let mut c = if by == 0 && (y as f32 - ground_top) < block * 0.45 {
                    mix(grass, [grass[0] * 0.7, grass[1] * 0.75, grass[2] * 0.7], noise * 0.6)
                } else {
                    mix(dirt, [dirt[0] * 0.65, dirt[1] * 0.65, dirt[2] * 0.65], noise * 0.7)
                };
                let shade = 1.0 - depth * 0.35;
                c = [c[0] * shade, c[1] * shade, c[2] * shade];
                color = c;
            }
            // Árvores: tronco + copa em blocos, em posições fixas.
            for (tx, ts) in [(0.10f32, 1.0f32), (0.88, 1.25), (0.72, 0.8), (0.26, 0.7)] {
                let trunk_w = 0.008 * ts;
                let trunk_top = 0.60 - 0.10 * ts;
                if (fx - tx).abs() < trunk_w && fy > trunk_top && fy < 0.66 {
                    color = if night {
                        [0.10, 0.07, 0.04]
                    } else {
                        [0.36, 0.25, 0.15]
                    };
                }
                let leaf_w = 0.045 * ts;
                let leaf_cy = trunk_top - 0.045 * ts;
                if (fx - tx).abs() < leaf_w && (fy - leaf_cy).abs() < 0.075 * ts {
                    let noise = (hash2(x as i32 / 14, y as i32 / 14) % 7) as f32 / 6.0;
                    let leaf = if night {
                        [0.05, 0.16, 0.07]
                    } else {
                        [0.20, 0.58, 0.22]
                    };
                    color = mix(leaf, [leaf[0] * 0.6, leaf[1] * 0.65, leaf[2] * 0.6], noise * 0.7);
                }
            }
            img[y * w + x] = color;
        }
    }
    img
}

fn rasterize(verts: &[HudVertex], w: usize, h: usize, night: bool) -> Vec<[f32; 3]> {
    let mut img = panorama(w, h, night);
    let to_px = |p: [f32; 2]| {
        (
            (p[0] * 0.5 + 0.5) * w as f32,
            (0.5 - p[1] * 0.5) * h as f32,
        )
    };
    for tri in verts.chunks_exact(3) {
        let pts: [(f32, f32); 3] = [
            to_px(tri[0].position),
            to_px(tri[1].position),
            to_px(tri[2].position),
        ];
        let color = tri[0].color;
        let alpha = color[3].clamp(0.0, 1.0);
        if alpha <= 0.0 {
            continue;
        }
        let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
        let max_x = pts
            .iter()
            .map(|p| p.0)
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(w as f32 - 1.0) as i32;
        let min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as i32;
        let max_y = pts
            .iter()
            .map(|p| p.1)
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(h as f32 - 1.0) as i32;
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
                if w0 >= -1e-6 && w1 >= -1e-6 && w2 >= -1e-6 {
                    let idx = py as usize * w + px as usize;
                    for c in 0..3 {
                        img[idx][c] = img[idx][c] * (1.0 - alpha) + color[c] * alpha;
                    }
                }
            }
        }
    }
    img
}

fn write_ppm(path: &std::path::Path, img: &[[f32; 3]], w: usize, h: usize) {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in img {
        for c in px {
            out.push((c.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    std::fs::write(path, out).expect("gravar previa");
    println!("previa: {}", path.display());
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).expect("criar pasta de saida");
    let (w, h) = (1280usize, 720usize);
    let aspect = w as f32 / h as f32;

    // Tela inicial sobre panorama diurno claro (pior caso) e noturno.
    let buttons = title_buttons(aspect, true);
    let verts = build_title_screen(aspect, &buttons, 0, None, 1.3);
    write_ppm(&dir.join("previa-titulo.ppm"), &rasterize(&verts, w, h, false), w, h);
    write_ppm(
        &dir.join("previa-titulo-noite.ppm"),
        &rasterize(&verts, w, h, true),
        w,
        h,
    );
    // Sem mundos: JOGAR desabilitado.
    let buttons = title_buttons(aspect, false);
    let verts = build_title_screen(aspect, &buttons, 1, None, 1.3);
    write_ppm(
        &dir.join("previa-titulo-sem-mundo.ppm"),
        &rasterize(&verts, w, h, false),
        w,
        h,
    );

    // Ultrawide (21:9) com hover no segundo botão, e 4:3.
    let (uw, uh) = (1680usize, 720usize);
    let uaspect = uw as f32 / uh as f32;
    let buttons = title_buttons(uaspect, true);
    let verts = build_title_screen(uaspect, &buttons, 0, Some(1), 1.3);
    write_ppm(
        &dir.join("previa-titulo-ultrawide.ppm"),
        &rasterize(&verts, uw, uh, false),
        uw,
        uh,
    );
    let (fw, fh) = (960usize, 720usize);
    let faspect = fw as f32 / fh as f32;
    let buttons = title_buttons(faspect, true);
    let verts = build_title_screen(faspect, &buttons, 2, None, 1.3);
    write_ppm(
        &dir.join("previa-titulo-4x3.ppm"),
        &rasterize(&verts, fw, fh, false),
        fw,
        fh,
    );

    // Tela inicial COM atualização disponível (regressão 2026-12-12:
    // botão dourado pulsante no topo, pílula abaixo dos botões).
    for (name, pw, ph) in [
        ("previa-titulo-atualizar.ppm", w, h),
        ("previa-titulo-atualizar-4x3.ppm", fw, fh),
        ("previa-titulo-atualizar-ultrawide.ppm", uw, uh),
    ] {
        let paspect = pw as f32 / ph as f32;
        let buttons = title_buttons_with_update(
            paspect,
            true,
            Some(("ATUALIZAR PARA V-GEOGRAFIA", true)),
        );
        let verts = build_title_screen(paspect, &buttons, 1, None, 0.7);
        write_ppm(&dir.join(name), &rasterize(&verts, pw, ph, false), pw, ph);
    }

    // Configurações com os valores padrão (a tela da foto do David).
    let settings = Settings::default();
    let rows_settings: Vec<(String, String)> = SettingId::ALL
        .iter()
        .map(|id| {
            (
                id.label().to_string(),
                format!("< {} >", settings.value_text(*id)),
            )
        })
        .collect();
    let back = settings_buttons(aspect).remove(0);
    let verts = build_settings_screen(aspect, &rows_settings, 0, None, &back, false);
    write_ppm(
        &dir.join("previa-configuracoes.ppm"),
        &rasterize(&verts, w, h, false),
        w,
        h,
    );

    let buttons = pause_buttons(aspect);
    let verts = build_menu_screen(
        aspect,
        "PAUSADO",
        "O mundo parou - Esc volta",
        &buttons,
        0,
        None,
    );
    write_ppm(&dir.join("previa-pausa.ppm"), &rasterize(&verts, w, h, false), w, h);


    // Mundos: lista cheia (selecionado + hover), vazia, confirmação
    // de apagar e proporção extrema 4:3.
    let rows: Vec<WorldRowView> = [
        ("Mundo Principal", "sobrevivência - seed 20261212 - 12/12/2026 - 4,2 MB"),
        ("Base da Vila", "sobrevivência - seed 987654 - 10/12/2026 - 1,8 MB"),
        ("Teste Criativo", "criativo - seed 42 - 08/12/2026 - 640 KB"),
        ("Mundo Antigo", "sobrevivência - seed ? - 01/12/2026 - 2,1 MB"),
    ]
    .iter()
    .map(|(name, detail)| WorldRowView {
        name: name.to_string(),
        detail: detail.to_string(),
    })
    .collect();
    let buttons = worlds_buttons(aspect, true);
    let verts = build_worlds_screen(aspect, &rows, Some(1), Some(2), &buttons, 0, None, None);
    write_ppm(&dir.join("previa-mundos.ppm"), &rasterize(&verts, w, h, false), w, h);
    let buttons = worlds_buttons(aspect, false);
    let verts = build_worlds_screen(aspect, &[], None, None, &buttons, 1, None, None);
    write_ppm(&dir.join("previa-mundos-vazio.ppm"), &rasterize(&verts, w, h, false), w, h);
    let buttons = confirm_delete_buttons(aspect);
    let verts = build_worlds_screen(
        aspect,
        &rows,
        Some(1),
        None,
        &buttons,
        1,
        None,
        Some("Apagar Base da Vila para sempre?"),
    );
    write_ppm(&dir.join("previa-mundos-apagar.ppm"), &rasterize(&verts, w, h, false), w, h);
    let buttons = worlds_buttons(faspect, true);
    let verts = build_worlds_screen(faspect, &rows, Some(0), None, &buttons, 0, Some(3), None);
    write_ppm(&dir.join("previa-mundos-4x3.ppm"), &rasterize(&verts, fw, fh, false), fw, fh);

    // Criar mundo: foco no nome e no modo; extremo ultrawide.
    let buttons = create_buttons(aspect);
    let verts = build_create_screen(
        aspect,
        ["Mundo do David", "(aleatória)", "< sobrevivência >"],
        0,
        &buttons,
        0,
        None,
    );
    write_ppm(&dir.join("previa-criar-mundo.ppm"), &rasterize(&verts, w, h, false), w, h);
    let buttons = create_buttons(uaspect);
    let verts = build_create_screen(
        uaspect,
        ["Base Nova", "20261212", "< criativo >"],
        2,
        &buttons,
        0,
        Some(0),
    );
    write_ppm(
        &dir.join("previa-criar-mundo-ultrawide.ppm"),
        &rasterize(&verts, uw, uh, false),
        uw,
        uh,
    );

    // Configurações ultrawide (extremo) com hover.
    let back = settings_buttons(uaspect).remove(0);
    let verts = build_settings_screen(uaspect, &rows_settings, 2, Some(4), &back, false);
    write_ppm(
        &dir.join("previa-configuracoes-ultrawide.ppm"),
        &rasterize(&verts, uw, uh, false),
        uw,
        uh,
    );

    // Morte (véu vermelho), erro e carregamento.
    let buttons = death_buttons(aspect);
    let verts = build_death_screen(
        aspect,
        "Nível 12 - seus itens ficaram onde você caiu",
        &buttons,
        0,
        None,
    );
    write_ppm(&dir.join("previa-morte.ppm"), &rasterize(&verts, w, h, false), w, h);
    let buttons = error_buttons(aspect);
    let verts = build_menu_screen(
        aspect,
        "NÃO DEU PARA ABRIR O MUNDO",
        "SAVE CORROMPIDO - O ARQUIVO FICOU INTACTO",
        &buttons,
        0,
        None,
    );
    write_ppm(&dir.join("previa-erro.ppm"), &rasterize(&verts, w, h, false), w, h);
    let verts = build_loading_screen(aspect, "Abrindo Mundo Principal", 0.65);
    write_ppm(&dir.join("previa-carregamento.ppm"), &rasterize(&verts, w, h, false), w, h);
    let verts = build_loading_screen(faspect, "Criando Mundo do David", 0.25);
    write_ppm(
        &dir.join("previa-carregamento-4x3.ppm"),
        &rasterize(&verts, fw, fh, false),
        fw,
        fh,
    );

    // Inventário e comércio no painel TechCraft.
    let mut inventory = [SlotView::default(); 36];
    inventory[0] = SlotView::new(IconKind::Pickaxe, [0.45, 0.85, 0.90, 1.0], 1);
    inventory[1] = SlotView::new(IconKind::Block, [0.55, 0.40, 0.25, 1.0], 64);
    inventory[2] = SlotView::new(IconKind::Apple, [0.90, 0.20, 0.20, 1.0], 12);
    inventory[9] = SlotView::new(IconKind::Gem, [0.20, 0.90, 0.45, 1.0], 7);
    inventory[10] = SlotView::new(IconKind::Sword, [0.80, 0.82, 0.88, 1.0], 1);
    inventory[18] = SlotView::new(IconKind::Bread, [0.85, 0.65, 0.35, 1.0], 23);
    let layout = inventory_layout(aspect, 3, 3);
    let craft = [SlotView::default(); 9];
    let output = SlotView::new(IconKind::Block, [0.70, 0.55, 0.35, 1.0], 4);
    let verts = build_inventory_ui(aspect, &layout, &inventory, &craft, output, None, (0.0, 0.0));
    write_ppm(&dir.join("previa-inventario.ppm"), &rasterize(&verts, w, h, false), w, h);

    let offers: Vec<TradeOfferView> = [
        ("20 TRIGO = 1 ESMERALDA", 3u8, false, true),
        ("1 ESMERALDA = 6 PÃES", 0, false, true),
        ("15 CARVÃO = 1 ESMERALDA", 12, false, false),
        ("1 ESMERALDA = 1 PICARETA", 0, true, false),
    ]
    .iter()
    .map(|(label, uses, locked, affordable)| TradeOfferView {
        cost: SlotView::new(IconKind::Gem, [0.20, 0.90, 0.45, 1.0], 1),
        result: SlotView::new(IconKind::Bread, [0.85, 0.65, 0.35, 1.0], 6),
        label: label.to_string(),
        uses: *uses,
        max_uses: 12,
        locked: *locked,
        affordable: *affordable,
    })
    .collect();
    let layout = trade_layout(aspect);
    let verts = build_trade_ui(
        aspect,
        &layout,
        "FAZENDEIRO - NÍVEL 2",
        "Troque com o aldeão - esmeralda é a moeda",
        &offers,
        &inventory,
        None,
        (0.0, 0.0),
    );
    write_ppm(&dir.join("previa-comercio.ppm"), &rasterize(&verts, w, h, false), w, h);

    // Inventário criativo: catálogo real do registro (página 1),
    // busca filtrada focada e proporção 4:3.
    let registry = ItemRegistry::new();
    let catalog = creative_catalog(&registry);
    let slot_of = |item: jogo_voxel::item::ItemId| {
        let def = registry.get(item).expect("item do catálogo");
        SlotView {
            color: Some([def.color[0], def.color[1], def.color[2], 1.0]),
            count: def.max_stack,
            icon: classify_icon(IconHints {
                name: def.name,
                places_block: def.places.is_some(),
                tool: def.tool.map(|t| match t.kind {
                    jogo_voxel::block::ToolKind::Pickaxe => ToolKindHint::Pickaxe,
                    jogo_voxel::block::ToolKind::Axe => ToolKindHint::Axe,
                    jogo_voxel::block::ToolKind::Sword => ToolKindHint::Sword,
                    jogo_voxel::block::ToolKind::Shovel => ToolKindHint::Shovel,
                    jogo_voxel::block::ToolKind::Hoe => ToolKindHint::Hoe,
                    jogo_voxel::block::ToolKind::Igniter | jogo_voxel::block::ToolKind::Shears | jogo_voxel::block::ToolKind::Brush => ToolKindHint::Other,
                }),
                armor: def.armor.map(|a| match a.slot {
                    jogo_voxel::item::ArmorSlot::Helmet => ArmorKindHint::Helmet,
                    jogo_voxel::item::ArmorSlot::Chestplate => ArmorKindHint::Chestplate,
                    jogo_voxel::item::ArmorSlot::Leggings => ArmorKindHint::Leggings,
                    jogo_voxel::item::ArmorSlot::Boots => ArmorKindHint::Boots,
                }),
                is_food: def.food.is_some(),
                tile: def.tile,
            }),
            tile: def.tile,
            name: Some(def.name),
            ..Default::default()
        }
    };
    let page_views = |items: &[jogo_voxel::item::ItemId]| -> Vec<SlotView> {
        items.iter().map(|item| slot_of(*item)).collect()
    };
    let layout = creative_layout(aspect);
    let range = creative_page_range(0, catalog.len());
    let verts = build_creative_ui(
        aspect,
        &layout,
        &page_views(&catalog[range]),
        &inventory,
        None,
        (0.0, 0.0),
        "",
        false,
        0,
        creative_pages(catalog.len()),
        Some("Grama"),
    );
    write_ppm(&dir.join("previa-criativo.ppm"), &rasterize(&verts, w, h, false), w, h);

    // Página 2 do criativo (tech/cinética/digital ao lado dos
    // vanilla: conferência de paridade de ícone, v7).
    let range = creative_page_range(1, catalog.len());
    let verts = build_creative_ui(
        aspect,
        &layout,
        &page_views(&catalog[range]),
        &inventory,
        None,
        (0.0, 0.0),
        "",
        false,
        1,
        creative_pages(catalog.len()),
        Some("Placa de cobre"),
    );
    write_ppm(&dir.join("previa-criativo-p2.ppm"), &rasterize(&verts, w, h, false), w, h);

    let identidade: fn(&str) -> &str = |name| name;
    let filtrados = creative_filter(&catalog, &registry, "conduite", &identidade);
    let range = creative_page_range(0, filtrados.len());
    let verts = build_creative_ui(
        aspect,
        &layout,
        &page_views(&filtrados[range]),
        &inventory,
        None,
        (0.0, 0.0),
        "conduite",
        true,
        0,
        creative_pages(filtrados.len()),
        Some("Conduíte Básico"),
    );
    write_ppm(&dir.join("previa-criativo-busca.ppm"), &rasterize(&verts, w, h, false), w, h);

    let layout43 = creative_layout(faspect);
    let range = creative_page_range(2, catalog.len());
    let verts = build_creative_ui(
        faspect,
        &layout43,
        &page_views(&catalog[range]),
        &inventory,
        None,
        (0.0, 0.0),
        "",
        false,
        2,
        creative_pages(catalog.len()),
        None,
    );
    write_ppm(&dir.join("previa-criativo-4x3.ppm"), &rasterize(&verts, fw, fh, false), fw, fh);

    // Amostra da fonte: maiúsculas, minúsculas, acentos, dígitos.
    let mut verts = Vec::new();
    push_rect(&mut verts, -1.0, -1.0, 1.0, 1.0, [0.05, 0.08, 0.12, 1.0]);
    let lines = [
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 0.020),
        ("abcdefghijklmnopqrstuvwxyz", 0.020),
        ("ÁÀÂÃÉÊÍÓÔÕÚÇ áàâãéêíóôõúç", 0.020),
        ("0123456789 %.,:;!?-+/()<>", 0.020),
        ("Configurações - Música desligada, visão 75", 0.016),
        ("O coração do aldeão: pão, açúcar e ação!", 0.016),
    ];
    for (i, (line, px_h)) in lines.iter().enumerate() {
        push_text(
            &mut verts,
            line,
            -0.92,
            0.82 - i as f32 * 0.26,
            *px_h,
            aspect,
            [0.97, 0.96, 0.90, 1.0],
        );
    }
    write_ppm(&dir.join("previa-fonte.ppm"), &rasterize(&verts, w, h, false), w, h);
}
