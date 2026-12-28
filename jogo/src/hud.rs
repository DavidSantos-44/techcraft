//! HUD detalhado (geometria pura em coordenadas NDC, sem GPU): mira,
//! hotbar, vida/fome/XP/ar, efeitos e telas de inventário.
//!
//! Tudo é desenho próprio por código, sem asset de terceiros
//! embutido: os ícones de item são pixel-art 16x16 (padrões de
//! caracteres abaixo) ou miniatura isométrica de bloco — ou, se
//! houver pacote de texturas externo local (`texpack`), a imagem
//! dele rasterizada do mesmo jeito. Tudo vira quads
//! coloridos com runs horizontais fundidos (um quad por trecho de
//! mesma cor na linha). Ícone procedural custa ~150-400 vértices;
//! ícone do pacote, até 1536 (16×16 sem runs) — o buffer de HUD do
//! render tem 262144 vértices para o baú cheio com pacote caber.

// O mesmo layout sai da CPU e alimenta o buffer do HUD.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "render", derive(bytemuck::Pod, bytemuck::Zeroable))]
pub struct HudVertex {
    /// Posição NDC: x/y em -1..1, origem no centro, y para cima.
    pub position: [f32; 2],
    pub color: [f32; 4],
}

/// Retângulo NDC `(x0, y0, x1, y1)` (y0 embaixo, y1 em cima).
pub type Rect = (f32, f32, f32, f32);

#[path="hud_advancement.rs"]
pub(crate) mod advancement_screen;

#[path="hud_effect_overlay.rs"]
pub mod effect_overlay;

fn push_quad(verts: &mut Vec<HudVertex>, x0: f32, y0: f32, x1: f32, y1: f32, color: [f32; 4]) {
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y0), (x1, y1), (x0, y1)];
    verts.extend(corners.map(|(x, y)| HudVertex { position: [x, y], color }));
}

fn push_tri(verts: &mut Vec<HudVertex>, a: (f32, f32), b: (f32, f32), c: (f32, f32), color: [f32; 4]) {
    verts.extend([a, b, c].map(|(x, y)| HudVertex { position: [x, y], color }));
}

/// Polígono convexo como leque de triângulos a partir do 1º vértice.
fn push_poly(verts: &mut Vec<HudVertex>, pts: &[(f32, f32)], color: [f32; 4]) {
    for i in 1..pts.len().saturating_sub(1) {
        push_tri(verts, pts[0], pts[i], pts[i + 1], color);
    }
}

/// Polígono convexo com cor por vértice (gradiente interpolado pelo
/// shader): é o que dá volume 3D às faces do bloco isométrico —
/// luz no vértice de cima, sombra descendo para a base da face.
fn push_poly_gradient(verts: &mut Vec<HudVertex>, pts: &[((f32, f32), [f32; 4])]) {
    for i in 1..pts.len().saturating_sub(1) {
        for (pos, color) in [pts[0], pts[i], pts[i + 1]] {
            verts.push(HudVertex { position: [pos.0, pos.1], color });
        }
    }
}

/// Segmento grosso (aresta iluminada do cubo isométrico).
fn push_line(verts: &mut Vec<HudVertex>, a: (f32, f32), b: (f32, f32), width: f32, color: [f32; 4]) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    push_poly(
        verts,
        &[
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ],
        color,
    );
}

/// Retângulo sólido em NDC (telas da casca: título, pausa, mundos...).
/// Geometria pura no mesmo pipeline do HUD, sem asset de terceiros.
pub fn push_rect(
    verts: &mut Vec<HudVertex>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: [f32; 4],
) {
    push_quad(verts, x0, y0, x1, y1, color);
}

// ---- cores derivadas (sombreamento consistente dos ícones) ----

fn shade(color: [f32; 4], factor: f32) -> [f32; 4] {
    [
        (color[0] * factor).clamp(0.0, 1.0),
        (color[1] * factor).clamp(0.0, 1.0),
        (color[2] * factor).clamp(0.0, 1.0),
        color[3],
    ]
}

/// Clareia em direção ao branco (`t` 0..1).
fn tint(color: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        color[0] + (1.0 - color[0]) * t,
        color[1] + (1.0 - color[1]) * t,
        color[2] + (1.0 - color[2]) * t,
        color[3],
    ]
}

fn with_alpha(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], alpha]
}

/// Contorno escuro derivado da cor principal (nunca preto puro:
/// mantém um pouco do matiz, como contorno de pixel-art).
fn outline_of(color: [f32; 4]) -> [f32; 4] {
    let d = shade(color, 0.22);
    [d[0] * 0.7 + 0.03, d[1] * 0.7 + 0.025, d[2] * 0.7 + 0.035, color[3].max(0.95)]
}

// ---- identidade do ícone de item ----

/// Que desenho um item ganha no slot. A cor principal continua em
/// `SlotView::color` (cor média do `ItemDef`); `SlotView::accent` é
/// a cor secundária opcional (topo do bloco de grama, líquido do
/// balde/poção, folha da maçã, emblema do livro...) e
/// `SlotView::tile` serve de semente determinística dos speckles do
/// bloco. Sem accent, cada ícone usa um padrão sensato próprio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconKind {
    /// Slot vazio (só desenha se houver cor: legado vira bloco).
    #[default]
    Empty,
    /// Miniatura isométrica 3D (3 faces sombreadas + speckles).
    Block,
    Pickaxe,
    Axe,
    Sword,
    Shovel,
    Hoe,
    Apple,
    Bread,
    /// Bife/carne (porco, carneiro, carne podre...).
    Meat,
    /// Coxa de frango (carne + osso).
    Drumstick,
    Carrot,
    /// Barra/lingote de metal.
    Ingot,
    /// Gema lapidada (diamante, esmeralda, ametista...).
    Gem,
    /// Montinho de pó com faíscas (redstone, blaze, minério moído).
    Dust,
    Stick,
    /// Pepitas/fragmentos pequenos agrupados.
    Nugget,
    /// Pedaço bruto de minério/carvão com veios.
    Chunk,
    Bucket,
    /// Frasco de poção/garrafa (líquido = accent ou cor principal).
    Potion,
    Book,
    Helmet,
    Chestplate,
    Leggings,
    Boots,
    Bow,
    Arrow,
    Compass,
    Shield,
    Egg,
    Bone,
    Paper,
    /// Muda/semente/planta.
    Plant,
    /// Célula/componente tech com núcleo brilhante.
    Cell,
    /// Placa de metal prensada com rebites (tech).
    Plate,
    /// Bobina de fio de cobre (tech).
    Wire,
    /// Máquina tech/cinética: carcaça com painel, respiro e luz.
    Machine,
    /// Cabo/conduíte: tubo diagonal com anéis.
    Conduit,
    /// Armazenamento digital: painel com tela e grade de células.
    Storage,
    /// Engrenagem cinética.
    Gear,
    /// Eixo de transmissão com colares.
    Shaft,
    /// Correia transportadora com roletes.
    Belt,
    /// Roda d'água com pás.
    Wheel,
    /// Manivela manual.
    Crank,
    /// Tocha (chama + cabo) — sem pacote não vira cubo genérico.
    Torch,
    /// Fallback bonito: amuleto redondo com estrela.
    Generic,
}

/// Tipo de ferramenta simplificado para classificação (espelha o
/// `ToolKind` do item sem acoplar o HUD ao registro de itens).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKindHint {
    Pickaxe,
    Axe,
    Sword,
    Shovel,
    Hoe,
    Other,
}

/// Peça de armadura simplificada para classificação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorKindHint {
    Helmet,
    Chestplate,
    Leggings,
    Boots,
}

/// Dados simples para classificar o ícone, preenchidos pelo
/// coordenador a partir do `ItemDef`:
///
/// ```text
/// IconHints {
///     name: def.name,                       // ex. "picareta de ferro"
///     places_block: def.places.is_some(),
///     tool: def.tool.map(|t| match t.kind { ToolKind::Pickaxe => ToolKindHint::Pickaxe, ... }),
///     armor: def.armor.map(|a| match a.slot { ArmorSlot::Helmet => ArmorKindHint::Helmet, ... }),
///     is_food: def.food.is_some(),
///     tile: def.tile,
/// }
/// ```
///
/// E no `SlotView`: `icon: classify_icon(hints)`, `tile: def.tile`,
/// `accent:` opcional (ex. grama: verde do topo; balde de água/lava e
/// poções: cor do líquido — se omitido, usa a cor principal).
#[derive(Clone, Copy, Debug, Default)]
pub struct IconHints<'a> {
    pub name: &'a str,
    pub places_block: bool,
    pub tool: Option<ToolKindHint>,
    pub armor: Option<ArmorKindHint>,
    pub is_food: bool,
    pub tile: u16,
}

/// Classificação pura item -> ícone. Prioridade: ferramenta e
/// armadura (pelo tipo), depois nomes especiais (balde, poção,
/// barra, pó... mesmo quando o item também coloca bloco, como o pó
/// de redstone), comida pelo nome, bloco colocável e, por fim, o
/// fallback genérico. Nomes são os do registro (minúsculos, sem
/// acento: "maca", "pao", "pocao de cura", "barra de ferro"...).
pub fn classify_icon(hints: IconHints) -> IconKind {
    if let Some(tool) = hints.tool {
        return match tool {
            ToolKindHint::Pickaxe => IconKind::Pickaxe,
            ToolKindHint::Axe => IconKind::Axe,
            ToolKindHint::Sword => IconKind::Sword,
            ToolKindHint::Shovel => IconKind::Shovel,
            ToolKindHint::Hoe => IconKind::Hoe,
            ToolKindHint::Other => IconKind::Generic,
        };
    }
    if let Some(armor) = hints.armor {
        return match armor {
            ArmorKindHint::Helmet => IconKind::Helmet,
            ArmorKindHint::Chestplate => IconKind::Chestplate,
            ArmorKindHint::Leggings => IconKind::Leggings,
            ArmorKindHint::Boots => IconKind::Boots,
        };
    }
    let name = hints.name;
    let has = |needle: &str| name.contains(needle);
    if name == "escudo" { return IconKind::Shield; }
    // Item de bloco de minério é cubo (isométrico com o tile do
    // minério), não a gema/material que ele dropa — sem isto,
    // "minerio de diamante/esmeralda/lapis" caía no ícone de gema e
    // "minerio de carvao" no de pedaço.
    if hints.places_block && name.starts_with("minerio de") {
        return IconKind::Block;
    }
    // Ferramentas/armadura pelo nome (se o tipo não veio).
    if has("picareta") {
        return IconKind::Pickaxe;
    }
    if has("machado") {
        return IconKind::Axe;
    }
    if has("espada") {
        return IconKind::Sword;
    }
    if has("pa de") {
        return IconKind::Shovel;
    }
    if has("enxada") {
        return IconKind::Hoe;
    }
    if has("capacete") {
        return IconKind::Helmet;
    }
    if has("peitoral") {
        return IconKind::Chestplate;
    }
    if has("calca") {
        return IconKind::Leggings;
    }
    if has("bota") {
        return IconKind::Boots;
    }
    // Especiais pelo nome (antes de bloco/comida genéricos).
    if has("tocha") {
        return IconKind::Torch;
    }
    if has("balde") {
        return IconKind::Bucket;
    }
    if has("pocao") || has("garrafa") {
        return IconKind::Potion;
    }
    if has("livro") {
        return IconKind::Book;
    }
    if has("arco") && !has("arco-iris") {
        return IconKind::Bow;
    }
    if has("flecha") {
        return IconKind::Arrow;
    }
    if has("graveto") || has("vara de") {
        return IconKind::Stick;
    }
    if has("pepita") {
        return IconKind::Nugget;
    }
    if has("barra de") || has("lingote") {
        return IconKind::Ingot;
    }
    if has("po de") || has("po luminoso") || has("acucar") {
        return IconKind::Dust;
    }
    if has("diamante") || has("esmeralda") || has("ametista") || has("quartzo") || has("lapis") {
        return IconKind::Gem;
    }
    if has("celula de armazenamento") || has("circuito") || has("chip") {
        return IconKind::Cell;
    }
    // Tech/cinética/digital próprios (v7): desenho dedicado em vez
    // de cubo genérico — era a diferença gritante para os ícones
    // vanilla na grade criativa (foto do David, 2026-12-12).
    if has("placa de") {
        return IconKind::Plate;
    }
    if has("fio de") {
        return IconKind::Wire;
    }
    if has("cabo de") || has("conduite") {
        return IconKind::Conduit;
    }
    if has("controlador") || has("drive") || has("terminal") || has("interface") || has("cpu") {
        return IconKind::Storage;
    }
    if has("engrenagem") {
        return IconKind::Gear;
    }
    if has("eixo") {
        return IconKind::Shaft;
    }
    if has("correia") {
        return IconKind::Belt;
    }
    if has("roda dagua") {
        return IconKind::Wheel;
    }
    if has("manivela") {
        return IconKind::Crank;
    }
    if has("gerador")
        || has("bateria")
        || has("triturador")
        || has("fornalha eletrica")
        || has("compressor")
        || has("motor")
        || has("moedor")
        || has("prensa")
        || has("misturador")
        || has("serraria")
        || has("caixa de transmissao")
    {
        return IconKind::Machine;
    }
    if has("carvao") || has("bruto") || has("pedra lascada") || has("pederneira") {
        return IconKind::Chunk;
    }
    if has("osso") {
        return IconKind::Bone;
    }
    if has("papel") || has("mapa") {
        return IconKind::Paper;
    }
    if has("muda") || has("semente") || has("flor") || has("trigo") {
        return IconKind::Plant;
    }
    // Comida pelo nome (vale mesmo sem `food`, ex. fruta do coro).
    if has("maca") || has("fruta") {
        return IconKind::Apple;
    }
    if has("pao") {
        return IconKind::Bread;
    }
    if has("cenoura") {
        return IconKind::Carrot;
    }
    if has("frango") || has("coxa") {
        return IconKind::Drumstick;
    }
    if has("ovo") && !has("dragao") {
        return IconKind::Egg;
    }
    if has("porco") || has("carneiro") || has("carne") || has("bife") || has("peixe") {
        return IconKind::Meat;
    }
    if hints.is_food {
        return IconKind::Meat;
    }
    if hints.places_block {
        return IconKind::Block;
    }
    IconKind::Generic
}

// ---- pixel-art 16x16 dos ícones ----
//
// Legenda da paleta (relativa à cor principal/secundária do item):
//   K contorno escuro derivado   P principal      p principal escura
//   L principal clara (brilho)   W branco especular
//   A secundária (accent)        a secundária escura
//   H cabo de madeira            h madeira escura
//   S metal claro                s metal escuro
//   B osso/papel creme           b creme sombreado
//   . transparente
// Desenho próprio, grade 16x16, contorno + sombreamento em todos.

const ICON_SWORD: [&str; 16] = [
    "..............K.",
    ".............KLK",
    "............KLLK",
    "...........KLLpK",
    "..........KLLpK.",
    ".........KLLpK..",
    "........KLLpK...",
    ".......KLLpK....",
    "..K....KLLpK....",
    "...KAAKLLpK.....",
    "....KAAKpK......",
    "...KhHK.........",
    "..KhHK..........",
    ".KhHK...........",
    "KhHK............",
    "KKKK............",
];
const ICON_PICKAXE: [&str; 16] = [
    "...KKKKKKKKK....",
    ".KKLLPPPPPPPpKK.",
    "KLLK.KKKKKKK.KpK",
    "KpK.....HH...KpK",
    "KK.....HHh....KK",
    "......HHh.......",
    ".....HHh........",
    "....HHh.........",
    "...HHh..........",
    "..HHh...........",
    ".HHh............",
    "KhHK............",
    "KKKK............",
    "................",
    "................",
    "................",
];
const ICON_AXE: [&str; 16] = [
    "......KKKKKKKK..",
    ".....KLLPPPPPPK.",
    "....KLLPPPPPPpK.",
    "....KLPp...KPPK.",
    "...KHHK....KPPK.",
    "...HHhK...KPPpK.",
    "..HHh.KKKKPPpK..",
    "..HHh...KKKKK...",
    ".HHh............",
    ".HHh............",
    "HHh.............",
    "HHh.............",
    "KhK.............",
    "KKK.............",
    "................",
    "................",
];
const ICON_SHOVEL: [&str; 16] = [
    "..........KKKK..",
    ".........KLLPPK.",
    "........KLLPPpK.",
    ".......KLLPPppK.",
    ".......KLPPppK..",
    "......KPPppK....",
    "......KKpKK.....",
    ".....HHh........",
    "....HHh.........",
    "...HHh..........",
    "..HHh...........",
    ".HHh............",
    "KhHK............",
    "KKKK............",
    "................",
    "................",
];
const ICON_HOE: [&str; 16] = [
    "....KKKKKKKKKK..",
    "...KLLPPPPPPPpK.",
    "...KLPp......KpK",
    "...KKK.......KK.",
    "...HHh..........",
    "..HHh...........",
    "..HHh...........",
    ".HHh............",
    ".HHh............",
    "HHh.............",
    "HHh.............",
    "KhK.............",
    "KKK.............",
    "................",
    "................",
    "................",
];
const ICON_APPLE: [&str; 16] = [
    ".......Kh.......",
    "......Kh..KKK...",
    "......h..KAAAK..",
    ".....KKKKKaaK...",
    "...KKLLPPPPKK...",
    "..KLWPPPPPPpK...",
    ".KLWPPPPPPppK...",
    ".KLPPPPPPpppK...",
    ".KPPPPPPppppK...",
    ".KPPPPPPppppK...",
    "..KPPPPppppK....",
    "..KPPPPppppK....",
    "...KPPppppK.....",
    "...KKppppKK.....",
    "....KKKKKK......",
    "................",
];
const ICON_BREAD: [&str; 16] = [
    "................",
    "....KKKKKKKK....",
    "..KKLLLLLLLLKK..",
    ".KLLPPPPPPPPpK..",
    ".KLPaPPaPPaPpK..",
    "KLPPaPPaPPaPPpK.",
    "KPPPPPPPPPPPPpK.",
    "KPPPPPPPPPPPPpK.",
    ".KPPPPPPPPPPpK..",
    ".KpPPPPPPPPppK..",
    "..KpppppppppK...",
    "...KKKKKKKKK....",
    "................",
    "................",
    "................",
    "................",
];
const ICON_MEAT: [&str; 16] = [
    "................",
    ".....KKKKKK.....",
    "...KKLLPPPPKK...",
    "..KLWPPPPPPPpK..",
    ".KLPPKKKKKKPppK.",
    ".KPPKBBBBBBKppK.",
    "KPPKBWWBBBbbKppK",
    "KPPKBBBBBBbbKppK",
    ".KPPKKKKKKKppK..",
    ".KpPPPPPPpppK...",
    "..KppPPPPppK....",
    "...KKppppKK.....",
    ".....KKKKK......",
    "................",
    "................",
    "................",
];
const ICON_DRUMSTICK: [&str; 16] = [
    ".......KKKKK....",
    ".....KKLLPPPK...",
    "....KLWPPPPPpK..",
    "...KLPPPPPPppK..",
    "...KPPPPPPpppK..",
    "...KPPPPppppK...",
    "....KPPppppK....",
    "....KKpppKK.....",
    "...KBbKKK.......",
    "..KBBbK.........",
    ".KBBbK..........",
    "KBBK.KBK........",
    "KBbKKBbK........",
    ".KKKKKK.........",
    "................",
    "................",
];
const ICON_CARROT: [&str; 16] = [
    "....KAK.KAK.....",
    "...KAAK.KAAK....",
    "....KAKAK.......",
    ".....KKK........",
    "...KKLLPPK......",
    "..KLWPPPPpK.....",
    "..KPPaPPppK.....",
    "...KPPPPpK......",
    "...KPaPPpK......",
    "....KPPpK.......",
    "....KPPK........",
    ".....KpK........",
    ".....KK.........",
    "................",
    "................",
    "................",
];
const ICON_INGOT: [&str; 16] = [
    "................",
    "................",
    "....KKKKKKKK....",
    "...KLLLLLLLLK...",
    "..KLLWWLLLLLpK..",
    ".KLLLLLLLLLLppK.",
    ".KKKKKKKKKKKKpK.",
    "KPPPPPPPPPPPPppK",
    "KPLPPPPPPPPPpppK",
    "KPPPPPPPPPPppppK",
    ".KppppppppppppK.",
    "..KKKKKKKKKKKK..",
    "................",
    "................",
    "................",
    "................",
];
const ICON_GEM: [&str; 16] = [
    "................",
    "...KKKKKKKKKK...",
    "..KLLLLWWLLLLK..",
    ".KLLPPPPPPPPpK..",
    ".KKKKKKKKKKKKK..",
    "..KLLPAAAAppK...",
    "..KLPPAAAAApK...",
    "...KPPAAAApK....",
    "...KPAAAAppK....",
    "....KAAAApK.....",
    "....KAAApK......",
    ".....KApK.......",
    ".....KKK........",
    "................",
    "................",
    "................",
];
const ICON_DUST: [&str; 16] = [
    "..W......W......",
    ".....W.......W..",
    "..K.....K.......",
    ".......KKK......",
    ".....KKLLLKK....",
    "....KLLPPPpK....",
    "...KLWPPPPPpK...",
    "..KLPPPPPPppK...",
    ".KLPPaPPPPpppK..",
    ".KPPPPPPPPpppK..",
    "KPPaPPPPaPPpppK.",
    "KpppppppppppppK.",
    ".KKKKKKKKKKKKK..",
    "................",
    "................",
    "................",
];
const ICON_STICK: [&str; 16] = [
    ".............KK.",
    "............KhHK",
    "...........KhHK.",
    "......KK..KhHK..",
    ".....KhHKKHHK...",
    "....KhHHHK......",
    "...KhHHK........",
    "..KhHHK.........",
    ".KhHHK..........",
    ".KhHK...........",
    "KhHK............",
    "KhHK............",
    "KKK.............",
    "................",
    "................",
    "................",
];
const ICON_NUGGET: [&str; 16] = [
    "................",
    "................",
    "....KKK....KK...",
    "...KLLPK..KLLK..",
    "..KLWPPpK.KPpK..",
    "..KPPPPpKKKK....",
    "...KpppK........",
    "......KKKKK.....",
    "..KKK.KLLPPK....",
    ".KLLPKLWPPppK...",
    ".KPppKPPPPppK...",
    "..KKK.KppppK....",
    ".......KKKK.....",
    "................",
    "................",
    "................",
];
const ICON_CHUNK: [&str; 16] = [
    "................",
    ".....KKKKK......",
    "...KKLLPPPpKK...",
    "..KLWPPPPPPppK..",
    ".KLPPaPPPPaPpK..",
    ".KPPPPPPPPpppK..",
    "KPPaPPPPPPaPppK.",
    "KPPPPPaPPPPpppK.",
    ".KPPPPPPPPpppK..",
    ".KpPPaPPPPppK...",
    "..KppppppppK....",
    "...KKKKKKKK.....",
    "................",
    "................",
    "................",
    "................",
];
const ICON_BUCKET: [&str; 16] = [
    "....KKKKKKKK....",
    "..KKsSSSSSSsKK..",
    ".KsK.KAAAAK.KsK.",
    ".KsK.KAAAAK.KsK.",
    "..KKKKKKKKKKKK..",
    "..KSSSSSSSSsK...",
    "..KSWSSSSSSsK...",
    "..KSWSSSSSSsK...",
    "...KSSSSSSsK....",
    "...KSSSSSSsK....",
    "...KsSSSSssK....",
    "....KssssssK....",
    "....KKKKKKKK....",
    "................",
    "................",
    "................",
];
const ICON_POTION: [&str; 16] = [
    "......KKKK......",
    "......KhhK......",
    "......KKKK......",
    ".....KSSSSK.....",
    ".....KS..SK.....",
    "....KS....SK....",
    "...KS.KKKK.SK...",
    "..KS.KAAAAK.SK..",
    "..K.KAWAAaaK.K..",
    ".KS.KAAAAaaK.SK.",
    ".K.KAAAAAaaaK.K.",
    ".K.KAAWAAaaaK.K.",
    "..K.KAAAAaaaK.K.",
    "..KSKaaaaaaKSK..",
    "...KKKKKKKKKK...",
    "................",
];
const ICON_BOOK: [&str; 16] = [
    "..KKKKKKKKKKK...",
    ".KLLPPPPPPPPKBB.",
    ".KLPpPPPPPPpKBb.",
    ".KPp.KKKK.pKBb..",
    ".KPp.KAAK.pKBb..",
    ".KPpKAAAAKpKBb..",
    ".KPp.KAAK.pKBb..",
    ".KPp.KKKK.pKBb..",
    ".KPpPPPPPPpKBb..",
    ".KpppppppppKBb..",
    ".KpppppppppKBB..",
    "..KKKKKKKKKKK...",
    "................",
    "................",
    "................",
    "................",
];
const ICON_HELMET: [&str; 16] = [
    "....KKKKKKKK....",
    "..KKLLPPPPPPKK..",
    ".KLWPPPPPPPPpK..",
    ".KLPPPPPPPPppK..",
    ".KPPPPPPPPpppK..",
    ".KPPKKKKKKpppK..",
    ".KPK......KpK...",
    ".KPK.KAAK.KpK...",
    ".KPK.KAAK.KpK...",
    "..KK.KAAK.KK....",
    "....KKKKKK......",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const ICON_CHESTPLATE: [&str; 16] = [
    ".KKK........KKK.",
    "KLLPK.KKKK.KPpK.",
    "KLPPKKLLLLKKPpK.",
    ".KPPPPPPPPPPpK..",
    "..KLPPPPPPppK...",
    "..KPPKAAKPPpK...",
    "..KPPKAAKPPpK...",
    "..KPPPPPPPPpK...",
    "..KPPPPPPPPpK...",
    "..KpPPPPPPppK...",
    "..KppppppppK....",
    "...KKKKKKKK.....",
    "................",
    "................",
    "................",
    "................",
];
const ICON_LEGGINGS: [&str; 16] = [
    "..KKKKKKKKKKK...",
    "..KLLPPPPPPpK...",
    "..KLPPPPPPppK...",
    "..KPPPPPPpppK...",
    "..KPPPKKpppK....",
    "..KPPK.KppK.....",
    "..KPPK.KppK.....",
    "..KPPK.KppK.....",
    "..KPPK.KppK.....",
    "..KpPK.KppK.....",
    "..KppK.KppK.....",
    "..KKKK.KKKK.....",
    "................",
    "................",
    "................",
    "................",
];
const ICON_BOOTS: [&str; 16] = [
    "..KKKK...KKKK...",
    "..KLLPK..KLLPK..",
    "..KLPPK..KLPPK..",
    "..KPPpK..KPPpK..",
    "..KPPpK..KPPpK..",
    "..KPPpK..KPPpK..",
    "..KPPpKK.KPPpKK.",
    "..KPPpppKKPppppK",
    "..KpppppppppppK.",
    "..KKKKKKKKKKKKK.",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const ICON_BOW: [&str; 16] = [
    ".....KK.........",
    "...KKLLK....K...",
    "..KLPPK....K....",
    ".KLPPK....K.....",
    ".KPPK....K......",
    "KPPK....K.......",
    "KPPK...K........",
    "KpPK..K.........",
    "KpPK.K..........",
    "KppK.K..........",
    "KppK..K.........",
    "KppK...K........",
    ".KppK....K......",
    "..KppK....K.....",
    "...KKLLK....K...",
    ".....KK.........",
];
const ICON_ARROW: [&str; 16] = [
    ".............KK.",
    "............KSSK",
    "...........KSSsK",
    "..........KSsK..",
    ".........KHK....",
    "........KHK.....",
    ".......KHK......",
    "......KHK.......",
    ".....KHK........",
    "....KHK.........",
    "...KHK..........",
    ".KAAKHK.........",
    "KAAAAK..........",
    "KAAK.KAAK.......",
    ".KK..KAAK.......",
    "......KK........",
];
const ICON_EGG: [&str; 16] = [
    "......KKKK......",
    "....KKLLLLKK....",
    "...KLWPPPPpK....",
    "...KLPPaPPpK....",
    "..KLPPPPPPppK...",
    "..KPPaPPPPppK...",
    "..KPPPPPaPppK...",
    "..KPPPPPPpppK...",
    "..KpPPaPPppK....",
    "...KppppppK.....",
    "....KKKKKK......",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const ICON_BONE: [&str; 16] = [
    "..........KKKK..",
    ".........KBBbBK.",
    "........KBBbK.K.",
    ".......KBBbK....",
    "......KBBbK.....",
    ".....KBBbK......",
    "....KBBbK.......",
    "...KBBbK........",
    "..KBBbK.........",
    ".KBBbK..........",
    "KBBbK.KKK.......",
    "KBbK.KBBbK......",
    ".KKKKBBbK.......",
    "....KKKK........",
    "................",
    "................",
];
const ICON_PAPER: [&str; 16] = [
    "...KKKKKKKKK....",
    "..KBBBBBBBBBK...",
    "..KBaaaaaaaBK...",
    "..KBBBBBBBBBK...",
    "..KBaaaaaBBBK...",
    "..KBBBBBBBBBK...",
    "..KBaaaaaaaBK...",
    "..KBBBBBBBBBK...",
    "..KBaaaaBBBK....",
    "..KBBBBBBBBBK...",
    "..KbbbbbbbbbK...",
    "...KKKKKKKKK....",
    "................",
    "................",
    "................",
    "................",
];
const ICON_PLANT: [&str; 16] = [
    "....KK....KK....",
    "..KKAAK.KKAAK...",
    ".KAAWAKKAAWAK...",
    ".KAAAAKAAAAK....",
    "..KAAKKKAAK.....",
    "...KKKPKKK......",
    "......KPK.......",
    "..KK..KPK..KK...",
    ".KAAKKKPKKKAAK..",
    ".KAAAAKPKAAAAK..",
    "..KAAKKPKKAAK...",
    "...KK.KPK.KK....",
    "......KpK.......",
    ".....KhhK.......",
    "....KKKKKK......",
    "................",
];
const ICON_CELL: [&str; 16] = [
    "....K.K..K.K....",
    "...KKKKKKKKKK...",
    "..KSSSSSSSSSsK..",
    "..KSKKKKKKKKsK..",
    "..KSKLLLLLLKsK..",
    "..KSKLWAAALSKsK.",
    "..KSKLAWAAAKsK..",
    "..KSKAAAAAAKsK..",
    "..KSKAAAAaaKsK..",
    "..KSKaaaaaaKsK..",
    "..KSKKKKKKKKsK..",
    "..KssssssssssK..",
    "...KKKKKKKKKK...",
    "....K.K..K.K....",
    "................",
    "................",
];

const ICON_TORCH: [&str; 16] = [
    ".......KK.......",
    "......KAAK......",
    ".....KAAWAK.....",
    ".....KAWAAK.....",
    "....KAAAAAAK....",
    "....KALAAaAK....",
    ".....KAAAAK.....",
    "......KaaK......",
    "......KHHK......",
    "......KHhK......",
    "......KHhK......",
    "......KHhK......",
    "......KHhK......",
    "......KhhK......",
    ".......KK.......",
    "................",
];
const ICON_GENERIC: [&str; 16] = [
    "......KKKK......",
    "....KKLLLLKK....",
    "...KLWPPPPpK....",
    "..KLPPKKKPPpK...",
    "..KPPKAAAKPpK...",
    ".KPPKAAAAAKPpK..",
    ".KPKAAAAAAAKpK..",
    ".KPKAAWAAAAKpK..",
    ".KPPKAAAAAKPpK..",
    "..KPPKAAAKPpK...",
    "..KpPPKKKPPpK...",
    "...KppPPPPpK....",
    "....KKppppKK....",
    "......KKKK......",
    "................",
    "................",
];

// ---- ícones próprios tech/cinética/digital (v7) ----
// Mesmo padrão dos vanilla: contorno escuro, luz de cima-esquerda,
// sombra embaixo-direita, detalhe legível em 16×16. A cor principal
// é a do item (laranja do gerador, azul do triturador...), o accent
// é o brilho/painel.

const ICON_PLATE: [&str; 16] = [
    "................",
    "................",
    "...KKKKKKKKKK...",
    "..KLLLLLLLLLLpK.",
    ".KLLPPPPPPPPPPpK",
    ".KLsPPPPPPPPsPpK",
    "KPPPPPPPPPPPPPpK",
    "KPPPPPPPPPPPPPpK",
    "KPPPPPPPPPPPPPpK",
    "KpPPPPPPPPPPPppK",
    ".KpsPPPPPPPPspK.",
    ".KppppppppppppK.",
    "..KKKKKKKKKKKK..",
    "................",
    "................",
    "................",
];
const ICON_WIRE: [&str; 16] = [
    "................",
    ".....KKKKKK.....",
    "...KKLLLLLLKK...",
    "..KLPPPPPPPPpK..",
    ".KLPpKKKKKKpPpK.",
    ".KPpK......KpPK.",
    "KLPpK.KKKK.KpPpK",
    "KPPpK.KLLK.KpPPK",
    "KPPpK.KPPK.KpPPK",
    ".KPpK.KppK.KpPK.",
    ".KLPpK....KpPpK.",
    "..KLPPpKKpPPpK..",
    "...KKPPPPPPKK...",
    ".....KKKKKK.....",
    "................",
    "................",
];
const ICON_MACHINE: [&str; 16] = [
    "................",
    "..KKKKKKKKKKKK..",
    ".KLLLLLLLLLLLLpK",
    ".KLSSSSSSSSSSspK",
    ".KLSKKKKKKKKKspK",
    ".KLSKAAAAAAKsspK",
    ".KLSKAWAAAAKsspK",
    ".KLSKAAAAaAKsspK",
    ".KLSKKKKKKKKsspK",
    ".KLSSSSSSSSssspK",
    ".KLSsSsSsSsSsspK",
    ".KLSSSSSSSSssspK",
    ".KpppppppppppppK",
    "..KKKKKKKKKKKKK.",
    "................",
    "................",
];
const ICON_CONDUIT: [&str; 16] = [
    "................",
    "..........KKKKK.",
    ".........KLLLLpK",
    "........KLPpPppK",
    ".......KLPpKKK..",
    "......KLPpK.....",
    ".....KLPpK......",
    "....KLPpKKKK....",
    "...KLPpPppPpK...",
    "..KLPpK.KKKK....",
    ".KLPpK..........",
    ".KPpK...........",
    "KPpK............",
    "KKK.............",
    "................",
    "................",
];
const ICON_STORAGE: [&str; 16] = [
    "................",
    "..KKKKKKKKKKKK..",
    ".KLLLLLLLLLLLLpK",
    ".KLKKKKKKKKKKKpK",
    ".KLKAAAAAAAAKppK",
    ".KLKAWAAAAAAKppK",
    ".KLKAAAAAAaAKppK",
    ".KLKKKKKKKKKKppK",
    ".KLKAAKAAKAAKppK",
    ".KLKAAKAAKAAKppK",
    ".KLKKKKKKKKKKppK",
    ".KLKAAKAAKAAKppK",
    ".KppppppppppppK.",
    "..KKKKKKKKKKKK..",
    "................",
    "................",
];
const ICON_GEAR: [&str; 16] = [
    ".......KK.......",
    "......KLLK......",
    "..KK..KLLK..KK..",
    ".KLLKKLLLLKKLpK.",
    ".KLLLLLLLLLLLpK.",
    "..KLLPPPPPPpK...",
    "...KPPKKKKpK....",
    ".KKKPK....KpKKK.",
    ".KLLK......KpK..",
    ".KKKPK....KpKKK.",
    "...KPPKKKKpK....",
    "..KPPPPPPPPpK...",
    ".KPPPPPPPPPPPpK.",
    ".KpPKKPPPKKpK...",
    "..KK..KppK..KK..",
    "......KKKK......",
];
const ICON_SHAFT: [&str; 16] = [
    ".............KKK",
    "............KLLK",
    "...........KLLpK",
    "..........KLPpK.",
    ".........KLPpK..",
    "....KKKKKLPpK...",
    "...KLLLLPpK.....",
    "..KLPpKKK.......",
    ".KLPpK..........",
    "KLPpK...........",
    "KPpK....KKKK....",
    "KKK....KLLLpK...",
    "......KLPpPpK...",
    ".....KPPpK......",
    "....KppK........",
    "....KKK.........",
];
const ICON_BELT: [&str; 16] = [
    "................",
    "................",
    "................",
    "..KKKKKKKKKKKK..",
    ".KLLLLLLLLLLLLpK",
    "KPPPPPPPPPPPPPpK",
    "KpKKKKKKKKKKKKpK",
    ".KsSKsSKsSKsSK..",
    ".KsSKsSKsSKsSK..",
    "..KKKKKKKKKKKK..",
    "...s........s...",
    "..KsK......KsK..",
    "..KKK......KKK..",
    "................",
    "................",
    "................",
];
const ICON_WHEEL: [&str; 16] = [
    "......KKKK......",
    "....KKLLLLKK....",
    "...KLPpKKpPLK...",
    "..KLPpK..KpPLK..",
    ".KLPpK....KpPLK.",
    ".KPpK..KK..KpPK.",
    "KPPpK.KLLK.KpPPK",
    "KPPpK.KPPK.KpPPK",
    "KPPpK.KppK.KpPPK",
    ".KPpK..KK..KpPK.",
    ".KPPpK....KpPPK.",
    "..KPPpK..KpPPK..",
    "...KPPpKKpPPK...",
    "....KKPPPPKK....",
    "......KKKK......",
    "................",
];
const ICON_CRANK: [&str; 16] = [
    "................",
    "..........KKKK..",
    ".........KLLLLK.",
    ".........KLHHhK.",
    ".........KHHhK..",
    "..........KKK...",
    ".........KPPpK..",
    "........KPPpK...",
    "...KKKKKPPpK....",
    "..KLLLLPpK......",
    ".KLPpKKK........",
    ".KPpK...........",
    "KPPpK...........",
    "KpK.............",
    "KK..............",
    "................",
];

const ICON_SHIELD: [&str; 16] = [
    "................",
    "...KKKKKKKKKK...",
    "..KLLLLLLLLLLK..",
    "..KLPPPPPPPPHK..",
    "..KLPPPPPPPPHK..",
    "..KLPPPPPPPPHK..",
    "..KLPPKKKKPPHK..",
    "..KLPPKHHKPPHK..",
    "..KLPPKHHKPPHK..",
    "..KLPPKKKKPPHK..",
    "...KLPPPPPPHK...",
    "...KLPPPPPPHK...",
    "....KLPPPPHK....",
    ".....KLLLLK.....",
    "......KKKK......",
    "................",
];

fn icon_pattern(kind: IconKind) -> Option<&'static [&'static str; 16]> {
    Some(match kind {
        IconKind::Empty | IconKind::Block | IconKind::Compass => return None,
        IconKind::Pickaxe => &ICON_PICKAXE,
        IconKind::Axe => &ICON_AXE,
        IconKind::Sword => &ICON_SWORD,
        IconKind::Shovel => &ICON_SHOVEL,
        IconKind::Hoe => &ICON_HOE,
        IconKind::Apple => &ICON_APPLE,
        IconKind::Bread => &ICON_BREAD,
        IconKind::Meat => &ICON_MEAT,
        IconKind::Drumstick => &ICON_DRUMSTICK,
        IconKind::Carrot => &ICON_CARROT,
        IconKind::Ingot => &ICON_INGOT,
        IconKind::Gem => &ICON_GEM,
        IconKind::Dust => &ICON_DUST,
        IconKind::Stick => &ICON_STICK,
        IconKind::Nugget => &ICON_NUGGET,
        IconKind::Chunk => &ICON_CHUNK,
        IconKind::Bucket => &ICON_BUCKET,
        IconKind::Potion => &ICON_POTION,
        IconKind::Book => &ICON_BOOK,
        IconKind::Helmet => &ICON_HELMET,
        IconKind::Chestplate => &ICON_CHESTPLATE,
        IconKind::Leggings => &ICON_LEGGINGS,
        IconKind::Boots => &ICON_BOOTS,
        IconKind::Bow => &ICON_BOW,
        IconKind::Shield => &ICON_SHIELD,
        IconKind::Arrow => &ICON_ARROW,
        IconKind::Egg => &ICON_EGG,
        IconKind::Bone => &ICON_BONE,
        IconKind::Paper => &ICON_PAPER,
        IconKind::Plant => &ICON_PLANT,
        IconKind::Cell => &ICON_CELL,
        IconKind::Plate => &ICON_PLATE,
        IconKind::Wire => &ICON_WIRE,
        IconKind::Machine => &ICON_MACHINE,
        IconKind::Conduit => &ICON_CONDUIT,
        IconKind::Storage => &ICON_STORAGE,
        IconKind::Gear => &ICON_GEAR,
        IconKind::Shaft => &ICON_SHAFT,
        IconKind::Belt => &ICON_BELT,
        IconKind::Wheel => &ICON_WHEEL,
        IconKind::Crank => &ICON_CRANK,
        IconKind::Torch => &ICON_TORCH,
        IconKind::Generic => &ICON_GENERIC,
    })
}

/// Accent padrão por ícone quando o chamador não passa um.
fn default_accent(kind: IconKind, primary: [f32; 4]) -> [f32; 4] {
    match kind {
        IconKind::Apple | IconKind::Carrot | IconKind::Plant => [0.30, 0.72, 0.28, primary[3]],
        IconKind::Book => [0.95, 0.78, 0.28, primary[3]],
        IconKind::Gem => tint(primary, 0.35),
        IconKind::Chunk | IconKind::Egg => tint(primary, 0.45),
        IconKind::Paper => [0.45, 0.42, 0.38, primary[3]],
        IconKind::Arrow => [0.85, 0.30, 0.28, primary[3]],
        IconKind::Torch => [0.98, 0.62, 0.16, primary[3]],
        IconKind::Generic | IconKind::Cell | IconKind::Machine | IconKind::Storage => tint(primary, 0.30),
        // Balde/poção: líquido é a própria cor principal do item.
        _ => primary,
    }
}

fn palette_color(ch: char, primary: [f32; 4], accent: [f32; 4]) -> Option<[f32; 4]> {
    Some(match ch {
        '.' | ' ' => return None,
        'K' => outline_of(primary),
        'P' => primary,
        'p' => shade(primary, 0.62),
        'L' => tint(primary, 0.38),
        'W' => [1.0, 1.0, 1.0, primary[3]],
        'A' => accent,
        'a' => shade(accent, 0.60),
        'H' => [0.62, 0.45, 0.26, primary[3]],
        'h' => [0.42, 0.29, 0.16, primary[3]],
        'S' => [0.78, 0.80, 0.85, primary[3]],
        's' => [0.48, 0.50, 0.56, primary[3]],
        'B' => [0.93, 0.89, 0.78, primary[3]],
        'b' => [0.72, 0.66, 0.54, primary[3]],
        _ => primary,
    })
}

/// Desenha um padrão pixel-art dentro de `rect`, fundindo runs
/// horizontais da mesma cor num quad só. `fill_frac` < 1 apaga
/// (escurece) a parte à direita — meio coração/coxa.
fn push_pattern(
    verts: &mut Vec<HudVertex>,
    pattern: &[&str],
    rect: Rect,
    primary: [f32; 4],
    accent: [f32; 4],
    fill_frac: f32,
) {
    push_pattern_inner(verts, pattern, rect, primary, accent, fill_frac, None);
}

/// Silhueta do padrão numa cor só: sombra projetada e parede
/// extrudada do ícone 3D. Uma cor = fusão máxima de quads, custo
/// baixo mesmo com o inventário cheio.
fn push_pattern_silhouette(
    verts: &mut Vec<HudVertex>,
    pattern: &[&str],
    rect: Rect,
    color: [f32; 4],
) {
    push_pattern_inner(verts, pattern, rect, color, color, 1.0, Some(color[3]));
}

fn push_pattern_inner(
    verts: &mut Vec<HudVertex>,
    pattern: &[&str],
    rect: Rect,
    primary: [f32; 4],
    accent: [f32; 4],
    fill_frac: f32,
    shadow_alpha: Option<f32>,
) {
    let rows = pattern.len().max(1);
    let cols = pattern.iter().map(|r| r.chars().count()).max().unwrap_or(1);
    let cell_w = (rect.2 - rect.0) / cols as f32;
    let cell_h = (rect.3 - rect.1) / rows as f32;
    let grid: Vec<Vec<char>> = pattern
        .iter()
        .map(|line| {
            let mut row: Vec<char> = line.chars().collect();
            row.resize(cols, '.');
            row
        })
        .collect();
    let lit = |col: usize| (col as f32 + 0.5) / cols as f32 <= fill_frac;
    // Relevo 3D do padrão: célula na borda de cima/esquerda da
    // silhueta pega luz (bevel claro), borda de baixo/direita fica
    // em sombra — o ícone ganha espessura em vez de ser adesivo.
    let empty = |row: i32, col: i32| -> bool {
        row < 0
            || col < 0
            || row as usize >= rows
            || col as usize >= cols
            || matches!(grid[row as usize][col as usize], '.' | ' ')
    };
    let cell_color = |row: usize, col: usize| -> Option<[f32; 4]> {
        let ch = grid[row][col];
        let color = palette_color(ch, primary, accent)?;
        if shadow_alpha.is_some() {
            // Silhueta: primary já é a cor única (sombra ou parede).
            return Some(primary);
        }
        if lit(col) {
            if ch == 'K' {
                Some(color)
            } else if empty(row as i32 - 1, col as i32) {
                // Luz de cima (bevel horizontal: funde bem em runs e
                // não estoura o teto de vértices do inventário).
                Some(tint(color, 0.22))
            } else if empty(row as i32 + 1, col as i32) {
                Some(shade(color, 0.74))
            } else {
                Some(color)
            }
        } else if ch == 'K' {
            Some([0.10, 0.09, 0.10, 0.90])
        } else {
            let d = shade(color, 0.30);
            Some([d[0], d[1], d[2], 0.88])
        }
    };
    // Fusão gulosa de retângulos da mesma cor (horizontal + vertical):
    // áreas chapadas viram um quad só, o custo cai ~4x.
    let mut visited = vec![vec![false; cols]; rows];
    for row in 0..rows {
        for col in 0..cols {
            if visited[row][col] {
                continue;
            }
            let Some(color) = cell_color(row, col) else {
                visited[row][col] = true;
                continue;
            };
            let mut width = 1;
            while col + width < cols
                && !visited[row][col + width]
                && cell_color(row, col + width) == Some(color)
            {
                width += 1;
            }
            let mut height = 1;
            'grow: while row + height < rows {
                for dc in 0..width {
                    let (r, c) = (row + height, col + dc);
                    if visited[r][c] || cell_color(r, c) != Some(color) {
                        break 'grow;
                    }
                }
                height += 1;
            }
            for r in row..row + height {
                for c in col..col + width {
                    visited[r][c] = true;
                }
            }
            let x0 = rect.0 + col as f32 * cell_w;
            let y1 = rect.3 - row as f32 * cell_h;
            push_quad(
                verts,
                x0,
                y1 - height as f32 * cell_h,
                x0 + width as f32 * cell_w,
                y1,
                color,
            );
        }
    }
}

/// Hash determinístico simples (speckles estáveis por tile/índice).
fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x % 10000) as f32 / 10000.0
}

/// Rasteriza uma imagem do pacote externo como quads coloridos
/// (runs horizontais de mesma cor fundidos, alpha respeitado) —
/// o pipeline do HUD não amostra textura, então o PNG vira
/// geometria, igual à pixel-art procedural. `u0..u1` recorta uma
/// faixa horizontal (barra de XP parcial); `override_color`
/// troca o RGB mantendo o alpha do pixel (sombra do ícone).
fn push_image_region(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    image: &crate::texpack::Image,
    u0: f32,
    u1: f32,
    override_color: Option<[f32; 4]>,
) {
    if image.width == 0 || image.height == 0 || u1 <= u0 {
        return;
    }
    let col_start = (u0.clamp(0.0, 1.0) * image.width as f32).floor() as u32;
    let col_end = ((u1.clamp(0.0, 1.0) * image.width as f32).ceil() as u32)
        .min(image.width)
        .max(col_start + 1);
    let px_w = (rect.2 - rect.0) / image.width as f32;
    let px_h = (rect.3 - rect.1) / image.height as f32;
    for y in 0..image.height {
        // y=0 é o topo da imagem; o rect tem y0 embaixo.
        let quad_y1 = rect.3 - y as f32 * px_h;
        let quad_y0 = quad_y1 - px_h;
        let mut x = col_start;
        while x < col_end {
            let pixel = image.pixel(x, y);
            if pixel[3] < 8 {
                x += 1;
                continue;
            }
            let mut run_end = x + 1;
            while run_end < col_end && image.pixel(run_end, y) == pixel {
                run_end += 1;
            }
            let color = match override_color {
                Some(c) => [c[0], c[1], c[2], c[3] * pixel[3] as f32 / 255.0],
                None => [
                    pixel[0] as f32 / 255.0,
                    pixel[1] as f32 / 255.0,
                    pixel[2] as f32 / 255.0,
                    pixel[3] as f32 / 255.0,
                ],
            };
            push_quad(
                verts,
                rect.0 + x as f32 * px_w,
                quad_y0,
                rect.0 + run_end as f32 * px_w,
                quad_y1,
                color,
            );
            x = run_end;
        }
    }
}

/// Imagem inteira do pacote externo dentro de `rect`.
fn push_image(verts: &mut Vec<HudVertex>, rect: Rect, image: &crate::texpack::Image) {
    push_image_region(verts, rect, image, 0.0, 1.0, None);
}

/// Ícone de item vindo do pacote externo: sombra da silhueta
/// deslocada (mesma profundidade dos ícones procedurais) + imagem.
fn push_pack_item_icon(verts: &mut Vec<HudVertex>, rect: Rect, image: &crate::texpack::Image) {
    // Sombra só para ícone com recorte (ferramenta/comida); textura
    // de bloco quase opaca dispensa — metade dos vértices.
    let opaque = image.rgba.chunks_exact(4).filter(|p| p[3] >= 128).count();
    let total = (image.width * image.height).max(1) as usize;
    if opaque * 10 < total * 9 {
        let dx = (rect.2 - rect.0) * 0.055;
        let dy = (rect.3 - rect.1) * 0.055;
        let shadow_rect = (rect.0 + dx, rect.1 - dy, rect.2 + dx, rect.3 - dy);
        push_image_region(verts, shadow_rect, image, 0.0, 1.0, Some([0.0, 0.0, 0.0, 0.38]));
    }
    push_image(verts, rect, image);
}

/// Miniatura isométrica de bloco: topo claro (accent, se houver —
/// ex. grama), face esquerda média, direita escura, contorno e
/// speckles determinísticos pela semente (`tile`).
fn push_block_icon(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    primary: [f32; 4],
    accent: Option<[f32; 4]>,
    tile: u16,
) {
    let cx = (rect.0 + rect.2) / 2.0;
    let cy = (rect.1 + rect.3) / 2.0;
    let hw = (rect.2 - rect.0) / 2.0 * 0.92;
    let hh = (rect.3 - rect.1) / 2.0 * 0.92;
    // Vértices do hexágono isométrico.
    let top = (cx, cy + hh);
    let upper_r = (cx + hw, cy + hh * 0.5);
    let lower_r = (cx + hw, cy - hh * 0.5);
    let bottom = (cx, cy - hh);
    let lower_l = (cx - hw, cy - hh * 0.5);
    let upper_l = (cx - hw, cy + hh * 0.5);
    let center = (cx, cy);
    // Sombra de contato no fundo do slot: elipse escura sob o cubo,
    // é o que "assenta" o bloco em vez de flutuar chapado.
    let shadow_pts: Vec<(f32, f32)> = (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            (cx + a.cos() * hw * 0.92, cy - hh * 0.94 + a.sin() * hh * 0.16)
        })
        .collect();
    push_poly(verts, &shadow_pts, [0.0, 0.0, 0.0, 0.34 * primary[3]]);
    // Contorno: hexágono um pouco maior atrás.
    let grow = 1.07;
    let outline: Vec<(f32, f32)> = [top, upper_r, lower_r, bottom, lower_l, upper_l]
        .iter()
        .map(|p| (cx + (p.0 - cx) * grow, cy + (p.1 - cy) * grow))
        .collect();
    push_poly(verts, &outline, outline_of(primary));
    let top_color = accent.map(|a| tint(a, 0.10)).unwrap_or_else(|| tint(primary, 0.30));
    let left_color = shade(primary, 0.82);
    let right_color = shade(primary, 0.55);
    // Faces levemente encolhidas rumo ao centro: a fresta escura
    // entre elas vira a aresta do cubo. Cada face com gradiente
    // próprio (luz no alto, sombra descendo) para volume 3D de
    // verdade, não três cores chapadas.
    let shrink = |p: (f32, f32)| (p.0 + (center.0 - p.0) * 0.035, p.1 + (center.1 - p.1) * 0.035);
    push_poly_gradient(
        verts,
        &[
            (shrink(top), tint(top_color, 0.28)),
            (shrink(upper_r), shade(top_color, 0.92)),
            (shrink(center), shade(top_color, 0.78)),
            (shrink(upper_l), tint(top_color, 0.10)),
        ],
    );
    push_poly_gradient(
        verts,
        &[
            (shrink(upper_l), tint(left_color, 0.16)),
            (shrink(center), shade(left_color, 0.88)),
            (shrink(bottom), shade(left_color, 0.58)),
            (shrink(lower_l), shade(left_color, 0.72)),
        ],
    );
    push_poly_gradient(
        verts,
        &[
            (shrink(center), shade(right_color, 1.05)),
            (shrink(upper_r), shade(right_color, 0.95)),
            (shrink(lower_r), shade(right_color, 0.62)),
            (shrink(bottom), shade(right_color, 0.50)),
        ],
    );
    // Arestas iluminadas: topo esquerdo e quina central pegando luz.
    let edge_w = hw * 0.045;
    push_line(
        verts,
        shrink(upper_l),
        shrink(top),
        edge_w,
        [1.0, 1.0, 1.0, 0.38 * primary[3]],
    );
    push_line(
        verts,
        shrink(top),
        shrink(upper_r),
        edge_w,
        [1.0, 1.0, 1.0, 0.20 * primary[3]],
    );
    push_line(
        verts,
        shrink(center),
        shrink(bottom),
        edge_w,
        [0.0, 0.0, 0.0, 0.28 * primary[3]],
    );
    // Speckles: pontinhos claros/escuros dentro de cada face,
    // posicionados por interpolação paramétrica da face.
    let seed = (tile as u32).wrapping_mul(2654435761) ^ 0xA53A_9D01;
    let speck_w = hw * 0.13;
    let speck_h = hh * 0.13;
    for i in 0..15u32 {
        let face = i % 3;
        let u = 0.15 + 0.70 * hash01(seed ^ i.wrapping_mul(0x0101_0101));
        let v = 0.15 + 0.70 * hash01(seed ^ i.wrapping_mul(0x9E37_79B1) ^ 0x77);
        let (a, b, c, d) = match face {
            0 => (upper_l, top, upper_r, center), // topo (losango)
            1 => (upper_l, center, bottom, lower_l),
            _ => (center, upper_r, lower_r, bottom),
        };
        // Bilinear no quadrilátero a-b-c-d (a->b topo, d->c base).
        let px = (a.0 * (1.0 - u) + b.0 * u) * (1.0 - v) + (d.0 * (1.0 - u) + c.0 * u) * v;
        let py = (a.1 * (1.0 - u) + b.1 * u) * (1.0 - v) + (d.1 * (1.0 - u) + c.1 * u) * v;
        let base = [top_color, left_color, right_color][face as usize];
        let color = if i % 3 == 0 {
            tint(base, 0.35)
        } else if i % 3 == 1 {
            shade(base, 0.68)
        } else {
            accent.unwrap_or_else(|| shade(base, 0.8))
        };
        push_quad(
            verts,
            px - speck_w / 2.0,
            py - speck_h / 2.0,
            px + speck_w / 2.0,
            py + speck_h / 2.0,
            with_alpha(color, primary[3]),
        );
    }
    // Brilho especular no canto superior esquerdo do topo.
    push_quad(
        verts,
        cx - hw * 0.55,
        cy + hh * 0.62,
        cx - hw * 0.30,
        cy + hh * 0.74,
        [1.0, 1.0, 1.0, 0.35 * primary[3]],
    );
}

/// Desenha o ícone de um item dentro de `rect` (já com a margem do
/// slot aplicada por quem chama). `Empty` sem cor não desenha nada;
/// `Empty` com cor é o legado (paleta criativa/coordenador antigo)
/// e vira miniatura de bloco.
pub fn push_item_icon(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    icon: IconKind,
    color: Option<[f32; 4]>,
    accent: Option<[f32; 4]>,
    tile: u16,
) {
    let Some(primary) = color else { return };
    if primary[3] <= 0.0 {
        return;
    }
    match icon {
        IconKind::Empty | IconKind::Block => push_block_icon(verts, rect, primary, accent, tile),
        IconKind::Compass => push_compass_icon(verts, rect, tile.min(31) as u8),
        kind => {
            if let Some(pattern) = icon_pattern(kind) {
                let accent = accent.unwrap_or_else(|| default_accent(kind, primary));
                // Profundidade 3D em duas camadas: parede extrudada
                // escura deslocada (a "espessura" do item, que também
                // faz o papel de sombra no slot) e a face da frente
                // com bevel. Uma camada só de silhueta para o
                // inventário cheio caber no teto de vértices.
                let dx = (rect.2 - rect.0) * 0.055;
                let dy = (rect.3 - rect.1) * 0.055;
                let side_rect = (rect.0 + dx, rect.1 - dy, rect.2 + dx, rect.3 - dy);
                push_pattern_silhouette(verts, pattern, side_rect, shade(primary, 0.42));
                push_pattern(verts, pattern, rect, primary, accent, 1.0);
            }
        }
    }
}

/// Mostrador simples com agulha legível no slot. São polígonos
/// pequenos, sem rasterizar sprites ou alocar imagem por quadro.
fn push_compass_icon(verts: &mut Vec<HudVertex>, rect: Rect, frame: u8) {
    let center = ((rect.0 + rect.2) * 0.5, (rect.1 + rect.3) * 0.5);
    let half = ((rect.2 - rect.0) * 0.5, (rect.3 - rect.1) * 0.5);
    let pt = |x: f32, y: f32| (center.0 + x * half.0, center.1 + y * half.1);
    let edges = [[-0.90, -0.42], [-0.42, -0.90], [0.42, -0.90], [0.90, -0.42],
                 [0.90, 0.42], [0.42, 0.90], [-0.42, 0.90], [-0.90, 0.42]];
    push_poly(verts, &edges.map(|[x, y]| pt(x, y)), [0.15, 0.18, 0.21, 1.0]);
    push_poly(verts, &edges.map(|[x, y]| pt(x * 0.89, y * 0.89)), [0.72, 0.79, 0.83, 1.0]);
    push_poly(verts, &edges.map(|[x, y]| pt(x * 0.71, y * 0.71)), [0.23, 0.31, 0.37, 1.0]);
    let theta = f32::from(frame) * std::f32::consts::TAU / 32.0;
    let (sx, cy) = theta.sin_cos();
    let rim_a = pt(cy * 0.16, -sx * 0.16);
    let rim_b = pt(-cy * 0.16, sx * 0.16);
    push_tri(verts, rim_b, rim_a, pt(sx * 0.68, cy * 0.68), [1.0, 0.26, 0.22, 1.0]);
    push_tri(verts, rim_a, rim_b, pt(-sx * 0.55, -cy * 0.55), [0.81, 0.91, 0.95, 1.0]);
    let (x0, y0) = pt(-0.08, -0.08);
    let (x1, y1) = pt(0.08, 0.08);
    push_quad(verts, x0, y0, x1, y1, [0.16, 0.21, 0.25, 1.0]);
}

/// Geometria só do ícone (testes/prévia): vértices dentro de `rect`
/// (a sombra pode passar ~5% da largura para direita/baixo).
pub fn build_item_icon(
    rect: Rect,
    icon: IconKind,
    color: Option<[f32; 4]>,
    accent: Option<[f32; 4]>,
    tile: u16,
) -> Vec<HudVertex> {
    let mut v = Vec::with_capacity(384);
    push_item_icon(&mut v, rect, icon, color, accent, tile);
    v
}


// ---- ícones próprios (v9): biblioteca de materiais do dot ----

fn rgba_f32(px: [u8; 4], shade_factor: f32) -> [f32; 4] {
    [
        px[0] as f32 / 255.0 * shade_factor,
        px[1] as f32 / 255.0 * shade_factor,
        px[2] as f32 / 255.0 * shade_factor,
        px[3] as f32 / 255.0,
    ]
}

/// Rasteriza pixels 16×16 dentro de `rect` (runs horizontais
/// fundidos, alpha binário — nearest, sem antialiasing).
fn push_pixels16(verts: &mut Vec<HudVertex>, rect: Rect, pixels: &[[u8; 4]; 256]) {
    let cell_w = (rect.2 - rect.0) / 16.0;
    let cell_h = (rect.3 - rect.1) / 16.0;
    for y in 0..16usize {
        let quad_y1 = rect.3 - y as f32 * cell_h;
        let mut x = 0usize;
        while x < 16 {
            let px = pixels[y * 16 + x];
            if px[3] < 128 {
                x += 1;
                continue;
            }
            let mut end = x + 1;
            while end < 16 && pixels[y * 16 + end] == px {
                end += 1;
            }
            push_quad(
                verts,
                rect.0 + x as f32 * cell_w,
                quad_y1 - cell_h,
                rect.0 + end as f32 * cell_w,
                quad_y1,
                rgba_f32(px, 1.0),
            );
            x = end;
        }
    }
}

/// Miniatura isométrica da máquina colocável: cubo 3D com a frente
/// real do bloco (carcaça comum + glifo do mecanismo, os mesmos
/// pixels da face no mundo), topo claro com respiro e lateral
/// escura — não um desenho chapado que diverge do bloco.
fn push_machine_icon(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    maquina: &crate::icones::Maquina,
    tier: u8,
) {
    let cx = (rect.0 + rect.2) / 2.0;
    let cy = (rect.1 + rect.3) / 2.0;
    let hw = (rect.2 - rect.0) / 2.0 * 0.94;
    let hh = (rect.3 - rect.1) / 2.0 * 0.94;
    // Vista 3/4 com frente DOMINANTE (correção pós-v12: antes a
    // frente ocupava ~2/3 da largura, inclinada, e topo/lateral de
    // aço idênticos dominavam — todas as máquinas liam iguais no
    // slot). Agora a frente é ~78% da largura, quase reta, e o
    // topo/lateral levam a faixa de acento da família.
    let tl = (cx - hw, cy + hh * 0.42);
    let tr = (cx + hw * 0.55, cy + hh * 0.62);
    let br = (cx + hw * 0.55, cy - hh * 0.78);
    let bl = (cx - hw, cy - hh * 0.98);
    let d = (hw * 0.45, hh * 0.36); // vetor de profundidade
    let tl_d = (tl.0 + d.0, tl.1 + d.1);
    let tr_d = (tr.0 + d.0, tr.1 + d.1);
    let br_d = (br.0 + d.0, br.1 + d.1);
    // Sombra de contato + contorno.
    let shadow_pts: Vec<(f32, f32)> = (0..16)
        .map(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            (cx + a.cos() * hw * 0.92, cy - hh * 0.96 + a.sin() * hh * 0.14)
        })
        .collect();
    push_poly(verts, &shadow_pts, [0.0, 0.0, 0.0, 0.34]);
    let outline = [tl, tl_d, tr_d, br_d, br, bl];
    let grow = 1.06;
    let outline: Vec<(f32, f32)> = outline
        .iter()
        .map(|p| (cx + (p.0 - cx) * grow, cy + (p.1 - cy) * grow))
        .collect();
    push_poly(verts, &outline, rgba_f32(crate::icones::Material::Aco.tone(1), 1.0));
    // Topo: aço claro com respiro (linhas escuras) — família comum.
    push_poly(
        verts,
        &[tl, tl_d, tr_d, tr],
        rgba_f32(crate::icones::Material::Aco.tone(4), 1.0),
    );
    for t in [0.30f32, 0.55, 0.80] {
        let a = (tl.0 + (tr.0 - tl.0) * t, tl.1 + (tr.1 - tl.1) * t);
        let b = (tl_d.0 + (tr_d.0 - tl_d.0) * t, tl_d.1 + (tr_d.1 - tl_d.1) * t);
        push_line(verts, a, b, hw * 0.05, rgba_f32(crate::icones::Material::Aco.tone(2), 1.0));
    }
    // Faixa de acento da família atravessando o topo.
    {
        let a = (tl.0 + (tr.0 - tl.0) * 0.12, tl.1 + (tr.1 - tl.1) * 0.12);
        let b = (tl_d.0 + (tr_d.0 - tl_d.0) * 0.12, tl_d.1 + (tr_d.1 - tl_d.1) * 0.12);
        push_line(verts, a, b, hw * 0.16, rgba_f32(maquina.acento.tone(3), 1.0));
    }
    // Lateral direita: aço escuro com respiro.
    push_poly(
        verts,
        &[tr, tr_d, br_d, br],
        rgba_f32(crate::icones::Material::Aco.tone(2), 1.0),
    );
    for t in [0.35f32, 0.65] {
        let a = (tr.0 + (tr_d.0 - tr.0) * t, tr.1 + (tr_d.1 - tr.1) * t);
        let b = (br.0 + (br_d.0 - br.0) * t, br.1 + (br_d.1 - br.1) * t);
        push_line(verts, a, b, hw * 0.05, rgba_f32(crate::icones::Material::Aco.tone(1), 1.0));
    }
    // Faixa de acento descendo a lateral (continua a do topo).
    {
        let a = (tr.0 + (tr_d.0 - tr.0) * 0.30, tr.1 + (tr_d.1 - tr.1) * 0.30);
        let b = (br.0 + (br_d.0 - br.0) * 0.30, br.1 + (br_d.1 - br.1) * 0.30);
        push_line(verts, a, b, hw * 0.14, rgba_f32(maquina.acento.tone(2), 1.0));
    }
    // Pips de tier no canto inferior da lateral: MV (tier 2) ganha
    // duas marcas claras — antes LV e MV eram o MESMO ícone.
    for i in 0..tier {
        let t = 0.55 + i as f32 * 0.22;
        let px = br.0 + (br_d.0 - br.0) * t;
        let py = br.1 + (br_d.1 - br.1) * t + hh * 0.10;
        push_quad(
            verts,
            px - hw * 0.07,
            py - hh * 0.07,
            px + hw * 0.07,
            py + hh * 0.07,
            rgba_f32(crate::icones::Material::Energia.tone(5), 1.0),
        );
    }
    // Frente: pixels reais da frente do bloco, mapeados
    // bilinearmente no paralelogramo, runs por linha.
    let front = crate::icones::machine_front_pixels(maquina);
    let bilinear = |u: f32, v: f32| {
        let tx = tl.0 + (tr.0 - tl.0) * u;
        let ty = tl.1 + (tr.1 - tl.1) * u;
        let bx = bl.0 + (br.0 - bl.0) * u;
        let by = bl.1 + (br.1 - bl.1) * u;
        (tx + (bx - tx) * v, ty + (by - ty) * v)
    };
    for y in 0..16usize {
        let mut x = 0usize;
        while x < 16 {
            let px = front[y * 16 + x];
            let mut end = x + 1;
            while end < 16 && front[y * 16 + end] == px {
                end += 1;
            }
            let (u0, u1) = (x as f32 / 16.0, end as f32 / 16.0);
            let (v0, v1) = (y as f32 / 16.0, (y + 1) as f32 / 16.0);
            push_poly(
                verts,
                &[
                    bilinear(u0, v0),
                    bilinear(u1, v0),
                    bilinear(u1, v1),
                    bilinear(u0, v1),
                ],
                rgba_f32(px, 0.98),
            );
            x = end;
        }
    }
}

/// Ícone próprio (tech/cinética/digital) pelo nome interno do item:
/// componente plano do dot com sombra da silhueta, ou miniatura 3D
/// da máquina. `false` = item sem desenho próprio (vanilla).
pub fn push_own_icon(verts: &mut Vec<HudVertex>, rect: Rect, name: &str) -> bool {
    if let Some(maquina) = crate::icones::maquina_do_nome(name) {
        // Tier pelo nome: "(media voltagem)" = MV (2 pips), resto LV.
        let tier = if name.contains("media voltagem") { 2 } else { 1 };
        push_machine_icon(verts, rect, maquina, tier);
        return true;
    }
    if let Some(icone) = crate::icones::icone_plano_do_nome(name) {
        let pixels = icone.pixels();
        // Sombra da silhueta deslocada (profundidade no slot).
        let dx = (rect.2 - rect.0) * 0.055;
        let dy = (rect.3 - rect.1) * 0.055;
        let shadow: [[u8; 4]; 256] = pixels.map(|px| {
            if px[3] >= 128 {
                [0, 0, 0, 97]
            } else {
                [0, 0, 0, 0]
            }
        });
        push_pixels16(verts, (rect.0 + dx, rect.1 - dy, rect.2 + dx, rect.3 - dy), &shadow);
        push_pixels16(verts, rect, &pixels);
        return true;
    }
    false
}

/// Sprite 16×16 do item para o viewmodel (extrusão pela máscara):
/// desenho próprio, frente da máquina ou padrão procedural do HUD
/// na cor do item. `None` = bloco (modelo 3D usa os tiles).
pub fn icon_sprite_pixels(name: &str, color: [f32; 3]) -> Option<[[u8; 4]; 256]> {
    if let Some(icone) = crate::icones::icone_plano_do_nome(name) {
        return Some(icone.pixels());
    }
    if let Some(maquina) = crate::icones::maquina_do_nome(name) {
        return Some(crate::icones::machine_front_pixels(maquina));
    }
    let kind = classify_icon(IconHints { name, ..Default::default() });
    if kind == IconKind::Generic {
        // Sem desenho próprio: quem chama usa o tile do item —
        // amuleto genérico na mão era a "textura bugada" da v7.
        return None;
    }
    let pattern = icon_pattern(kind)?;
    let primary = [color[0], color[1], color[2], 1.0];
    let accent = default_accent(kind, primary);
    let mut out = [[0u8; 4]; 256];
    for (y, row) in pattern.iter().enumerate() {
        for (x, ch) in row.chars().take(16).enumerate() {
            if let Some(c) = palette_color(ch, primary, accent) {
                out[y * 16 + x] = [
                    (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                    (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                    (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                    255,
                ];
            }
        }
    }
    Some(out)
}

// ---- moldura de slot (bevel + gradiente + estados) ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotFrame {
    Normal,
    Selected,
    Enchanted,
    Highlight,
}

/// Moldura completa do slot: contorno externo, bevel (luz em
/// cima/esquerda, sombra embaixo/direita), fundo com gradiente
/// vertical + vinheta nas bordas internas. `hotbar` usa fundo
/// translúcido sobre o mundo; painel usa fundo opaco. `time_secs`
/// anima brilho do selecionado/encantado (0 = fase estática).
fn push_slot_frame(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    aspect: f32,
    frame: SlotFrame,
    hotbar: bool,
    time_secs: f32,
) {
    let (x0, y0, x1, y1) = rect;
    let w = x1 - x0;
    let h = y1 - y0;
    let pulse = 0.5 + 0.5 * (time_secs * 3.2).sin();
    // Brilho externo (glow) do selecionado/encantado.
    match frame {
        SlotFrame::Selected | SlotFrame::Highlight => {
            let g = 0.010 + 0.004 * pulse;
            push_quad(
                verts,
                x0 - g / aspect,
                y0 - g,
                x1 + g / aspect,
                y1 + g,
                [1.0, 0.82, 0.30, 0.16 + 0.10 * pulse],
            );
        }
        SlotFrame::Enchanted => {
            let g = 0.008 + 0.004 * pulse;
            push_quad(
                verts,
                x0 - g / aspect,
                y0 - g,
                x1 + g / aspect,
                y1 + g,
                [0.62, 0.30, 0.98, 0.18 + 0.12 * pulse],
            );
        }
        SlotFrame::Normal => {}
    }
    // Borda externa: dourada grossa no selecionado, roxa no
    // encantado, cinza-azulada nos demais.
    let (border, grow) = match frame {
        SlotFrame::Selected | SlotFrame::Highlight => {
            (tint([1.0, 0.80, 0.25, 1.0], 0.25 * pulse), 0.0055)
        }
        SlotFrame::Enchanted => (tint([0.66, 0.34, 0.98, 1.0], 0.30 * pulse), 0.0040),
        SlotFrame::Normal => ([0.55, 0.58, 0.64, 0.92], 0.0025),
    };
    let gx = grow / aspect;
    push_quad(verts, x0 - gx, y0 - grow, x1 + gx, y1 + grow, border);
    // Fundo com gradiente vertical (claro em cima, escuro embaixo).
    let (top_bg, bot_bg) = if hotbar {
        ([0.16, 0.17, 0.21, 0.66], [0.05, 0.05, 0.08, 0.72])
    } else {
        ([0.23, 0.24, 0.28, 0.97], [0.11, 0.12, 0.15, 0.97])
    };
    let bands = 3;
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let t1 = (i + 1) as f32 / bands as f32;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let color = [
            mix(bot_bg[0], top_bg[0], (t0 + t1) / 2.0),
            mix(bot_bg[1], top_bg[1], (t0 + t1) / 2.0),
            mix(bot_bg[2], top_bg[2], (t0 + t1) / 2.0),
            mix(bot_bg[3], top_bg[3], (t0 + t1) / 2.0),
        ];
        push_quad(verts, x0, y0 + h * t0, x1, y0 + h * t1, color);
    }
    // Bevel interno: luz cima/esquerda, sombra baixo/direita.
    let bevel_y = h * 0.045;
    let bevel_x = w * 0.045;
    let light = [0.85, 0.88, 0.94, if hotbar { 0.35 } else { 0.55 }];
    let dark = [0.0, 0.0, 0.0, if hotbar { 0.45 } else { 0.60 }];
    push_quad(verts, x0, y1 - bevel_y, x1, y1, light);
    push_quad(verts, x0, y0, x0 + bevel_x, y1, light);
    push_quad(verts, x0, y0, x1, y0 + bevel_y, dark);
    push_quad(verts, x1 - bevel_x, y0, x1, y1, dark);
    // Vinheta: cantos internos levemente escurecidos.
    let vx = w * 0.16;
    let vy = h * 0.16;
    let vin = [0.0, 0.0, 0.0, 0.16];
    push_quad(verts, x0, y1 - vy, x0 + vx, y1, vin);
    push_quad(verts, x1 - vx, y1 - vy, x1, y1, vin);
    push_quad(verts, x0, y0, x0 + vx, y0 + vy, vin);
    push_quad(verts, x1 - vx, y0, x1, y0 + vy, vin);
    // Faíscas do encantamento (posições fixas, alpha pulsante).
    if frame == SlotFrame::Enchanted {
        for i in 0..4u32 {
            let fx = x0 + w * (0.12 + 0.76 * hash01(i * 7919 + 13));
            let fy = y0 + h * (0.12 + 0.76 * hash01(i * 104729 + 7));
            let s = h * 0.035;
            let alpha = 0.35 + 0.55 * (0.5 + 0.5 * (time_secs * 4.0 + i as f32 * 1.7).sin());
            let sparkle = [0.85, 0.65, 1.0, alpha];
            push_quad(verts, fx - s / aspect, fy - s * 0.35, fx + s / aspect, fy + s * 0.35, sparkle);
            push_quad(verts, fx - s * 0.35 / aspect, fy - s, fx + s * 0.35 / aspect, fy + s, sparkle);
        }
    }
}

/// Mira refinada: 4 braços com contorno escuro, centro vazado e
/// pontinho central — legível sobre qualquer fundo.
fn push_crosshair(verts: &mut Vec<HudVertex>, aspect: f32) {
    let arm_y = 0.021;
    let arm_x = arm_y / aspect;
    let gap_y = 0.0055;
    let gap_x = gap_y / aspect;
    let thick_y = 0.0032;
    let thick_x = thick_y / aspect;
    // Braços: (x0, y0, x1, y1) sem o centro.
    let arms = [
        (-arm_x, -thick_y, -gap_x, thick_y),
        (gap_x, -thick_y, arm_x, thick_y),
        (-thick_x, gap_y, thick_x, arm_y),
        (-thick_x, -arm_y, thick_x, -gap_y),
    ];
    for (grow, color) in [
        (0.0024, [0.0, 0.0, 0.0, 0.60]),
        (0.0, [1.0, 1.0, 1.0, 0.95]),
    ] {
        let gx = grow / aspect;
        for (x0, y0, x1, y1) in arms {
            push_quad(verts, x0 - gx, y0 - grow, x1 + gx, y1 + grow, color);
        }
        // Ponto central.
        let dot_y = 0.0022 + grow;
        let dot_x = dot_y / aspect;
        push_quad(verts, -dot_x, -dot_y, dot_x, dot_y, color);
    }
}

fn push_baked_hud_sprite(v: &mut Vec<HudVertex>, rect: Rect, sprite: &crate::texpack::HudSpriteMesh) {
    let dx = (rect.2 - rect.0) / sprite.width as f32;
    let dy = (rect.3 - rect.1) / sprite.height as f32;
    for run in &sprite.rects {
        let [x0, y0, x1, y1] = run.xyxy;
        push_quad(v, rect.0 + x0 as f32 * dx, rect.3 - y1 as f32 * dy,
            rect.0 + x1 as f32 * dx, rect.3 - y0 as f32 * dy,
            run.color.map(|c| c as f32 / 255.0));
    }
}

// Ative somente depois do upload feito pelo renderer real. Exportadores
// headless e testes que usam outros packs continuam com a malha em cores.
static GPU_MENU_PACK: std::sync::OnceLock<&'static crate::texpack::TexturePack> = std::sync::OnceLock::new();

#[cfg(feature="render")]
pub(crate) fn enable_gpu_menu_pack(pack:&'static crate::texpack::TexturePack) {
    let _ = GPU_MENU_PACK.set(pack);
}

fn push_menu_atlas_quad(v:&mut Vec<HudVertex>,rect:Rect,uv:[f32;4]) {
    let [u0,v0,u1,v1]=uv;
    let a=HudVertex {position:[rect.0,rect.1],color:[u0,v1,0.,-1.]};
    let b=HudVertex {position:[rect.2,rect.1],color:[u1,v1,0.,-1.]};
    let c=HudVertex {position:[rect.2,rect.3],color:[u1,v0,0.,-1.]};
    let d=HudVertex {position:[rect.0,rect.3],color:[u0,v0,0.,-1.]};
    v.extend([a,b,c,a,c,d]);
}

fn push_menu_atlas_icon(v:&mut Vec<HudVertex>,rect:Rect,name:Option<&str>,
    pack:Option<&crate::texpack::TexturePack>) -> bool
{
    let Some((pack,name))=pack.zip(name) else {return false;};
    if !GPU_MENU_PACK.get().is_some_and(|active|std::ptr::eq(*active,pack)) {return false;}
    let Some(uv)=pack.menu_icon_atlas_uv(name) else {return false;};
    push_menu_atlas_quad(v,rect,uv);
    true
}

fn java_hotbar_sprites() -> Option<(&'static crate::texpack::HudSpriteMesh, &'static crate::texpack::HudSpriteMesh)> {
    let sprites = crate::texpack::hud_sprites()?;
    Some((sprites.hotbar.as_ref()?, sprites.hotbar_selection.as_ref()?))
}

pub fn build_java_hotbar_backdrop(aspect: f32, selected: usize) -> Option<Vec<HudVertex>> {
    let (bar, selection) = java_hotbar_sprites()?;
    let aspect = aspect.max(0.1);
    let (_, bottom, _, slot_h, _) = hotbar_geometry(aspect);
    let py = slot_h / 20.0;
    let px = py / aspect;
    let left = -91.0 * px;
    let mut verts = Vec::with_capacity(6 * (bar.rects.len() + selection.rects.len()));
    push_baked_hud_sprite(&mut verts, (left, bottom, -left, bottom + 22.0 * py), bar);
    if selected < 9 {
        let x = left + (20.0 * selected as f32 - 1.0) * px;
        push_baked_hud_sprite(&mut verts, (x, bottom, x + 24.0 * px, bottom + 23.0 * py), selection);
    }
    Some(verts)
}

/// Geometria da hotbar (mira opcional + 9 slots). Compartilhada por
/// `build_hud` (legado, só cores = blocos) e pelo HUD de survival.
#[cfg(feature="qa-cartography-app-readonly")]
pub(crate) fn map_app_readonly_hotbar_rect(aspect:f32,selected:usize)->Option<Rect>{
    if selected>=9||java_hotbar_sprites().is_some(){return None;}
    let (x,bottom,w,h,gap)=hotbar_geometry(aspect.max(0.1));
    let left=x+selected as f32*(w+gap);Some((left,bottom,left+w,bottom+h))
}
fn hotbar_geometry(aspect: f32) -> (f32, f32, f32, f32, f32) {
    // (x_start, y_bottom, slot_w, slot_h, gap)
    let slot_h = 0.115;
    let slot_w = slot_h / aspect;
    let gap = 0.008 / aspect;
    let total_w = 9.0 * slot_w + 8.0 * gap;
    (-total_w / 2.0, -0.975, slot_w, slot_h, gap)
}

/// Geometria das fileiras de status (corações/fome/ar) sobre a hotbar:
/// `(icon_w, icon_h, step, y)` em NDC. Proporções do vanilla: slot de
/// 20 px, ícone de 9 px com passo de 8 px — a fileira de 10 ocupa
/// 81 dos 182 px da hotbar, então vida (esquerda) e fome (direita)
/// nunca se encontram no meio. A versão anterior usava ícone de
/// 11×10 "px" com passo maior: cada fileira tinha 0,354 NDC e as duas
/// somavam mais que a hotbar inteira (0,618) — na foto do David com o
/// pacote, corações e coxinhas enormes se sobrepunham no centro.
pub fn status_row_geometry(aspect: f32) -> (f32, f32, f32, f32) {
    let aspect = aspect.max(0.1);
    let (_, y_bottom, _, slot_h, _) = hotbar_geometry(aspect);
    // 9/20 do slot, quadrado em pixels (x dividido pelo aspect).
    let icon_h = slot_h * (9.0 / 20.0);
    let icon_w = icon_h / aspect;
    // Passo de 8/20 do slot: ícones vizinhos se encostam 1 px, como
    // no vanilla, sem invadir a outra fileira.
    let step = slot_h * (8.0 / 20.0) / aspect;
    // Acima da barra de XP (que fica logo sobre a hotbar).
    let y = y_bottom + slot_h + 0.045;
    (icon_w, icon_h, step, y)
}

/// Monta a geometria do HUD para um frame (versão legada só com
/// cores: cada slot vira miniatura isométrica de bloco).
/// `aspect` = largura/altura da janela; `selected` = índice 0..9.
pub fn build_hud(aspect: f32, selected: usize, slot_colors: [[f32; 4]; 9]) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(4096);
    push_crosshair(&mut v, aspect);
    let (x_start, y_bottom, slot_w, slot_h, gap) = hotbar_geometry(aspect);
    for i in 0..9 {
        let x0 = x_start + i as f32 * (slot_w + gap);
        let rect = (x0, y_bottom, x0 + slot_w, y_bottom + slot_h);
        let frame = if i == selected {
            SlotFrame::Selected
        } else {
            SlotFrame::Normal
        };
        push_slot_frame(&mut v, rect, aspect, frame, true, 0.0);
        let inset_x = slot_w * 0.13;
        let inset_y = slot_h * 0.13;
        let icon_rect = (x0 + inset_x, y_bottom + inset_y, x0 + slot_w - inset_x, y_bottom + slot_h - inset_y);
        let color = slot_colors[i];
        if color[3] > 0.0 {
            push_item_icon(&mut v, icon_rect, IconKind::Block, Some(color), None, i as u16 * 7 + 3);
        }
    }
    v
}


// ---- survival: contadores, vida/fome, progresso de quebra, inventário ----

/// O que desenhar num slot: ícone + cor do item (None = vazio),
/// quantidade e fração de durabilidade restante para ferramenta.
///
/// Compatibilidade: campos novos (`icon`, `accent`, `tile`) têm
/// padrão via `..Default::default()`; literais antigos sem o
/// `..Default::default()` precisam ganhá-lo (ou preencher os
/// campos). Slot vazio = `SlotView::default()` (sem cor, sem ícone).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotView {
    pub color: Option<[f32; 4]>,
    pub count: u8,
    pub durability_frac: Option<f32>,
    /// Linhas lógicas de decoração cooldown (0..16); zero não desenha.
    pub cooldown_rows:u8,
    /// Encantado: moldura roxa brilhante + faíscas no slot.
    pub enchanted: bool,
    /// Desenho do item (ver `classify_icon` para o mapeamento a
    /// partir do `ItemDef`). `Empty` com cor = legado, vira bloco.
    pub icon: IconKind,
    /// Cor secundária opcional (topo do bloco, líquido, folha...).
    pub accent: Option<[f32; 4]>,
    /// Tile do item: semente dos speckles do bloco isométrico.
    pub tile: u16,
    /// Nome PT do item (`ItemDef::name`): chave do ícone do pacote
    /// de texturas externo (`texpack`), quando houver um ao lado do
    /// executável. `None` = só ícone procedural.
    pub name: Option<&'static str>,
    pub custom_name: Option<crate::item::ItemName>,
    pub enchantments: crate::enchant::EnchantSet,
    #[cfg(feature="qa-skeleton-trap-items")] pub(crate) typed_gear:Option<crate::horse::skeleton_equipment::Levels>,
    /// Enfeite de armadura da peça (faixa colorida + descrição).
    pub trim: Option<crate::ferraria::Trim>,
}

impl SlotView {
    /// Slot ocupado simples (ícone + cor + quantidade).
    pub fn new(icon: IconKind, color: [f32; 4], count: u8) -> Self {
        Self {
            color: Some(color),
            count,
            icon,
            ..Default::default()
        }
    }
}

/// Slot extra independente da seleção da barra. Vazio não desenha.
pub fn push_offhand_slot(verts: &mut Vec<HudVertex>, aspect: f32, view: SlotView, blocking: bool) {
    if view.color.is_none() { return; }
    let aspect = aspect.max(0.1);
    let (left, bottom, width, height, gap) = hotbar_geometry(aspect);
    let x = left - width - gap * 4.0;
    if x < -0.99 { return; } // não sobrepõe slots em janela estreita
    let rect = (x, bottom, x + width, bottom + height);
    let frame = if blocking { SlotFrame::Selected }
        else if view.enchanted { SlotFrame::Enchanted } else { SlotFrame::Normal };
    push_slot_frame(verts, rect, aspect, frame, true, 0.0);
    push_slot_contents(verts, rect, view, aspect);
}

/// Quantidade da pilha no canto do slot (fonte 5x11, alinhada à
/// direita; `bottom_y` é a base dos dígitos).
fn push_number(
    verts: &mut Vec<HudVertex>,
    value: u8,
    right_x: f32,
    bottom_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    if value <= 1 {
        return; // pilha de 1 não mostra número, como no clássico
    }
    let text = value.to_string();
    let x = right_x - text_width(&text, px_h, aspect);
    push_text(verts, &text, x, bottom_y + text_height(px_h), px_h, aspect, color);
}

/// Número qualquer (nível de XP), centralizado em `center_x`.
fn push_number_centered(
    verts: &mut Vec<HudVertex>,
    value: u32,
    center_x: f32,
    bottom_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    let text = value.to_string();
    push_text_centered(
        verts,
        &text,
        center_x,
        bottom_y + text_height(px_h),
        px_h,
        aspect,
        color,
    );
}

// Coração e coxinha 11x10 com contorno, gradiente (L claro em cima,
// p escuro embaixo), brilho especular W e, na coxa, osso B/b.
// Mesma largura total de antes (11 * 0.0054 ≈ 7 * 0.0085).
const HEART: [&str; 10] = [
    ".KKK...KKK.",
    "KLLLKKKPPpK",
    "KLWLLPPPPpK",
    "KLLPPPPPPpK",
    "KLPPPPPPppK",
    ".KPPPPPPpK.",
    ".KpPPPPppK.",
    "..KpPPppK..",
    "...KpppK...",
    "....KKK....",
];
const DRUMSTICK: [&str; 10] = [
    "....KKKKK..",
    "..KKLLPPPpK",
    ".KLWPPPPPpK",
    ".KLPPPPPPpK",
    "..KPPPPPpK.",
    "..KpPPPppK.",
    "...KKppKK..",
    "..KBbK.....",
    ".KBBbK.KK..",
    "KBBbKKBbK..",
];
const BUBBLE: [&str; 9] = [
    "...KKK...",
    ".KKLLLKK.",
    ".KLWPPpK.",
    "KLPPPPPpK",
    "KLPPPPppK",
    "KPPPPPppK",
    ".KpppppK.",
    ".KKpppKK.",
    "...KKK...",
];

/// Ícone de status (coração/coxa/bolha) com preenchimento parcial:
/// metade esquerda acesa, direita apagada mas com silhueta.
fn push_status_icon(
    verts: &mut Vec<HudVertex>,
    pattern: &[&str],
    rect: Rect,
    fill_frac: f32,
    color: [f32; 4],
) {
    if fill_frac <= 0.0 {
        // Fundo apagado completo (contorno + interior escuro).
        push_pattern(verts, pattern, rect, color, color, 0.0);
        return;
    }
    push_pattern(verts, pattern, rect, color, color, fill_frac.clamp(0.0, 1.0));
}

/// Barra horizontal com moldura bevel, trilho escuro, preenchimento
/// em gradiente (claro em cima), brilho na borda do preenchimento e
/// segmentinhos verticais. Usada por XP e progresso de quebra.
fn push_bar(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    aspect: f32,
    fraction: f32,
    fill: [f32; 4],
    segments: usize,
) {
    let (x0, y0, x1, y1) = rect;
    let h = y1 - y0;
    // Moldura externa escura + bevel claro em cima.
    push_quad(verts, x0 - 0.003 / aspect, y0 - 0.003, x1 + 0.003 / aspect, y1 + 0.003, [0.04, 0.05, 0.05, 0.85]);
    push_quad(verts, x0, y0, x1, y1, [0.10, 0.12, 0.10, 0.85]);
    push_quad(verts, x0, y1 - h * 0.18, x1, y1, [0.85, 0.88, 0.90, 0.28]);
    push_quad(verts, x0, y0, x1, y0 + h * 0.18, [0.0, 0.0, 0.0, 0.45]);
    let fill_w = (x1 - x0) * fraction.clamp(0.0, 1.0);
    if fill_w > 0.0 {
        // Gradiente vertical em 3 faixas.
        let bands = [
            (0.0, 0.35, shade(fill, 0.62)),
            (0.35, 0.75, fill),
            (0.75, 1.0, tint(fill, 0.38)),
        ];
        for (t0, t1, color) in bands {
            push_quad(verts, x0, y0 + h * t0, x0 + fill_w, y0 + h * t1, color);
        }
        // Brilho especular no topo do preenchimento + ponta clara.
        push_quad(verts, x0, y1 - h * 0.22, x0 + fill_w, y1 - h * 0.08, [1.0, 1.0, 1.0, 0.35]);
        let tip_w = (0.004 / aspect).min(fill_w);
        push_quad(verts, x0 + fill_w - tip_w, y0, x0 + fill_w, y1, tint(fill, 0.55));
    }
    // Segmentos (risquinhos escuros regulares sobre a barra).
    if segments > 1 {
        for i in 1..segments {
            let sx = x0 + (x1 - x0) * i as f32 / segments as f32;
            push_quad(
                verts,
                sx - 0.0012 / aspect,
                y0 + h * 0.12,
                sx + 0.0012 / aspect,
                y1 - h * 0.12,
                [0.0, 0.0, 0.0, 0.40],
            );
        }
    }
}

/// Ícone de status (coração/fome) do pacote externo: fundo +
/// cheio/metade conforme `fill` (0, 0.5 ou 1). Devolve `false`
/// sem sprite, para quem chama cair no desenho procedural.
fn push_pack_status_icon(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    container: Option<&crate::texpack::Image>,
    full: Option<&crate::texpack::Image>,
    half: Option<&crate::texpack::Image>,
    fill: f32,
) -> bool {
    if full.is_none() && container.is_none() {
        return false;
    }
    if let Some(image) = container {
        push_image(verts, rect, image);
    }
    let foreground = if fill >= 1.0 {
        full
    } else if fill >= 0.5 {
        half.or(full)
    } else {
        None
    };
    if let Some(image) = foreground {
        push_image(verts, rect, image);
    }
    true
}

fn push_food_status_icon(
    v: &mut Vec<HudVertex>, rect: Rect, fill: f32, hunger_effect: bool,
    sprites: Option<&crate::texpack::HudSprites>,
) {
    let drawn = sprites.is_some_and(|s| {
        if hunger_effect {
            let (Some(empty), Some(full), Some(half)) = (&s.food_hunger_container, &s.food_hunger_full, &s.food_hunger_half) else {
                return false;
            };
            push_pack_status_icon(v, rect, Some(empty), Some(full), Some(half), fill)
        } else {
            push_pack_status_icon(v, rect, s.food_container.as_ref(), s.food_full.as_ref(), s.food_half.as_ref(), fill)
        }
    });
    if !drawn {
        let color = if hunger_effect { [0.43, 0.54, 0.26, 1.0] } else { [0.85, 0.52, 0.22, 1.0] };
        push_status_icon(v, &DRUMSTICK, rect, fill, color);
    }
}

#[cfg(test)]
#[test]
fn fome_hud_seleciona_sprites_locais_sem_trocar_hud_saudavel() {
    use crate::texpack::{HudSprites,Image};
    let pixel = |r,g,b| Some(Image {width:1,height:1,rgba:vec![r,g,b,255]});
    let mut sprites = HudSprites { food_container: pixel(30,20,10), food_full: pixel(200,100,50),
        food_half: pixel(180,90,40), food_hunger_container: pixel(20,30,10),
        food_hunger_full: pixel(50,200,100), food_hunger_half: pixel(40,180,90),
        ..Default::default() };
    let rect = (0.,0.,1.,1.);
    for (fill, healthy, sick) in [(0.,[30,20,10],[20,30,10]), (0.5,[180,90,40],[40,180,90]), (1.,[200,100,50],[50,200,100])] {
        let mut normal=Vec::new();
        let mut hungry=Vec::new();
        push_food_status_icon(&mut normal,rect,fill,false,Some(&sprites));
        push_food_status_icon(&mut hungry,rect,fill,true,Some(&sprites));
        assert_eq!(normal.len(),hungry.len());
        for (a,b) in normal.iter().zip(&hungry) { assert_eq!(a.position,b.position); }
        let rgb = |v:&[HudVertex]| v.last().unwrap().color[..3].iter().map(|c|(c*255.).round() as u8).collect::<Vec<_>>();
        assert_eq!(rgb(&normal),healthy);
        assert_eq!(rgb(&hungry),sick);
    }
    // Uma textura ausente não deixa meia barra invisível.
    sprites.food_hunger_half=None;
    let mut fallback=Vec::new();
    let mut expected=Vec::new();
    push_food_status_icon(&mut fallback,rect,0.5,true,Some(&sprites));
    push_food_status_icon(&mut expected,rect,0.5,true,None);
    assert_eq!(fallback,expected);
    println!("HUNGER_HUD_DRAW_OK states=3 fallback=1");
}

/// Bolhas de ar (submerso): 10 bolhas acima da fileira da fome,
/// alinhadas à direita como ela. `air_points` 0..20 (como vida/fome;
/// ímpar = meia bolha apagada à direita). Quem chama só inclui
/// quando o jogador está debaixo d'água e o ar não está cheio:
///
/// ```text
/// if submerged { hud.extend(build_air_hud(aspect, air)); }
/// ```
pub fn build_air_hud(aspect: f32, air_points: f32) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(1024);
    push_air_bubbles(&mut v, aspect, air_points);
    v
}

/// Versão que anexa num vetor existente (ver `build_air_hud`).
pub fn push_air_bubbles(verts: &mut Vec<HudVertex>, aspect: f32, air_points: f32) {
    let aspect = aspect.max(0.1);
    let (x_start, _, slot_w, _, gap) = hotbar_geometry(aspect);
    let total_w = 9.0 * slot_w + 8.0 * gap;
    let (icon_w, icon_h, step, row_y) = status_row_geometry(aspect);
    // Fileira logo acima de corações/fome, alinhada à direita com a
    // fome (mesmo passo, sem sobrepor a fileira de baixo).
    let y = row_y + icon_h + 0.010;
    for i in 0..10 {
        let fill = ((air_points - i as f32 * 2.0) / 2.0).clamp(0.0, 1.0);
        let x = x_start + total_w - icon_w - i as f32 * step;
        let rect = (x, y, x + icon_w, y + icon_h);
        let sprites = crate::texpack::hud_sprites();
        let bubble = sprites.and_then(|s| {
            if fill >= 1.0 {
                s.air.as_ref()
            } else if fill > 0.0 {
                s.air_bursting.as_ref().or(s.air.as_ref())
            } else {
                None
            }
        });
        match bubble {
            Some(image) => push_image(verts, rect, image),
            None if sprites.is_some_and(|s| s.air.is_some()) => {}
            None => push_status_icon(verts, &BUBBLE, rect, fill, [0.55, 0.80, 0.98, 0.95]),
        }
    }
}

/// HUD de survival: mira + hotbar com ícones/quantidades, corações,
/// fome, XP e barra de progresso de quebra. No criativo, vida/fome/
/// XP somem. `time_secs` anima brilho do slot selecionado e faíscas
/// de encantamento (passe o relógio do jogo; 0 = estático).
#[allow(clippy::too_many_arguments)]
pub fn build_survival_hud_timed(
    aspect: f32,
    selected: usize,
    hotbar: [SlotView; 9],
    health: f32,
    hunger: f32,
    break_progress: Option<f32>,
    creative: bool,
    xp_fraction: f32,
    xp_level: u32,
    time_secs: f32,
) -> Vec<HudVertex> {
    build_survival_hud_layered(aspect, selected, hotbar, health, hunger, break_progress,
        creative, xp_fraction, xp_level, time_secs, false, None)
}

/// Cache limitado à geometria estática dos nove conteúdos e da linha
/// de estado. O brilho animado das molduras e as barras de quebra
/// continuam sendo desenhados a cada quadro, sem diminuir a frequência.
#[derive(Default)]
pub struct SurvivalHudCache {
    slots: [HudSlotCache; 9],
    status: HudStatusCache,
}

#[derive(Default)]
struct HudSlotCache {
    key: Option<(Rect, SlotView, f32, bool)>,
    vertices: Vec<HudVertex>,
}

#[derive(Default)]
struct HudStatusCache {
    key: Option<(f32, f32, f32, f32, u32, bool, f32, u32, HeartStyle)>,
    vertices: Vec<HudVertex>,
}

impl SurvivalHudCache {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self, aspect: f32, selected: usize, hotbar: [SlotView; 9],
        health: f32, hunger: f32, break_progress: Option<f32>, creative: bool,
        xp_fraction: f32, xp_level: u32, time_secs: f32, hunger_effect: bool,
        absorption: f32, armor_points: u32, heart_style: HeartStyle, split_backdrop: Option<&mut bool>,
    ) -> Vec<HudVertex> {
        self.build_with_scratch(aspect,selected,hotbar,health,hunger,break_progress,creative,
            xp_fraction,xp_level,time_secs,hunger_effect,absorption,armor_points,heart_style,split_backdrop,None)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_with_scratch(
        &mut self,aspect:f32,selected:usize,hotbar:[SlotView;9],
        health:f32,hunger:f32,break_progress:Option<f32>,creative:bool,
        xp_fraction:f32,xp_level:u32,time_secs:f32,hunger_effect:bool,
        absorption:f32,armor_points:u32,heart_style:HeartStyle,split_backdrop:Option<&mut bool>,
        scratch:Option<Vec<HudVertex>>,
    )->Vec<HudVertex>{
        build_survival_hud_inner(aspect,selected,hotbar,health,hunger,break_progress,creative,
            xp_fraction,xp_level,time_secs,hunger_effect,absorption,armor_points,heart_style,
            split_backdrop,Some(self),scratch)
    }
}

fn push_hotbar_slot(
    v: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32, java_bar: bool,
    cache: Option<&mut HudSlotCache>,
) {
    if let Some(cache) = cache {
        let key = (rect, view, aspect, java_bar);
        if cache.key != Some(key) {
            cache.vertices.clear();
            push_slot_contents_style(&mut cache.vertices, rect, view, aspect, java_bar);
            cache.key = Some(key);
        }
        v.extend_from_slice(&cache.vertices);
    } else {
        push_slot_contents_style(v, rect, view, aspect, java_bar);
    }
}

/// Com `split_backdrop`, só a barra estática vai para o buffer reaproveitado
/// do renderer; a variante pública continua montando o HUD completo.
pub(crate) fn build_survival_hud_layered(
    aspect: f32,
    selected: usize,
    hotbar: [SlotView; 9],
    health: f32,
    hunger: f32,
    break_progress: Option<f32>,
    creative: bool,
    xp_fraction: f32,
    xp_level: u32,
    time_secs: f32,
    hunger_effect: bool,
    split_backdrop: Option<&mut bool>,
) -> Vec<HudVertex> {
    build_survival_hud_inner(aspect, selected, hotbar, health, hunger,
        break_progress, creative, xp_fraction, xp_level, time_secs,
        hunger_effect, 0.0, 0, HeartStyle::Normal, split_backdrop, None,None)
}

#[allow(clippy::too_many_arguments)]
fn build_survival_hud_inner(
    aspect: f32,
    selected: usize,
    hotbar: [SlotView; 9],
    health: f32,
    hunger: f32,
    break_progress: Option<f32>,
    creative: bool,
    xp_fraction: f32,
    xp_level: u32,
    time_secs: f32,
    hunger_effect: bool,
    absorption: f32,
    armor_points: u32,
    heart_style: HeartStyle,
    split_backdrop: Option<&mut bool>,
    mut cache: Option<&mut SurvivalHudCache>,
    scratch:Option<Vec<HudVertex>>,
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v=scratch.unwrap_or_else(||Vec::with_capacity(8192));
    v.clear();
    if v.capacity()<8192{v.reserve(8192);}
    push_crosshair(&mut v, aspect);

    let (x_start, y_bottom, slot_w, slot_h, gap) = hotbar_geometry(aspect);
    let total_w = 9.0 * slot_w + 8.0 * gap;

    if java_hotbar_sprites().is_some() {
        if let Some(split) = split_backdrop {
            *split = true;
        } else if let Some(backdrop) = build_java_hotbar_backdrop(aspect, selected) {
            v.extend(backdrop);
        }
        let w = slot_h / aspect;
        let left = -4.5 * w;
        let bottom = y_bottom + slot_h / 20.0;
        for (i, slot) in hotbar.iter().enumerate() {
            let x = left + i as f32 * w;
            push_hotbar_slot(&mut v, (x, bottom, x + w, bottom + slot_h), *slot, aspect, true,
                cache.as_deref_mut().map(|cache| &mut cache.slots[i]));
        }
    } else {
        // Hotbar: moldura bevel + ícone detalhado + número/durabilidade.
        for (i, slot) in hotbar.iter().enumerate() {
            let x0 = x_start + i as f32 * (slot_w + gap);
            let rect = (x0, y_bottom, x0 + slot_w, y_bottom + slot_h);
            let frame = if i == selected {
                SlotFrame::Selected
            } else if slot.enchanted {
                SlotFrame::Enchanted
            } else {
                SlotFrame::Normal
            };
            push_slot_frame(&mut v, rect, aspect, frame, true, time_secs);
            push_hotbar_slot(&mut v, rect, *slot, aspect, false,
                cache.as_deref_mut().map(|cache| &mut cache.slots[i]));
        }
    }

    if !creative {
        if let Some(cache) = cache.as_deref_mut() {
            let key = (aspect, health, hunger, xp_fraction, xp_level, hunger_effect, absorption, armor_points, heart_style);
            if cache.status.key != Some(key) {
                cache.status.vertices.clear();
                push_survival_status(&mut cache.status.vertices, aspect, health, hunger,
                    xp_fraction, xp_level, hunger_effect, absorption, armor_points, heart_style, x_start, y_bottom, slot_h, total_w);
                cache.status.key = Some(key);
            }
            v.extend_from_slice(&cache.status.vertices);
        } else {
            push_survival_status(&mut v, aspect, health, hunger, xp_fraction,
                xp_level, hunger_effect, absorption, armor_points, heart_style, x_start, y_bottom, slot_h, total_w);
        }
    }

    // Progresso de quebra: barra fina acima da hotbar, no centro.
    if let Some(progress) = break_progress {
        let bar_w = 0.22 / aspect;
        let bar_y = y_bottom + slot_h + 0.175;
        push_bar(
            &mut v,
            (-bar_w / 2.0, bar_y, bar_w / 2.0, bar_y + 0.014),
            aspect,
            progress,
            [1.0, 0.95, 0.55, 0.95],
            10,
        );
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn push_survival_status(
    v: &mut Vec<HudVertex>, aspect: f32, health: f32, hunger: f32,
    xp_fraction: f32, xp_level: u32, hunger_effect: bool, absorption: f32,
    armor_points: u32, heart_style: HeartStyle,
    x_start: f32, y_bottom: f32, slot_h: f32, total_w: f32,
) {
    // Corações à esquerda, fome à direita, sobre a hotbar e acima
    // da barra de XP (proporções vanilla, ver status_row_geometry).
    let (icon_w, icon_h, step, y) = status_row_geometry(aspect);
    let sprites = crate::texpack::hud_sprites();
    for i in 0..10 {
        let heart_fill = ((health - i as f32 * 2.0) / 2.0).clamp(0.0, 1.0);
        let hx = x_start + i as f32 * step;
        let heart_rect = (hx, y, hx + icon_w, y + icon_h);
        push_health_heart(v,heart_rect,heart_fill,heart_style,sprites);
        let hunger_fill = ((hunger - i as f32 * 2.0) / 2.0).clamp(0.0, 1.0);
        let fx = x_start + total_w - icon_w - i as f32 * step;
        let food_rect = (fx, y, fx + icon_w, y + icon_h);
        push_food_status_icon(v, food_rect, hunger_fill, hunger_effect, sprites);
    }

    // Os corações de absorção têm uma segunda fileira à esquerda;
    // as bolhas e a fome permanecem no lado direito.
    push_absorption_hearts_styled(v, aspect, absorption, heart_style, sprites);
    push_armor_row(v, aspect, armor_points, absorption, sprites);

    // Barra de XP logo acima da hotbar, com o nível no centro.
    // Com pacote externo, fundo + progresso são os sprites
    // dele (progresso recortado na fração); sem, a barra
    // procedural de sempre.
    let bar_y = y_bottom + slot_h + 0.016;
    let bar_rect = (x_start, bar_y, x_start + total_w, bar_y + 0.016);
    let xp_sprites = crate::texpack::hud_sprites()
        .and_then(|s| Some((s.xp_background.as_ref()?, s.xp_progress.as_ref()?)));
    match xp_sprites {
        Some((background, progress)) => {
            push_image(v, bar_rect, background);
            let fraction = xp_fraction.clamp(0.0, 1.0);
            if fraction > 0.0 {
                // Região 0..fração mapeada no retângulo inteiro:
                // a largura desenhada sai fração × largura total.
                push_image_region(v, bar_rect, progress, 0.0, fraction, None);
            }
        }
        None => push_bar(v, bar_rect, aspect, xp_fraction, [0.45, 0.95, 0.30, 0.95], 18),
    }
    // Nível com contorno escuro (desenha deslocado atrás).
    for (dx, dy, color) in [
        (0.0018, 0.0, [0.0, 0.0, 0.0, 0.9]),
        (-0.0018, 0.0, [0.0, 0.0, 0.0, 0.9]),
        (0.0, 0.0018, [0.0, 0.0, 0.0, 0.9]),
        (0.0, 0.0, [0.55, 1.0, 0.35, 1.0]),
    ] {
        push_number_centered(
            v,
            xp_level,
            dx / aspect,
            bar_y + 0.022 + dy,
            0.010,
            aspect,
            color,
        );
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HeartStyle { Normal, Poisoned, Withered }

impl HeartStyle {
    pub fn for_effects(effects:&crate::alchemy::EffectSet)->Self {
        use crate::alchemy::EffectKind;
        // A Java seleciona veneno antes de murcha quando ambos estão ativos.
        if effects.has(EffectKind::Poison) {Self::Poisoned}
        else if effects.has(EffectKind::Wither) {Self::Withered}
        else {Self::Normal}
    }
}

fn push_health_heart(
    v:&mut Vec<HudVertex>,rect:Rect,fill:f32,style:HeartStyle,
    sprites:Option<&crate::texpack::HudSprites>,
) {
    // A fileira saudável continua no caminho e cores anteriores.
    let drew=sprites.is_some_and(|s|{
        let (full,half)=match style {
            HeartStyle::Normal=>(s.heart_full.as_ref(),s.heart_half.as_ref()),
            HeartStyle::Poisoned=>(s.heart_poisoned_full.as_ref(),s.heart_poisoned_half.as_ref()),
            HeartStyle::Withered=>(s.heart_withered_full.as_ref(),s.heart_withered_half.as_ref()),
        };
        if style!=HeartStyle::Normal && (full.is_none() || half.is_none()) {return false;}
        push_pack_status_icon(v,rect,s.heart_container.as_ref(),full,half,fill)
    });
    if !drew {
        let color=match style {
            HeartStyle::Normal=>[0.92,0.16,0.20,1.],
            HeartStyle::Poisoned=>[0.32,0.55,0.12,1.],
            HeartStyle::Withered=>[0.20,0.20,0.23,1.],
        };
        push_status_icon(v,&HEART,rect,fill,color);
    }
}

const ARMOR_HUD_ICON:[&str;9]=[
    "..KK.KK..",".KLLKLLK.","KLLPPPLLK","KPPPpPPPK",".KPPpPPK.",
    ".KPPpPPK.",".KpppppK.",".KpppppK.","..KKKKK.."
];

fn push_armor_row(
    v:&mut Vec<HudVertex>,aspect:f32,points:u32,absorption:f32,
    sprites:Option<&crate::texpack::HudSprites>,
) {
    if points==0 {return;}
    let (x_start,_,_,slot_h,_)=hotbar_geometry(aspect);
    let (icon_w,icon_h,step,y)=status_row_geometry(aspect);
    // A fileira sobe acima dos corações dourados quando presentes;
    // lado direito (ar/fome) mantém seu layout.
    let row_height=slot_h*0.5;
    let y=y+row_height*if absorption>0.0 {2.0}else{1.0};
    for i in 0..10 {
        let remaining=points.min(20).saturating_sub(i*2);
        let x=x_start+i as f32*step;
        let rect=(x,y,x+icon_w,y+icon_h);
        let sprite=sprites.and_then(|s|match remaining {
            0=>s.armor_empty.as_ref(),1=>s.armor_half.as_ref(),_=>s.armor_full.as_ref(),
        });
        if let Some(image)=sprite {push_image(v,rect,image);}
        else {push_status_icon(v,&ARMOR_HUD_ICON,rect,(remaining as f32*0.5).min(1.),[0.79,0.83,0.88,1.]);}
    }
}

#[cfg(test)]
fn push_absorption_hearts(
    v: &mut Vec<HudVertex>, aspect: f32, amount: f32,
    sprites: Option<&crate::texpack::HudSprites>,
) {
    push_absorption_hearts_styled(v,aspect,amount,HeartStyle::Normal,sprites);
}

fn push_absorption_hearts_styled(
    v: &mut Vec<HudVertex>, aspect: f32, amount: f32, style:HeartStyle,
    sprites: Option<&crate::texpack::HudSprites>,
) {
    if !amount.is_finite() || amount <= 0.0 { return; }
    let (x_start, _, _, slot_h, _) = hotbar_geometry(aspect);
    let (icon_w, icon_h, step, y) = status_row_geometry(aspect);
    let points = amount.ceil().min(20.0); // maçã normal: quatro pontos; encantada futura: 16.
    let y = y + slot_h * (10.0 / 20.0);
    for i in 0..(points / 2.0).ceil() as usize {
        let fill = ((points - i as f32 * 2.0) / 2.0).clamp(0.0, 1.0);
        let x = x_start + i as f32 * step;
        let rect = (x, y, x + icon_w, y + icon_h);
        let drawn = sprites.is_some_and(|s| {
            // Na Java a murcha também escurece os corações extras;
            // veneno mantém a aparência dourada da absorção.
            let (full,half)=if style==HeartStyle::Withered {(&s.heart_withered_full,&s.heart_withered_half)}
                else {(&s.heart_absorbing_full,&s.heart_absorbing_half)};
            let (Some(bg),Some(full),Some(half))=(&s.heart_container,full,half) else {return false;};
            push_pack_status_icon(v,rect,Some(bg),Some(full),Some(half),fill)
        });
        if !drawn {
            let color=if style==HeartStyle::Withered {[0.20,0.20,0.23,1.]}else{[1.0,0.74,0.10,1.0]};
            push_status_icon(v,&HEART,rect,fill,color);
        }
    }
}

#[cfg(test)]
#[test]
fn absorcao_hud_usa_sprites_locais_e_some_quando_zero() {
    use crate::texpack::{HudSprites,Image};
    let pixel = |r,g,b|Some(Image {width:1,height:1,rgba:vec![r,g,b,255]});
    let sprites=HudSprites {
        heart_container:pixel(30,20,10),heart_absorbing_full:pixel(240,180,10),
        heart_absorbing_half:pixel(200,140,20),..Default::default()
    };
    let mut v=Vec::new();
    let aspect=16./9.;
    push_absorption_hearts(&mut v,aspect,0.,Some(&sprites));
    assert!(v.is_empty());
    push_absorption_hearts(&mut v,aspect,2.2,Some(&sprites)); // três pontos no HUD
    assert_eq!(v.len(),24);
    let (_, _, _, y)=status_row_geometry(aspect);
    assert!(v.iter().all(|p|p.position[1]>y));
    let rgb=|p:&HudVertex|p.color[..3].iter().map(|c|(c*255.).round() as u8).collect::<Vec<_>>();
    assert_eq!(rgb(&v[6]),[240,180,10]);
    assert_eq!(rgb(&v[18]),[200,140,20]);
    v.clear();
    push_absorption_hearts(&mut v,aspect,4.,None);
    assert!(!v.is_empty() && v.iter().all(|p|p.position[1]>y));
    println!("ABSORPTION_HUD_OK golden_hearts=2 half=1 zero=0 local=1 fallback=1");
}

/// HUD de survival sem relógio (brilhos em fase estática). Para
/// animar selecionado/encantado, use `build_survival_hud_timed`.
#[allow(clippy::too_many_arguments)]
pub fn build_survival_hud(
    aspect: f32,
    selected: usize,
    hotbar: [SlotView; 9],
    health: f32,
    hunger: f32,
    break_progress: Option<f32>,
    creative: bool,
    xp_fraction: f32,
    xp_level: u32,
) -> Vec<HudVertex> {
    build_survival_hud_timed(
        aspect,
        selected,
        hotbar,
        health,
        hunger,
        break_progress,
        creative,
        xp_fraction,
        xp_level,
        0.0,
    )
}

/// Conteúdo do slot sobre a moldura: ícone com margem, quantidade
/// no canto e barrinha de durabilidade embaixo.
fn push_slot_contents(verts: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32) {
    push_slot_contents_style(verts, rect, view, aspect, false);
}

#[cfg(feature="qa-recovery-native-items")]
fn push_native_recovery_icon(verts:&mut Vec<HudVertex>,rect:Rect,view:SlotView,pack:Option<&crate::texpack::TexturePack>)->bool{
    use crate::recovery_native as n;
    if !n::enabled(){return false;}
    let sprite=match view.name{Some(n::COMPASS_NAME)=>n::hud_sprite(view.tile as u8,pack),Some(n::ECHO_NAME)=>n::echo_hud(pack),_=>return false};
    push_baked_hud_sprite(verts,rect,sprite);true
}
fn push_slot_contents_style(verts: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32, java_bar: bool) {
    if view.color.is_none() {
        return;
    }
    let inset_x = (rect.2 - rect.0) * 0.11;
    let inset_y = (rect.3 - rect.1) * 0.11;
    let icon_rect = (rect.0 + inset_x, rect.1 + inset_y, rect.2 - inset_x, rect.3 - inset_y);
    #[cfg(feature="qa-recovery-native-items")]
    if push_native_recovery_icon(verts,icon_rect,view,crate::texpack::global()){push_slot_details(verts,rect,view,aspect);push_cooldown_overlay(verts,icon_rect,view);return;}
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if view.name==Some(crate::chiseled_bookshelf_runtime::ITEM_NAME){
        if let Some(mesh)=crate::texpack::global().and_then(|p|p.inventory_model_sprite(crate::chiseled_bookshelf_runtime::ITEM_NAME)){push_baked_hud_sprite(verts,icon_rect,mesh);}
        push_slot_details(verts,rect,view,aspect);push_cooldown_overlay(verts,icon_rect,view);return;
    }
    #[cfg(feature="qa-recovery-compass-runtime")]
    if view.name==Some(crate::recovery_qa::COMPASS_NAME){
        if let Some(pack)=crate::texpack::global(){
            if let Some(mesh)=compass_inventory_sprite(view,pack){push_baked_hud_sprite(verts,icon_rect,mesh);}
            else if let Some(image)=pack.item_icon(crate::recovery_qa::COMPASS_NAME){push_pack_item_icon(verts,icon_rect,image);}
        }
        push_slot_details(verts,rect,view,aspect);push_cooldown_overlay(verts,icon_rect,view);return;
    }
    if view.name.is_some_and(|name| push_own_icon(verts, icon_rect, name)) {
        // Ícone próprio (dot/máquina): o pacote não tem esses itens.
    } else {
        match view.name.and_then(crate::texpack::item_icon) {
            Some(image) if java_bar => push_image(verts, icon_rect, image),
            Some(image) => push_pack_item_icon(verts, icon_rect, image),
            None => push_item_icon(verts, icon_rect, view.icon, view.color, view.accent, view.tile),
        }
    }
    push_slot_details(verts,rect,view,aspect);
    push_cooldown_overlay(verts,icon_rect,view);
}

/// Decoração Java: retângulo branco ARGB 0x7fffffff ancorado na base
/// do ícone lógico 16x16; restante arredondado para cima.
fn push_cooldown_overlay(v:&mut Vec<HudVertex>,rect:Rect,view:SlotView){
    if view.cooldown_rows==0 || view.color.is_none(){return;}
    let rows=view.cooldown_rows.min(16);
    push_quad(v,rect.0,rect.1,rect.2,rect.1+(rect.3-rect.1)*f32::from(rows)/16.,[1.,1.,1.,127./255.]);
}

fn push_slot_details(verts: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32) {
    // Faixa do enfeite: banda na cor do material sobre o ícone da
    // peça (o padrão aparece na descrição; o desenho por padrão é
    // simplificado de propósito).
    if let Some(trim) = view.trim {
        let c = trim.material_def().color;
        let band_y = rect.3 - (rect.3 - rect.1) * 0.30;
        push_quad(
            verts,
            rect.0 + (rect.2 - rect.0) * 0.14,
            band_y,
            rect.2 - (rect.2 - rect.0) * 0.14,
            band_y + (rect.3 - rect.1) * 0.13,
            [c[0], c[1], c[2], 0.95],
        );
    }
    push_number(
        verts,
        view.count,
        rect.2 - 0.006 / aspect,
        rect.1 + 0.006,
        0.0075,
        aspect,
        [1.0, 1.0, 1.0, 0.98],
    );
    if let Some(frac) = view.durability_frac {
        let frac = frac.clamp(0.0, 1.0);
        let bar_y = rect.1 + 0.004;
        let x0 = rect.0 + 0.005 / aspect;
        let x1 = rect.2 - 0.005 / aspect;
        push_quad(verts, x0 - 0.0015 / aspect, bar_y - 0.0015, x1 + 0.0015 / aspect, bar_y + 0.0075, [0.05, 0.05, 0.05, 0.85]);
        let color = if frac > 0.4 {
            [0.35, 0.9, 0.35, 0.95]
        } else if frac > 0.15 {
            [0.95, 0.8, 0.25, 0.95]
        } else {
            [0.95, 0.3, 0.25, 0.95]
        };
        if frac > 0.0 {
            push_quad(verts, x0, bar_y, x0 + (x1 - x0) * frac, bar_y + 0.006, color);
            push_quad(verts, x0, bar_y + 0.004, x0 + (x1 - x0) * frac, bar_y + 0.006, tint(color, 0.4));
        }
    }
}


// ---- tela de inventário + crafting (geometria e clique puros) ----

#[derive(Clone, Debug, PartialEq)]
pub struct InventoryLayout {
    pub inventory: [Rect; 36],
    pub craft: Vec<Rect>,
    pub output: Rect,
    pub panel: Rect,
    pub equipment: Option<[Rect; 5]>,
    pub java_crafting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiHit {
    Inventory(usize),
    Craft(usize),
    Armor(usize),
    Offhand,
    Output,
}

/// A aba pessoal do Criativo tem outra geometria, sem área de fabricação.
pub struct CreativePersonalLayout {
    pub items: InventoryLayout,
    pub portrait: Rect,
    pub discard: Rect,
    pub catalog_tab: Rect,
}

pub fn creative_personal_layout(width: u32, height: u32) -> CreativePersonalLayout {
    let width = width.max(1);
    let height = height.max(1);
    let auto = (width / 320).min(height / 240).max(1) as f32;
    let scale = auto.min(width as f32 / 195.).min(height as f32 / 178.);
    let (dx,dy) = (2.*scale / width as f32,2.*scale / height as f32);
    let rect = |x:f32,y:f32,w:f32,h:f32| (
        (x-97.5)*dx,(68.-y-h)*dy,(x+w-97.5)*dx,(68.-y)*dy,
    );
    let slot = |x,y| rect(x,y,16.,16.);
    CreativePersonalLayout {
        items: InventoryLayout {
            panel: rect(0.,0.,195.,136.),
            inventory: std::array::from_fn(|i| {
                let y=if i<9 {112.} else {54.+((i-9)/9) as f32*18.};
                slot(9.+(i%9) as f32*18.,y)
            }),
            equipment:Some([slot(54.,6.),slot(54.,33.),slot(108.,6.),slot(108.,33.),slot(35.,20.)]),
            craft:Vec::new(),
            output:(2.,2.,-2.,-2.),
            java_crafting:false,
        },
        portrait: rect(73.,6.,32.,43.),
        discard: slot(173.,112.),
        catalog_tab: rect(111.,-20.,84.,20.),
    }
}

pub fn creative_personal_tab(layout: &CreativeLayout) -> Rect {
    CreativeTab::Personal.rect(layout.panel)
}

fn push_creative_tab(v:&mut Vec<HudVertex>,rect:Rect,label:&str,aspect:f32,hovered:bool) {
    push_quad(v,rect.0,rect.1,rect.2,rect.3,if hovered {[0.28,0.36,0.45,1.]} else {[0.15,0.21,0.28,1.]});
    push_text_centered(v,label,(rect.0+rect.2)*0.5,rect.3-(rect.3-rect.1)*0.22,
        fit_px_h(label,(rect.2-rect.0)*0.88,(rect.3-rect.1)*0.10,aspect),
        aspect,[0.96,0.97,0.98,1.]);
}

fn push_inventory_portrait(v:&mut Vec<HudVertex>,rect:Rect,look_x:f32,look_y:f32,
    portrait:&crate::texpack::portrait::InventoryPortrait,equipment:&[SlotView;5],mouse_ndc:(f32,f32),
    _shoulders:[Option<u8>;2],
) {
    let x = (mouse_ndc.0-(rect.0+rect.2)*0.5)/look_x;
    let y = (mouse_ndc.1-(rect.1+rect.3)*0.5)/look_y;
    #[cfg(feature="qa-parrot-shoulder-portrait")]
    if _shoulders.iter().any(Option::is_some){
        let mut mask=0u8;
        for (i,name) in [(2,"calca de ferro"),(3,"botas de ferro"),(1,"peitoral de ferro"),(0,"capacete de ferro")]{
            if equipment[i].name==Some(name)&&equipment[i].color.is_some(){mask|=1<<i;}
        }
        if let Some(sprite)=portrait.shoulder_sprite(x,y,_shoulders,mask){push_baked_hud_sprite(v,rect,&sprite);return;}
    }
    push_baked_hud_sprite(v,rect,portrait.sprite(x,y));
    // A camada interna da calça vem antes das botas/peitoral.
    for (i,name) in [(2,"calca de ferro"),(3,"botas de ferro"),
        (1,"peitoral de ferro"),(0,"capacete de ferro")]
    {
        if equipment[i].name==Some(name) && equipment[i].color.is_some() {
            if let Some(overlay)=portrait.iron_sprite(x,y,i) {
                push_baked_hud_sprite(v,rect,overlay);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_creative_personal_ui(
    aspect:f32,layout:&CreativePersonalLayout,inventory:&[SlotView;36],equipment:&[SlotView;5],
    cursor:Option<SlotView>,mouse:(f32,f32),pack:Option<&crate::texpack::TexturePack>,
) -> Vec<HudVertex> {
    build_creative_personal_tabbed_ui(aspect,layout,inventory,equipment,cursor,mouse,pack,None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_creative_personal_tabbed_ui(
    aspect:f32,layout:&CreativePersonalLayout,inventory:&[SlotView;36],equipment:&[SlotView;5],
    cursor:Option<SlotView>,mouse:(f32,f32),pack:Option<&crate::texpack::TexturePack>,
    tabs: Option<CreativeTabStyle<'_>>,
) -> Vec<HudVertex> {
    build_creative_personal_with_shoulders(aspect,layout,inventory,equipment,cursor,mouse,pack,tabs,[None;2])
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_creative_personal_with_shoulders(
    aspect:f32,layout:&CreativePersonalLayout,inventory:&[SlotView;36],equipment:&[SlotView;5],
    cursor:Option<SlotView>,mouse:(f32,f32),pack:Option<&crate::texpack::TexturePack>,
    tabs: Option<CreativeTabStyle<'_>>,shoulders:[Option<u8>;2],
) -> Vec<HudVertex> {
    let mut v=Vec::with_capacity(4096);
    let items=&layout.items;
    let sprites=pack.map(|pack|pack.hud());
    let panel=sprites.and_then(|s|s.creative_personal_panel.as_ref());
    push_screen_veil(&mut v);
    if let Some(panel)=panel {
        push_baked_hud_sprite(&mut v,items.panel,panel);
    } else {
        push_panel(&mut v,items.panel,aspect);
        let r=layout.portrait;
        push_quad(&mut v,r.0,r.1,r.2,r.3,[0.04,0.05,0.06,1.]);
        let r=layout.discard;
        push_creative_tab(&mut v,r,"X",aspect,contains_slot(r,mouse));
    }
    if let Some(style) = tabs {
        push_creative_category_tabs(&mut v, items.panel, style, mouse, aspect, pack);
    } else {
        push_creative_tab(&mut v,layout.catalog_tab,"Catálogo",aspect,contains_slot(layout.catalog_tab,mouse));
    }
    if let Some(p)=sprites.and_then(|s|s.inventory_portrait.as_ref()) {
        let r=layout.portrait;
        push_inventory_portrait(&mut v,r,(r.2-r.0)*0.36,(r.3-r.1)*0.35,p,equipment,mouse,shoulders);
    }
    let mut hovered=None;
    let mut slot = |r:Rect,view:SlotView,placeholder:Option<&crate::texpack::HudSpriteMesh>| {
        if panel.is_none() {
            push_creative_slot(&mut v,r,view,aspect,pack);
        } else if let Some(pack)=pack {
            push_java_inventory_item(&mut v,r,view,aspect,pack);
        }
        if let Some(sprite)=placeholder.filter(|_|view.color.is_none()) {
            push_baked_hud_sprite(&mut v,r,sprite);
        }
        if contains_slot(r,mouse) {
            push_quad(&mut v,r.0,r.1,r.2,r.3,[1.,1.,1.,0.40]);
            hovered=Some(view);
        }
    };
    for (&r,&view) in items.inventory.iter().zip(inventory) { slot(r,view,None); }
    if let Some(rects)=items.equipment {
        for (i,(r,&view)) in rects.into_iter().zip(equipment).enumerate() {
            slot(r,view,sprites.and_then(|s|s.equipment_placeholders[i].as_ref()));
        }
    }
    if let Some(view)=cursor {
        let w=(items.inventory[0].2-items.inventory[0].0)*0.5;
        let h=(items.inventory[0].3-items.inventory[0].1)*0.5;
        let r=(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h);
        if let Some(pack)=pack { push_java_inventory_item(&mut v,r,view,aspect,pack); }
        else { push_catalog_item(&mut v,r,view,None); push_cooldown_overlay(&mut v,r,view); }
    } else if let (Some(view),Some(pack))=(hovered,pack) {
        push_java_item_tooltip(&mut v,items.panel,136.,mouse,view,pack,aspect);
    }
    v
}

#[test]
fn aba_pessoal_criativa_alinha_slots_sem_fabricacao() {
    let mid=|r:Rect|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
    for (w,h) in [(800,480),(1280,720),(1920,1080),(800,240)] {
        let l=creative_personal_layout(w,h);
        for (i,&r) in l.items.inventory.iter().enumerate() {
            assert_eq!(inventory_hit_test(&l.items,mid(r)),Some(UiHit::Inventory(i)));
        }
        for (i,r) in l.items.equipment.unwrap().into_iter().enumerate() {
            let expected=if i<4 {UiHit::Armor(i)} else {UiHit::Offhand};
            assert_eq!(inventory_hit_test(&l.items,mid(r)),Some(expected));
        }
        for r in [l.portrait,l.catalog_tab,l.discard] {
            assert_eq!(inventory_hit_test(&l.items,mid(r)),None);
            assert!(r.0>=-1. && r.1>=-1. && r.2<=1. && r.3<=1.);
        }
        assert!(l.items.craft.is_empty());
    }
}

/// Layout da tela: crafting em cima (2x2 inventário, 3x3 bancada),
/// inventário principal 9x3 e hotbar embaixo, tudo centrado.
pub fn inventory_layout(aspect: f32, craft_width: usize, craft_height: usize) -> InventoryLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;

    // Altura total: crafting + respiro + 3 linhas + respiro + hotbar.
    let craft_h = craft_height as f32 * slot_h + (craft_height.saturating_sub(1)) as f32 * gap_y;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = craft_h + 0.05 + inv_h;
    let top = total_h / 2.0;

    // Crafting encostado à esquerda, saída à direita dele.
    let mut craft = Vec::with_capacity(craft_width * craft_height);
    for row in 0..craft_height {
        for col in 0..craft_width {
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = top - row as f32 * (slot_h + gap_y);
            craft.push((x0, y1 - slot_h, x0 + slot_w, y1));
        }
    }
    let output_x = x_start + (craft_width as f32 + 1.0) * (slot_w + gap_x);
    let output_y1 = top - (craft_h - slot_h) / 2.0;
    let output = (output_x, output_y1 - slot_h, output_x + slot_w, output_y1);

    // Inventário: slots 9..36 nas 3 linhas de cima, hotbar 0..9 embaixo.
    let inv_top = top - craft_h - 0.05;
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for col in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + col } else { col };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }

    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    InventoryLayout { inventory, craft, output, panel, equipment: None, java_crafting:false }
}

/// Slots do inventário pessoal na mesma grade de pixels que o painel Java.
pub fn java_inventory_layout(width: u32, height: u32) -> InventoryLayout {
    java_fabrication_layout(width,height,false)
}

pub fn java_crafting_layout(width: u32, height: u32) -> InventoryLayout {
    java_fabrication_layout(width,height,true)
}

fn java_fabrication_layout(width: u32, height: u32, bench:bool) -> InventoryLayout {
    let width = width.max(1);
    let height = height.max(1);
    let auto = (width / 320).min(height / 240).max(1) as f32;
    let scale = auto.min(width as f32 / 176.).min(height as f32 / 166.);
    let x = 2. * scale / width as f32;
    let y = 2. * scale / height as f32;
    let rect = |px: f32, py: f32, w: f32, h: f32| (
        (px - 88.) * x, (83. - py - h) * y,
        (px + w - 88.) * x, (83. - py) * y,
    );
    let slot = |px, py| rect(px, py, 16., 16.);
    InventoryLayout {
        inventory: std::array::from_fn(|i| {
            let col = (i % 9) as f32;
            let row = if i < 9 { 142. } else { 84. + ((i - 9) / 9) as f32 * 18. };
            slot(8. + col * 18., row)
        }),
        craft: if bench {
            (0..9).map(|i| slot(30.+(i%3) as f32*18.,17.+(i/3) as f32*18.)).collect()
        } else { vec![slot(98.,18.),slot(116.,18.),slot(98.,36.),slot(116.,36.)] },
        output: if bench { slot(124.,35.) } else { slot(154.,28.) },
        panel: rect(0., 0., 176., 166.),
        equipment: (!bench).then(|| [slot(8.,8.),slot(8.,26.),slot(8.,44.),slot(8.,62.),slot(77.,62.)]),
        java_crafting:bench,
    }
}

pub fn inventory_hit_test(layout: &InventoryLayout, mouse_ndc: (f32, f32)) -> Option<UiHit> {
    let inside = |r: &Rect| {
        mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
    };
    if let Some(equipment) = &layout.equipment {
        for (i, rect) in equipment.iter().enumerate() {
            if inside(rect) {
                return Some(if i < 4 { UiHit::Armor(i) } else { UiHit::Offhand });
            }
        }
    }
    if inside(&layout.output) {
        return Some(UiHit::Output);
    }
    for (i, rect) in layout.craft.iter().enumerate() {
        if inside(rect) {
            return Some(UiHit::Craft(i));
        }
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside(rect) {
            return Some(UiHit::Inventory(i));
        }
    }
    None
}

fn push_slot(verts: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32, highlight: bool) {
    push_slot_timed(verts, rect, view, aspect, highlight, 0.0);
}

/// Slot de painel: moldura bevel/gradiente, ícone detalhado,
/// quantidade e durabilidade. `highlight` = saída pronta (dourado);
/// encantado ganha moldura roxa com faíscas animadas por `time_secs`.
fn push_slot_timed(
    verts: &mut Vec<HudVertex>,
    rect: Rect,
    view: SlotView,
    aspect: f32,
    highlight: bool,
    time_secs: f32,
) {
    let frame = if highlight {
        SlotFrame::Highlight
    } else if view.enchanted {
        SlotFrame::Enchanted
    } else {
        SlotFrame::Normal
    };
    push_slot_frame(verts, rect, aspect, frame, false, time_secs);
    push_slot_contents(verts, rect, view, aspect);
}

/// Painel das telas no estilo TechCraft (mesmo do menu principal):
/// sombra projetada, contorno escuro, fio dourado, corpo azul-noite
/// em gradiente, fio verde no topo e bevel de luz. Usado por
/// inventário, fornalha, baú, comércio e demais telas internas —
/// um desenho só, sem custo novo por frame (geometria de HUD).
fn push_panel(verts: &mut Vec<HudVertex>, p: Rect, aspect: f32) {
    // Sombra projetada deslocada para baixo.
    push_quad(
        verts,
        p.0 + 0.008 / aspect,
        p.1 - 0.014,
        p.2 + 0.008 / aspect,
        p.3 - 0.014,
        [0.0, 0.0, 0.0, 0.42],
    );
    // Contorno escuro externo.
    push_quad(verts, p.0 - 0.006 / aspect, p.1 - 0.006, p.2 + 0.006 / aspect, p.3 + 0.006, [0.010, 0.025, 0.040, 0.97]);
    // Fio dourado discreto.
    push_quad(verts, p.0 - 0.0025 / aspect, p.1 - 0.0025, p.2 + 0.0025 / aspect, p.3 + 0.0025, [0.62, 0.46, 0.17, 0.92]);
    // Corpo azul-noite em gradiente vertical.
    let bands = 6;
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let t1 = (i + 1) as f32 / bands as f32;
        let t = (t0 + t1) / 2.0;
        let color = [0.030 + 0.025 * t, 0.060 + 0.035 * t, 0.100 + 0.045 * t, 0.96];
        push_quad(verts, p.0, p.1 + (p.3 - p.1) * t0, p.2, p.1 + (p.3 - p.1) * t1, color);
    }
    // Fio verde no topo (assinatura das telas) + brilho abaixo.
    push_quad(verts, p.0, p.3 - 0.010, p.2, p.3, [0.24, 0.72, 0.32, 0.90]);
    push_quad(verts, p.0, p.3 - 0.015, p.2, p.3 - 0.010, [1.0, 1.0, 1.0, 0.10]);
    // Bevel: luz na esquerda, sombra embaixo/direita.
    push_quad(verts, p.0, p.1, p.0 + 0.005 / aspect, p.3, [1.0, 1.0, 1.0, 0.14]);
    push_quad(verts, p.0, p.1, p.2, p.1 + 0.006, [0.0, 0.0, 0.0, 0.45]);
    push_quad(verts, p.2 - 0.005 / aspect, p.1, p.2, p.3, [0.0, 0.0, 0.0, 0.32]);
}

/// Véu atrás das telas internas: azul-noite translúcido (o mundo
/// continua legível atrás), no lugar do preto chapado antigo.
fn push_screen_veil(verts: &mut Vec<HudVertex>) {
    push_quad(verts, -1.0, -1.0, 1.0, 1.0, [0.008, 0.030, 0.055, 0.55]);
}

/// Tela de inventário aberta: fundo escurecido, painel, slots, grade de
/// crafting, saída e a pilha do cursor seguindo o mouse.
#[allow(clippy::too_many_arguments)]
pub fn build_inventory_ui(
    aspect: f32,
    layout: &InventoryLayout,
    inventory: &[SlotView; 36],
    craft: &[SlotView],
    output: SlotView,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    build_inventory_ui_timed(aspect, layout, inventory, craft, output, cursor, mouse_ndc, 0.0)
}

/// Inventário com relógio: anima faíscas de itens encantados.
#[allow(clippy::too_many_arguments)]
pub fn build_inventory_ui_timed(
    aspect: f32,
    layout: &InventoryLayout,
    inventory: &[SlotView; 36],
    craft: &[SlotView],
    output: SlotView,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
    time_secs: f32,
) -> Vec<HudVertex> {
    build_inventory_ui_timed_with_pack(aspect, layout, inventory, craft, output,
        cursor, mouse_ndc, time_secs, crate::texpack::global())
}

#[allow(clippy::too_many_arguments)]
fn build_inventory_ui_timed_with_pack(
    aspect: f32, layout: &InventoryLayout, inventory: &[SlotView; 36], craft: &[SlotView],
    output: SlotView, cursor: Option<SlotView>, mouse_ndc: (f32, f32), time_secs: f32,
    pack: Option<&crate::texpack::TexturePack>,
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    push_panel(&mut v, layout.panel, aspect);
    // Fundo e ícone são independentes: um pacote sem gui/inventory.png
    // ainda pode conter os modelos e texturas originais dos itens.
    let mut slot = |rect: Rect, view: SlotView, highlight: bool| {
        let frame = if highlight { SlotFrame::Highlight }
            else if view.enchanted { SlotFrame::Enchanted } else { SlotFrame::Normal };
        push_slot_frame(&mut v, rect, aspect, frame, false, time_secs);
        if view.color.is_none() { return; }
        let dx = (rect.2-rect.0)*0.11;
        let dy = (rect.3-rect.1)*0.11;
        push_menu_item_visual(&mut v, (rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy), view, pack);
        push_slot_details(&mut v, rect, view, aspect);
        push_cooldown_overlay(&mut v,(rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy),view);
    };
    for (&rect,&view) in layout.inventory.iter().zip(inventory) {
        slot(rect, view, false);
    }
    for (i, &rect) in layout.craft.iter().enumerate() {
        slot(rect, craft.get(i).copied().unwrap_or_default(), false);
    }
    slot(layout.output, output, output.color.is_some());
    push_cursor_with_icon(&mut v, cursor, mouse_ndc, aspect,
        |v, rect, view| push_menu_item_visual(v, rect, view, pack));
    v
}


fn inventory_font_width(text: &str, font: &std::collections::HashMap<char, crate::texpack::HudSpriteMesh>) -> Option<f32> {
    text.chars().try_fold(0., |width, ch| Some(width + font.get(&ch)?.width as f32 + 1.))
}

fn push_inventory_font(v: &mut Vec<HudVertex>, text: &str, origin: (f32,f32),
    px: (f32,f32), color: [f32;4], font: &std::collections::HashMap<char, crate::texpack::HudSpriteMesh>)
{
    let (mut x,top) = origin;
    let (dx,dy) = px;
    for ch in text.chars() {
        let Some(glyph) = font.get(&ch) else { return; };
        for r in &glyph.rects {
            let [x0,y0,x1,y1] = r.xyxy;
            push_quad(v, x+x0 as f32*dx, top-y1 as f32*dy, x+x1 as f32*dx,
                top-y0 as f32*dy, [color[0],color[1],color[2],color[3]*r.color[3] as f32/255.]);
        }
        x += (glyph.width as f32 + 1.)*dx;
    }
}

fn push_java_inventory_label(v: &mut Vec<HudVertex>, panel: Rect, aspect: f32,
    font: &std::collections::HashMap<char, crate::texpack::HudSpriteMesh>,
    label:&str, pos:[f32;2],
)
{
    push_java_panel_label(v,panel,aspect,font,label,pos,166.);
}

fn push_java_panel_label(v:&mut Vec<HudVertex>,panel:Rect,aspect:f32,
    font:&std::collections::HashMap<char,crate::texpack::HudSpriteMesh>,
    label:&str,pos:[f32;2],height:f32,
) {
    let dy = (panel.3-panel.1)/height;
    let dx = (panel.2-panel.0)/176.;
    let x = panel.0+pos[0]*dx;
    let top = panel.3-pos[1]*dy;
    let color = [0.25,0.25,0.25,1.];
    if let Some(width) = inventory_font_width(label, font) {
        push_inventory_font(v,label,(x,top),(dx*(74./width).min(1.),dy),color,font);
    } else {
        // O font helper da casa recebe 1/5 da altura nominal, não pixels.
        let unit = fit_px_h(label,74.*dx,7.*dy/5.,aspect);
        push_text_pass(v,label,x,top-1.5*dy,unit,aspect,color);
    }
}

fn push_menu_item_visual(v: &mut Vec<HudVertex>, rect: Rect, view: SlotView,
    pack: Option<&crate::texpack::TexturePack>,
) {
    #[cfg(feature="qa-recovery-native-items")]
    if push_native_recovery_icon(v,rect,view,pack){return;}
    if let Some(mesh) = pack.and_then(|p| compass_inventory_sprite(view,p)) {
        push_baked_hud_sprite(v, rect, mesh);
    } else if !view.name.is_some_and(|name| push_own_icon(v, rect, name)) {
        if push_menu_atlas_icon(v,rect,view.name,pack) { return; }
        match pack.and_then(|p| view.name.and_then(|name| p.inventory_model_sprite(name))) {
            Some(mesh) => push_baked_hud_sprite(v, rect, mesh),
            None => {
                match pack.and_then(|p| view.name.and_then(|name| p.inventory_icon(name))) {
                    Some(image) => push_image(v, rect, image),
                    None => push_item_icon(v, rect, view.icon, view.color, view.accent, view.tile),
                }
            }
        }
    }
}

#[cfg(feature="qa-chiseled-bookshelf-runtime")]
pub(crate) fn shelf_exact_hud_probe(view:SlotView)->bool{
    let Some(pack)=crate::texpack::global()else{return false;};
    let Some(mesh)=pack.inventory_model_sprite(crate::chiseled_bookshelf_runtime::ITEM_NAME)else{return false;};
    let rect=(-0.2,-0.2,0.2,0.2);let mut expect=Vec::new();push_baked_hud_sprite(&mut expect,rect,mesh);
    let mut menu=Vec::new();push_menu_item_visual(&mut menu,rect,view,Some(pack));
    let mut creative=Vec::new();push_catalog_item(&mut creative,rect,view,Some(pack));
    let mut bar=Vec::new();push_slot_contents_style(&mut bar,rect,view,16./9.,true);
    let (dx,dy)=((rect.2-rect.0)*0.11,(rect.3-rect.1)*0.11);
    let mut bar_expected=Vec::new();push_baked_hud_sprite(&mut bar_expected,(rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy),mesh);
    !expect.is_empty()&&menu==expect&&creative==expect&&bar.starts_with(&bar_expected)
}
fn push_java_inventory_item(v: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32,
    pack: &crate::texpack::TexturePack)
{
    if view.color.is_none() { return; }
    push_menu_item_visual(v, rect, view, Some(pack));
    let dx = (rect.2-rect.0)/16.;
    let dy = (rect.3-rect.1)/16.;
    if let Some(frac) = view.durability_frac.filter(|f| *f < 1.) {
        let frac = frac.clamp(0.,1.);
        let filled = (13.*frac).round();
        push_quad(v,rect.0+2.*dx,rect.1+dy,rect.0+15.*dx,rect.1+3.*dy,[0.,0.,0.,1.]);
        if filled > 0. {
            let rgb = inventory_wear_color(frac);
            push_quad(v,rect.0+2.*dx,rect.1+2.*dy,rect.0+(2.+filled)*dx,rect.1+3.*dy,rgb);
        }
    }
    if view.count > 1 {
        let label = view.count.to_string();
        let font = &pack.hud().inventory_font;
        if let Some(width) = inventory_font_width(&label,font) {
            let x = rect.2-(width-1.)*dx;
            let top = rect.1+8.*dy;
            push_inventory_font(v,&label,(x+dx,top-dy),(dx,dy),[0.25,0.25,0.25,1.],font);
            push_inventory_font(v,&label,(x,top),(dx,dy),[1.,1.,1.,1.],font);
        } else {
            push_number(v,view.count,rect.2,rect.1+dy,7.*dy/5.,aspect,[1.,1.,1.,1.]);
        }
    }
    push_cooldown_overlay(v,rect,view);
}

/// Tooltip de item nas telas Java. Posicionamento em pixels lógicos
/// do próprio painel, com bordas protegidas nas janelas estreitas.
fn push_java_item_tooltip(v:&mut Vec<HudVertex>,panel:Rect,panel_h:f32,
    mouse:(f32,f32),view:SlotView,pack:&crate::texpack::TexturePack,aspect:f32)
{
    push_java_item_tooltip_with_data(v,panel,panel_h,mouse,view,&pack.hud().inventory_font,aspect,crate::vanilla_data::global());
}

#[cfg(feature="qa-skeleton-trap-items")]
fn skeleton_gear_tooltip_lines(levels:crate::horse::skeleton_equipment::Levels,data:Option<&crate::vanilla_data::VanillaData>)->Vec<String>{
    use crate::horse::skeleton_equipment::Kind;
    Kind::TOOLTIP_ORDER.into_iter().filter_map(|kind|{
        let level=levels.level(kind);if level==0{return None}
        let (key,fallback)=kind.tooltip_label();let name=data.and_then(|d|d.display_name(key)).unwrap_or(fallback);
        if level==1&&matches!(kind,Kind::Flame|Kind::Infinity|Kind::AquaAffinity){return Some(name.to_string());}
        let roman=match level{1=>"I",2=>"II",3=>"III",4=>"IV",5=>"V",_=>return None};
        Some(format!("{name} {roman}"))
    }).collect()
}
#[cfg(all(test,feature="qa-skeleton-trap-items"))]
#[test]
fn skeleton_trap_gear_tooltip_exact_source_order_and_zero_level(){
    use crate::horse::skeleton_equipment::{Gear,Kind,Levels};
    let mut l=[0;11];for(k,n)in [(Kind::Infinity,1),(Kind::Unbreaking,3),(Kind::Flame,1),(Kind::Power,5),(Kind::Punch,2)]{l[k as usize]=n;}
    let bow=Levels::from_bytes(Gear::Bow,l).unwrap();
    assert_eq!(skeleton_gear_tooltip_lines(bow,None),["Força V","Chama","Impacto II","Inquebrável III","Infinidade"]);
    let mut h=[0;11];for(k,n)in [(Kind::BlastProtection,4),(Kind::AquaAffinity,1),(Kind::Respiration,3),(Kind::Unbreaking,2)]{h[k as usize]=n;}
    let helm=Levels::from_bytes(Gear::IronHelmet,h).unwrap();
    assert_eq!(skeleton_gear_tooltip_lines(helm,None),["Proteção contra explosões IV","Respiração III","Afinidade aquática","Inquebrável II"]);
    assert!(skeleton_gear_tooltip_lines(Levels::default(),None).is_empty());
    println!("SKELETON_TRAP_GEAR_TOOLTIP_OK source_order=1 real_levels=9 zero_no_fake_enchantment=1");
}

fn push_java_item_tooltip_with_data(v:&mut Vec<HudVertex>,panel:Rect,panel_h:f32,
    mouse:(f32,f32),view:SlotView,font:&std::collections::HashMap<char,crate::texpack::HudSpriteMesh>,aspect:f32,data:Option<&crate::vanilla_data::VanillaData>)
{
    if view.color.is_none() { return; }
    let custom=view.custom_name;
    let label=if let Some(label)=custom.as_ref().filter(|label|!label.is_empty()) { label.as_str() }
        else {
            let Some(name)=view.name.or_else(||(view.icon==IconKind::Compass).then_some("bussola")) else { return; };
            data.map(|data|data.display_name_or(name))
                .unwrap_or_else(||crate::vanilla_data::own_display_name(name).unwrap_or(name))
        };
    #[cfg(feature="experimental-jukebox")]
    let lore=view.name.and_then(|name|data.and_then(|d|d.jukebox_texts.description_for_label(name)));
    #[cfg(not(feature="experimental-jukebox"))]
    let lore:Option<&str>=None;
    let arrow_lore=view.name.and_then(crate::tipped_arrow::item_for_name).and_then(crate::tipped_arrow::effect).map(|e|{
        let key=crate::tipped_arrow::effect_translation_key(e.kind);
        let name=data.and_then(|d|d.display_name(key)).unwrap_or(e.kind.name());
        let rank=match e.amplifier{0=>"",1=>" II",3=>" IV",_=>""};
        if e.kind.is_instant(){format!("{name}{rank}")}else{
            let seconds=e.ticks/20;format!("{name}{rank} ({}:{:02})",seconds/60,seconds%60)
        }
    });
    let lingering_lore=view.name.and_then(crate::lingering::item_for_name).and_then(crate::lingering::effect).map(|(kind,amp,ticks)|{
        let key=crate::tipped_arrow::effect_translation_key(kind);
        let name=data.and_then(|d|d.display_name(key)).unwrap_or(kind.name());
        let rank=match amp{0=>"",1=>" II",3=>" IV",_=>""};let seconds=ticks/20;
        format!("{name}{rank} ({}:{:02})",seconds/60,seconds%60)
    });
    let lore=arrow_lore.as_deref().or(lingering_lore.as_deref()).or(lore);
    let mut enchantments=view.enchantments.iter().map(|(e,level)| {
        let name=data.and_then(|data|data.display_name(e.translation_key())).unwrap_or(e.def().name);
        let level=match level { 1=>"I",2=>"II",3=>"III",4=>"IV",5=>"V",_=>"?" };
        format!("{name} {level}")
    }).collect::<Vec<_>>();
    #[cfg(feature="qa-skeleton-trap-items")]
    if let Some(levels)=view.typed_gear{enchantments.extend(skeleton_gear_tooltip_lines(levels,data));}
    // Enfeite como no clássico: padrão e material em linhas próprias.
    if let Some(trim)=view.trim {
        enchantments.push(format!("Enfeite {}", trim.pattern_def().name));
        enchantments.push(format!("Material: {}", trim.material_def().name));
    }
    let px=(panel.2-panel.0)/176.;
    let py=(panel.3-panel.1)/panel_h;
    if !(px>0. && py>0. && mouse.0.is_finite() && mouse.1.is_finite()) { return; }
    let measure=|text:&str|inventory_font_width(text,font).unwrap_or(text.chars().count() as f32*6.);
    let max=enchantments.iter().map(|s|measure(s)).chain(lore.map(measure)).fold(measure(label),f32::max);
    let logical_height=14.+9.*(enchantments.len()+usize::from(lore.is_some())) as f32;
    let Some(rect)=java_tooltip_rect_height(mouse,(px,py),max,logical_height) else { return; };
    let (l,b,r,t)=rect;
    let dy=py.min((t-b)/logical_height);
    let border=[0.23,0.09,0.34,1.];
    push_quad(v,l,b,r,t,border);
    push_quad(v,l+px,b+dy,r-px,t-dy,[0.055,0.022,0.080,0.98]);
    let width=r-l-6.*px;
    let mut line=|label:&str,offset:f32,color:[f32;4]| {
        let top=t-(3.+offset)*dy;
        if let Some(logical)=inventory_font_width(label,font) {
            let scale=px.min(width/logical.max(1.));
            push_inventory_font(v,label,(l+3.*px+scale,top-dy),(scale,dy),[0.21,0.21,0.21,1.],font);
            push_inventory_font(v,label,(l+3.*px,top),(scale,dy),color,font);
        } else {
            push_text_fitted(v,label,l+3.*px,top,7.*dy/5.,width,aspect,color);
        }
    };
    line(label,0.,[1.;4]);
    if let Some(lore)=lore{line(lore,9.,[0.68,0.68,0.68,1.]);}
    for (i,enchant) in enchantments.iter().enumerate() {
        line(enchant,9.*(i+1+usize::from(lore.is_some())) as f32,[0.68,0.68,0.68,1.]);
    }
}

pub fn java_tooltip_rect(mouse:(f32,f32),pixel:(f32,f32),text_w:f32)->Option<Rect> {
    java_tooltip_rect_height(mouse,pixel,text_w,14.)
}

fn java_tooltip_rect_height(mouse:(f32,f32),pixel:(f32,f32),text_w:f32,text_h:f32)->Option<Rect> {
    let (px,py)=pixel;
    if !(px.is_finite() && py.is_finite() && px>0. && py>0. && text_w.is_finite()
        && mouse.0.is_finite() && mouse.1.is_finite()) { return None; }
    let pad_x=(2.*px).min(0.12);
    let pad_y=(2.*py).min(0.12);
    let width=((text_w.max(1.)+8.)*px).min(2.-2.*pad_x);
    let height=(text_h*py).min(2.-2.*pad_y);
    let mut x=mouse.0+10.*px;
    if x+width>1.-pad_x { x=mouse.0-10.*px-width; }
    let min_x=-1.+pad_x;
    let x=x.clamp(min_x,(1.-pad_x-width).max(min_x));
    let max_y=1.-pad_y;
    let top=(mouse.1+8.*py).clamp((-1.+pad_y+height).min(max_y),max_y);
    Some((x,top-height,x+width,top))
}

fn contains_slot(rect:Rect,mouse:(f32,f32))->bool {
    (rect.0..=rect.2).contains(&mouse.0) && (rect.1..=rect.3).contains(&mouse.1)
}

fn inventory_wear_color(frac: f32) -> [f32;4] {
    let hue = frac * 2.;
    if hue < 1. {[1.,hue,0.,1.]} else {[2.-hue,1.,0.,1.]}
}

/// Não desenha molduras por cima do painel: a textura e os cliques
/// compartilham exatamente a mesma grade.
#[allow(clippy::too_many_arguments)]
pub fn build_java_inventory_ui(
    aspect: f32, layout: &InventoryLayout, inventory: &[SlotView; 36],
    craft: &[SlotView], output: SlotView, equipment: &[SlotView; 5],
    cursor: Option<SlotView>, mouse_ndc: (f32, f32),
) -> Option<Vec<HudVertex>> {
    build_java_inventory_ui_with_pack(aspect,layout,inventory,craft,output,equipment,cursor,mouse_ndc,
        crate::texpack::global()?)
}

#[allow(clippy::too_many_arguments)]
pub fn build_java_inventory_ui_with_pack(
    aspect: f32, layout: &InventoryLayout, inventory: &[SlotView; 36],
    craft: &[SlotView], output: SlotView, equipment: &[SlotView; 5],
    cursor: Option<SlotView>, mouse_ndc: (f32, f32), pack: &crate::texpack::TexturePack,
) -> Option<Vec<HudVertex>> {
    build_java_inventory_with_shoulders(aspect,layout,inventory,craft,output,equipment,cursor,mouse_ndc,pack,[None;2])
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_java_inventory_with_shoulders(
    aspect: f32,layout:&InventoryLayout,inventory:&[SlotView;36],craft:&[SlotView],output:SlotView,equipment:&[SlotView;5],
    cursor:Option<SlotView>,mouse_ndc:(f32,f32),pack:&crate::texpack::TexturePack,shoulders:[Option<u8>;2],
)->Option<Vec<HudVertex>> {
    let sprites = pack.hud();
    let panel = if layout.java_crafting {
        sprites.crafting_panel.as_ref()?
    } else {
        layout.equipment.as_ref()?;
        sprites.inventory_panel.as_ref()?
    };
    let mut v = Vec::with_capacity(panel.rects.len() * 6 + 2048);
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v, layout.panel, panel);
    let label_pos=if layout.java_crafting { [28.,6.] } else { [97.,7.] };
    push_java_inventory_label(&mut v,layout.panel,aspect,&sprites.inventory_font,"Fabricação",label_pos);
    if layout.java_crafting {
        push_java_inventory_label(&mut v,layout.panel,aspect,&sprites.inventory_font,"Inventário",[8.,73.]);
    }
    if let Some(portrait) = sprites.inventory_portrait.as_ref().filter(|_| !layout.java_crafting) {
        // Área preta interna da textura Java; não cobre slots ou cliques.
        let (left, bottom, right, top) = layout.panel;
        let dx = (right-left)/176.;
        let dy = (top-bottom)/166.;
        let rect = (left+26.*dx, top-78.*dy, left+75.*dx, top-8.*dy);
        push_inventory_portrait(&mut v,rect,18.*dx,23.*dy,portrait,equipment,mouse_ndc,shoulders);
    }
    let mut hovered=None;
    let mut item = |rect: Rect, view: SlotView, placeholder: Option<&crate::texpack::HudSpriteMesh>| {
        if let Some(sprite) = placeholder.filter(|_| view.color.is_none()) {
            push_baked_hud_sprite(&mut v, rect, sprite);
        }
        push_java_inventory_item(&mut v, rect, view, aspect, pack);
        if contains_slot(rect,mouse_ndc) {
            push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, [1.,1.,1.,0.40]);
            hovered=Some(view);
        }
    };
    for (&rect, &view) in layout.inventory.iter().zip(inventory) { item(rect, view, None); }
    for (&rect, &view) in layout.craft.iter().zip(craft) { item(rect, view, None); }
    item(layout.output, output, None);
    if let Some(equipment_rects)=&layout.equipment {
        for (i, (&rect, &view)) in equipment_rects.iter().zip(equipment).enumerate() {
            item(rect, view, sprites.equipment_placeholders[i].as_ref());
        }
    }
    if let Some(view) = cursor {
        let w = layout.inventory[0].2-layout.inventory[0].0;
        let h = layout.inventory[0].3-layout.inventory[0].1;
        let (x,y) = mouse_ndc;
        push_java_inventory_item(&mut v,(x-w/2.,y-h/2.,x+w/2.,y+h/2.),view,aspect,pack);
    }
    if cursor.is_none() {
        if let Some(view)=hovered { push_java_item_tooltip(&mut v,layout.panel,166.,mouse_ndc,view,pack,aspect); }
    }
    Some(v)
}

#[path = "hud_recipe_book.rs"]
pub mod recipe_book;

// ---- inventário criativo: catálogo completo paginado + busca ----
//
// No modo criativo, abrir o inventário (E) mostra TODOS os itens do
// registro (blocos, materiais, ferramentas, tech, cinética, digital)
// numa grade paginada com busca, como o menu criativo clássico —
// antes só havia a paleta de 9 blocos da hotbar (tecla V), e o David
// não achava os itens (2026-12-12). Abaixo da grade fica o inventário
// inteiro (principal + hotbar) para soltar o que pegou. Geometria,
// catálogo e filtro são puros; a casca traduz clique/tecla.

/// Colunas da grade do catálogo criativo (igual à hotbar).
#[path = "hud_creative_tabs.rs"]
mod creative_tabs;
pub use creative_tabs::{creative_tab_hit, creative_tab_offers, CreativeTab, CREATIVE_TABS};
type CreativeTabStyle<'a> = (CreativeTab, &'a [SlotView; CREATIVE_TABS.len()]);

pub const CREATIVE_COLS: usize = 9;
/// Linhas do catálogo por página.
pub const CREATIVE_ROWS: usize = 5;
/// Itens por página do catálogo.
pub const CREATIVE_PAGE_SIZE: usize = CREATIVE_COLS * CREATIVE_ROWS;

/// Catálogo criativo: todos os itens registrados, na ordem do
/// registro (que já agrupa construção, materiais, tech, cinética,
/// digital, vila, dimensão final, biomas...), sem repetir ID. É a
/// fonte única da grade: item novo no registro entra sozinho.
pub fn creative_catalog(registry: &crate::item::ItemRegistry) -> Vec<crate::item::ItemId> {
    let mut catalog: Vec<crate::item::ItemId> = Vec::with_capacity(registry.len());
    for id in registry.ids() {
        // A definição do livro não representa um livro válido sem o
        // encantamento armazenado; creative_offers monta variantes válidas.
        if matches!(id, crate::item::ITEM_SHULKER_BOX | crate::item::ITEM_ENCHANTED_BOOK) { continue; }
        if crate::item::canonical_item_id(id) != id { continue; }
        if !catalog.contains(&id) {
            catalog.push(id);
        }
    }
    catalog
}

/// Normaliza para busca: minúsculas e sem acento ("pão" acha "pao",
/// "AÇÚCAR" acha "acucar"), espaços das pontas fora.
pub fn normalize_search(text: &str) -> String {
    text.trim()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'a',
            'é' | 'ê' | 'É' | 'Ê' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'o',
            'ú' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// Filtra o catálogo pela busca: casa no nome oficial exibido
/// (`display_name`, o lang pt-BR quando houver) OU no nome interno
/// do registro, sem acento/caixa. Busca vazia devolve tudo.
pub fn creative_filter(
    catalog: &[crate::item::ItemId],
    registry: &crate::item::ItemRegistry,
    query: &str,
    display_name: &dyn for<'a> Fn(&'a str) -> &'a str,
) -> Vec<crate::item::ItemId> {
    let needle = normalize_search(query);
    if needle.is_empty() {
        return catalog.to_vec();
    }
    catalog
        .iter()
        .copied()
        .filter(|id| {
            registry.get(*id).is_some_and(|def| {
                normalize_search(def.name).contains(&needle)
                    || normalize_search(display_name(def.name)).contains(&needle)
            })
        })
        .collect()
}

/// Uma entrada da grade, não apenas um ID: livros armazenam o
/// encantamento e o nível em cada pilha, e nunca aparecem vazios.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeOffer {
    Item(crate::item::ItemId),
    Book(crate::enchant::Enchantment, u8),
}

impl CreativeOffer {
    pub fn name(
        self, items: &crate::item::ItemRegistry,
        display_name: &dyn for<'a> Fn(&'a str) -> &'a str,
    ) -> Option<String> {
        use crate::item::ITEM_ENCHANTED_BOOK;
        match self {
            Self::Item(id) => Some(display_name(items.get(id)?.name).to_owned()),
            Self::Book(enchant, level) => {
                let book = display_name(items.get(ITEM_ENCHANTED_BOOK)?.name);
                let levels = ["","I","II","III","IV","V"];
                Some(format!("{book}: {} {}", enchant.def().name, levels.get(usize::from(level))?))
            }
        }
    }

    pub fn pick(
        self, cursor: Option<crate::item::ItemStack>, items: &crate::item::ItemRegistry,
        right_button: bool,
    ) -> Option<crate::item::ItemStack> {
        use crate::item::{ItemStack, ITEM_ENCHANTED_BOOK};
        if cursor.is_some_and(|s|s.hive_payload.is_some()){return cursor;}
        match self {
            Self::Item(id) => creative_pick(cursor, items, id, right_button),
            Self::Book(enchant, level) => {
                if !(1..=enchant.def().max_level).contains(&level) { return None; }
                // Livro não empilha: escolher outro nível troca a variante,
                // mesmo quando o ID do item é o mesmo.
                let mut stack = ItemStack::new(items, ITEM_ENCHANTED_BOOK, 1);
                stack.enchants.set(enchant, level);
                Some(stack)
            }
        }
    }
}

pub fn creative_offers(
    items: &crate::item::ItemRegistry, query: &str,
    display_name: &dyn for<'a> Fn(&'a str) -> &'a str,
) -> Vec<CreativeOffer> {
    let catalog = creative_catalog(items);
    let mut out: Vec<_> = creative_filter(&catalog, items, query, display_name).into_iter()
        .map(CreativeOffer::Item).collect();
    let needle = normalize_search(query);
    for def in crate::enchant::ENCHANT_DEFS {
        for level in 1..=def.max_level {
            let book = CreativeOffer::Book(def.enchant, level);
            if needle.is_empty() || book.name(items, display_name).is_some_and(|name|
                normalize_search(&name).contains(&needle)) {
                out.push(book);
            }
        }
    }
    out
}

#[cfg(test)]
#[test]
fn criativo_lista_livros_validos_e_troca_variante_sem_empilhar() {
    use crate::{enchant::{Enchantment, ENCHANT_DEFS}, item::{ItemRegistry, ITEM_ENCHANTED_BOOK}};
    let items = ItemRegistry::new();
    let local = str::trim;
    let book = |rank| CreativeOffer::Book(Enchantment::Sharpness, rank);
    assert_eq!(creative_offers(&items, "AFIACAO", &local), (1..=5).map(book).collect::<Vec<_>>());
    assert_eq!(creative_offers(&items, "afiacao iv", &local), [book(4)]);
    let books = creative_offers(&items, "livro encantado", &local);
    assert_eq!(books.len(), ENCHANT_DEFS.iter().map(|d| usize::from(d.max_level)).sum::<usize>());
    assert!(!creative_catalog(&items).contains(&ITEM_ENCHANTED_BOOK), "não cadastrar livro vazio");
    let first = book(2).pick(None, &items, false).unwrap();
    let second = book(4).pick(Some(first), &items, true).unwrap();
    assert_eq!(first.enchants.level(Enchantment::Sharpness), 2);
    assert_eq!(second.enchants.level(Enchantment::Sharpness), 4);
    assert_eq!(first.count, 1);
    assert_eq!(second.count, 1);
    assert!(book(0).pick(None, &items, false).is_none());
}

/// Pegar item da grade criativa para o cursor (lógica pura):
/// clique esquerdo pega a pilha cheia (`max_stack`), direito pega
/// 1; com o mesmo item no cursor, completa até o máximo (direito
/// soma 1); com outro item no cursor, substitui — como no menu
/// criativo clássico, a fonte é infinita e nada volta para a grade.
pub fn creative_pick(
    cursor: Option<crate::item::ItemStack>,
    registry: &crate::item::ItemRegistry,
    item: crate::item::ItemId,
    right_button: bool,
) -> Option<crate::item::ItemStack> {
    if cursor.is_some_and(|s|s.hive_payload.is_some()){return cursor;}
    let max = registry.max_stack(item);
    match cursor {
        Some(mut held) if held.item == item => {
            held.count = if right_button {
                (held.count + 1).min(max)
            } else {
                max
            };
            Some(held)
        }
        _ => Some(crate::item::ItemStack::new(
            registry,
            item,
            if right_button { 1 } else { max },
        )),
    }
}

/// Quantas páginas o total filtrado ocupa (mínimo 1, mesmo vazio).
pub fn creative_pages(total: usize) -> usize {
    total.div_ceil(CREATIVE_PAGE_SIZE).max(1)
}

/// Prende a página no intervalo válido do total filtrado.
pub fn creative_clamp_page(page: usize, total: usize) -> usize {
    page.min(creative_pages(total) - 1)
}

/// Faixa [início, fim) da página dentro da lista filtrada.
pub fn creative_page_range(page: usize, total: usize) -> std::ops::Range<usize> {
    let page = creative_clamp_page(page, total);
    let start = (page * CREATIVE_PAGE_SIZE).min(total);
    start..(start + CREATIVE_PAGE_SIZE).min(total)
}

#[derive(Clone, Debug, PartialEq)]
pub struct CreativeLayout {
    pub panel: Rect,
    /// Caixa de busca (clique foca; digitar filtra).
    pub search: Rect,
    /// Botões de página anterior/seguinte.
    pub prev_page: Rect,
    pub next_page: Rect,
    /// Slots do catálogo da página (9x5).
    pub catalog: [Rect; CREATIVE_PAGE_SIZE],
    /// Inventário inteiro: principal 9x3 + hotbar embaixo.
    pub inventory: [Rect; 36],
    /// Linha do nome do item sob o mouse / ajuda.
    pub name_line: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeHit {
    Catalog(usize),
    Inventory(usize),
    Search,
    PrevPage,
    NextPage,
}

/// Layout da tela criativa: título + busca em cima, catálogo 9x5,
/// linha de nome/página, inventário 9x3 e hotbar. Slots um pouco
/// menores que os do inventário comum para caber tudo sem rolar a
/// tela; a paginação é da grade, não da janela.
pub fn creative_layout(aspect: f32) -> CreativeLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.115;
    let slot_w = slot_h / aspect;
    let gap_x = 0.007 / aspect;
    let gap_y = 0.007;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;

    // Alturas: cabeçalho (título/busca) + catálogo + nome + inventário.
    let header_h = 0.095;
    let catalog_h = CREATIVE_ROWS as f32 * slot_h + (CREATIVE_ROWS - 1) as f32 * gap_y;
    let name_h = 0.115;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = header_h + catalog_h + name_h + inv_h;
    let top = total_h / 2.0;

    // Busca à direita do cabeçalho; botões de página nas pontas da
    // linha do nome.
    let search_w = grid_w * 0.52;
    let search = (
        x_start + grid_w - search_w,
        top - header_h + 0.012,
        x_start + grid_w,
        top - 0.012,
    );

    let mut catalog = [(0.0, 0.0, 0.0, 0.0); CREATIVE_PAGE_SIZE];
    let catalog_top = top - header_h;
    for row in 0..CREATIVE_ROWS {
        for col in 0..CREATIVE_COLS {
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = catalog_top - row as f32 * (slot_h + gap_y);
            catalog[row * CREATIVE_COLS + col] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }

    let name_top = catalog_top - catalog_h;
    let button_w = 0.055 / aspect;
    let prev_page = (x_start, name_top - name_h + 0.006, x_start + button_w, name_top - 0.006);
    let next_page = (
        x_start + grid_w - button_w,
        name_top - name_h + 0.006,
        x_start + grid_w,
        name_top - 0.006,
    );
    let name_line = (
        x_start + button_w + 0.01 / aspect,
        name_top - name_h,
        x_start + grid_w - button_w - 0.01 / aspect,
        name_top,
    );

    // Inventário: slots 9..36 nas 3 linhas, hotbar 0..9 embaixo
    // (mesma ordem visual do inventário comum).
    let inv_top = name_top - name_h;
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for col in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + col } else { col };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }

    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    CreativeLayout { panel, search, prev_page, next_page, catalog, inventory, name_line }
}

pub fn creative_hit_test(layout: &CreativeLayout, mouse_ndc: (f32, f32)) -> Option<CreativeHit> {
    let inside = |r: &Rect| {
        mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
    };
    if inside(&layout.search) {
        return Some(CreativeHit::Search);
    }
    if inside(&layout.prev_page) {
        return Some(CreativeHit::PrevPage);
    }
    if inside(&layout.next_page) {
        return Some(CreativeHit::NextPage);
    }
    for (i, rect) in layout.catalog.iter().enumerate() {
        if inside(rect) {
            return Some(CreativeHit::Catalog(i));
        }
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside(rect) {
            return Some(CreativeHit::Inventory(i));
        }
    }
    None
}

/// Tela do inventário criativo: painel, título, busca, grade da
/// página (só os itens da página; slot além do total fica vazio),
/// nome do item sob o mouse (oficial quando houver) ou ajuda,
/// página atual, inventário inteiro e pilha do cursor.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compass_inventory_sprite(view: SlotView, pack: &crate::texpack::TexturePack)
    -> Option<&crate::texpack::HudSpriteMesh>
{
    if view.icon != IconKind::Compass { return None; }
    #[cfg(feature="qa-recovery-compass-runtime")]
    if view.name==Some(crate::recovery_qa::COMPASS_NAME){
        return pack.recovery_compass_sprite(view.tile as u8);
    }
    pack.inventory_compass_sprite(view.tile.min(31) as u8)
}

fn push_catalog_item(v: &mut Vec<HudVertex>, rect: Rect, view: SlotView,
    pack: Option<&crate::texpack::TexturePack>)
{
    #[cfg(feature="qa-recovery-native-items")]
    if push_native_recovery_icon(v,rect,view,pack){return;}
    if let Some(model) = pack.and_then(|p| compass_inventory_sprite(view,p)) {
        push_baked_hud_sprite(v,rect,model);
    } else if push_menu_atlas_icon(v,rect,view.name,pack) {
        // A mesma ordem dos vértices mantém ícone, pilha e tooltip.
    } else if let Some(model) = pack.and_then(|p| view.name.and_then(|n| p.creative_model_sprite(n))) {
        push_baked_hud_sprite(v,rect,model);
    } else if view.name.is_some_and(|name| push_own_icon(v,rect,name)) {
        // Itens exclusivos do TechCraft não têm par na instalação Java.
    } else if let Some(image) = pack.and_then(|p| view.name.and_then(|n| p.inventory_icon(n))) {
        push_image(v,rect,image);
    } else {
        push_item_icon(v,rect,view.icon,view.color,view.accent,view.tile);
    }
}

fn push_creative_category_tabs(
    v: &mut Vec<HudVertex>, panel: Rect, (selected, icons): CreativeTabStyle<'_>,
    mouse: (f32, f32), aspect: f32, pack: Option<&crate::texpack::TexturePack>,
) {
    for (tab, &icon) in CREATIVE_TABS.into_iter().zip(icons) {
        #[cfg(feature="qa-spawn-egg-app")] if tab==CreativeTab::SpawnEggs&&icon.color.is_none(){continue;}
        let r = tab.rect(panel);
        let (row, col) = tab.position();
        let sprite = pack.and_then(|p| p.hud().creative_category_tabs[row][col][usize::from(tab == selected)].as_ref());
        if let Some(sprite) = sprite {
            push_baked_hud_sprite(v, r, sprite);
        } else {
            let color = if tab == selected { [0.70, 0.72, 0.75, 1.] }
                else if contains_slot(r, mouse) { [0.32, 0.41, 0.51, 1.] }
                else { [0.16, 0.23, 0.31, 1.] };
            push_quad(v, r.0, r.1, r.2, r.3, color);
        }
        let center = ((r.0 + r.2) * 0.5, (r.1 + r.3) * 0.5);
        let dy = ((r.3-r.1) * 0.36).min((r.2-r.0) * aspect * 0.4);
        let dx = dy / aspect;
        push_catalog_item(v, (center.0-dx,center.1-dy,center.0+dx,center.1+dy), icon, pack);
    }
}

fn push_creative_slot(v: &mut Vec<HudVertex>, rect: Rect, view: SlotView, aspect: f32,
    pack: Option<&crate::texpack::TexturePack>)
{
    let frame = if view.enchanted { SlotFrame::Enchanted } else { SlotFrame::Normal };
    push_slot_frame(v,rect,aspect,frame,false,0.);
    if view.color.is_none() { return; }
    let dx = (rect.2-rect.0)*0.055;
    let dy = (rect.3-rect.1)*0.055;
    push_catalog_item(v,(rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy),view,pack);
    push_slot_details(v,rect,view,aspect);
    push_cooldown_overlay(v,(rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy),view);
}

pub fn build_creative_ui(
    aspect: f32,
    layout: &CreativeLayout,
    catalog_page: &[SlotView],
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
    search: &str,
    search_focused: bool,
    page: usize,
    pages: usize,
    hover_name: Option<&str>,
) -> Vec<HudVertex> {
    build_creative_ui_with_pack(aspect, layout, catalog_page, inventory, cursor, mouse_ndc,
        search, search_focused, page, pages, hover_name, crate::texpack::global())
}

/// Explicit resource pack path for the catalog renderer and its regression tests.
#[allow(clippy::too_many_arguments)]
pub fn build_creative_ui_with_pack(
    aspect: f32, layout: &CreativeLayout, catalog_page: &[SlotView],
    inventory: &[SlotView;36], cursor: Option<SlotView>, mouse_ndc: (f32,f32),
    search: &str, search_focused: bool, page: usize, pages: usize,
    hover_name: Option<&str>, pack: Option<&crate::texpack::TexturePack>,
) -> Vec<HudVertex> {
    build_creative_tabbed_ui(aspect,layout,catalog_page,inventory,cursor,mouse_ndc,
        search,search_focused,page,pages,hover_name,pack,None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_creative_tabbed_ui(
    aspect: f32, layout: &CreativeLayout, catalog_page: &[SlotView],
    inventory: &[SlotView;36], cursor: Option<SlotView>, mouse_ndc: (f32,f32),
    search: &str, search_focused: bool, page: usize, pages: usize,
    hover_name: Option<&str>, pack: Option<&crate::texpack::TexturePack>,
    tabs: Option<CreativeTabStyle<'_>>,
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(8192);
    push_screen_veil(&mut v);
    push_panel(&mut v, layout.panel, aspect);

    if let Some(style) = tabs {
        push_creative_category_tabs(&mut v, layout.panel, style, mouse_ndc, aspect, pack);
    } else {
        let personal=creative_personal_tab(layout);
        push_creative_tab(&mut v,personal,"Inventário",aspect,contains_slot(personal,mouse_ndc));
    }
    let selected = tabs.map(|(tab, _)| tab);
    let show_search = selected.is_none_or(|tab| tab == CreativeTab::Search);
    let title_right = if show_search { layout.search.0 } else { layout.panel.2 };

    // Título à esquerda do cabeçalho (encolhe para não tocar a busca).
    let title_x = layout.panel.0 + 0.035 / aspect;
    push_text_fitted(
        &mut v,
        selected.map_or("CRIATIVO", CreativeTab::label),
        title_x,
        layout.search.3 - 0.010,
        0.012,
        (title_right - title_x - 0.015 / aspect).max(0.01),
        aspect,
        [0.95, 0.96, 0.98, 0.98],
    );

    // Caixa de busca: fundo, borda (verde quando focada), texto ou
    // dica, cursor piscante simples (barra fixa quando focada).
    if show_search {
    let s = layout.search;
    push_quad(&mut v, s.0, s.1, s.2, s.3, [0.02, 0.04, 0.06, 0.95]);
    let border = if search_focused {
        [0.24, 0.72, 0.32, 0.95]
    } else {
        [0.45, 0.50, 0.55, 0.80]
    };
    let bw = 0.0035;
    push_quad(&mut v, s.0, s.3 - bw, s.2, s.3, border);
    push_quad(&mut v, s.0, s.1, s.2, s.1 + bw, border);
    push_quad(&mut v, s.0, s.1, s.0 + bw / aspect, s.3, border);
    push_quad(&mut v, s.2 - bw / aspect, s.1, s.2, s.3, border);
    let search_px = 0.010;
    let text_x = s.0 + 0.012 / aspect;
    let text_top = s.3 - 0.010;
    if search.is_empty() {
        push_text_fitted(
            &mut v,
            "Buscar... (clique ou /)",
            text_x,
            text_top,
            search_px,
            (s.2 - s.0) - 0.03 / aspect,
            aspect,
            [0.55, 0.60, 0.65, 0.90],
        );
    } else {
        push_text_fitted(
            &mut v,
            search,
            text_x,
            text_top,
            search_px,
            (s.2 - s.0) - 0.03 / aspect,
            aspect,
            [0.97, 0.97, 0.95, 0.98],
        );
    }
    if search_focused {
        let caret_x = text_x + text_width(search, search_px, aspect) + 0.004 / aspect;
        if caret_x < s.2 - 0.008 / aspect {
            push_quad(&mut v, caret_x, s.1 + 0.010, caret_x + 0.004 / aspect, s.3 - 0.010, [0.97, 0.97, 0.95, 0.95]);
        }
    }

    }
    // Grade do catálogo da página.
    for (i, rect) in layout.catalog.iter().enumerate() {
        let view = catalog_page.get(i).copied().unwrap_or_default();
        push_creative_slot(&mut v, *rect, view, aspect, pack);
    }

    // Botões de página + linha do nome/ajuda + página atual.
    for (rect, label, enabled) in [
        (layout.prev_page, "<", page > 0),
        (layout.next_page, ">", page + 1 < pages.max(1)),
    ] {
        let bg = if enabled { [0.10, 0.16, 0.22, 0.95] } else { [0.05, 0.07, 0.10, 0.80] };
        push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, bg);
        let color = if enabled { [0.95, 0.96, 0.98, 0.98] } else { [0.40, 0.44, 0.48, 0.80] };
        push_text_centered(
            &mut v,
            label,
            (rect.0 + rect.2) / 2.0,
            rect.3 - 0.019,
            0.013,
            aspect,
            color,
        );
    }
    let name_top = layout.name_line.3 - 0.010;
    let hovered_tab = tabs.and_then(|(_,icons)|creative_tab_hit(layout.panel,mouse_ndc).filter(|tab|CREATIVE_TABS.iter().position(|t|t==tab).is_some_and(|i|icons[i].color.is_some()))).map(CreativeTab::label);
    let hover_name = hovered_tab.or(hover_name);
    let label = hover_name.unwrap_or("Clique pega a pilha - Shift-clique guarda - roda pagina");
    let px = fit_px_h(label, layout.name_line.2 - layout.name_line.0, 0.0105, aspect);
    push_text_centered(
        &mut v,
        label,
        (layout.name_line.0 + layout.name_line.2) / 2.0,
        name_top,
        px,
        aspect,
        if hover_name.is_some() { [1.0, 0.95, 0.75, 0.98] } else { [0.70, 0.75, 0.80, 0.92] },
    );
    let page_label = format!("{}/{}", page + 1, pages.max(1));
    push_text_centered(
        &mut v,
        &page_label,
        (layout.name_line.0 + layout.name_line.2) / 2.0,
        layout.name_line.1 + 0.038,
        0.0085,
        aspect,
        [0.60, 0.65, 0.70, 0.92],
    );

    // Inventário inteiro embaixo.
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_creative_slot(&mut v, *rect, inventory[i], aspect, pack);
    }
    if let Some(view) = cursor.filter(|view| view.color.is_some()) {
        let half = 0.0475;
        let (x,y) = mouse_ndc;
        let rx = x+half/aspect;
        push_catalog_item(&mut v,(x-half/aspect,y-half,rx,y+half),view,pack);
        push_number(&mut v,view.count,rx,y-half,0.0075,aspect,[1.,1.,1.,0.98]);
        push_cooldown_overlay(&mut v,(x-half/aspect,y-half,rx,y+half),view);
    }
    #[cfg(feature="experimental-jukebox")]
    if cursor.is_none(){
        if let Some(pack)=pack{
            let hovered=layout.catalog.iter().zip(catalog_page).chain(layout.inventory.iter().zip(inventory)).find(|(rect,_)|contains_slot(**rect,mouse_ndc)).map(|(_,v)|*v);
            if let Some(view)=hovered.filter(|v|v.name.is_some_and(|n|crate::jukebox::DISC_LABELS.contains(&n))){
                push_java_item_tooltip(&mut v,layout.panel,166.,mouse_ndc,view,pack,aspect);
            }
        }
    }
    v
}

// ---- tela da fornalha (geometria e clique puros) ----

#[derive(Clone, Debug, PartialEq)]
pub struct FurnaceLayout {
    pub inventory: [Rect; 36],
    pub input: Rect,
    pub fuel: Rect,
    pub output: Rect,
    pub panel: Rect,
    /// Área da chama (combustível) e da seta (progresso).
    pub flame: Rect,
    pub arrow: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnaceHit {
    Inventory(usize),
    Input,
    Fuel,
    Output,
}

/// Layout da fornalha: entrada em cima, combustível embaixo, chama ao
/// lado do combustível, seta de progresso e saída à direita; inventário
/// embaixo igual ao da tela de crafting.
pub fn furnace_layout(aspect: f32) -> FurnaceLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;

    // Parte de cima: 2 linhas (entrada/combustível) + inventário.
    let top_h = 2.0 * slot_h + gap_y;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = top_h + 0.05 + inv_h;
    let top = total_h / 2.0;

    let col = |c: usize| x_start + c as f32 * (slot_w + gap_x);
    let input = (col(2), top - slot_h, col(2) + slot_w, top);
    let fuel_y1 = top - slot_h - gap_y;
    let fuel = (col(2), fuel_y1 - slot_h, col(2) + slot_w, fuel_y1);
    // Chama entre entrada e combustível, à esquerda deles.
    let flame = (
        col(1),
        fuel_y1 - slot_h * 0.45,
        col(1) + slot_w,
        top - slot_h * 0.55,
    );
    // Seta no meio, saída à direita na altura entre os dois slots.
    let mid_y = top - slot_h - gap_y / 2.0;
    let arrow = (col(3), mid_y - slot_h * 0.22, col(5), mid_y + slot_h * 0.22);
    let output = (col(6), mid_y - slot_h / 2.0, col(6) + slot_w, mid_y + slot_h / 2.0);

    let inv_top = top - top_h - 0.05;
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for c in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + c } else { c };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = col(c);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    FurnaceLayout { inventory, input, fuel, output, panel, flame, arrow }
}

/// Slots em pixels do painel Java; máquinas próprias usam o layout antigo.
pub fn java_furnace_layout(width:u32,height:u32)->FurnaceLayout {
    let inv=java_inventory_layout(width,height);
    let p=inv.panel;
    let dx=(p.2-p.0)/176.;
    let dy=(p.3-p.1)/166.;
    let rect=|x,y,w,h| (p.0+x*dx,p.3-(y+h)*dy,p.0+(x+w)*dx,p.3-y*dy);
    FurnaceLayout {
        inventory:inv.inventory,input:rect(56.,17.,16.,16.),fuel:rect(56.,53.,16.,16.),
        output:rect(116.,35.,16.,16.),panel:p,flame:rect(56.,36.,14.,14.),arrow:rect(79.,34.,24.,16.),
    }
}

/// Recorte dos sprites no tamanho nativo. Não redimensiona a área já
/// acesa: a brasa some de cima para baixo, a seta nasce da esquerda.
#[derive(Clone, Copy)]
enum HudFill { LeftToRight, BottomToTop, TopToBottom }

fn push_hud_progress(v:&mut Vec<HudVertex>,r:Rect,mesh:&crate::texpack::HudSpriteMesh,
    progress:f32,fill:HudFill)
{
    if !progress.is_finite() || progress<=0. { return; }
    let (w,h)=(mesh.width,mesh.height);
    let (dx,dy)=((r.2-r.0)/w as f32,(r.3-r.1)/h as f32);
    let limit=(progress.min(1.)*(if matches!(fill,HudFill::LeftToRight) { w } else { h }) as f32)
        .ceil() as u32;
    for q in &mesh.rects {
        let [x0,mut y0,mut x1,mut y1]=q.xyxy;
        match fill {
            HudFill::LeftToRight => x1=x1.min(limit),
            HudFill::BottomToTop => y0=y0.max(h-limit),
            HudFill::TopToBottom => y1=y1.min(limit),
        }
        if x1<=x0 || y1<=y0 { continue; }
        push_quad(v,r.0+x0 as f32*dx,r.3-y1 as f32*dy,r.0+x1 as f32*dx,r.3-y0 as f32*dy,
            q.color.map(|u|f32::from(u)/255.));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_java_furnace_ui(
    aspect:f32,layout:&FurnaceLayout,inventory:&[SlotView;36], input:SlotView,fuel:SlotView,
    output:SlotView,burn:f32,cook:f32,cursor:Option<SlotView>,mouse:(f32,f32),
    pack:&crate::texpack::TexturePack,kind:crate::furnace::FurnaceKind,
)->Option<Vec<HudVertex>> {
    let art=pack.hud().furnace_panels[usize::from(kind==crate::furnace::FurnaceKind::Smoker)].as_ref()?;
    let mut v=Vec::with_capacity(art.panel.rects.len()*6+1024);
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v,layout.panel,&art.panel);
    let title=match kind { crate::furnace::FurnaceKind::Furnace=>"Fornalha", _=>"Defumador" };
    let font=&pack.hud().inventory_font;
    let label_w=inventory_font_width(title,font).unwrap_or(39.);
    push_java_inventory_label(&mut v,layout.panel,aspect,font,title,[(176.-label_w)*0.5,6.]);
    push_java_inventory_label(&mut v,layout.panel,aspect,font,"Inventário",[8.,73.]);
    if let Some(lit)=&art.lit { push_hud_progress(&mut v,layout.flame,lit,burn,HudFill::BottomToTop); }
    else if burn>0. {
        let f=layout.flame;
        push_quad(&mut v,f.0,f.1,f.2,f.1+(f.3-f.1)*burn.min(1.),[1.,0.54,0.15,1.]);
    }
    if let Some(progress)=&art.progress { push_hud_progress(&mut v,layout.arrow,progress,cook,HudFill::LeftToRight); }
    else if cook>0. {
        let a=layout.arrow;
        push_quad(&mut v,a.0,a.1,a.0+(a.2-a.0)*cook.min(1.),a.3,[0.91,0.91,0.91,1.]);
    }
    let mut hovered=None;
    for (&rect,&view) in layout.inventory.iter().zip(inventory)
        .chain([(layout.input,input),(layout.fuel,fuel),(layout.output,output)].iter().map(|(r,v)|(r,v)))
    {
        push_java_inventory_item(&mut v,rect,view,aspect,pack);
        if contains_slot(rect,mouse) {
            hovered=Some(view);
            push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.40]);
        }
    }
    if let Some(view)=cursor {
        let w=(layout.input.2-layout.input.0)*0.5;
        let h=(layout.input.3-layout.input.1)*0.5;
        push_java_inventory_item(&mut v,(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h),view,aspect,pack);
    }
    if cursor.is_none() {
        if let Some(view)=hovered { push_java_item_tooltip(&mut v,layout.panel,166.,mouse,view,pack,aspect); }
    }
    Some(v)
}

pub fn furnace_hit_test(layout: &FurnaceLayout, mouse_ndc: (f32, f32)) -> Option<FurnaceHit> {
    let inside = |r: &Rect| {
        mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
    };
    if inside(&layout.output) {
        return Some(FurnaceHit::Output);
    }
    if inside(&layout.input) {
        return Some(FurnaceHit::Input);
    }
    if inside(&layout.fuel) {
        return Some(FurnaceHit::Fuel);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside(rect) {
            return Some(FurnaceHit::Inventory(i));
        }
    }
    None
}

/// Tela da fornalha aberta: painel, slots, chama (fração de combustível
/// restante), seta de progresso e pilha do cursor.
#[allow(clippy::too_many_arguments)]
pub fn build_furnace_ui(
    aspect: f32,
    layout: &FurnaceLayout,
    inventory: &[SlotView; 36],
    input: SlotView,
    fuel: SlotView,
    output: SlotView,
    burn_fraction: f32,
    cook_fraction: f32,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_slot(&mut v, layout.input, input, aspect, false);
    push_slot(&mut v, layout.fuel, fuel, aspect, false);
    push_slot(&mut v, layout.output, output, aspect, output.color.is_some());

    // Chama: fundo escuro + parte acesa proporcional ao combustível.
    let f = layout.flame;
    push_quad(&mut v, f.0, f.1, f.2, f.3, [0.16, 0.17, 0.20, 0.95]);
    let lit_h = (f.3 - f.1) * burn_fraction.clamp(0.0, 1.0);
    if lit_h > 0.0 {
        push_quad(&mut v, f.0, f.1, f.2, f.1 + lit_h, [0.98, 0.55, 0.14, 1.0]);
        push_quad(
            &mut v,
            f.0 + (f.2 - f.0) * 0.3,
            f.1,
            f.2 - (f.2 - f.0) * 0.3,
            f.1 + lit_h * 0.65,
            [1.0, 0.85, 0.40, 1.0],
        );
    }
    // Seta: trilho escuro + preenchimento do progresso.
    let a = layout.arrow;
    push_quad(&mut v, a.0, a.1, a.2, a.3, [0.16, 0.17, 0.20, 0.95]);
    let fill_w = (a.2 - a.0) * cook_fraction.clamp(0.0, 1.0);
    if fill_w > 0.0 {
        push_quad(&mut v, a.0, a.1, a.0 + fill_w, a.3, [0.95, 0.95, 0.95, 1.0]);
    }

    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

/// Tela de máquina da tech unificada: mesmo layout da fornalha
/// (entrada/combustível/saída + inventário), com a área da chama
/// virando barra de energia e título com nome/tier/voltagem.
/// `energy_fraction`/`progress_fraction` 0..1; fusível queimado
/// pinta a barra de vermelho e mostra o aviso de troca.
#[allow(clippy::too_many_arguments)]
pub fn build_machine_ui(
    aspect: f32,
    layout: &FurnaceLayout,
    inventory: &[SlotView; 36],
    input: SlotView,
    fuel: SlotView,
    output: SlotView,
    energy_fraction: f32,
    progress_fraction: f32,
    title: &str,
    fuse_burned: bool,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    push_text_fitted(
        &mut v,
        title,
        layout.input.0,
        p.3 - 0.012,
        0.010,
        p.2 - layout.input.0 - 0.02 / aspect,
        aspect,
        [0.92, 0.96, 1.0, 0.95],
    );
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_slot(&mut v, layout.input, input, aspect, false);
    push_slot(&mut v, layout.fuel, fuel, aspect, false);
    push_slot(&mut v, layout.output, output, aspect, output.color.is_some());

    // Barra de energia onde a fornalha tem a chama.
    let f = layout.flame;
    push_quad(&mut v, f.0, f.1, f.2, f.3, [0.16, 0.17, 0.20, 0.95]);
    let fill_h = (f.3 - f.1) * energy_fraction.clamp(0.0, 1.0);
    if fill_h > 0.0 {
        let color = if fuse_burned {
            [0.92, 0.20, 0.16, 1.0]
        } else {
            [0.98, 0.72, 0.16, 1.0]
        };
        push_quad(&mut v, f.0, f.1, f.2, f.1 + fill_h, color);
    }
    if fuse_burned {
        push_text_fitted(
            &mut v,
            "FUSÍVEL QUEIMADO: botão direito com fio de cobre",
            layout.input.0,
            layout.fuel.1 - 0.012,
            0.008,
            p.2 - layout.input.0 - 0.02 / aspect,
            aspect,
            [0.98, 0.45, 0.40, 0.98],
        );
    }
    // Seta de progresso da receita.
    let a = layout.arrow;
    push_quad(&mut v, a.0, a.1, a.2, a.3, [0.16, 0.17, 0.20, 0.95]);
    let fill_w = (a.2 - a.0) * progress_fraction.clamp(0.0, 1.0);
    if fill_w > 0.0 {
        push_quad(&mut v, a.0, a.1, a.0 + fill_w, a.3, [0.55, 0.92, 0.45, 1.0]);
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

// ---- tela do suporte de poções (geometria e clique puros) ----

#[derive(Clone, Debug, PartialEq)]
pub struct BrewingLayout {
    pub inventory: [Rect; 36],
    pub ingredient: Rect,
    pub fuel: Rect,
    pub bottles: [Rect; 3],
    pub panel: Rect,
    /// Barra vertical de progresso do preparo.
    pub progress: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrewingHit {
    Inventory(usize),
    Ingredient,
    Fuel,
    Bottle(usize),
}

/// Layout do suporte: ingrediente no topo ao centro, combustível à
/// esquerda, 3 garrafas embaixo e inventário igual às outras telas.
pub fn brewing_layout(aspect: f32) -> BrewingLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let top_h = 2.0 * slot_h + gap_y;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = top_h + 0.05 + inv_h;
    let top = total_h / 2.0;
    let col = |c: usize| x_start + c as f32 * (slot_w + gap_x);
    let ingredient = (col(4), top - slot_h, col(4) + slot_w, top);
    let fuel = (col(1), top - slot_h, col(1) + slot_w, top);
    let bottle_y1 = top - slot_h - gap_y;
    let bottles = [3usize, 4, 5].map(|c| (col(c), bottle_y1 - slot_h, col(c) + slot_w, bottle_y1));
    let progress = (
        col(4) + slot_w * 0.42,
        bottle_y1 + 0.004,
        col(4) + slot_w * 0.58,
        top - slot_h - 0.004,
    );
    let inv_top = top - top_h - 0.05;
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for c in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + c } else { c };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = col(c);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    BrewingLayout { inventory, ingredient, fuel, bottles, panel, progress }
}

pub fn java_brewing_layout(width:u32,height:u32)->BrewingLayout {
    let inv=java_inventory_layout(width,height);
    let p=inv.panel;
    let slot=|x,y| java_panel_rect(p,x,y,16.,16.);
    BrewingLayout {
        inventory:inv.inventory, panel:p, ingredient:slot(79.,17.), fuel:slot(17.,17.),
        bottles:[slot(56.,51.),slot(79.,58.),slot(102.,51.)],
        progress:java_panel_rect(p,97.,16.,9.,28.),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_java_brewing_ui(
    aspect:f32, layout:&BrewingLayout,inventory:&[SlotView;36],
    ingredient:SlotView,fuel:SlotView,bottles:[SlotView;3],progress:f32,remaining:f32,
    charges:u8,cursor:Option<SlotView>,mouse:(f32,f32),pack:&crate::texpack::TexturePack,
)->Option<Vec<HudVertex>> {
    let art=pack.hud();
    let panel=art.brewing_panel.as_ref()?;
    let p=layout.panel;
    let mut v=Vec::with_capacity(panel.rects.len()*6+1024);
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v,p,panel);
    push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Suporte de poções",[8.,6.]);
    push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Inventário",[8.,73.]);
    if let Some(sprite)=&art.brewing_progress[0] {
        push_hud_progress(&mut v,layout.progress,sprite,progress,HudFill::TopToBottom);
    } else if progress.is_finite() && progress>0. {
        let r=layout.progress;
        push_quad(&mut v,r.0,r.3-progress.min(1.)*(r.3-r.1),r.2,r.3,[0.91,0.91,0.91,1.]);
    }
    let fuel_bar=java_panel_rect(p,60.,44.,18.,5.);
    let fraction=f32::from(charges)/f32::from(crate::alchemy::BREWS_PER_BLAZE_POWDER);
    if let Some(sprite)=&art.brewing_progress[1] {
        push_hud_progress(&mut v,fuel_bar,sprite,fraction,HudFill::LeftToRight);
    } else if fraction>0. {
        let r=fuel_bar;
        push_quad(&mut v,r.0,r.1,r.0+fraction.min(1.)*(r.2-r.0),r.3,[0.92,0.53,0.18,1.]);
    }
    if remaining.is_finite() && remaining>0. {
        if let Some(sprite)=&art.brewing_progress[2] {
            let bubbles=java_panel_rect(p,63.,14.,12.,29.);
            let step=(remaining*10.).floor() as usize % 7;
            let heights=[29.,24.,20.,16.,11.,6.,0.];
            push_hud_progress(&mut v,bubbles,sprite,heights[step]/29.,HudFill::BottomToTop);
        }
    }
    let mut hovered=None;
    for (rect,view) in layout.inventory.iter().copied().zip(inventory.iter().copied())
        .chain([(layout.ingredient,ingredient),(layout.fuel,fuel)])
        .chain(layout.bottles.into_iter().zip(bottles))
    {
        push_java_inventory_item(&mut v,rect,view,aspect,pack);
        if contains_slot(rect,mouse) {
            hovered=Some(view);
            push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.40]);
        }
    }
    if let Some(view)=cursor {
        let w=(layout.fuel.2-layout.fuel.0)*0.5;
        let h=(layout.fuel.3-layout.fuel.1)*0.5;
        push_java_inventory_item(&mut v,(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h),view,aspect,pack);
    } else if let Some(view)=hovered {
        push_java_item_tooltip(&mut v,p,166.,mouse,view,pack,aspect);
    }
    Some(v)
}

pub fn brewing_hit_test(layout: &BrewingLayout, mouse_ndc: (f32, f32)) -> Option<BrewingHit> {
    let inside = |r: &Rect| {
        mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
    };
    if inside(&layout.ingredient) {
        return Some(BrewingHit::Ingredient);
    }
    if inside(&layout.fuel) {
        return Some(BrewingHit::Fuel);
    }
    for (i, rect) in layout.bottles.iter().enumerate() {
        if inside(rect) {
            return Some(BrewingHit::Bottle(i));
        }
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside(rect) {
            return Some(BrewingHit::Inventory(i));
        }
    }
    None
}

/// Tela do suporte aberta: título, slots, progresso do preparo,
/// cargas de combustível restantes e dica do próximo passo.
#[allow(clippy::too_many_arguments)]
pub fn build_brewing_ui(
    aspect: f32,
    layout: &BrewingLayout,
    inventory: &[SlotView; 36],
    ingredient: SlotView,
    fuel: SlotView,
    bottles: [SlotView; 3],
    progress_fraction: f32,
    fuel_charges: u8,
    status: &str,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    push_text_fitted(
        &mut v,
        "SUPORTE DE POÇÕES",
        layout.fuel.0,
        p.3 - 0.012,
        0.010,
        p.2 - layout.fuel.0 - 0.02 / aspect,
        aspect,
        [0.92, 0.88, 1.0, 0.95],
    );
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_slot(&mut v, layout.ingredient, ingredient, aspect, false);
    push_slot(&mut v, layout.fuel, fuel, aspect, false);
    for (rect, view) in layout.bottles.iter().zip(bottles.iter()) {
        push_slot(&mut v, *rect, *view, aspect, false);
    }
    // Rótulos curtos sob combustível e garrafas.
    push_text(&mut v, "PÓ DE BLAZE", layout.fuel.0, layout.fuel.1 - 0.012, 0.0075, aspect, [0.85, 0.80, 0.70, 0.95]);
    push_text(
        &mut v,
        &format!("CARGAS: {fuel_charges}"),
        layout.fuel.0,
        layout.fuel.1 - 0.042,
        0.0075,
        aspect,
        [0.98, 0.72, 0.30, 0.95],
    );
    // Progresso: trilho vertical + preenchimento de baixo para cima.
    let pr = layout.progress;
    push_quad(&mut v, pr.0, pr.1, pr.2, pr.3, [0.16, 0.17, 0.20, 0.95]);
    let fill_h = (pr.3 - pr.1) * progress_fraction.clamp(0.0, 1.0);
    if fill_h > 0.0 {
        push_quad(&mut v, pr.0, pr.1, pr.2, pr.1 + fill_h, [0.72, 0.42, 0.98, 1.0]);
    }
    if !status.is_empty() {
        push_text_fitted(
            &mut v,
            status,
            layout.bottles[0].0,
            layout.bottles[0].1 - 0.012,
            0.008,
            p.2 - layout.bottles[0].0 - 0.02 / aspect,
            aspect,
            [0.85, 0.92, 0.88, 0.95],
        );
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

/// Um efeito ativo para desenhar no canto da tela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectView {
    pub color: [f32; 3],
    pub amplifier: u8,
    pub remaining_secs: f32,
    pub name: &'static str,
}

// Símbolos 9x9 dos efeitos (branco com contorno sobre a cor do
// efeito): coração, raio, escudo, olho, gota, estrela, cruz.
const EFFECT_HEART: [&str; 9] = [
    ".KKK.KKK.",
    "KWWKKKWWK",
    "KWWWWWWWK",
    "KWWWWWWWK",
    ".KWWWWWK.",
    ".KWWWWWK.",
    "..KWWWK..",
    "...KWK...",
    "....K....",
];
const EFFECT_BOLT: [&str; 9] = [
    "....KKKK.",
    "...KWWWK.",
    "..KWWK...",
    ".KWWKKK..",
    "KWWWWWWK.",
    ".KKKWWK..",
    "...KWWK..",
    "..KWWK...",
    "..KK.....",
];
const EFFECT_SHIELD: [&str; 9] = [
    ".KKKKKKK.",
    "KWWWWWWWK",
    "KWWKKKWWK",
    "KWKWWKWWK",
    "KWKWWKWWK",
    ".KWKWKWK.",
    ".KWWWWWK.",
    "..KWWWK..",
    "...KKK...",
];
const EFFECT_EYE: [&str; 9] = [
    "...KKK...",
    ".KKWWWKK.",
    "KWWKKKWWK",
    "KWKWWKWWK",
    "KWWKKKWWK",
    ".KKWWWKK.",
    "...KKK...",
    ".........",
    ".........",
];
const EFFECT_DROP: [&str; 9] = [
    "....K....",
    "...KWK...",
    "...KWK...",
    "..KWWWK..",
    ".KWWWWWK.",
    ".KWWWWWK.",
    "KWWWWWWWK",
    ".KWWWWWK.",
    "..KKKKK..",
];
const EFFECT_STAR: [&str; 9] = [
    "....K....",
    "...KWK...",
    "...KWK...",
    "KKKWWWWKK",
    ".KWWWWWK.",
    "..KWWWK..",
    ".KWWKWWK.",
    "KWK...KWK",
    "KK.....KK",
];
const EFFECT_CROSS: [&str; 9] = [
    "...KKK...",
    "...KWK...",
    "...KWK...",
    ".KKKWWKKK",
    ".KWWWWWWK",
    ".KKKWWKKK",
    "...KWK...",
    "...KWK...",
    "...KKK...",
];

/// Símbolo pelo nome do efeito (nomes do registro de poções).
fn effect_symbol(name: &str) -> &'static [&'static str; 9] {
    let n = name;
    if n.contains("cura") || n.contains("regener") {
        &EFFECT_HEART
    } else if n.contains("forca") || n.contains("velocidade") || n.contains("salto") {
        &EFFECT_BOLT
    } else if n.contains("resistencia") || n.contains("protecao") {
        &EFFECT_SHIELD
    } else if n.contains("visao") {
        &EFFECT_EYE
    } else if n.contains("respiracao") || n.contains("agua") {
        &EFFECT_DROP
    } else if n.contains("veneno") || n.contains("fraqueza") || n.contains("lentidao") || n.contains("dano") {
        &EFFECT_CROSS
    } else {
        &EFFECT_STAR
    }
}

/// Ícones de efeitos ativos no canto superior direito: moldura
/// bevel com gradiente da cor do efeito, símbolo pixel-art, nome,
/// nível (II/IV) e tempo restante m:ss. Pisca quando faltam menos
/// de 10 s (quem chama passa o relógio em `blink_on`).
pub fn build_effect_hud(aspect: f32, effects: &[EffectView], blink_on: bool) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    let icon_h = 0.085;
    let icon_w = icon_h / aspect;
    let gap = 0.012;
    let right = 0.985;
    for (i, effect) in effects.iter().take(8).enumerate() {
        let y1 = 0.985 - i as f32 * (icon_h + gap);
        let y0 = y1 - icon_h;
        let x1 = right;
        let x0 = x1 - icon_w;
        let expiring = effect.remaining_secs < 10.0;
        let alpha = if expiring && !blink_on { 0.35 } else { 0.95 };
        let base = [effect.color[0], effect.color[1], effect.color[2], alpha];
        // Moldura escura + bevel + fundo em gradiente da cor.
        push_quad(&mut v, x0 - 0.004 / aspect, y0 - 0.004, x1 + 0.004 / aspect, y1 + 0.004, [0.04, 0.04, 0.07, 0.85 * alpha]);
        let bands = 4;
        for b in 0..bands {
            let t0 = b as f32 / bands as f32;
            let t1 = (b + 1) as f32 / bands as f32;
            let factor = 0.55 + 0.55 * (t0 + t1) / 2.0;
            push_quad(&mut v, x0, y0 + icon_h * t0, x1, y0 + icon_h * t1, shade(base, factor));
        }
        let bevel_y = icon_h * 0.05;
        let bevel_x = icon_w * 0.05;
        push_quad(&mut v, x0, y1 - bevel_y, x1, y1, [1.0, 1.0, 1.0, 0.35 * alpha]);
        push_quad(&mut v, x0, y0, x0 + bevel_x, y1, [1.0, 1.0, 1.0, 0.22 * alpha]);
        push_quad(&mut v, x0, y0, x1, y0 + bevel_y, [0.0, 0.0, 0.0, 0.45 * alpha]);
        push_quad(&mut v, x1 - bevel_x, y0, x1, y1, [0.0, 0.0, 0.0, 0.35 * alpha]);
        // Símbolo central (branco/contorno sobre a cor).
        let inset_x = icon_w * 0.16;
        let inset_y = icon_h * 0.16;
        push_pattern(
            &mut v,
            effect_symbol(effect.name),
            (x0 + inset_x, y0 + inset_y, x1 - inset_x, y1 - inset_y),
            [1.0, 1.0, 1.0, alpha],
            [1.0, 1.0, 1.0, alpha],
            1.0,
        );
        // Pontinhos do amplificador no canto inferior do ícone.
        for p in 0..=effect.amplifier.min(3) {
            let px = x0 + icon_w * (0.14 + 0.16 * p as f32);
            let s = icon_h * 0.045;
            push_quad(&mut v, px, y0 + icon_h * 0.08, px + s / aspect, y0 + icon_h * 0.08 + s, [1.0, 0.92, 0.45, alpha]);
        }
        // Nome + nível à esquerda do ícone, tempo embaixo do nome.
        let level = match effect.amplifier {
            0 => "",
            1 => " II",
            3 => " IV",
            _ => " III",
        };
        let label = format!("{}{}", effect.name.to_uppercase(), level);
        let px_h = 0.008;
        let label_w = text_width(&label, px_h, aspect);
        push_text(&mut v, &label, x0 - label_w - 0.012 / aspect, y1 - 0.008, px_h, aspect, [0.95, 0.95, 0.98, alpha]);
        let secs = effect.remaining_secs.ceil().max(0.0) as u32;
        let timer = format!("{}:{:02}", secs / 60, secs % 60);
        let timer_w = text_width(&timer, px_h, aspect);
        push_text(&mut v, &timer, x0 - timer_w - 0.012 / aspect, y1 - 0.052, px_h, aspect, [0.85, 0.88, 0.92, alpha]);
    }
    v
}

// ---- tela do baú (geometria e clique puros) ----

#[derive(Clone, Debug, PartialEq)]
pub struct ChestLayout {
    pub chest: [Rect; 54],
    pub chest_len: usize,
    pub inventory: [Rect; 36],
    pub panel: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestHit {
    Chest(usize),
    Inventory(usize),
}

/// Layout do baú: 9x3 do baú em cima, inventário embaixo igual às
/// outras telas.
pub fn chest_layout(aspect: f32) -> ChestLayout {
    chest_layout_sized(aspect,false)
}

pub fn chest_layout_sized(aspect: f32, double: bool) -> ChestLayout {
    let aspect = aspect.max(0.1);
    let slot_h = if double { 0.090 } else { 0.105 };
    let rows=if double {6}else{3};
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let chest_h = rows as f32 * slot_h + (rows-1) as f32 * gap_y;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = chest_h + 0.05 + inv_h;
    let top = total_h / 2.0;

    let mut chest = [(0.0, 0.0, 0.0, 0.0); 54];
    for row in 0..rows {
        for col in 0..9 {
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = top - row as f32 * (slot_h + gap_y);
            chest[row * 9 + col] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    let inv_top = top - chest_h - 0.05;
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for col in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + col } else { col };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    ChestLayout { chest, chest_len: rows*9, inventory, panel }
}

pub fn java_chest_layout(width:u32,height:u32,double:bool)->ChestLayout {
    let (width,height)=(width.max(1),height.max(1));
    let rows=if double {6} else {3};
    let panel_h=114.+18.*rows as f32;
    let scale=((width/320).min(height/240).max(1) as f32)
        .min(width as f32/176.).min(height as f32/panel_h);
    let (dx,dy)=(2.*scale/width as f32,2.*scale/height as f32);
    let rect=|x,y,w,h| ((x-88.)*dx,(panel_h*0.5-y-h)*dy,(x+w-88.)*dx,(panel_h*0.5-y)*dy);
    let slot=|x,y| rect(x,y,16.,16.);
    ChestLayout {
        chest:std::array::from_fn(|i| if i<rows*9 {
            slot(8.+(i%9) as f32*18.,18.+(i/9) as f32*18.)
        } else { (0.,0.,0.,0.) }),
        chest_len:rows*9,
        inventory:std::array::from_fn(|i| {
            let y=if i<9 { 89. } else { 31.+((i-9)/9) as f32*18. };
            slot(8.+(i%9) as f32*18.,18.*rows as f32+y)
        }),
        panel:rect(0.,0.,176.,panel_h),
    }
}

/// Grade do funil físico. As áreas de clique são as mesmas com
/// o painel do Java local ou com a interface procedural.
pub(crate) fn java_hopper_layout(width:u32,height:u32)->ChestLayout {
    let (width,height)=(width.max(1),height.max(1));
    let panel_h=133.;
    let scale=((width/320).min(height/240).max(1) as f32)
        .min(width as f32/176.).min(height as f32/panel_h);
    let (dx,dy)=(2.*scale/width as f32,2.*scale/height as f32);
    let rect=|x,y,w,h| ((x-88.)*dx,(panel_h*0.5-y-h)*dy,(x+w-88.)*dx,(panel_h*0.5-y)*dy);
    let slot=|x,y|rect(x,y,16.,16.);
    ChestLayout {
        chest:std::array::from_fn(|i|if i<5 {slot(44.+18.*i as f32,20.)} else {(0.,0.,0.,0.)}),
        chest_len:5,
        inventory:std::array::from_fn(|i| {
            let y=if i<9 {109.} else {51.+((i-9)/9) as f32*18.};
            slot(8.+(i%9) as f32*18.,y)
        }),
        panel:rect(0.,0.,176.,panel_h),
    }
}

pub(crate) fn dispenser_layout(width:u32,height:u32)->ChestLayout{
    let (w,h)=(width.max(1),height.max(1));let panel_h=166.;
    let scale=((w/320).min(h/240).max(1)as f32).min(w as f32/176.).min(h as f32/panel_h);
    let (dx,dy)=(2.*scale/w as f32,2.*scale/h as f32);
    let rect=|x,y,w,h|((x-88.)*dx,(panel_h*0.5-y-h)*dy,(x+w-88.)*dx,(panel_h*0.5-y)*dy);
    let slot=|x,y|rect(x,y,16.,16.);
    ChestLayout{chest:std::array::from_fn(|i|if i<9{slot(62.+(i%3)as f32*18.,17.+(i/3)as f32*18.)}else{(0.,0.,0.,0.)}),
        chest_len:9,inventory:std::array::from_fn(|i|slot(8.+(i%9)as f32*18.,if i<9{142.}else{84.+((i-9)/9)as f32*18.})),panel:rect(0.,0.,176.,panel_h)}
}
pub fn build_java_chest_ui(
    aspect:f32,layout:&ChestLayout,chest:&[SlotView],inventory:&[SlotView;36],cursor:Option<SlotView>,
    mouse:(f32,f32),pack:&crate::texpack::TexturePack,
)->Option<Vec<HudVertex>> {
    let title=if layout.chest_len>27 {"Baú grande"} else {"Baú"};
    build_java_named_chest_ui(aspect,layout,chest,inventory,cursor,mouse,pack,title)
}

pub(crate) fn build_java_named_chest_ui(
    aspect:f32,layout:&ChestLayout,chest:&[SlotView],inventory:&[SlotView;36],cursor:Option<SlotView>,
    mouse:(f32,f32),pack:&crate::texpack::TexturePack,title:&str,
)->Option<Vec<HudVertex>> {
    let art=if layout.chest_len==9 {pack.hud().dispenser_panel.as_ref()}else if layout.chest_len==5 {pack.hud().hopper_panel.as_ref()}
        else {pack.hud().chest_panels[usize::from(layout.chest_len>27)].as_ref()}?;
    let mut v=Vec::with_capacity(art.rects.len()*6+2048);
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v,layout.panel,art);
    let font=&pack.hud().inventory_font;
    let h=art.height as f32;
    push_java_panel_label(&mut v,layout.panel,aspect,font,title,[8.,6.],h);
    push_java_panel_label(&mut v,layout.panel,aspect,font,"Inventário",[8.,h-94.],h);
    let mut hovered=None;
    for (&rect,&view) in layout.chest[..layout.chest_len].iter().zip(chest)
        .chain(layout.inventory.iter().zip(inventory))
    {
        push_java_inventory_item(&mut v,rect,view,aspect,pack);
        if contains_slot(rect,mouse) {
            hovered=Some(view);
            push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.40]);
        }
    }
    if let Some(view)=cursor {
        let slot=layout.inventory[0];
        let (w,h)=((slot.2-slot.0)*0.5,(slot.3-slot.1)*0.5);
        push_java_inventory_item(&mut v,(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h),view,aspect,pack);
    }
    if cursor.is_none() {
        if let Some(view)=hovered { push_java_item_tooltip(&mut v,layout.panel,h,mouse,view,pack,aspect); }
    }
    Some(v)
}

pub fn chest_hit_test(layout: &ChestLayout, mouse_ndc: (f32, f32)) -> Option<ChestHit> {
    let inside = |r: &Rect| {
        mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
    };
    for (i, rect) in layout.chest[..layout.chest_len].iter().enumerate() {
        if inside(rect) {
            return Some(ChestHit::Chest(i));
        }
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside(rect) {
            return Some(ChestHit::Inventory(i));
        }
    }
    None
}

/// Tela do baú aberta: painel, slots do baú e do inventário, cursor.
pub fn build_chest_ui(
    aspect: f32,
    layout: &ChestLayout,
    chest: &[SlotView],
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    for (i, rect) in layout.chest[..layout.chest_len].iter().enumerate() {
        push_slot(&mut v, *rect, chest[i], aspect, false);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

// ---- fonte bitmap 5x11 própria (menus, HUD, debug) ----
//
// Grade de 5 colunas por 11 linhas, desenhada por código (nenhum asset
// de fonte de terceiros): linhas 0-1 são o acento, 2-8 a altura das
// maiúsculas (7 linhas), 4-8 a altura-x das minúsculas e 9-10 os
// descendentes (g, j, p, q, y) e a cedilha. Tem maiúsculas,
// minúsculas, dígitos, pontuação e os acentos do português.
//
// Convenção de tamanho (compatível com a fonte 3x5 antiga): `px_h` é
// a escala nominal do texto — a altura das maiúsculas é `5 * px_h` e
// cada pixel da grade mede `5 * px_h / 7` de altura. `top_y` é o topo
// das maiúsculas; acentos desenham um pouco acima e descendentes um
// pouco abaixo da caixa nominal, como numa fonte de verdade.

/// Acento sobreposto ao glifo base (linhas 0-1, ou 9-10 na cedilha).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Accent {
    Acute,
    Grave,
    Circumflex,
    Tilde,
    Diaeresis,
    Cedilla,
}

impl Accent {
    /// Duas linhas de 5 colunas do acento.
    fn rows(self) -> [&'static str; 2] {
        match self {
            Accent::Acute => ["...##", "..##."],
            Accent::Grave => ["##...", ".##.."],
            Accent::Circumflex => ["..#..", ".#.#."],
            Accent::Tilde => ["..##.", ".##.."],
            Accent::Diaeresis => [".....", ".#.#."],
            Accent::Cedilla => ["..##.", ".##.."],
        }
    }
}

/// Monta a grade 5x11 a partir das 7 linhas das maiúsculas (linhas 2-8).
const fn cap(rows: [&'static str; 7]) -> [&'static str; 11] {
    [
        ".....", ".....", rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6],
        ".....", ".....",
    ]
}

/// Monta a grade 5x11 a partir das linhas 2-10 (minúsculas/pontuação).
const fn low(rows: [&'static str; 9]) -> [&'static str; 11] {
    [
        ".....", ".....", rows[0], rows[1], rows[2], rows[3], rows[4], rows[5], rows[6],
        rows[7], rows[8],
    ]
}

const BLANK: [&str; 11] = ["....."; 11];

/// Glifo 5x11 de um caractere + acento opcional. Caractere desconhecido
/// vira espaço.
fn glyph(ch: char) -> ([&'static str; 11], Option<Accent>) {
    use Accent::*;
    let (rows, accent) = match ch {
        'A' => (cap([".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]), None),
        'B' => (cap(["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."]), None),
        'C' => (cap([".####", "#....", "#....", "#....", "#....", "#....", ".####"]), None),
        'D' => (cap(["###..", "#..#.", "#...#", "#...#", "#...#", "#..#.", "###.."]), None),
        'E' => (cap(["#####", "#....", "#....", "####.", "#....", "#....", "#####"]), None),
        'F' => (cap(["#####", "#....", "#....", "####.", "#....", "#....", "#...."]), None),
        'G' => (cap([".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."]), None),
        'H' => (cap(["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]), None),
        'I' => (cap([".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."]), None),
        'J' => (cap(["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."]), None),
        'K' => (cap(["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]), None),
        'L' => (cap(["#....", "#....", "#....", "#....", "#....", "#....", "#####"]), None),
        'M' => (cap(["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]), None),
        'N' => (cap(["#...#", "##..#", "##..#", "#.#.#", "#..##", "#..##", "#...#"]), None),
        'O' => (cap([".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]), None),
        'P' => (cap(["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]), None),
        'Q' => (cap([".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]), None),
        'R' => (cap(["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]), None),
        'S' => (cap([".####", "#....", "#....", ".###.", "....#", "....#", "####."]), None),
        'T' => (cap(["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]), None),
        'U' => (cap(["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]), None),
        'V' => (cap(["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."]), None),
        'W' => (cap(["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"]), None),
        'X' => (cap(["#...#", ".#.#.", "..#..", "..#..", "..#..", ".#.#.", "#...#"]), None),
        'Y' => (cap(["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."]), None),
        'Z' => (cap(["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"]), None),
        'a' => (low([".....", ".....", ".###.", "....#", ".####", "#...#", ".####", ".....", "....."]), None),
        'b' => (low(["#....", "#....", "####.", "#...#", "#...#", "#...#", "####.", ".....", "....."]), None),
        'c' => (low([".....", ".....", ".####", "#....", "#....", "#....", ".####", ".....", "....."]), None),
        'd' => (low(["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####", ".....", "....."]), None),
        'e' => (low([".....", ".....", ".###.", "#...#", "#####", "#....", ".###.", ".....", "....."]), None),
        'f' => (low(["..##.", ".#...", "#####", ".#...", ".#...", ".#...", ".#...", ".....", "....."]), None),
        'g' => (low([".....", ".....", ".####", "#...#", "#...#", ".####", "....#", "....#", ".###."]), None),
        'h' => (low(["#....", "#....", "####.", "#...#", "#...#", "#...#", "#...#", ".....", "....."]), None),
        'i' => (low(["..#..", ".....", ".##..", "..#..", "..#..", "..#..", ".###.", ".....", "....."]), None),
        'j' => (low(["...#.", ".....", "..##.", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."]), None),
        'k' => (low(["#....", "#....", "#..#.", "#.#..", "##...", "#.#..", "#..#.", ".....", "....."]), None),
        'l' => (low([".##..", "..#..", "..#..", "..#..", "..#..", "..#..", ".###.", ".....", "....."]), None),
        'm' => (low([".....", ".....", "##.#.", "#.#.#", "#.#.#", "#.#.#", "#.#.#", ".....", "....."]), None),
        'n' => (low([".....", ".....", "####.", "#...#", "#...#", "#...#", "#...#", ".....", "....."]), None),
        'o' => (low([".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###.", ".....", "....."]), None),
        'p' => (low([".....", ".....", "####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]), None),
        'q' => (low([".....", ".....", ".####", "#...#", "#...#", ".####", "....#", "....#", "....#"]), None),
        'r' => (low([".....", ".....", "#.##.", "##..#", "#....", "#....", "#....", ".....", "....."]), None),
        's' => (low([".....", ".....", ".####", "#....", ".###.", "....#", "####.", ".....", "....."]), None),
        't' => (low([".#...", ".#...", "#####", ".#...", ".#...", ".#..#", "..##.", ".....", "....."]), None),
        'u' => (low([".....", ".....", "#...#", "#...#", "#...#", "#..##", ".##.#", ".....", "....."]), None),
        'v' => (low([".....", ".....", "#...#", "#...#", "#...#", ".#.#.", "..#..", ".....", "....."]), None),
        'w' => (low([".....", ".....", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#.", ".....", "....."]), None),
        'x' => (low([".....", ".....", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", ".....", "....."]), None),
        'y' => (low([".....", ".....", "#...#", "#...#", ".#.#.", "..#..", "..#..", ".#...", "#...."]), None),
        'z' => (low([".....", ".....", "#####", "...#.", "..#..", ".#...", "#####", ".....", "....."]), None),
        '0' => (cap([".###.", "#..##", "#.#.#", "##..#", "#...#", "#...#", ".###."]), None),
        '1' => (cap(["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."]), None),
        '2' => (cap([".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"]), None),
        '3' => (cap([".###.", "#...#", "....#", "..##.", "....#", "#...#", ".###."]), None),
        '4' => (cap(["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."]), None),
        '5' => (cap(["#####", "#....", "####.", "....#", "....#", "#...#", ".###."]), None),
        '6' => (cap([".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."]), None),
        '7' => (cap(["#####", "....#", "...#.", "..#..", "..#..", "..#..", "..#.."]), None),
        '8' => (cap([".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]), None),
        '9' => (cap([".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."]), None),
        '.' => (low([".....", ".....", ".....", ".....", ".....", ".....", ".##..", ".....", "....."]), None),
        ',' => (low([".....", ".....", ".....", ".....", ".....", ".##..", "..#..", ".#...", "....."]), None),
        ':' => (low([".....", ".....", ".##..", ".....", ".....", ".##..", ".....", ".....", "....."]), None),
        ';' => (low([".....", ".....", ".##..", ".....", ".....", ".##..", "..#..", ".#...", "....."]), None),
        '!' => (low(["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#..", ".....", "....."]), None),
        '?' => (low([".###.", "#...#", "....#", "..##.", "..#..", ".....", "..#..", ".....", "....."]), None),
        '-' | '–' | '—' => (low([".....", ".....", ".....", "#####", ".....", ".....", ".....", ".....", "....."]), None),
        '+' => (low([".....", "..#..", "..#..", "#####", "..#..", "..#..", ".....", ".....", "....."]), None),
        '/' => (low(["....#", "....#", "...#.", "..#..", ".#...", "#....", "#....", ".....", "....."]), None),
        '\\' => (low(["#....", "#....", ".#...", "..#..", "...#.", "....#", "....#", ".....", "....."]), None),
        '(' => (low(["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#.", ".....", "....."]), None),
        ')' => (low([".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#...", ".....", "....."]), None),
        '[' => (low(["..###", "..#..", "..#..", "..#..", "..#..", "..#..", "..###", ".....", "....."]), None),
        ']' => (low(["###..", "..#..", "..#..", "..#..", "..#..", "..#..", "###..", ".....", "....."]), None),
        '%' => (cap(["##..#", "##.#.", "...#.", "..#..", ".#...", ".#.#.", "#..##"]), None),
        '=' => (low([".....", ".....", "#####", ".....", "#####", ".....", ".....", ".....", "....."]), None),
        '<' => (low(["...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#.", ".....", "....."]), None),
        '>' => (low([".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#...", ".....", "....."]), None),
        '\'' => (low(["..#..", "..#..", ".#...", ".....", ".....", ".....", ".....", ".....", "....."]), None),
        '"' => (low([".#.#.", ".#.#.", ".#.#.", ".....", ".....", ".....", ".....", ".....", "....."]), None),
        '_' => (low([".....", ".....", ".....", ".....", ".....", ".....", "#####", ".....", "....."]), None),
        '*' => (low([".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", ".....", ".....", "....."]), None),
        '#' => (cap([".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#."]), None),
        '@' => (cap([".###.", "#...#", "#.###", "#.#.#", "#.##.", "#....", ".###."]), None),
        '&' => (cap([".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"]), None),
        '$' => (cap(["..#..", ".####", "#.#..", ".###.", "..#.#", "####.", "..#.."]), None),
        '°' => (low([".##..", "#..#.", ".##..", ".....", ".....", ".....", ".....", ".....", "....."]), None),
        '•' => (low([".....", ".....", ".....", ".##..", ".##..", ".....", ".....", ".....", "....."]), None),
        '×' => (low([".....", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", ".....", ".....", "....."]), None),
        // Acentos do português: glifo base + acento sobreposto.
        'Á' => (glyph('A').0, Some(Acute)),
        'À' => (glyph('A').0, Some(Grave)),
        'Â' => (glyph('A').0, Some(Circumflex)),
        'Ã' => (glyph('A').0, Some(Tilde)),
        'Ä' => (glyph('A').0, Some(Diaeresis)),
        'É' => (glyph('E').0, Some(Acute)),
        'Ê' => (glyph('E').0, Some(Circumflex)),
        'Í' => (glyph('I').0, Some(Acute)),
        'Ó' => (glyph('O').0, Some(Acute)),
        'Ô' => (glyph('O').0, Some(Circumflex)),
        'Õ' => (glyph('O').0, Some(Tilde)),
        'Ö' => (glyph('O').0, Some(Diaeresis)),
        'Ú' => (glyph('U').0, Some(Acute)),
        'Ü' => (glyph('U').0, Some(Diaeresis)),
        'Ç' => (glyph('C').0, Some(Cedilla)),
        'Ñ' => (glyph('N').0, Some(Tilde)),
        'á' => (glyph('a').0, Some(Acute)),
        'à' => (glyph('a').0, Some(Grave)),
        'â' => (glyph('a').0, Some(Circumflex)),
        'ã' => (glyph('a').0, Some(Tilde)),
        'ä' => (glyph('a').0, Some(Diaeresis)),
        'é' => (glyph('e').0, Some(Acute)),
        'ê' => (glyph('e').0, Some(Circumflex)),
        'í' => (low([".....", ".....", ".##..", "..#..", "..#..", "..#..", ".###.", ".....", "....."]), Some(Acute)),
        'ó' => (glyph('o').0, Some(Acute)),
        'ô' => (glyph('o').0, Some(Circumflex)),
        'õ' => (glyph('o').0, Some(Tilde)),
        'ö' => (glyph('o').0, Some(Diaeresis)),
        'ú' => (glyph('u').0, Some(Acute)),
        'ü' => (glyph('u').0, Some(Diaeresis)),
        'ç' => (glyph('c').0, Some(Cedilla)),
        'ñ' => (glyph('n').0, Some(Tilde)),
        _ => (BLANK, None),
    };
    (rows, accent)
}

/// O caractere tem desenho na fonte? (espaço e desconhecido: não)
pub fn glyph_has_ink(ch: char) -> bool {
    let (rows, accent) = glyph(ch);
    accent.is_some() || rows.iter().any(|row| row.contains('#'))
}

/// Avanço de um caractere em unidades de `px_h` (6 pixels de grade,
/// cada um com `5/7` de `px_h` de altura): 30/7 ≈ 4,286.
pub const TEXT_CHAR_PIXELS: f32 = 30.0 / 7.0;

/// Altura nominal do texto (maiúsculas) para um `px_h`.
pub fn text_height(px_h: f32) -> f32 {
    5.0 * px_h
}

/// Altura de um pixel da grade 5x11 para um `px_h`.
fn font_pixel_h(px_h: f32) -> f32 {
    5.0 * px_h / 7.0
}

/// Largura de um texto em NDC, para centralizar/alinhar sem chutar.
/// Conta caracteres (não bytes): acento ocupa um avanço só.
pub fn text_width(text: &str, px_h: f32, aspect: f32) -> f32 {
    text.chars().count() as f32 * TEXT_CHAR_PIXELS * px_h / aspect.max(0.1)
}

/// Caixa completa do texto desenhado por `push_text` em
/// `(x, top_y)`: `(x0, y0, x1, y1)` incluindo acento acima e
/// descendente abaixo da caixa nominal. Para testes de layout.
pub fn text_rect(text: &str, x: f32, top_y: f32, px_h: f32, aspect: f32) -> (f32, f32, f32, f32) {
    let fp = font_pixel_h(px_h);
    (
        x,
        top_y - 5.0 * px_h - 2.0 * fp,
        x + text_width(text, px_h, aspect),
        top_y + 2.0 * fp,
    )
}

/// Maior `px_h` (até `px_h_max`) com que `text` cabe em `max_width`
/// NDC. É a garantia anti-sobreposição: em vez de estourar a caixa,
/// a fonte encolhe.
pub fn fit_px_h(text: &str, max_width: f32, px_h_max: f32, aspect: f32) -> f32 {
    let natural = text_width(text, px_h_max, aspect);
    if natural <= max_width || natural <= 0.0 {
        px_h_max
    } else {
        (px_h_max * max_width / natural).max(0.0)
    }
}

fn push_glyph_rows(
    verts: &mut Vec<HudVertex>,
    rows: &[&str],
    first_row: usize,
    x: f32,
    top_y: f32,
    fp_h: f32,
    fp_w: f32,
    color: [f32; 4],
) {
    for (i, line) in rows.iter().enumerate() {
        let row = first_row + i;
        // Linha 2 é o topo das maiúsculas (`top_y`); linhas acima
        // (acento) sobem, abaixo descem.
        let y1 = top_y - (row as f32 - 2.0) * fp_h;
        // As linhas do glifo são máscaras ASCII, não o texto do jogador.
        let chars = line.as_bytes();
        let mut col = 0;
        while col < chars.len() {
            if chars[col] != b'#' {
                col += 1;
                continue;
            }
            let start = col;
            while col < chars.len() && chars[col] == b'#' {
                col += 1;
            }
            let x0 = x + start as f32 * fp_w;
            push_quad(verts, x0, y1 - fp_h, x + col as f32 * fp_w, y1, color);
        }
    }
}

fn push_text_pass(
    verts: &mut Vec<HudVertex>,
    text: &str,
    x: f32,
    top_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    let fp_h = font_pixel_h(px_h);
    let fp_w = fp_h / aspect.max(0.1);
    let mut cx = x;
    for ch in text.chars() {
        let (rows, accent) = glyph(ch);
        push_glyph_rows(verts, &rows, 0, cx, top_y, fp_h, fp_w, color);
        if let Some(accent) = accent {
            let first_row = if accent == Accent::Cedilla { 9 } else { 0 };
            push_glyph_rows(verts, &accent.rows(), first_row, cx, top_y, fp_h, fp_w, color);
        }
        cx += 6.0 * fp_w;
    }
}

/// Desenha texto a partir do canto superior esquerdo (`x`, `top_y` em
/// NDC; `top_y` é o topo das maiúsculas). Com sombra sutil deslocada
/// de um pixel da grade, para ler bem sobre o mundo/panorama.
pub fn push_text(
    verts: &mut Vec<HudVertex>,
    text: &str,
    x: f32,
    top_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    if text.is_empty() || px_h <= 0.0 {
        return;
    }
    let fp_h = font_pixel_h(px_h);
    let fp_w = fp_h / aspect.max(0.1);
    let shadow = [0.0, 0.0, 0.0, 0.55 * color[3]];
    push_text_pass(verts, text, x + fp_w, top_y - fp_h, px_h, aspect, shadow);
    push_text_pass(verts, text, x, top_y, px_h, aspect, color);
}

/// Texto centralizado horizontalmente em `center_x`; `top_y` é o topo
/// das maiúsculas, como em `push_text`.
pub fn push_text_centered(
    verts: &mut Vec<HudVertex>,
    text: &str,
    center_x: f32,
    top_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    let x = center_x - text_width(text, px_h, aspect) / 2.0;
    push_text(verts, text, x, top_y, px_h, aspect, color);
}

/// Texto à esquerda que encolhe para caber em `max_width` NDC.
/// Devolve o `px_h` usado.
pub fn push_text_fitted(
    verts: &mut Vec<HudVertex>,
    text: &str,
    x: f32,
    top_y: f32,
    px_h_max: f32,
    max_width: f32,
    aspect: f32,
    color: [f32; 4],
) -> f32 {
    let px_h = fit_px_h(text, max_width, px_h_max, aspect);
    push_text(verts, text, x, top_y, px_h, aspect, color);
    px_h
}

/// Texto centrado que encolhe para caber em `max_width` NDC.
/// Devolve o `px_h` usado.
pub fn push_text_centered_fitted(
    verts: &mut Vec<HudVertex>,
    text: &str,
    center_x: f32,
    top_y: f32,
    px_h_max: f32,
    max_width: f32,
    aspect: f32,
    color: [f32; 4],
) -> f32 {
    let px_h = fit_px_h(text, max_width, px_h_max, aspect);
    push_text_centered(verts, text, center_x, top_y, px_h, aspect, color);
    px_h
}

/// Local record title, transient HUD text. The caller owns the timer;
/// no translation lookup or formatting occurs in the draw loop.
#[cfg(feature="experimental-jukebox-audio")]
pub fn push_record_notice(v:&mut Vec<HudVertex>,label:&str,aspect:f32,alpha:f32){
    if let Some(font)=crate::texpack::hud_sprites().map(|s|&s.inventory_font){
        if let Some(w)=inventory_font_width(label,font){
            let py=0.00575_f32;let px=(py/aspect.max(0.1)).min(1.6/w.max(1.));
            let left=-w*px/2.;
            push_inventory_font(v,label,(left+px,-0.65-py),(px,py),[0.12,0.12,0.12,alpha],font);
            push_inventory_font(v,label,(left,-0.65),(px,py),[1.,1.,1.,alpha],font);
            return;
        }
    }
    push_text_centered_fitted(v,label,0.,-0.65,0.010,1.6,aspect,[1.,1.,1.,alpha]);
}

/// Barra do chefe (dragão do vazio) no topo da tela: nome + vida.
/// Geometria pura, mesmo pipeline do HUD.
pub fn build_boss_bar(aspect: f32, name: &str, health_fraction: f32) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(1024);
    let bar_w = 0.72 / aspect;
    let x0 = -bar_w / 2.0;
    let y1 = 0.90;
    let bar_h = 0.022;
    // Nome centralizado acima da barra (fonte 5x11 própria).
    push_text_centered_fitted(&mut v, name, 0.0, y1 + 0.075, 0.012, 1.6, aspect, [0.92, 0.88, 1.0, 0.98]);
    push_quad(&mut v, x0 - 0.004 / aspect, y1 - bar_h - 0.004, x0 + bar_w + 0.004 / aspect, y1 + 0.004, [0.05, 0.03, 0.10, 0.85]);
    push_quad(&mut v, x0, y1 - bar_h, x0 + bar_w, y1, [0.22, 0.10, 0.30, 0.90]);
    let fill = bar_w * health_fraction.clamp(0.0, 1.0);
    if fill > 0.0 {
        push_quad(&mut v, x0, y1 - bar_h, x0 + fill, y1, [0.78, 0.30, 0.95, 0.98]);
    }
    v
}

/// Painel da tela de debug (F3): fundo escuro translúcido no canto
/// superior esquerdo + linhas de texto por cima. Geometria pura.
pub fn build_debug_overlay(aspect: f32, lines: &[String]) -> Vec<HudVertex> {
    let mut v = Vec::with_capacity(8192);
    append_debug_overlay(&mut v, aspect, lines);
    v
}

/// Acrescenta o F3 no fim da malha de HUD sem criar outro buffer de vértices.
pub fn append_debug_overlay(v: &mut Vec<HudVertex>, aspect: f32, lines: &[String]) {
    let aspect = aspect.max(0.1);
    let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    push_debug_background(v, aspect, max_chars, lines.len());
    for (i, line) in lines.iter().enumerate() {
        push_debug_line(v, aspect, i, line);
    }
}

fn push_debug_background(v: &mut Vec<HudVertex>, aspect: f32, max_chars: usize, rows: usize) {
    let px_h = 0.011;
    let px_w = px_h / aspect;
    let line_h = px_h * 8.5;
    let panel_w = max_chars as f32 * TEXT_CHAR_PIXELS * px_w + 0.03 / aspect;
    let panel_h = rows as f32 * line_h + 0.03;
    let x0 = -0.99;
    let y1 = 0.99;
    push_quad(v, x0, y1 - panel_h, x0 + panel_w, y1, [0.02, 0.02, 0.04, 0.72]);
}

fn push_debug_line(v: &mut Vec<HudVertex>, aspect: f32, index: usize, line: &str) {
    let px_h = 0.011;
    let line_h = px_h * 8.5;
    push_text(
        v,
        line,
        -0.99 + 0.015 / aspect,
        0.99 - 0.015 - index as f32 * line_h,
        px_h,
        aspect,
        [0.92, 0.96, 1.0, 0.95],
    );
}

// Only the developer overlay uses this cache; menu and game UI still call
// push_text directly. The baked runs use glyph() as the single font source.
#[derive(Clone, Copy)]
struct DebugGlyphRun {
    row: u8,
    start: u8,
    end: u8,
}

fn debug_glyphs() -> &'static [Box<[DebugGlyphRun]>; 95] {
    static ASCII: std::sync::OnceLock<[Box<[DebugGlyphRun]>; 95]> = std::sync::OnceLock::new();
    ASCII.get_or_init(|| std::array::from_fn(|i| {
        let (rows, accent) = glyph((b' ' + i as u8) as char);
        debug_assert!(accent.is_none());
        let mut runs = Vec::with_capacity(16);
        for (y, mask) in rows.iter().enumerate() {
            let mask = mask.as_bytes();
            let mut x = 0;
            while x < mask.len() {
                if mask[x] != b'#' {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < mask.len() && mask[x] == b'#' {
                    x += 1;
                }
                runs.push(DebugGlyphRun { row: y as u8, start: start as u8, end: x as u8 });
            }
        }
        runs.into_boxed_slice()
    }))
}

fn push_debug_text_pass(
    v: &mut Vec<HudVertex>, text: &str, mut x: f32, top_y: f32,
    fp_h: f32, fp_w: f32, color: [f32; 4],
) {
    let cached = debug_glyphs();
    for ch in text.chars() {
        if (' '..='~').contains(&ch) {
            for run in &cached[ch as usize - b' ' as usize] {
                let y1 = top_y - (run.row as f32 - 2.0) * fp_h;
                let x0 = x + run.start as f32 * fp_w;
                push_quad(v, x0, y1 - fp_h, x + run.end as f32 * fp_w, y1, color);
            }
        } else {
            let (rows, accent) = glyph(ch);
            push_glyph_rows(v, &rows, 0, x, top_y, fp_h, fp_w, color);
            if let Some(accent) = accent {
                let row = if accent == Accent::Cedilla { 9 } else { 0 };
                push_glyph_rows(v, &accent.rows(), row, x, top_y, fp_h, fp_w, color);
            }
        }
        x += 6.0 * fp_w;
    }
}

fn push_debug_line_cached(v: &mut Vec<HudVertex>, aspect: f32, index: usize, line: &str) {
    if line.is_empty() {
        return;
    }
    let px_h = 0.011;
    let line_h = px_h * 8.5;
    let x = -0.99 + 0.015 / aspect;
    let y = 0.99 - 0.015 - index as f32 * line_h;
    let fp_h = font_pixel_h(px_h);
    let fp_w = fp_h / aspect.max(0.1);
    let color = [0.92, 0.96, 1.0, 0.95];
    let shadow = [0.0, 0.0, 0.0, 0.55 * color[3]];
    push_debug_text_pass(v, line, x + fp_w, y - fp_h, fp_h, fp_w, shadow);
    push_debug_text_pass(v, line, x, y, fp_h, fp_w, color);
}

#[derive(Default)]
struct DebugOverlayLine {
    text: String,
    chars: usize,
    vertices: Vec<HudVertex>,
}

/// Cache de geometria por linha, sem atrasar valores ou mudar a ordem
/// de desenho. Linhas de clima, seed e posições mudam menos que o FPS.
#[derive(Default)]
pub struct DebugOverlayCache {
    aspect_bits: u32,
    rows: Vec<DebugOverlayLine>,
}

impl DebugOverlayCache {
    pub fn append(&mut self, v: &mut Vec<HudVertex>, aspect: f32, lines: &[String]) {
        self.append_inner::<true>(v, aspect, lines);
    }

    fn append_inner<const FAST: bool>(&mut self, v: &mut Vec<HudVertex>, aspect: f32, lines: &[String]) {
        let aspect = aspect.max(0.1);
        let resized = self.aspect_bits != aspect.to_bits();
        self.aspect_bits = aspect.to_bits();
        self.rows.resize_with(lines.len(), DebugOverlayLine::default);
        let mut max_chars = 0;
        let mut vertices = 6;
        for (i, (line, row)) in lines.iter().zip(&mut self.rows).enumerate() {
            let changed = row.text != *line;
            if changed {
                row.text.clear();
                row.text.push_str(line);
                row.chars = line.chars().count();
            }
            if resized || changed {
                row.vertices.clear();
                if FAST {
                    push_debug_line_cached(&mut row.vertices, aspect, i, line);
                } else {
                    push_debug_line(&mut row.vertices, aspect, i, line);
                }
            }
            max_chars = max_chars.max(row.chars);
            vertices += row.vertices.len();
        }
        v.reserve(vertices);
        push_debug_background(v, aspect, max_chars, self.rows.len());
        for row in &self.rows {
            v.extend_from_slice(&row.vertices);
        }
    }

    /// Libera a geometria do F3 quando o painel está fechado.
    pub fn clear(&mut self) {
        if !self.rows.is_empty() {
            self.rows = Vec::new();
        }
    }
}

// ---- telas da mesa de encantamento e da bigorna (geometria pura) ----

fn inventory_grid(x_start: f32, inv_top: f32, slot_w: f32, slot_h: f32, gap_x: f32, gap_y: f32) -> [Rect; 36] {
    let mut inventory = [(0.0, 0.0, 0.0, 0.0); 36];
    for row in 0..4 {
        for c in 0..9 {
            let slot = if row < 3 { 9 + row * 9 + c } else { c };
            let extra_gap = if row == 3 { gap_y } else { 0.0 };
            let x0 = x_start + c as f32 * (slot_w + gap_x);
            let y1 = inv_top - row as f32 * (slot_h + gap_y) - extra_gap;
            inventory[slot] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    inventory
}

fn inside_rect(r: &Rect, mouse_ndc: (f32, f32)) -> bool {
    mouse_ndc.0 >= r.0 && mouse_ndc.0 <= r.2 && mouse_ndc.1 >= r.1 && mouse_ndc.1 <= r.3
}

fn push_cursor(verts: &mut Vec<HudVertex>, cursor: Option<SlotView>, mouse_ndc: (f32, f32), aspect: f32) {
    push_cursor_with_icon(verts, cursor, mouse_ndc, aspect, |verts, rect, view| {
        if !view.name.is_some_and(|name| push_own_icon(verts, rect, name)) {
            match view.name.and_then(crate::texpack::item_icon) {
                Some(image) => push_pack_item_icon(verts, rect, image),
                None => push_item_icon(verts, rect, view.icon, view.color, view.accent, view.tile),
            }
        }
    });
}

fn push_cursor_with_icon(
    verts: &mut Vec<HudVertex>, cursor: Option<SlotView>, mouse_ndc: (f32, f32), aspect: f32,
    icon: impl FnOnce(&mut Vec<HudVertex>, Rect, SlotView),
) {
    if let Some(view) = cursor {
        if view.color.is_some() {
            let size_h = 0.085;
            let size_w = size_h / aspect;
            let rect = (
                mouse_ndc.0 - size_w / 2.0,
                mouse_ndc.1 - size_h / 2.0,
                mouse_ndc.0 + size_w / 2.0,
                mouse_ndc.1 + size_h / 2.0,
            );
            icon(verts, rect, view);
            push_number(verts, view.count, rect.2 - 0.002 / aspect, rect.1 + 0.002, 0.0075, aspect, [1.0, 1.0, 1.0, 0.98]);
            push_cooldown_overlay(verts,rect,view);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnchantLayout {
    pub inventory: [Rect; 36],
    pub item: Rect,
    pub lapis: Rect,
    pub options: [Rect; 3],
    pub panel: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnchantHit {
    Inventory(usize),
    Item,
    Lapis,
    Option(usize),
}

/// Mesa: item + lápis à esquerda, 3 opções empilhadas à direita,
/// inventário embaixo.
pub fn enchant_layout(aspect: f32) -> EnchantLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let top_h = 3.0 * slot_h + 2.0 * gap_y;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = top_h + 0.05 + inv_h;
    let top = total_h / 2.0;
    let col = |c: usize| x_start + c as f32 * (slot_w + gap_x);
    let item = (col(1), top - slot_h, col(1) + slot_w, top);
    let lapis = (col(2), top - slot_h, col(2) + slot_w, top);
    let mut options = [(0.0, 0.0, 0.0, 0.0); 3];
    for (i, rect) in options.iter_mut().enumerate() {
        let y1 = top - i as f32 * (slot_h + gap_y);
        *rect = (col(4), y1 - slot_h, col(9) - gap_x, y1);
    }
    let inv_top = top - top_h - 0.05;
    let inventory = inventory_grid(x_start, inv_top, slot_w, slot_h, gap_x, gap_y);
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    EnchantLayout { inventory, item, lapis, options, panel }
}

pub fn java_enchant_layout(width:u32,height:u32) -> EnchantLayout {
    let inv=java_inventory_layout(width,height);
    let p=inv.panel;
    EnchantLayout {
        inventory:inv.inventory, panel:p,
        item:java_panel_rect(p,15.,47.,16.,16.),
        lapis:java_panel_rect(p,35.,47.,16.,16.),
        options:std::array::from_fn(|i| java_panel_rect(p,60.,14.+19.*i as f32,108.,19.)),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_java_enchant_ui(
    aspect:f32, layout:&EnchantLayout, inventory:&[SlotView;36],
    item:SlotView, lapis:SlotView, options:&[Option<EnchantOptionView>;3],
    cursor:Option<SlotView>, mouse:(f32,f32), pack:&crate::texpack::TexturePack,
) -> Option<Vec<HudVertex>> {
    let art=pack.hud();
    let panel=art.enchant_panel.as_ref()?;
    let p=layout.panel;
    let px=(p.2-p.0)/176.;
    let py=(p.3-p.1)/166.;
    let font=&art.inventory_font;
    let mut v=Vec::with_capacity(panel.rects.len()*6+1024);
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v,p,panel);
    push_java_inventory_label(&mut v,p,aspect,font,"Encantar",[8.,6.]);
    push_java_inventory_label(&mut v,p,aspect,font,"Inventário",[8.,73.]);
    let hit=enchant_hit_test(layout,mouse);
    for (i,(&rect,opt)) in layout.options.iter().zip(options).enumerate() {
        let active=opt.as_ref().is_some_and(|opt| opt.affordable);
        let hovered=hit==Some(EnchantHit::Option(i));
        let index=if !active { 0 } else if hovered { 2 } else { 1 };
        let col=[[0.30,0.24,0.18,1.],[0.55,0.43,0.26,1.],[0.69,0.54,0.33,1.]][index];
        if let Some(bg)=&art.enchant_buttons[index] { push_baked_hud_sprite(&mut v,rect,bg); }
        else { push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,col); }
        let Some(opt)=opt else { continue };
        if let Some(icon)=&art.enchant_level_icons[usize::from(active)][i] {
            let r=(rect.0+px,rect.1+py,rect.0+17.*px,rect.1+17.*py);
            push_baked_hud_sprite(&mut v,r,icon);
        }
        let label_color=if active { [0.92,0.85,0.70,1.] } else { [0.72,0.69,0.64,1.] };
        let requirement=opt.requirement.to_string();
        let start=rect.0+20.*px;
        push_text_fitted(&mut v,&opt.label,start,rect.3-3.*py,7.*py/5.,75.*px,aspect,label_color);
        let cost_color=if active { [0.57,0.97,0.24,1.] } else { [0.75,0.43,0.28,1.] };
        let x=rect.2-3.*px;
        let y=rect.3-9.*py;
        if let Some(w)=inventory_font_width(&requirement,font) {
            push_inventory_font(&mut v,&requirement,(x-w*px,y),(px,py),cost_color,font);
        } else {
            push_text_fitted(&mut v,&requirement,x-14.*px,y,7.*py/5.,14.*px,aspect,cost_color);
        }
    }
    let mut hovered=None;
    for (rect,view) in layout.inventory.iter().copied().zip(inventory.iter().copied())
        .chain([(layout.item,item),(layout.lapis,lapis)])
    {
        push_java_inventory_item(&mut v,rect,view,aspect,pack);
        if contains_slot(rect,mouse) {
            hovered=Some(view);
            push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.4]);
        }
    }
    if let Some(view)=cursor {
        push_java_inventory_item(&mut v,(mouse.0-8.*px,mouse.1-8.*py,mouse.0+8.*px,mouse.1+8.*py),
            view,aspect,pack);
    } else if let Some(view)=hovered {
        push_java_item_tooltip(&mut v,p,166.,mouse,view,pack,aspect);
    } else if let Some(EnchantHit::Option(i))=hit {
        if let Some(opt)=&options[i] {
            let color=if opt.affordable { [1.,1.,1.,1.] } else { [1.,0.54,0.48,1.] };
            let info=format!("Nível {} / {} lápis / {} níveis",opt.requirement,opt.cost,opt.cost);
            if let Some((l,b,r,t))=java_tooltip_rect(mouse,(px,py),info.chars().count() as f32*6.) {
                push_quad(&mut v,l,b,r,t,[0.055,0.022,0.080,0.98]);
                push_text_fitted(&mut v,&info,l+3.*px,t-3.*py,7.*py/5.,r-l-6.*px,aspect,color);
            }
        }
    }
    Some(v)
}

pub fn enchant_hit_test(layout: &EnchantLayout, mouse_ndc: (f32, f32)) -> Option<EnchantHit> {
    for (i, rect) in layout.options.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(EnchantHit::Option(i));
        }
    }
    if inside_rect(&layout.item, mouse_ndc) {
        return Some(EnchantHit::Item);
    }
    if inside_rect(&layout.lapis, mouse_ndc) {
        return Some(EnchantHit::Lapis);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(EnchantHit::Inventory(i));
        }
    }
    None
}

/// Uma opção desenhada na tela da mesa.
#[derive(Clone, Debug)]
pub struct EnchantOptionView {
    /// Ex.: "EFIC 3" (nome curto + nível do encantamento principal).
    pub label: String,
    /// Nível de XP exigido para clicar.
    pub requirement: u32,
    /// Custo em níveis e em lápis.
    pub cost: u32,
    /// Jogador consegue pagar (nível + lápis) agora?
    pub affordable: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn build_enchant_ui(
    aspect: f32,
    layout: &EnchantLayout,
    inventory: &[SlotView; 36],
    item: SlotView,
    lapis: SlotView,
    options: &[Option<EnchantOptionView>; 3],
    power: u32,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(4096);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_slot(&mut v, layout.item, item, aspect, false);
    push_slot(&mut v, layout.lapis, lapis, aspect, false);
    let title = format!("MESA DE ENCANTAMENTO - estantes {power}/15");
    push_text_fitted(&mut v, &title, layout.item.0, layout.item.1 - 0.02, 0.009, p.2 - layout.item.0 - 0.02 / aspect, aspect, [0.85, 0.75, 1.0, 0.95]);
    for (i, rect) in layout.options.iter().enumerate() {
        match &options[i] {
            Some(opt) => {
                let bg = if opt.affordable { [0.24, 0.16, 0.42, 0.98] } else { [0.16, 0.15, 0.20, 0.98] };
                push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, bg);
                let text_color = if opt.affordable { [0.95, 0.92, 1.0, 1.0] } else { [0.55, 0.55, 0.60, 1.0] };
                push_text_fitted(&mut v, &opt.label, rect.0 + 0.015 / aspect, rect.3 - 0.018, 0.011, rect.2 - rect.0 - 0.03 / aspect, aspect, text_color);
                let cost = format!("NÍVEL {} - custo {} - lápis {}", opt.requirement, opt.cost, opt.cost);
                push_text_fitted(&mut v, &cost, rect.0 + 0.015 / aspect, rect.3 - 0.058, 0.009, rect.2 - rect.0 - 0.03 / aspect, aspect, text_color);
            }
            None => {
                push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, [0.13, 0.13, 0.16, 0.9]);
            }
        }
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnvilLayout {
    pub inventory: [Rect; 36],
    pub left: Rect,
    pub right: Rect,
    pub output: Rect,
    /// Campo de nome (texto digitado).
    pub name_field: Rect,
    pub panel: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnvilHit {
    Inventory(usize),
    Left,
    Right,
    Output,
}

/// Bigorna: nome em cima, esquerda + direita -> saída, inventário embaixo.
pub fn anvil_layout(aspect: f32) -> AnvilLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let top_h = 2.0 * slot_h + 2.0 * gap_y + 0.05;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = top_h + 0.05 + inv_h;
    let top = total_h / 2.0;
    let col = |c: usize| x_start + c as f32 * (slot_w + gap_x);
    let name_field = (col(1), top - 0.07, col(8), top);
    let slots_y1 = top - 0.07 - gap_y - 0.02;
    let left = (col(1), slots_y1 - slot_h, col(1) + slot_w, slots_y1);
    let right = (col(3), slots_y1 - slot_h, col(3) + slot_w, slots_y1);
    let output = (col(6), slots_y1 - slot_h, col(6) + slot_w, slots_y1);
    let inv_top = top - top_h - 0.05;
    let inventory = inventory_grid(x_start, inv_top, slot_w, slot_h, gap_x, gap_y);
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    AnvilLayout { inventory, left, right, output, name_field, panel }
}

fn java_panel_rect(panel: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    let dx = (panel.2 - panel.0) / 176.;
    let dy = (panel.3 - panel.1) / 166.;
    (panel.0+x*dx, panel.3-(y+h)*dy, panel.0+(x+w)*dx, panel.3-y*dy)
}

pub fn java_anvil_layout(width: u32, height: u32) -> AnvilLayout {
    let inv = java_inventory_layout(width, height);
    let p = inv.panel;
    AnvilLayout {
        inventory: inv.inventory, panel: p,
        left: java_panel_rect(p,27.,47.,16.,16.),
        right: java_panel_rect(p,76.,47.,16.,16.),
        output: java_panel_rect(p,134.,47.,16.,16.),
        name_field: java_panel_rect(p,59.,20.,110.,16.),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_java_anvil_ui(
    aspect: f32, layout: &AnvilLayout, inventory: &[SlotView;36],
    left: SlotView, right: SlotView, output: SlotView, rename: &str,
    cost: Option<u32>, too_expensive: bool, affordable: bool,
    cursor: Option<SlotView>, mouse: (f32,f32), pack: &crate::texpack::TexturePack,
) -> Option<Vec<HudVertex>> {
    let art = pack.hud();
    let panel = art.anvil_panel.as_ref()?;
    let mut v = Vec::with_capacity(panel.rects.len()*6+1024);
    let p = layout.panel;
    let dy = (p.3-p.1)/166.;
    let has_input = left.color.is_some();
    push_screen_veil(&mut v);
    push_baked_hud_sprite(&mut v,p,panel);
    push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Reparar e nomear",[8.,6.]);
    push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Inventário",[8.,73.]);
    let field = layout.name_field;
    if let Some(sprite) = &art.anvil_name_fields[usize::from(has_input)] {
        push_baked_hud_sprite(&mut v,field,sprite);
    } else {
        let c = if has_input { 0.11 } else { 0.29 };
        push_quad(&mut v,field.0,field.1,field.2,field.3,[c,c,c,1.]);
    }
    if has_input {
        let name = if rename.is_empty() {
            left.custom_name.as_ref().map(|n| n.as_str())
                .or_else(|| left.name)
                .unwrap_or("")
        } else { rename };
        let rect = java_panel_rect(p,62.,24.,104.,10.);
        let available=rect.2-rect.0;
        let color=[0.98,0.98,0.98,1.];
        if let Some(w)=inventory_font_width(name,&art.inventory_font) {
            let px=((p.2-p.0)/176.).min(available/w.max(1.));
            push_inventory_font(&mut v,name,(rect.0,rect.3),(px,dy),color,&art.inventory_font);
        } else {
            let px=fit_px_h(name,available,7.*dy/5.,aspect);
            push_text_pass(&mut v,name,rect.0,rect.3,px,aspect,color);
        }
    }
    if (has_input || right.color.is_some()) && output.color.is_none() {
        if let Some(error) = &art.anvil_error {
            push_baked_hud_sprite(&mut v,java_panel_rect(p,99.,45.,28.,21.),error);
        }
    }
    if let Some(cost) = cost {
        let label = if too_expensive { "Caro demais!".to_owned() } else { format!("Custo: {cost}") };
        let c = if affordable { [0.50,1.,0.15,1.] } else { [1.,0.38,0.38,1.] };
        let rect = java_panel_rect(p,85.,68.,85.,12.);
        push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[0.22,0.22,0.22,0.95]);
        let label_rect = java_panel_rect(p,88.,70.,79.,8.);
        let px = fit_px_h(&label,label_rect.2-label_rect.0,7.*dy/5.,aspect);
        push_text_pass(&mut v,&label,label_rect.0,label_rect.3,px,aspect,c);
    }
    let mut hovered = None;
    for (rect,view) in layout.inventory.iter().copied().zip(inventory.iter().copied())
        .chain([(layout.left,left),(layout.right,right),(layout.output,output)])
    {
        push_java_inventory_item(&mut v,rect,view,aspect,pack);
        if contains_slot(rect,mouse) {
            hovered = Some(view);
            push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.40]);
        }
    }
    if let Some(view) = cursor {
        let w = (layout.left.2-layout.left.0)*0.5;
        let h = (layout.left.3-layout.left.1)*0.5;
        push_java_inventory_item(&mut v,(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h),view,aspect,pack);
    } else if let Some(view) = hovered {
        push_java_item_tooltip(&mut v,p,166.,mouse,view,pack,aspect);
    }
    Some(v)
}

pub fn anvil_hit_test(layout: &AnvilLayout, mouse_ndc: (f32, f32)) -> Option<AnvilHit> {
    if inside_rect(&layout.output, mouse_ndc) {
        return Some(AnvilHit::Output);
    }
    if inside_rect(&layout.left, mouse_ndc) {
        return Some(AnvilHit::Left);
    }
    if inside_rect(&layout.right, mouse_ndc) {
        return Some(AnvilHit::Right);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(AnvilHit::Inventory(i));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn build_anvil_ui(
    aspect: f32,
    layout: &AnvilLayout,
    inventory: &[SlotView; 36],
    left: SlotView,
    right: SlotView,
    output: SlotView,
    rename: &str,
    cost: Option<u32>,
    too_expensive: bool,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(4096);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    // Campo de nome: digitar renomeia (custa 1 nível junto do trabalho).
    let nf = layout.name_field;
    push_quad(&mut v, nf.0, nf.1, nf.2, nf.3, [0.05, 0.05, 0.07, 0.98]);
    let shown = if rename.is_empty() { "Digite para renomear" } else { rename };
    let color = if rename.is_empty() { [0.50, 0.52, 0.58, 1.0] } else { [0.95, 0.95, 0.98, 1.0] };
    push_text_fitted(&mut v, shown, nf.0 + 0.015 / aspect, nf.3 - 0.018, 0.011, nf.2 - nf.0 - 0.03 / aspect, aspect, color);
    push_slot(&mut v, layout.left, left, aspect, false);
    push_slot(&mut v, layout.right, right, aspect, false);
    push_slot(&mut v, layout.output, output, aspect, output.color.is_some() && !too_expensive);
    let plus_x = (layout.left.2 + layout.right.0) / 2.0 - 0.012 / aspect;
    push_text(&mut v, "+", plus_x, layout.left.3 - 0.03, 0.014, aspect, [0.9, 0.9, 0.95, 0.95]);
    let arrow_x = (layout.right.2 + layout.output.0) / 2.0 - 0.03 / aspect;
    push_text(&mut v, "->", arrow_x, layout.left.3 - 0.03, 0.014, aspect, [0.9, 0.9, 0.95, 0.95]);
    if let Some(cost) = cost {
        let (label, color) = if too_expensive {
            (format!("Custo {cost} níveis - caro demais"), [0.95, 0.35, 0.30, 1.0])
        } else {
            (format!("Custo {cost} níveis"), [0.65, 0.95, 0.55, 1.0])
        };
        push_text_fitted(&mut v, &label, layout.output.0, layout.output.1 - 0.02, 0.010, p.2 - layout.output.0 - 0.02 / aspect, aspect, color);
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct GrindstoneLayout{pub inventory:[Rect;36],pub inputs:[Rect;2],pub output:Rect,pub panel:Rect}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum GrindstoneHit{Inventory(usize),Input(usize),Output}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
pub(crate) fn java_grindstone_layout(width:u32,height:u32)->GrindstoneLayout{
    let inv=java_inventory_layout(width,height);let p=inv.panel;
    GrindstoneLayout{inventory:inv.inventory,panel:p,inputs:[java_panel_rect(p,49.,19.,16.,16.),java_panel_rect(p,49.,40.,16.,16.)],
        output:java_panel_rect(p,129.,34.,16.,16.)}
}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
pub(crate) fn grindstone_hit(layout:&GrindstoneLayout,mouse:(f32,f32))->Option<GrindstoneHit>{
    if inside_rect(&layout.output,mouse){return Some(GrindstoneHit::Output);}
    if let Some(i)=layout.inputs.iter().position(|r|inside_rect(r,mouse)){return Some(GrindstoneHit::Input(i));}
    layout.inventory.iter().position(|r|inside_rect(r,mouse)).map(GrindstoneHit::Inventory)
}
#[cfg(any(all(test,feature="qa-grindstone-app"),feature="qa-grindstone-runtime"))]
pub(crate) fn build_grindstone_ui(aspect:f32,layout:&GrindstoneLayout,inventory:&[SlotView;36],inputs:[SlotView;2],output:SlotView,
    cursor:Option<SlotView>,mouse:(f32,f32),pack:Option<&crate::texpack::TexturePack>)->Vec<HudVertex>{
    let mut v=Vec::with_capacity(4096);let p=layout.panel;push_screen_veil(&mut v);
    let slots=||layout.inventory.iter().copied().zip(inventory.iter().copied())
        .chain([(layout.inputs[0],inputs[0]),(layout.inputs[1],inputs[1]),(layout.output,output)]);
    if let Some(pack)=pack.filter(|pack|pack.hud().grindstone_panel.is_some()){
        let art=pack.hud();push_baked_hud_sprite(&mut v,p,art.grindstone_panel.as_ref().unwrap());
        push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Reparar e desencantar",[8.,6.]);
        push_java_inventory_label(&mut v,p,aspect,&art.inventory_font,"Inventário",[8.,73.]);
        let mut hovered=None;
        for (rect,view) in slots(){push_java_inventory_item(&mut v,rect,view,aspect,pack);
            if contains_slot(rect,mouse){hovered=Some(view);push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.4]);}}
        if let Some(view)=cursor{let w=(layout.inputs[0].2-layout.inputs[0].0)*0.5;let h=(layout.inputs[0].3-layout.inputs[0].1)*0.5;
            push_java_inventory_item(&mut v,(mouse.0-w,mouse.1-h,mouse.0+w,mouse.1+h),view,aspect,pack);
        }else if let Some(view)=hovered{push_java_item_tooltip(&mut v,p,166.,mouse,view,pack,aspect);}
    }else{
        push_panel(&mut v,p,aspect);
        for (rect,view) in slots(){push_slot(&mut v,rect,view,aspect,false);}
        let title=java_panel_rect(p,8.,6.,150.,12.);
        push_text_fitted(&mut v,"REBOLO: REPARAR E DESENCANTAR",title.0,title.3,0.012,title.2-title.0,aspect,[0.9,0.9,0.9,1.]);
        let arrow=java_panel_rect(p,84.,32.,30.,12.);
        push_text_fitted(&mut v,"->",arrow.0,arrow.3,0.015,arrow.2-arrow.0,aspect,[0.9,0.9,0.9,1.]);
        push_cursor(&mut v,cursor,mouse,aspect);
    }
    v
}

// ---- mesa de ferraria (3 entradas -> saída) ----

#[derive(Clone, Debug, PartialEq)]
pub struct SmithingLayout {
    pub inventory: [Rect; 36],
    pub template: Rect,
    pub base: Rect,
    pub addition: Rect,
    pub output: Rect,
    pub panel: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmithingHit {
    Inventory(usize),
    Template,
    Base,
    Addition,
    Output,
}

/// Mesa de ferraria: molde + equipamento + material -> saída,
/// inventário embaixo (mesma geometria da bigorna).
pub fn smithing_layout(aspect: f32) -> SmithingLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.105;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.008;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let top_h = 2.0 * slot_h + 2.0 * gap_y + 0.05;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = top_h + 0.05 + inv_h;
    let top = total_h / 2.0;
    let col = |c: usize| x_start + c as f32 * (slot_w + gap_x);
    let slots_y1 = top - 0.07 - gap_y - 0.02;
    let slot = |c: usize| (col(c), slots_y1 - slot_h, col(c) + slot_w, slots_y1);
    let inv_top = top - top_h - 0.05;
    let inventory = inventory_grid(x_start, inv_top, slot_w, slot_h, gap_x, gap_y);
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.03, x_start + grid_w + pad_x, top + 0.03);
    SmithingLayout {
        inventory,
        template: slot(0),
        base: slot(2),
        addition: slot(4),
        output: slot(7),
        panel,
    }
}

pub fn smithing_hit_test(layout: &SmithingLayout, mouse_ndc: (f32, f32)) -> Option<SmithingHit> {
    if inside_rect(&layout.output, mouse_ndc) {
        return Some(SmithingHit::Output);
    }
    if inside_rect(&layout.template, mouse_ndc) {
        return Some(SmithingHit::Template);
    }
    if inside_rect(&layout.base, mouse_ndc) {
        return Some(SmithingHit::Base);
    }
    if inside_rect(&layout.addition, mouse_ndc) {
        return Some(SmithingHit::Addition);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(SmithingHit::Inventory(i));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn build_smithing_ui(
    aspect: f32,
    layout: &SmithingLayout,
    inventory: &[SlotView; 36],
    template: SlotView,
    base: SlotView,
    addition: SlotView,
    output: SlotView,
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(4096);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_text_fitted(&mut v, "MESA DE FERRARIA", layout.template.0, layout.template.3 + 0.055, 0.013, p.2 - layout.template.0 - 0.02 / aspect, aspect, [0.95, 0.90, 0.80, 0.98]);
    push_text_fitted(&mut v, "molde + equipamento + material", layout.template.0, layout.template.3 + 0.022, 0.009, p.2 - layout.template.0 - 0.02 / aspect, aspect, [0.70, 0.72, 0.78, 0.95]);
    push_slot(&mut v, layout.template, template, aspect, false);
    push_slot(&mut v, layout.base, base, aspect, false);
    push_slot(&mut v, layout.addition, addition, aspect, false);
    push_slot(&mut v, layout.output, output, aspect, output.color.is_some());
    for (a, b) in [(layout.template, layout.base), (layout.base, layout.addition)] {
        let plus_x = (a.2 + b.0) / 2.0 - 0.012 / aspect;
        push_text(&mut v, "+", plus_x, a.3 - 0.03, 0.014, aspect, [0.9, 0.9, 0.95, 0.95]);
    }
    let arrow_x = (layout.addition.2 + layout.output.0) / 2.0 - 0.03 / aspect;
    push_text(&mut v, "->", arrow_x, layout.addition.3 - 0.03, 0.014, aspect, [0.9, 0.9, 0.95, 0.95]);
    // Descrição do resultado: enfeite (padrão/material) ou melhoria.
    if let Some(trim) = output.trim {
        let label = format!("enfeite {} de {}", trim.pattern_def().name, trim.material_def().name);
        let c = trim.material_def().color;
        push_text_fitted(&mut v, &label, layout.output.0, layout.output.1 - 0.02, 0.010, p.2 - layout.output.0 - 0.02 / aspect, aspect, [c[0], c[1], c[2], 0.98]);
    } else if output.color.is_some() {
        push_text_fitted(&mut v, "melhoria de netherita", layout.output.0, layout.output.1 - 0.02, 0.010, p.2 - layout.output.0 - 0.02 / aspect, aspect, [0.80, 0.72, 0.70, 0.98]);
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

// ---- armazenamento digital: terminal e CPU (geometria pura) ----

/// Linhas visíveis na lista do terminal.
pub const TERMINAL_ROWS: usize = 10;

/// Rolagem da lista do terminal: lógica pura, separada da
/// renderização. `offset` é o índice da primeira linha visível;
/// toda operação recebe o total atual e prende o offset no intervalo
/// válido, então lista que encolhe (busca, retirar o último) nunca
/// deixa a tela vazia com item escondido acima.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalScroll {
    pub offset: usize,
}

impl TerminalScroll {
    pub fn new() -> Self {
        Self::default()
    }
    /// Maior offset válido para este total (última página cheia).
    pub fn max_offset(total: usize) -> usize {
        total.saturating_sub(TERMINAL_ROWS)
    }
    /// Prende o offset no intervalo válido deste total.
    pub fn clamp(&mut self, total: usize) {
        self.offset = self.offset.min(Self::max_offset(total));
    }
    /// Rola `delta` linhas (positivo desce, negativo sobe).
    pub fn scroll_by(&mut self, delta: i32, total: usize) {
        let max = Self::max_offset(total) as i64;
        self.offset = (self.offset as i64 + delta as i64).clamp(0, max) as usize;
    }
    /// Rola uma página (PageUp/PageDown).
    pub fn page(&mut self, down: bool, total: usize) {
        self.scroll_by(
            if down { TERMINAL_ROWS as i32 } else { -(TERMINAL_ROWS as i32) },
            total,
        );
    }
    pub fn to_top(&mut self) {
        self.offset = 0;
    }
    pub fn to_bottom(&mut self, total: usize) {
        self.offset = Self::max_offset(total);
    }
    /// Índice na lista completa da linha visível `row`, se existir.
    pub fn entry_index(&self, row: usize, total: usize) -> Option<usize> {
        let index = self.offset + row;
        (row < TERMINAL_ROWS && index < total).then_some(index)
    }
    /// Faixa visível [início, fim) para desenhar só o que aparece.
    pub fn visible_range(&self, total: usize) -> std::ops::Range<usize> {
        let start = self.offset.min(Self::max_offset(total));
        start..(start + TERMINAL_ROWS).min(total)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerminalLayout {
    pub panel: Rect,
    pub search: Rect,
    pub list: Rect,
    pub rows: [Rect; TERMINAL_ROWS],
    pub inventory: [Rect; 36],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalHit {
    Row(usize),
    List,
    Inventory(usize),
}

/// O que desenhar numa linha do terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalEntryView {
    pub name: String,
    pub count: u32,
    pub craftable: bool,
    pub color: [f32; 4],
}

pub fn terminal_layout(aspect: f32) -> TerminalLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.088;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.007;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let header_h = 0.17;
    let row_h = 0.050;
    let list_h = TERMINAL_ROWS as f32 * row_h;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = header_h + list_h + 0.045 + inv_h;
    let top = total_h / 2.0;
    let search = (x_start, top - 0.145, x_start + grid_w, top - 0.085);
    let list_top = top - header_h;
    let list = (x_start, list_top - list_h, x_start + grid_w, list_top);
    let mut rows = [(0.0, 0.0, 0.0, 0.0); TERMINAL_ROWS];
    for (i, row) in rows.iter_mut().enumerate() {
        let y1 = list_top - i as f32 * row_h;
        *row = (x_start, y1 - row_h, x_start + grid_w, y1);
    }
    let inv_top = list.1 - 0.045;
    let inventory = inventory_grid(x_start, inv_top, slot_w, slot_h, gap_x, gap_y);
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.055, x_start + grid_w + pad_x, top + 0.03);
    TerminalLayout { panel, search, list, rows, inventory }
}

pub fn terminal_hit_test(layout: &TerminalLayout, mouse_ndc: (f32, f32)) -> Option<TerminalHit> {
    for (i, rect) in layout.rows.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(TerminalHit::Row(i));
        }
    }
    if inside_rect(&layout.list, mouse_ndc) || inside_rect(&layout.search, mouse_ndc) {
        return Some(TerminalHit::List);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(TerminalHit::Inventory(i));
        }
    }
    None
}

/// Tela do terminal: status da rede, busca, lista rolável (nome +
/// quantidade exata + marcador de craftable, barra de rolagem e
/// faixa visível) e inventário. `entries` já vem recortado na faixa
/// visível; `scroll`/`total` só desenham a barra e o indicador.
/// Clique numa linha retira; com pilha no cursor, clique na lista
/// deposita. Roda do mouse e setas/PageUp/PageDown/Home/End rolam.
#[allow(clippy::too_many_arguments)]
pub fn build_terminal_ui(
    aspect: f32,
    layout: &TerminalLayout,
    entries: &[TerminalEntryView],
    scroll: TerminalScroll,
    total: usize,
    search: &str,
    status: &str,
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(8192);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_quad(&mut v, p.0, p.1, p.2, p.3, [0.08, 0.11, 0.14, 0.97]);
    let x = layout.search.0;
    push_text_fitted(&mut v, "TERMINAL DE ARMAZENAMENTO", x, p.3 - 0.022, 0.011, p.2 - x - 0.02 / aspect, aspect, [0.55, 0.95, 0.98, 1.0]);
    push_text_fitted(&mut v, status, x, p.3 - 0.062, 0.0085, p.2 - x - 0.02 / aspect, aspect, [0.85, 0.92, 0.98, 1.0]);
    let s = layout.search;
    push_quad(&mut v, s.0, s.1, s.2, s.3, [0.04, 0.05, 0.07, 0.98]);
    let shown = if search.is_empty() { "Buscar: digite para filtrar" } else { search };
    let color = if search.is_empty() { [0.50, 0.55, 0.62, 1.0] } else { [0.95, 0.98, 1.0, 1.0] };
    push_text_fitted(&mut v, shown, s.0 + 0.015 / aspect, s.3 - 0.016, 0.010, s.2 - s.0 - 0.03 / aspect, aspect, color);
    let l = layout.list;
    push_quad(&mut v, l.0, l.1, l.2, l.3, [0.05, 0.06, 0.09, 0.98]);
    for (i, rect) in layout.rows.iter().enumerate() {
        if i % 2 == 1 {
            push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, [0.09, 0.11, 0.15, 0.9]);
        }
        let Some(entry) = entries.get(i) else { continue };
        let box_h = (rect.3 - rect.1) * 0.62;
        let box_w = box_h / aspect;
        let bx = rect.0 + 0.012 / aspect;
        let by = rect.1 + (rect.3 - rect.1 - box_h) / 2.0;
        push_quad(&mut v, bx, by, bx + box_w, by + box_h, entry.color);
        let count_text = if entry.craftable {
            format!("+ {}", entry.count)
        } else {
            format!("{}", entry.count)
        };
        let text_w = text_width(&count_text, 0.0095, aspect);
        // Nome encolhe para nunca encostar na quantidade.
        let name_x = bx + box_w + 0.014 / aspect;
        let name_max_w = (rect.2 - 0.014 / aspect - text_w - 0.03 / aspect - name_x).max(0.02);
        push_text_fitted(
            &mut v,
            &entry.name,
            name_x,
            rect.3 - 0.014,
            0.0095,
            name_max_w,
            aspect,
            [0.93, 0.96, 1.0, 1.0],
        );
        let count_color = if entry.craftable {
            [0.82, 0.55, 0.98, 1.0]
        } else {
            [0.98, 0.95, 0.70, 1.0]
        };
        push_text(
            &mut v,
            &count_text,
            rect.2 - 0.014 / aspect - text_w,
            rect.3 - 0.014,
            0.0095,
            aspect,
            count_color,
        );
    }
    if entries.is_empty() {
        push_text(&mut v, "Nada aqui", l.0 + 0.02 / aspect, l.3 - 0.03, 0.010, aspect, [0.55, 0.60, 0.68, 1.0]);
    }
    // Barra de rolagem + faixa visível, só quando passa de uma página.
    if total > TERMINAL_ROWS {
        let range = scroll.visible_range(total);
        let track_w = 0.012 / aspect;
        let track_x = l.2 - track_w - 0.004 / aspect;
        push_quad(&mut v, track_x, l.1, track_x + track_w, l.3, [0.16, 0.20, 0.26, 0.95]);
        let list_h = l.3 - l.1;
        let thumb_h = list_h * TERMINAL_ROWS as f32 / total as f32;
        let thumb_top = l.3 - list_h * range.start as f32 / total as f32;
        push_quad(
            &mut v,
            track_x,
            thumb_top - thumb_h,
            track_x + track_w,
            thumb_top,
            [0.55, 0.95, 0.98, 0.95],
        );
        let label = format!("{}-{} DE {}", range.start + 1, range.end, total);
        let px_w = 0.0085 / aspect;
        let text_w = label.chars().count() as f32 * TEXT_CHAR_PIXELS * px_w;
        push_text(
            &mut v,
            &label,
            l.2 - 0.02 / aspect - text_w,
            l.3 + 0.012,
            0.0085,
            aspect,
            [0.65, 0.72, 0.82, 1.0],
        );
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_text_fitted(
        &mut v,
        "Clique retira - direito retira 1 - shift+clique crafta - roda/setas rolam",
        x,
        p.1 + 0.038,
        0.0075,
        p.2 - x - 0.02 / aspect,
        aspect,
        [0.65, 0.72, 0.82, 1.0],
    );
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct CpuLayout {
    pub panel: Rect,
    pub grid: [Rect; 9],
    pub output: Rect,
    pub encode: Rect,
    pub cancel: Rect,
    pub patterns: [Rect; 9],
    pub inventory: [Rect; 36],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuHit {
    Grid(usize),
    Encode,
    Cancel,
    Pattern(usize),
    Inventory(usize),
}

/// O que desenhar numa linha de padrão da CPU.
#[derive(Clone, Debug, PartialEq)]
pub struct CpuPatternView {
    pub name: String,
    pub output_count: u8,
    pub color: [f32; 4],
}

pub fn cpu_layout(aspect: f32) -> CpuLayout {
    let aspect = aspect.max(0.1);
    let slot_h = 0.088;
    let slot_w = slot_h / aspect;
    let gap_x = 0.008 / aspect;
    let gap_y = 0.007;
    let grid_w = 9.0 * slot_w + 8.0 * gap_x;
    let x_start = -grid_w / 2.0;
    let header_h = 0.11;
    let upper_h = 9.0 * 0.042;
    let inv_h = 4.0 * slot_h + 4.0 * gap_y;
    let total_h = header_h + upper_h + 0.045 + inv_h;
    let top = total_h / 2.0;
    let upper_top = top - header_h;
    let mut grid = [(0.0, 0.0, 0.0, 0.0); 9];
    for row in 0..3 {
        for col in 0..3 {
            let x0 = x_start + col as f32 * (slot_w + gap_x);
            let y1 = upper_top - row as f32 * (slot_h + gap_y);
            grid[row * 3 + col] = (x0, y1 - slot_h, x0 + slot_w, y1);
        }
    }
    let output_x = x_start + 4.0 * (slot_w + gap_x);
    let output_y1 = upper_top - slot_h - gap_y;
    let output = (output_x, output_y1 - slot_h, output_x + slot_w, output_y1);
    let encode = (
        x_start,
        upper_top - 3.0 * (slot_h + gap_y) - 0.055,
        x_start + 3.0 * slot_w + 2.0 * gap_x,
        upper_top - 3.0 * (slot_h + gap_y) - 0.005,
    );
    let cancel = (
        output_x,
        encode.1,
        output_x + slot_w,
        encode.3,
    );
    let patterns_x = x_start + 5.5 * (slot_w + gap_x);
    let patterns_w = x_start + grid_w - patterns_x;
    let mut patterns = [(0.0, 0.0, 0.0, 0.0); 9];
    for (i, rect) in patterns.iter_mut().enumerate() {
        let y1 = upper_top - i as f32 * 0.042;
        *rect = (patterns_x, y1 - 0.042, patterns_x + patterns_w, y1);
    }
    let inv_top = upper_top - upper_h - 0.045;
    let inventory = inventory_grid(x_start, inv_top, slot_w, slot_h, gap_x, gap_y);
    let pad_x = 0.03 / aspect;
    let panel = (x_start - pad_x, -top - 0.055, x_start + grid_w + pad_x, top + 0.03);
    CpuLayout { panel, grid, output, encode, cancel, patterns, inventory }
}

pub fn cpu_hit_test(layout: &CpuLayout, mouse_ndc: (f32, f32)) -> Option<CpuHit> {
    if inside_rect(&layout.encode, mouse_ndc) {
        return Some(CpuHit::Encode);
    }
    if inside_rect(&layout.cancel, mouse_ndc) {
        return Some(CpuHit::Cancel);
    }
    for (i, rect) in layout.grid.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(CpuHit::Grid(i));
        }
    }
    for (i, rect) in layout.patterns.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(CpuHit::Pattern(i));
        }
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(CpuHit::Inventory(i));
        }
    }
    None
}

/// Tela da CPU: grade 3x3 para montar o padrão, saída prevista, botão
/// gravar, lista de padrões (clique pede um lote, shift pede 8),
/// status/faltantes do trabalho e inventário.
#[allow(clippy::too_many_arguments)]
pub fn build_cpu_ui(
    aspect: f32,
    layout: &CpuLayout,
    grid: &[SlotView; 9],
    output: SlotView,
    patterns: &[CpuPatternView],
    status: &str,
    detail: &str,
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let aspect = aspect.max(0.1);
    let mut v = Vec::with_capacity(8192);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_quad(&mut v, p.0, p.1, p.2, p.3, [0.10, 0.08, 0.14, 0.97]);
    let x = layout.grid[0].0;
    push_text_fitted(&mut v, "CPU DE CRAFTING", x, p.3 - 0.022, 0.011, p.2 - x - 0.02 / aspect, aspect, [0.88, 0.60, 0.98, 1.0]);
    push_text_fitted(&mut v, status, x, p.3 - 0.062, 0.0085, p.2 - x - 0.02 / aspect, aspect, [0.90, 0.92, 0.98, 1.0]);
    for (i, rect) in layout.grid.iter().enumerate() {
        push_slot(&mut v, *rect, grid[i], aspect, false);
    }
    push_slot(&mut v, layout.output, output, aspect, output.color.is_some());
    let e = layout.encode;
    push_quad(&mut v, e.0, e.1, e.2, e.3, [0.16, 0.34, 0.22, 0.98]);
    push_text_fitted(&mut v, "GRAVAR PADRÃO", e.0 + 0.02 / aspect, e.3 - 0.014, 0.0095, e.2 - e.0 - 0.04 / aspect, aspect, [0.90, 1.0, 0.92, 1.0]);
    let c = layout.cancel;
    push_quad(&mut v, c.0, c.1, c.2, c.3, [0.38, 0.16, 0.16, 0.98]);
    push_text(&mut v, "PARAR", c.0 + 0.012 / aspect, c.3 - 0.014, 0.0095, aspect, [1.0, 0.90, 0.90, 1.0]);
    push_text_fitted(&mut v, detail, x, e.1 - 0.018, 0.0085, p.2 - x - 0.02 / aspect, aspect, [0.98, 0.85, 0.60, 1.0]);
    for (i, rect) in layout.patterns.iter().enumerate() {
        push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, [0.07, 0.06, 0.11, 0.95]);
        let Some(pattern) = patterns.get(i) else { continue };
        let box_h = (rect.3 - rect.1) * 0.6;
        let box_w = box_h / aspect;
        let bx = rect.0 + 0.010 / aspect;
        let by = rect.1 + (rect.3 - rect.1 - box_h) / 2.0;
        push_quad(&mut v, bx, by, bx + box_w, by + box_h, pattern.color);
        let label = format!("{} X{}", pattern.name.chars().take(18).collect::<String>(), pattern.output_count);
        push_text_fitted(&mut v, &label, bx + box_w + 0.012 / aspect, rect.3 - 0.011, 0.0085, rect.2 - bx - box_w - 0.024 / aspect, aspect, [0.93, 0.94, 1.0, 1.0]);
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *rect, inventory[i], aspect, false);
    }
    push_text_fitted(
        &mut v,
        "Monte a receita - gravar - clique no padrão crafta 1 - shift+clique crafta 8",
        x,
        p.1 + 0.038,
        0.0075,
        p.2 - x - 0.02 / aspect,
        aspect,
        [0.70, 0.68, 0.82, 1.0],
    );
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

// ---- tela de comércio com aldeão (geometria e clique puros) ----

/// Uma linha de oferta na tela de trocas.
#[derive(Clone, Debug, PartialEq)]
pub struct TradeOfferView {
    pub cost: SlotView,
    pub result: SlotView,
    /// Ex.: "20 TRIGO = 1 ESMERALDA" (nomes vêm do registro de itens).
    pub label: String,
    pub uses: u8,
    pub max_uses: u8,
    /// Nível do aldeão ainda não destravou esta oferta.
    pub locked: bool,
    /// Jogador tem o custo agora (linha acesa).
    pub affordable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TradeLayout {
    pub rows: [Rect; crate::merchant::VISIBLE_OFFERS],
    pub cost: [Rect; crate::merchant::VISIBLE_OFFERS],
    pub result: [Rect; crate::merchant::VISIBLE_OFFERS],
    pub scroll_track:Rect,
    pub input: [Rect;2],
    pub output: Rect,
    pub inventory: [Rect; 36],
    pub panel: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeHit {
    Offer(usize),
    Scrollbar,
    Input(usize),
    Output,
    Inventory(usize),
}

/// Duas colunas: lista de ofertas e estação de troca acima da mochila.
/// Escala única para telas estreitas, sem sobrepor clique/ícone.
pub fn trade_layout(aspect: f32) -> TradeLayout {
    let aspect = aspect.max(0.1);
    let scale=(aspect*1.90/1.97).min(1.0);
    let sx=scale/aspect;
    let sy=scale;
    let xy=|(x0,y0,x1,y1):Rect|(x0*sx,y0*sy,x1*sx,y1*sy);
    // 7 × 88×20; offsets e proporção do scroll segundo as
    // constantes públicas MerchantScreen, Java 1.21.1.
    let mut rows=[(0.,0.,0.,0.);crate::merchant::VISIBLE_OFFERS];
    let mut cost=rows;let mut result=rows;
    let pixel=0.82/88.;let top=0.60;let left=-0.95;
    for i in 0..rows.len(){
        let y=top-i as f32*20.*pixel;
        rows[i]=xy((left,top-(i+1) as f32*20.*pixel,left+88.*pixel,y));
        cost[i]=xy((left+5.*pixel,y-18.*pixel,left+21.*pixel,y-2.*pixel));
        result[i]=xy((left+68.*pixel,y-18.*pixel,left+84.*pixel,y-2.*pixel));
    }
    let scroll_track=xy((left+94.*pixel,top-141.*pixel,left+100.*pixel,top-2.*pixel));
    let inventory=inventory_grid(0.018*sx,-0.065*sy,0.095*sx,0.095*sy,0.008*sx,0.007*sy);
    TradeLayout {
        rows,cost,result,inventory,scroll_track,
        input:[xy((0.125,0.098,0.235,0.208)),xy((0.255,0.098,0.365,0.208))],
        output:xy((0.625,0.098,0.735,0.208)),
        panel:xy((-0.985,-0.79,0.985,0.82)),
    }
}

#[derive(Clone,Copy,Debug,Default)]
pub struct TradeSlotsView {
    pub selected: Option<usize>,
    pub scroll_offset:usize,
    pub offer_total:usize,
    pub input:[SlotView;2],
    pub output:SlotView,
}

pub fn trade_scroll_fraction(layout:&TradeLayout,mouse_y:f32)->f32{
    let t=layout.scroll_track;let height=t.3-t.1;let thumb=height*27./139.;
    ((t.3-thumb*0.5-mouse_y)/(height-thumb)).clamp(0.,1.)
}
pub fn trade_hit_test(layout: &TradeLayout, mouse_ndc: (f32, f32)) -> Option<TradeHit> {
    if inside_rect(&layout.scroll_track,mouse_ndc){return Some(TradeHit::Scrollbar);}
    for (i, rect) in layout.rows.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(TradeHit::Offer(i));
        }
    }
    for (i,rect) in layout.input.iter().enumerate() {
        if inside_rect(rect,mouse_ndc){return Some(TradeHit::Input(i));}
    }
    if inside_rect(&layout.output,mouse_ndc){return Some(TradeHit::Output);}
    for (i, rect) in layout.inventory.iter().enumerate() {
        if inside_rect(rect, mouse_ndc) {
            return Some(TradeHit::Inventory(i));
        }
    }
    None
}

/// Tela de comércio aberta: profissão/nível no título, ofertas com
/// custo → resultado e usos, inventário embaixo e cursor.
pub fn build_trade_ui(
    aspect: f32,
    layout: &TradeLayout,
    title: &str,
    subtitle: &str,
    offers: &[TradeOfferView],
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    build_trade_ui_with_pack(aspect, layout, title, subtitle, offers, inventory, cursor,
        mouse_ndc, crate::texpack::global())
}

/// A tela de troca mantém o painel atual, mas reutiliza os ícones
/// preparados na abertura do jogo, assim como o inventário.
#[allow(clippy::too_many_arguments)]
pub fn build_trade_ui_with_pack(
    aspect: f32,
    layout: &TradeLayout,
    title: &str,
    subtitle: &str,
    offers: &[TradeOfferView],
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
    pack: Option<&crate::texpack::TexturePack>,
) -> Vec<HudVertex> {
    build_merchant_ui_with_pack(aspect,layout,title,subtitle,offers,inventory,cursor,mouse_ndc,pack,TradeSlotsView{offer_total:offers.len(),..Default::default()})
}

#[allow(clippy::too_many_arguments)]
pub fn build_merchant_ui_with_pack(
    aspect:f32,layout:&TradeLayout,title:&str,subtitle:&str,
    offers:&[TradeOfferView],inventory:&[SlotView;36],cursor:Option<SlotView>,
    mouse_ndc:(f32,f32),pack:Option<&crate::texpack::TexturePack>,trade:TradeSlotsView,
)->Vec<HudVertex>{
    let aspect = aspect.max(0.1);
    let slot = |v: &mut Vec<HudVertex>, rect: Rect, view: SlotView, ready: bool| {
        let frame = if ready { SlotFrame::Highlight }
            else if view.enchanted { SlotFrame::Enchanted }
            else { SlotFrame::Normal };
        push_slot_frame(v, rect, aspect, frame, false, 0.);
        if view.color.is_none() { return; }
        let dx = (rect.2 - rect.0) * 0.11;
        let dy = (rect.3 - rect.1) * 0.11;
        push_menu_item_visual(v, (rect.0+dx, rect.1+dy, rect.2-dx, rect.3-dy), view, pack);
        push_slot_details(v, rect, view, aspect);
        push_cooldown_overlay(v,(rect.0+dx,rect.1+dy,rect.2-dx,rect.3-dy),view);
    };
    let mut v = Vec::with_capacity(4096);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    let x = layout.rows[0].0;
    push_text_fitted(&mut v, title, x, p.3 - 0.024, 0.012, p.2 - x - 0.02 / aspect, aspect, [1.0, 0.84, 0.42, 1.0]);
    push_text_fitted(&mut v, subtitle, x, p.3 - 0.092, 0.0085, p.2 - x - 0.02 / aspect, aspect, [0.88, 0.92, 0.88, 1.0]);
    for (i, rect) in layout.rows.iter().enumerate() {
        let Some(offer) = offers.get(i) else { continue };
        let sold_out = offer.uses >= offer.max_uses;
        // Linha com o acabamento dos botões do menu: contorno,
        // moldura por estado (dourada quando dá para trocar,
        // apagada quando trancada/esgotada) e bevel de luz.
        let (bg, frame) = if trade.selected==Some(i) {
            ([0.18,0.26,0.35,0.97],[1.0,0.84,0.42,1.0])
        } else if offer.locked || sold_out {
            ([0.10, 0.11, 0.13, 0.95], [0.30, 0.33, 0.37, 0.90])
        } else if offer.affordable {
            ([0.13, 0.36, 0.20, 0.97], [1.0, 0.78, 0.25, 1.0])
        } else {
            ([0.13, 0.22, 0.30, 0.95], [0.42, 0.62, 0.73, 0.90])
        };
        push_quad(&mut v, rect.0 - 0.003 / aspect, rect.1 - 0.003, rect.2 + 0.003 / aspect, rect.3 + 0.003, [0.012, 0.030, 0.045, 0.97]);
        push_quad(&mut v, rect.0 - 0.0015 / aspect, rect.1 - 0.0015, rect.2 + 0.0015 / aspect, rect.3 + 0.0015, frame);
        push_quad(&mut v, rect.0, rect.1, rect.2, rect.3, bg);
        push_quad(&mut v, rect.0, rect.3 - 0.005, rect.2, rect.3, [1.0, 1.0, 1.0, 0.20]);
        push_quad(&mut v, rect.0, rect.1, rect.2, rect.1 + 0.005, [0.0, 0.0, 0.0, 0.32]);
        slot(&mut v, layout.cost[i], offer.cost, false);
        slot(&mut v, layout.result[i], offer.result, offer.affordable && !offer.locked && !sold_out);
        let text_color = if offer.locked || sold_out {
            [0.68, 0.71, 0.74, 1.0]
        } else {
            [0.94, 0.96, 0.94, 1.0]
        };
        // Uma linha só (oferta + estado): duas linhas não cabiam na
        // altura da linha sem se sobrepor na fonte do HUD.
        let status = if offer.locked {
            "trancado".to_string()
        } else if sold_out {
            "esgotado".to_string()
        } else {
            format!("usos {}/{}", offer.uses, offer.max_uses)
        };
        let line = format!("{} ({})", offer.label, status);
        let label_x = layout.cost[i].2 + 0.018 / aspect;
        let (_, cy) = ((rect.0 + rect.2) / 2.0, (rect.1 + rect.3) / 2.0);
        push_text_fitted(
            &mut v,
            &line,
            label_x,
            cy + 0.020,
            0.0085,
            layout.result[i].0 - label_x - 0.02 / aspect,
            aspect,
            text_color,
        );
    }
    let t=layout.scroll_track;let max=trade.offer_total.saturating_sub(crate::merchant::VISIBLE_OFFERS);
    let h=(t.3-t.1)*27./139.;
    let f=if max>0{trade.scroll_offset.min(max) as f32/max as f32}else{0.};
    let y=t.3-(t.3-t.1-h)*f;
    push_quad(&mut v,t.0,t.1,t.2,t.3,[0.18,0.19,0.20,1.]);
    if let Some(sprite)=pack.and_then(|p|p.hud().merchant_scroller[if max>0{1}else{0}].as_ref()){
        push_baked_hud_sprite(&mut v,(t.0,y-h,t.2,y),sprite);
    }else{
        push_quad(&mut v,t.0,y-h,t.2,y,if max>0{[0.74,0.75,0.76,1.]}else{[0.36,0.37,0.38,1.]});
    }
    for (i, rect) in layout.inventory.iter().enumerate() {
        slot(&mut v, *rect, inventory[i], false);
    }
    let scale=(aspect*1.90/1.97).min(1.0);
    for (i,rect) in layout.input.iter().enumerate(){
        slot(&mut v,*rect,trade.input[i],false);
    }
    slot(&mut v,layout.output,trade.output,trade.output.color.is_some());
    let center_y=(layout.output.1+layout.output.3)*0.5;
    let x1=layout.input[1].2+0.075*scale/aspect;
    let x2=layout.output.0-0.075*scale/aspect;
    push_quad(&mut v,x1,center_y-0.008*scale,x2,center_y+0.008*scale,[0.85,0.85,0.85,1.]);
    push_quad(&mut v,x2-0.010*scale/aspect,center_y-0.032*scale,x2,center_y+0.032*scale,[0.85,0.85,0.85,1.]);
    let x=layout.inventory[9].0;
    push_text_fitted(&mut v,"Escolha a oferta / retire a saída",x,0.295*scale,0.009*scale,
        p.2-x-0.02*scale/aspect,aspect,[0.90,0.92,0.90,1.0]);
    push_text_fitted(&mut v,"Shift: lotes / Esc: devolver itens",x,-0.54*scale,0.0075*scale,
        p.2-x-0.02*scale/aspect,aspect,[0.68,0.82,0.68,1.0]);
    push_cursor_with_icon(&mut v, cursor, mouse_ndc, aspect,
        |v, rect, view| push_menu_item_visual(v, rect, view, pack));
    v
}

#[cfg(test)]
mod tests_inventory_text_bounds {
    use super::*;
    use crate::texpack::{HudSpriteMesh, SpriteRect};

    #[cfg(feature="experimental-jukebox")]
    #[test]
    fn jukebox_lore_tooltip_custom_name_and_bounds(){
        let songs=crate::jukebox::SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:disc","description":"Fixture longer lore","length_in_seconds":1,"comparator_output":1}"#.to_vec())]);
        let mut data=crate::vanilla_data::VanillaData::default();
        data.jukebox_texts=crate::jukebox_text::JukeboxTextCatalog::bake(&songs,&Default::default());
        let view=SlotView{name:Some("disco cat"),custom_name:crate::item::ItemName::new("QA"),color:Some([1.;4]),..Default::default()};
        let font=std::collections::HashMap::new();let panel=(-0.5,-0.7,0.5,0.7);
        let draw=|data,mouse|{
            let mut v=Vec::new();push_java_item_tooltip_with_data(&mut v,panel,166.,mouse,view,&font,16./9.,data);v
        };
        for mouse in [(0.,0.),(0.99,0.99),(-0.99,-0.99)]{
            let plain=draw(None,mouse);let lore=draw(Some(&data),mouse);
            assert!(lore.len()>plain.len());
            assert!(lore.iter().any(|v|v.color==[0.68,0.68,0.68,1.]));
            assert!(lore.iter().all(|v|v.position.iter().all(|x|x.is_finite()&&x.abs()<=1.)));
            assert!(!plain.iter().any(|v|v.color==[0.68,0.68,0.68,1.]));
        }
        println!("JUKEBOX_LORE_HUD_OK corners=3 custom_name=1 missing=1 gray=1");
    }

    #[test]
    fn titulo_local_e_fallback_cabem_antes_da_grade() {
        for (width,height) in [(1280,720),(1920,1080),(650,900),(320,240)] {
            let aspect = width as f32/height as f32;
            let layout = java_inventory_layout(width,height);
            let p = layout.panel;
            let palette = "Fabricação".chars().map(|ch| (ch,HudSpriteMesh {
                width: 8, height: 8,
                rects: vec![SpriteRect {xyxy:[0,0,8,8],color:[255;4]}],
            })).collect();
            for font in [&std::collections::HashMap::new(),&palette] {
                let mut verts = Vec::new();
                push_java_inventory_label(&mut verts,p,aspect,font,"Fabricação",[97.,7.]);
                assert!(!verts.is_empty());
                for v in verts {
                    let [x,y] = v.position;
                    assert!(x >= layout.craft[0].0-0.01 && x < p.2);
                    assert!(y <= p.3 && y > layout.craft[0].3);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "hud_menu_icons_test.rs"]
mod hud_menu_icons_test;

#[cfg(test)]
#[path = "hud_f3_runs_test.rs"]
mod hud_f3_runs_test;

pub(crate) fn horse_equipment_layout(width: u32, height: u32) -> ChestLayout {
    let (width, height) = (width.max(1), height.max(1));
    let scale = ((width / 320).min(height / 240).max(1) as f32)
        .min(width as f32 / 176.0)
        .min(height as f32 / 166.0);
    let (dx, dy) = (2.0 * scale / width as f32, 2.0 * scale / height as f32);
    let rect = |x, y, w, h| ((x - 88.0) * dx, (83.0 - y - h) * dy,
                            (x + w - 88.0) * dx, (83.0 - y) * dy);
    let mut chest = [(0.0, 0.0, 0.0, 0.0); 54];
    chest[0] = rect(8.0, 20.0, 16.0, 16.0);
    chest[1] = rect(8.0, 38.0, 16.0, 16.0);
    ChestLayout {
        chest,
        chest_len: 2,
        inventory: std::array::from_fn(|i| {
            let y = if i < 9 { 142.0 } else { 84.0 + ((i - 9) / 9) as f32 * 18.0 };
            rect(8.0 + (i % 9) as f32 * 18.0, y, 16.0, 16.0)
        }),
        panel: rect(0.0, 0.0, 176.0, 166.0),
    }
}

pub(crate) fn build_horse_equipment_ui(
    aspect: f32,
    layout: &ChestLayout,
    gear: [SlotView; 2],
    inventory: &[SlotView; 36],
    cursor: Option<SlotView>,
    mouse_ndc: (f32, f32),
) -> Vec<HudVertex> {
    let mut v = Vec::with_capacity(2048);
    push_screen_veil(&mut v);
    let p = layout.panel;
    push_panel(&mut v, p, aspect);
    let pixel = (p.3 - p.1) / 166.0;
    let text_scale = pixel * 1.4;
    let color = [0.96, 0.93, 0.87, 1.0];
    push_text(&mut v, "Cavalo", layout.chest[0].0, p.3 - 6.0 * pixel, text_scale, aspect, color);
    for (i, label) in ["Sela", "Armadura"].iter().enumerate() {
        let slot = layout.chest[i];
        push_slot(&mut v, slot, gear[i], aspect, false);
        push_text(&mut v, label, slot.2 + 5.0 * pixel / aspect, slot.3 - 4.0 * pixel,
                  text_scale, aspect, color);
    }
    push_text(&mut v, "Inventário", layout.inventory[9].0, p.3 - 72.0 * pixel,
              text_scale, aspect, color);
    for (i, r) in layout.inventory.iter().enumerate() {
        push_slot(&mut v, *r, inventory[i], aspect, false);
    }
    push_cursor(&mut v, cursor, mouse_ndc, aspect);
    v
}

#[cfg(test)]
mod survival_hud_cache_bench {
    use super::*;
    use std::{hint::black_box,time::Instant};

    #[derive(Clone, Copy)]
    struct Frame {
        aspect:f32, selected:usize, slots:[SlotView;9], health:f32, hunger:f32,
        progress:Option<f32>, creative:bool, fraction:f32, level:u32,
        time:f32, hunger_effect:bool,
    }
    fn make_frames(case:usize) -> Vec<Frame> {
        let names=["pedra","trilho","espada de ferro","cenoura","vara de pescar",
            "pão","carne podre","areia","bússola"];
        (0..240).map(|i| {
            let mut slots=std::array::from_fn(|j| SlotView {
                color:Some([0.2+j as f32*0.07,0.6,0.35,1.]),
                count: if j==2 {1} else {64}, icon:if j==2 {IconKind::Sword} else {IconKind::Block},
                tile:j as u16, name:Some(names[j]), enchanted:j==2,
                durability_frac:if j==2 {Some(0.65)} else {None}, ..Default::default()
            });
            if case==1 {
                slots[0].count=64-(i/13) as u8;
                slots[2].durability_frac=Some(0.65-(i/17) as f32*0.025);
                slots[8].tile=i as u16%32;
                if i%61<4 { slots[4]=SlotView::default(); }
            } else if case==2 {
                for slot in &mut slots { slot.count=64-(i%63) as u8; }
            }
            Frame {
                aspect:if case==1 && i/60%2==1 {4./3.} else {16./9.},
                selected:(i/7)%9, slots, health:if case==0 {20.} else {20.-(i/30) as f32},
                hunger:if case==0 {18.} else {18.-(i/25) as f32},
                progress:(case!=0 && i%19<10).then_some((i%10) as f32/10.),
                creative:case==1 && i/40%3==1,
                fraction:if case==0 {0.43} else {(i/27%5) as f32/5.},
                level:if case==0 {23} else {(i/27) as u32},
                time:i as f32/180., hunger_effect:case!=0 && i/23%2==1,
            }
        }).collect()
    }
    fn draw(f:&Frame,cache:Option<&mut SurvivalHudCache>)->(bool,Vec<HudVertex>) {
        let mut split=false;
        let v= match cache {
            Some(cache)=>cache.build(f.aspect,f.selected,f.slots,f.health,f.hunger,f.progress,
                f.creative,f.fraction,f.level,f.time,f.hunger_effect,0.0,0,HeartStyle::Normal,Some(&mut split)),
            None=>build_survival_hud_layered(f.aspect,f.selected,f.slots,f.health,f.hunger,f.progress,
                f.creative,f.fraction,f.level,f.time,f.hunger_effect,Some(&mut split)),
        };
        (split,v)
    }
    fn time(frames:&[Frame],cached:bool)->f64 {
        let mut cache=SurvivalHudCache::default();
        let _=draw(&frames[0],cached.then_some(&mut cache));
        let begin=Instant::now();
        for f in frames {
            let result=draw(black_box(f),cached.then_some(&mut cache));
            black_box(result);
        }
        begin.elapsed().as_secs_f64()*1e6/frames.len() as f64
    }
    #[test]
    fn cache_hud_survival_preserva_geometria_e_mede_cpu() {
        let pack=java_hotbar_sprites().is_some();
        if std::env::var("TC_EXPECT_HUD_PACK").as_deref()==Ok("1") {
            assert!(pack,"a bancada não carregou HUD de Java");
            assert!(crate::texpack::item_icon("trilho").is_some(),"sem ícone local na bancada");
        }
        if std::env::var("TC_EXPECT_HUD_PACK").as_deref()==Ok("0") { assert!(!pack); }
        for (case,name) in ["stable","mixed","all_slots"].into_iter().enumerate() {
            let frames=make_frames(case);
            let mut cache=SurvivalHudCache::default();
            let mut vertices=0;
            for f in &frames {
                let (split,old)=draw(f,None);
                let (split_fast,fast)=draw(f,Some(&mut cache));
                assert_eq!(split,split_fast);
                assert_eq!(old,fast,"{name}: t={}",f.time);
                vertices+=old.len();
            }
            let mut samples=[Vec::new(),Vec::new()];
            for round in 0..9 {
                for j in [round%2,1-round%2] { samples[j].push(time(&frames,j==1)); }
            }
            for sample in &mut samples { sample.sort_by(f64::total_cmp); }
            println!("SURVIVAL_HUD_CACHE_OK pack={} case={name} frames=240 vertices={vertices} old_p50_us={:.3} new_p50_us={:.3} old_p90_us={:.3} new_p90_us={:.3}",
                pack as u8,samples[0][4],samples[1][4],samples[0][8],samples[1][8]);
        }
    }
}

#[cfg(test)]
mod armor_status_hud_tests {
    use super::*;
    use crate::{alchemy::{EffectKind,EffectSet},texpack::{HudSprites,Image}};

    fn pixel(rgb:[u8;3])->Option<Image> {Some(Image {width:1,height:1,rgba:vec![rgb[0],rgb[1],rgb[2],255]})}
    fn rgb(v:&HudVertex)->Vec<u8> {v.color[..3].iter().map(|c|(c*255.).round() as u8).collect()}
    #[test]
    fn armadura_meia_e_cheia_sobem_acima_da_absorcao() {
        let sprites=HudSprites { armor_empty:pixel([45,45,45]),armor_half:pixel([120,120,120]),
            armor_full:pixel([220,220,220]),..Default::default() };
        let aspect=16./9.;
        let mut v=Vec::new();
        push_armor_row(&mut v,aspect,0,0.,Some(&sprites));
        assert!(v.is_empty());
        push_armor_row(&mut v,aspect,7,0.,Some(&sprites));
        assert_eq!(v.len(),60);
        for i in 0..10 {
            let expect=if i<3 {[220,220,220]}else if i==3 {[120,120,120]}else{[45,45,45]};
            assert_eq!(rgb(&v[6*i]),expect);
        }
        let first=v[0].position[1];
        v.clear();
        push_armor_row(&mut v,aspect,7,4.,Some(&sprites));
        let (_,_,_,slot_h,_)=hotbar_geometry(aspect);
        assert!((v[0].position[1]-first-slot_h*0.5).abs()<1e-6);
        v.clear();
        push_armor_row(&mut v,aspect,7,0.,None);
        assert!(!v.is_empty());
        println!("ARMOR_HUD_OK icons=10 full=3 half=1 empty=6 zero=0 raised=1");
    }

    #[test]
    fn coracoes_status_usa_sprites_locais_e_mantem_saudavel() {
        let sprites=HudSprites {
            heart_container:pixel([30,30,30]),heart_full:pixel([220,20,20]),heart_half:pixel([180,15,15]),
            heart_poisoned_full:pixel([50,140,20]),heart_poisoned_half:pixel([40,110,15]),
            heart_withered_full:pixel([22,25,28]),heart_withered_half:pixel([35,38,42]),
            ..Default::default()
        };
        let rect=(0.,0.,1.,1.);
        let mut v=Vec::new();
        for (style,full,half) in [(HeartStyle::Normal,[220,20,20],[180,15,15]),
            (HeartStyle::Poisoned,[50,140,20],[40,110,15]),(HeartStyle::Withered,[22,25,28],[35,38,42])] {
            push_health_heart(&mut v,rect,1.,style,Some(&sprites));
            assert_eq!(rgb(v.last().unwrap()),full);
            v.clear();
            push_health_heart(&mut v,rect,0.5,style,Some(&sprites));
            assert_eq!(rgb(v.last().unwrap()),half);
            v.clear();
        }
        let mut effects=EffectSet::new();
        assert_eq!(HeartStyle::for_effects(&effects),HeartStyle::Normal);
        effects.apply(EffectKind::Poison,0,5.);
        assert_eq!(HeartStyle::for_effects(&effects),HeartStyle::Poisoned);
        effects.apply(EffectKind::Wither,0,5.);
        assert_eq!(HeartStyle::for_effects(&effects),HeartStyle::Poisoned);
        effects.remove(EffectKind::Poison);
        assert_eq!(HeartStyle::for_effects(&effects),HeartStyle::Withered);
        push_absorption_hearts_styled(&mut v,16./9.,2.,HeartStyle::Withered,Some(&sprites));
        assert_eq!(rgb(v.last().unwrap()),[22,25,28]);
        effects.clear();
        assert_eq!(HeartStyle::for_effects(&effects),HeartStyle::Normal);
        println!("HEART_STATUS_HUD_OK normal=1 poisoned=1 withered=1 halves=3 priority=1");
    }

    #[test]
    fn cache_invalida_armadura_e_efeito_sem_trocar_hotbar() {
        let mut cache=SurvivalHudCache::default();
        let slots=[SlotView::default();9];
        for (armor,health,abs,style) in [(0,20.,0.,HeartStyle::Normal),(7,13.,4.,HeartStyle::Poisoned),
            (7,13.,4.,HeartStyle::Withered),(0,13.,0.,HeartStyle::Normal)]{
            let mut split1=false;let mut split2=false;
            let cached=cache.build(16./9.,0,slots,health,10.,None,false,0.,0,1.,false,abs,armor,style,Some(&mut split1));
            let old=build_survival_hud_inner(16./9.,0,slots,health,10.,None,false,0.,0,1.,false,abs,armor,style,Some(&mut split2),None,None);
            assert_eq!(split1,split2);assert_eq!(cached,old);
        }
        println!("ARMOR_STATUS_CACHE_OK changes=4 exact=1");
    }
}

/// Letras da placa em coordenadas locais do painel. O atlas da
/// instalação já foi convertido em sprites; este resultado é cacheado
/// por texto/face na casca, não rebakeado por frame.
pub fn sign_line_mesh(text:&str)->Vec<[f32;2]>{
    let font=crate::texpack::global().map(|p|&p.hud().inventory_font);
    let px=0.008f32;
    let width=crate::sign::line_width(text)as f32*px;
    let mut x=-width*0.5;let mut out=Vec::new();
    for ch in text.chars(){
        if let Some(glyph)=font.and_then(|m|m.get(&ch)){
            let mut v=Vec::new();
            for r in &glyph.rects{
                let [a,b,c,d]=r.xyxy;
                push_quad(&mut v,x+a as f32*px,-(d as f32)*px,x+c as f32*px,-(b as f32)*px,[1.;4]);
            }
            out.extend(v.into_iter().map(|v|v.position));x+=(glyph.width+1)as f32*px;
        }else{
            let mut v=Vec::new();
            let mut buf=[0;4];let text=ch.encode_utf8(&mut buf);
            push_text_pass(&mut v,text,x,-0.016,px*7./5.,1.,[1.;4]);
            out.extend(v.into_iter().map(|v|v.position));x+=6.*px;
        }
    }
    out
}
pub const SIGN_DONE:Rect=(-0.27,-0.77,0.27,-0.61);
/// Tela própria: quatro linhas e botão concluído, sem inventário
/// nem cursor de item. A simulação do mundo continua.
pub fn sign_edit_hud(edit:&crate::sign::EditSign,aspect:f32)->Vec<HudVertex>{
    let mut out=Vec::new();
    push_quad(&mut out,-1.,-1.,1.,1.,[0.,0.,0.,0.55]);
    let hanging=matches!(crate::sign::SignPose::from_id(edit.id),Some(crate::sign::SignPose::Hanging(_)));
    push_text_centered(&mut out,if hanging{"Editar placa suspensa"}else{"Editar texto da placa"},0.,0.68,0.04,aspect,[1.;4]);
    let left=-0.48;let right=0.48;
    push_quad(&mut out,left,-0.42,right,0.45,[0.61,0.43,0.24,1.]);
    let font=crate::texpack::global().map(|p|&p.hud().inventory_font);
    let rgb=if edit.style==crate::sign::SignStyle::default(){[0.04,0.02,0.01]}else{edit.style.rgb()};
    let color=[rgb[0],rgb[1],rgb[2],1.];
    for i in 0..4{
        let line=&edit.text[i];let top=0.32-i as f32*0.18;
        if let Some(font)=font.filter(|f|inventory_font_width(line,f).is_some()){
            let width=inventory_font_width(line,font).unwrap_or(0.)*0.009;
            push_inventory_font(&mut out,line,(-width*0.5,top),(0.009,0.016),color,font);
        }else{
            push_text_centered(&mut out,line,0.,top,0.023,aspect,color);
        }
        if edit.line==i{
            push_quad(&mut out,left+0.02,top-0.12,right-0.02,top-0.117,[1.,1.,1.,0.8]);
        }
    }
    push_quad(&mut out,SIGN_DONE.0,SIGN_DONE.1,SIGN_DONE.2,SIGN_DONE.3,[0.35,0.35,0.35,1.]);
    push_text_centered(&mut out,"Concluído",0.,-0.632,0.026,aspect,[1.;4]);
    out
}

#[cfg(test)]
mod chorus_overlay_geometry_tests{
    use super::*;
    #[test]
    fn chorus_overlay_hotbar_cached_exact_and_vanishes(){
        let rect=(0.,0.,1.,1.);
        let mut slot=SlotView::new(IconKind::Generic,[0.6,0.2,0.6,1.],2);
        let mut cache=HudSlotCache::default();
        let mut base=Vec::new();
        push_hotbar_slot(&mut base,rect,slot,1.,true,Some(&mut cache));
        let color=[1.,1.,1.,127./255.];
        assert!(!base.iter().any(|v|v.color==color));
        for rows in [16,8,1,0]{
            slot.cooldown_rows=rows;
            let mut mesh=Vec::new();
            push_hotbar_slot(&mut mesh,rect,slot,1.,true,Some(&mut cache));
            let mut repeat=Vec::new();
            push_hotbar_slot(&mut repeat,rect,slot,1.,true,Some(&mut cache));
            assert_eq!(mesh,repeat);
            if rows==0{assert_eq!(mesh,base);continue;}
            assert_eq!(mesh.len(),base.len()+6);
            assert_eq!(&mesh[..base.len()],base.as_slice());
            let overlay=&mesh[base.len()..];
            assert!(overlay.iter().all(|v|v.color==color));
            assert_eq!(overlay[0].position,[0.11,0.11]);
            assert_eq!(overlay[2].position,[0.89,0.11+(0.89-0.11)*f32::from(rows)/16.]);
        }
        println!("CHORUS_OVERLAY_HOTBAR_OK quads=1 cache=1 zero_identical=1");
    }
}

#[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
#[path="hud/stonecutter_qa.rs"]
pub(crate) mod stonecutter_qa;

#[cfg(all(test,feature="qa-recovery-native-items"))]
#[test]
fn recovery_native_hud_fallback_dynamic(){
    use crate::recovery_native as n;
    let view=|frame|SlotView{color:Some([1.;4]),count:1,icon:IconKind::Compass,tile:frame,name:Some(n::COMPASS_NAME),..Default::default()};
    let mut a=Vec::new();let mut b=Vec::new();
    push_menu_item_visual(&mut a,(-0.1,-0.1,0.1,0.1),view(0),None);
    push_menu_item_visual(&mut b,(-0.1,-0.1,0.1,0.1),view(8),None);
    assert!(!a.is_empty()&&!b.is_empty());assert_ne!(bytemuck::cast_slice::<HudVertex,u8>(&a),bytemuck::cast_slice::<HudVertex,u8>(&b));
    println!("RECOVERY_NATIVE_HUD_FALLBACK_OK frames=2 different=1");
}

#[cfg(feature="qa-equine-cargo-app")]
pub(crate) fn equine_equipment_layout(width:u32,height:u32,chested:bool)->ChestLayout{
    let mut layout=horse_equipment_layout(width,height);
    let p=layout.panel;let dx=(p.2-p.0)/176.;let dy=(p.3-p.1)/166.;
    let rect=|x:f32,y:f32| (p.0+x*dx,p.3-(y+16.)*dy,p.0+(x+16.)*dx,p.3-y*dy);
    layout.chest[0]=rect(8.,18.);
    layout.chest[1..].fill((0.,0.,0.,0.));
    layout.chest_len=if chested{16}else{1};
    if chested{for i in 0..15{layout.chest[1+i]=rect(80.+(i%5)as f32*18.,18.+(i/5)as f32*18.);}}
    layout
}
#[cfg(feature="qa-equine-cargo-app")]
pub(crate) fn build_equine_equipment_ui(aspect:f32,layout:&ChestLayout,gear:&[SlotView],inventory:&[SlotView;36],cursor:Option<SlotView>,mouse:(f32,f32),title:&str)->Vec<HudVertex>{
    let mut v=Vec::with_capacity(2048);
    push_screen_veil(&mut v);let p=layout.panel;
    let pack=crate::texpack::global();
    let art=pack.and_then(|p|p.hud().equine_panels[usize::from(layout.chest_len>1)].as_ref());
    if let (Some(pack),Some(art))=(pack,art){
        push_baked_hud_sprite(&mut v,p,art);
        let font=&pack.hud().inventory_font;
        push_java_panel_label(&mut v,p,aspect,font,title,[8.,6.],166.);
        push_java_panel_label(&mut v,p,aspect,font,"Inventário",[8.,73.],166.);
        let mut hovered=None;
        for (&rect,&view) in layout.chest[..layout.chest_len].iter().zip(gear).chain(layout.inventory.iter().zip(inventory)){
            push_java_inventory_item(&mut v,rect,view,aspect,pack);
            if contains_slot(rect,mouse){hovered=Some(view);push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.40]);}
        }
        if let Some(view)=cursor{let s=layout.chest[0];let half=((s.2-s.0)*0.5,(s.3-s.1)*0.5);push_java_inventory_item(&mut v,(mouse.0-half.0,mouse.1-half.1,mouse.0+half.0,mouse.1+half.1),view,aspect,pack);}
        else if let Some(view)=hovered{push_java_item_tooltip(&mut v,p,166.,mouse,view,pack,aspect);}
    }else{
        push_panel(&mut v,p,aspect);
        let pixel=(p.3-p.1)/166.;let tint=[0.96,0.93,0.87,1.];
        push_text(&mut v,title,layout.chest[0].0,p.3-6.*pixel,pixel*1.4,aspect,tint);
        push_text(&mut v,"Inventário",layout.inventory[9].0,p.3-72.*pixel,pixel*1.4,aspect,tint);
        for (&rect,&view) in layout.chest[..layout.chest_len].iter().zip(gear).chain(layout.inventory.iter().zip(inventory)){push_slot(&mut v,rect,view,aspect,false);}
        push_cursor(&mut v,cursor,mouse,aspect);
    }
    v
}
