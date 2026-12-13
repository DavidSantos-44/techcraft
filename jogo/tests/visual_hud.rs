//! HUD detalhado: ícones pixel-art/isométricos, molduras bevel,
//! corações/coxinhas, XP, ar e efeitos — geometria pura, sem GPU.
//!
//! Teto documentado: o buffer de HUD do render tem 262144 vértices
//! (`HUD_CAPACITY` em render/mod.rs). Ícone custa ~150-400 vértices
//! (runs horizontais fundidos + sombra), então inventário cheio
//! (36 + crafting 3x3 + saída, todos encantados) deve ficar abaixo
//! de 34000 e o HUD de survival completo abaixo de 12000 — folga
//! grande para texto/debug por cima.

use jogo_voxel::hud::{
    build_air_hud, build_effect_hud, build_hud, build_inventory_ui, build_item_icon,
    build_survival_hud, classify_icon, inventory_layout, ArmorKindHint, EffectView, IconHints,
    IconKind, SlotView, ToolKindHint,
};

const ASPECT: f32 = 16.0 / 9.0;
const HUD_CAPACITY: usize = 262144;

fn slot(icon: IconKind, color: [f32; 3], count: u8) -> SlotView {
    SlotView {
        color: Some([color[0], color[1], color[2], 1.0]),
        count,
        icon,
        ..Default::default()
    }
}

const ALL_ICONS: [IconKind; 30] = [
    IconKind::Block,
    IconKind::Pickaxe,
    IconKind::Axe,
    IconKind::Sword,
    IconKind::Shovel,
    IconKind::Hoe,
    IconKind::Apple,
    IconKind::Bread,
    IconKind::Meat,
    IconKind::Drumstick,
    IconKind::Carrot,
    IconKind::Ingot,
    IconKind::Gem,
    IconKind::Dust,
    IconKind::Stick,
    IconKind::Nugget,
    IconKind::Chunk,
    IconKind::Bucket,
    IconKind::Potion,
    IconKind::Book,
    IconKind::Helmet,
    IconKind::Chestplate,
    IconKind::Leggings,
    IconKind::Boots,
    IconKind::Bow,
    IconKind::Arrow,
    IconKind::Egg,
    IconKind::Bone,
    IconKind::Paper,
    IconKind::Plant,
];

#[test]
fn icones_geram_vertices_dentro_do_slot() {
    let rect = (-0.05, -0.05, 0.05, 0.05);
    for icon in ALL_ICONS.iter().chain([IconKind::Cell, IconKind::Generic].iter()) {
        let verts = build_item_icon(rect, *icon, Some([0.7, 0.4, 0.2, 1.0]), None, 42);
        assert!(!verts.is_empty(), "{icon:?} sem vértices");
        assert!(verts.len() % 3 == 0, "{icon:?} não é lista de triângulos");
        // Detalhado de verdade: bem mais que um quadrado (6 vértices),
        // mas com teto sensato por ícone.
        assert!(verts.len() >= 60, "{icon:?} simples demais: {}", verts.len());
        assert!(verts.len() <= 900, "{icon:?} caro demais: {}", verts.len());
        for v in &verts {
            // Sombra deslocada pode passar ~5% do slot p/ direita/baixo.
            assert!(
                v.position[0] >= rect.0 - 0.001 && v.position[0] <= rect.2 + 0.008,
                "{icon:?} x fora do slot: {}",
                v.position[0]
            );
            assert!(
                v.position[1] >= rect.1 - 0.008 && v.position[1] <= rect.3 + 0.001,
                "{icon:?} y fora do slot: {}",
                v.position[1]
            );
        }
        // Não é chapado: várias cores distintas (contorno/sombra/brilho).
        let mut colors: Vec<[u8; 3]> = verts
            .iter()
            .map(|v| {
                [
                    (v.color[0] * 255.0) as u8,
                    (v.color[1] * 255.0) as u8,
                    (v.color[2] * 255.0) as u8,
                ]
            })
            .collect();
        colors.sort();
        colors.dedup();
        assert!(colors.len() >= 4, "{icon:?} com poucas cores: {}", colors.len());
    }
}

#[test]
fn slot_vazio_nao_desenha_icone() {
    let rect = (-0.05, -0.05, 0.05, 0.05);
    assert!(build_item_icon(rect, IconKind::Empty, None, None, 0).is_empty());
    assert!(build_item_icon(rect, IconKind::Pickaxe, None, None, 0).is_empty());
    assert_eq!(SlotView::default().icon, IconKind::Empty);
    assert!(SlotView::default().color.is_none());
    // Legado: cor sem ícone vira bloco isométrico (paleta criativa).
    assert!(!build_item_icon(rect, IconKind::Empty, Some([0.5, 0.4, 0.2, 1.0]), None, 0).is_empty());
}

#[test]
fn bloco_isometrico_tem_tres_faces_e_speckles_deterministicos() {
    let rect = (-0.05, -0.05, 0.05, 0.05);
    let a = build_item_icon(rect, IconKind::Block, Some([0.55, 0.38, 0.22, 1.0]), None, 7);
    let b = build_item_icon(rect, IconKind::Block, Some([0.55, 0.38, 0.22, 1.0]), None, 7);
    let c = build_item_icon(rect, IconKind::Block, Some([0.55, 0.38, 0.22, 1.0]), None, 8);
    assert_eq!(a.len(), b.len());
    assert!(
        a.iter().zip(&b).all(|(x, y)| x.position == y.position && x.color == y.color),
        "mesma semente = mesmo desenho"
    );
    assert!(
        a.iter().zip(&c).any(|(x, y)| x.position != y.position),
        "tile diferente muda os speckles"
    );
    // Accent muda o topo (ex. grama verde sobre terra).
    let grass = build_item_icon(
        rect,
        IconKind::Block,
        Some([0.55, 0.38, 0.22, 1.0]),
        Some([0.35, 0.75, 0.30, 1.0]),
        7,
    );
    assert!(grass.iter().any(|v| v.color[1] > 0.6 && v.color[0] < 0.5));
}

#[test]
fn classificacao_de_icone_por_tipo_e_nome() {
    let hints = |name: &'static str| IconHints { name, ..Default::default() };
    // Ferramenta/armadura pelo tipo vencem o nome.
    assert_eq!(
        classify_icon(IconHints {
            name: "picareta de diamante",
            tool: Some(ToolKindHint::Pickaxe),
            ..Default::default()
        }),
        IconKind::Pickaxe
    );
    assert_eq!(
        classify_icon(IconHints {
            name: "peitoral de ferro",
            armor: Some(ArmorKindHint::Chestplate),
            ..Default::default()
        }),
        IconKind::Chestplate
    );
    // Nomes reais do registro de itens.
    assert_eq!(classify_icon(hints("espada de ferro")), IconKind::Sword);
    assert_eq!(classify_icon(hints("machado de madeira")), IconKind::Axe);
    assert_eq!(classify_icon(hints("enxada de pedra")), IconKind::Hoe);
    assert_eq!(classify_icon(hints("capacete de ferro")), IconKind::Helmet);
    assert_eq!(classify_icon(hints("botas de ferro")), IconKind::Boots);
    assert_eq!(classify_icon(hints("balde de agua")), IconKind::Bucket);
    assert_eq!(classify_icon(hints("pocao de cura")), IconKind::Potion);
    assert_eq!(classify_icon(hints("garrafa com agua")), IconKind::Potion);
    assert_eq!(classify_icon(hints("livro")), IconKind::Book);
    assert_eq!(classify_icon(hints("barra de ferro")), IconKind::Ingot);
    assert_eq!(classify_icon(hints("pepita de ouro")), IconKind::Nugget);
    assert_eq!(classify_icon(hints("graveto")), IconKind::Stick);
    assert_eq!(classify_icon(hints("diamante")), IconKind::Gem);
    assert_eq!(classify_icon(hints("carvao")), IconKind::Chunk);
    assert_eq!(classify_icon(hints("ferro bruto")), IconKind::Chunk);
    assert_eq!(classify_icon(hints("celula de armazenamento 4k")), IconKind::Cell);
    assert_eq!(classify_icon(hints("osso")), IconKind::Bone);
    assert_eq!(classify_icon(hints("papel")), IconKind::Paper);
    assert_eq!(classify_icon(hints("muda")), IconKind::Plant);
    assert_eq!(classify_icon(hints("maca")), IconKind::Apple);
    assert_eq!(classify_icon(hints("pao")), IconKind::Bread);
    assert_eq!(classify_icon(hints("cenoura dourada")), IconKind::Carrot);
    assert_eq!(classify_icon(hints("porco assado")), IconKind::Meat);
    assert_eq!(classify_icon(hints("carne podre")), IconKind::Meat);
    // Pó de redstone coloca bloco, mas o ícone é pó.
    assert_eq!(
        classify_icon(IconHints { name: "po de redstone", places_block: true, ..Default::default() }),
        IconKind::Dust
    );
    // Bloco colocável e fallback.
    assert_eq!(
        classify_icon(IconHints { name: "terra", places_block: true, ..Default::default() }),
        IconKind::Block
    );
    assert_eq!(
        classify_icon(IconHints { name: "isqueiro", tool: Some(ToolKindHint::Other), ..Default::default() }),
        IconKind::Generic
    );
    assert_eq!(classify_icon(hints("coisa misteriosa")), IconKind::Generic);
    // Comida sem nome conhecido cai em carne.
    assert_eq!(
        classify_icon(IconHints { name: "lanche estranho", is_food: true, ..Default::default() }),
        IconKind::Meat
    );
}

#[test]
fn coracao_meio_difere_do_cheio_e_do_vazio() {
    let hotbar = [SlotView::default(); 9];
    let full = build_survival_hud(ASPECT, 0, hotbar, 20.0, 20.0, None, false, 0.5, 3);
    let half = build_survival_hud(ASPECT, 0, hotbar, 19.0, 19.0, None, false, 0.5, 3);
    let empty = build_survival_hud(ASPECT, 0, hotbar, 0.0, 0.0, None, false, 0.5, 3);
    let signature = |verts: &[jogo_voxel::hud::HudVertex]| {
        verts
            .iter()
            .map(|v| ((v.color[0] * 255.0) as u32) << 16 | ((v.color[1] * 255.0) as u32) << 8 | (v.color[2] * 255.0) as u32)
            .collect::<Vec<_>>()
    };
    assert_ne!(signature(&full), signature(&half), "meio coração/coxa legível");
    assert_ne!(signature(&half), signature(&empty));
    // Vermelho vivo presente no cheio, ausente no vazio.
    let has_bright_red = |verts: &[jogo_voxel::hud::HudVertex]| {
        verts.iter().any(|v| v.color[0] > 0.85 && v.color[1] < 0.25)
    };
    assert!(has_bright_red(&full));
    assert!(!has_bright_red(&empty));
}

#[test]
fn hud_e_inventario_cheios_abaixo_do_teto() {
    // Hotbar variada + vida/fome/XP/quebra.
    let mut hotbar = [SlotView::default(); 9];
    for (i, icon) in ALL_ICONS.iter().take(9).enumerate() {
        hotbar[i] = slot(*icon, [0.6, 0.45, 0.3], 64);
        hotbar[i].durability_frac = Some(0.5);
        hotbar[i].enchanted = i % 2 == 0;
    }
    let hud = build_survival_hud(ASPECT, 0, hotbar, 17.0, 13.0, Some(0.5), false, 0.7, 12);
    eprintln!("vértices: HUD survival {}", hud.len());
    assert!(hud.len() < 12000, "HUD survival: {} vértices", hud.len());
    assert!(hud.len() < HUD_CAPACITY);

    // Inventário 36 + crafting 3x3 + saída + cursor, tudo ocupado
    // e encantado (pior caso razoável).
    let mut inventory = [SlotView::default(); 36];
    for (i, s) in inventory.iter_mut().enumerate() {
        *s = slot(ALL_ICONS[i % ALL_ICONS.len()], [0.55, 0.5, 0.45], 64);
        s.enchanted = true;
        s.durability_frac = Some(0.3);
    }
    let craft: Vec<SlotView> = (0..9)
        .map(|i| slot(ALL_ICONS[i], [0.7, 0.6, 0.4], 16))
        .collect();
    let layout = inventory_layout(ASPECT, 3, 3);
    let ui = build_inventory_ui(
        ASPECT,
        &layout,
        &inventory,
        &craft,
        slot(IconKind::Sword, [0.5, 0.95, 0.96], 1),
        Some(slot(IconKind::Potion, [0.9, 0.3, 0.4], 3)),
        (0.1, 0.1),
    );
    assert!(ui.len() < 34000, "inventário cheio: {} vértices", ui.len());
    assert!(ui.len() < HUD_CAPACITY);
    eprintln!("vértices: HUD survival {}, inventário cheio {}", hud.len(), ui.len());
}

#[test]
fn selecionado_e_encantado_mudam_a_moldura() {
    let mut hotbar = [SlotView::default(); 9];
    hotbar[0] = slot(IconKind::Pickaxe, [0.85, 0.85, 0.88], 1);
    let selected = build_survival_hud(ASPECT, 0, hotbar, 20.0, 20.0, None, false, 0.0, 0);
    let unselected = build_survival_hud(ASPECT, 1, hotbar, 20.0, 20.0, None, false, 0.0, 0);
    assert_ne!(
        selected.iter().map(|v| v.position).collect::<Vec<_>>(),
        unselected.iter().map(|v| v.position).collect::<Vec<_>>(),
        "glow do selecionado muda de slot"
    );
    hotbar[0].enchanted = true;
    let enchanted = build_survival_hud(ASPECT, 1, hotbar, 20.0, 20.0, None, false, 0.0, 0);
    assert!(enchanted.len() > unselected.len(), "faíscas do encantado");
    assert!(enchanted.iter().any(|v| v.color[2] > 0.8 && v.color[0] > 0.4 && v.color[1] < 0.5));
}

#[test]
fn ar_e_efeitos_desenham() {
    let full = build_air_hud(ASPECT, 20.0);
    let half = build_air_hud(ASPECT, 9.0);
    let empty = build_air_hud(ASPECT, 0.0);
    assert!(!full.is_empty() && !half.is_empty() && !empty.is_empty());
    assert_ne!(full.len(), 0);
    // Bolha apagada não tem azul vivo.
    assert!(full.iter().any(|v| v.color[2] > 0.9 && v.color[0] > 0.4));
    assert!(!empty.iter().any(|v| v.color[2] > 0.9 && v.color[0] > 0.4));

    let effects = [
        EffectView { color: [0.9, 0.3, 0.4], amplifier: 1, remaining_secs: 65.0, name: "regeneracao" },
        EffectView { color: [0.4, 0.7, 0.95], amplifier: 0, remaining_secs: 8.0, name: "respiracao aquatica" },
    ];
    let hud = build_effect_hud(ASPECT, &effects, true);
    assert!(!hud.is_empty());
    assert!(build_effect_hud(ASPECT, &[], true).is_empty());
}

#[test]
fn hud_legado_so_cores_vira_blocos() {
    let colors = [[0.55, 0.38, 0.22, 1.0]; 9];
    let hud = build_hud(ASPECT, 3, colors);
    assert!(hud.len() > 1000, "hotbar detalhada: {}", hud.len());
    assert!(hud.len() < HUD_CAPACITY);
}

#[test]
fn fileiras_de_status_nao_se_sobrepoem_em_nenhum_aspect() {
    use jogo_voxel::hud::status_row_geometry;
    // Foto real de 2026-12-12: corações e coxinhas enormes se
    // sobrepondo no meio. Em qualquer aspect, vida (esquerda) e fome
    // (direita) cabem sobre a hotbar sem se tocar, com vão no centro.
    for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 1.0, 0.8] {
        let (icon_w, icon_h, step, y) = status_row_geometry(aspect);
        // Ícone quadrado em pixels e menor que o slot da hotbar.
        assert!((icon_w * aspect - icon_h).abs() < 1e-6, "aspect {aspect}");
        assert!(icon_h < 0.115, "ícone menor que o slot");
        // Largura de uma fileira (10 ícones) em NDC.
        let row_w = 9.0 * step + icon_w;
        // Hotbar: 9 slots de 0.115/aspect + 8 gaps de 0.008/aspect.
        let hotbar_w = (9.0 * 0.115 + 8.0 * 0.008) / aspect;
        assert!(
            row_w * 2.0 < hotbar_w,
            "aspect {aspect}: fileiras {row_w} x2 não cabem na hotbar {hotbar_w}"
        );
        // Fileira acima da hotbar (topo em -0.86) e abaixo do meio.
        assert!(y > -0.86 && y + icon_h < -0.70, "aspect {aspect} y={y}");
    }
}
