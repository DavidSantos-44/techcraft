//! Vela colocável (1–4 por bloco, 16 cores + sem cor, bolo com
//! vela), corda/trela funcional e ensopado suspeito com efeito.
//!
//! IDs reservados desta frente: blocos 2200–2299, itens 2200–2299.
//! Tiles novos só no fim do atlas (1144..=1171, depois da
//! ferraria; deslocados +54 no merge, ver texture.rs).
//!
//! Codificação da vela: quantidade (1–4) × acesa/apagada moram no
//! BlockId porque emissão de luz e forma derivam só do ID
//! (2200–2207). A cor (16 tingíveis; sem cor é ausência) mora num
//! mapa por posição no `World`, como os textos de placa. Bolo com
//! vela: 2208 apagada / 2209 acesa, cor no mesmo mapa. Flores
//! novas: 2210–2220. Itens: velas coloridas 2200–2215, flores
//! 2216–2226, variantes de ensopado por efeito 2227–2234 (a vela
//! sem cor, a trela e o ensopado genérico já existiam como saque
//! da arqueologia: itens 1935/1936/1929).
//!
//! Comportamento clássico (Java) como critério, código próprio e
//! nomes internos em pt-BR; nenhum asset embutido — texturas vêm
//! dos arquivos do David em runtime (texpack) com fallback
//! procedural (texture.rs).

use crate::alchemy::EffectKind;
use crate::block::BlockId;
use crate::dye_palette::DyeColor;
use crate::item::{ItemId, ITEM_CANDLE, ITEM_LEAD, ITEM_SUSPICIOUS_STEW};
use crate::math::{IVec3, Vec3};
use crate::mobs::MobKind;

// ---- Blocos (2200..=2220) ----------------------------------------

/// Primeira vela: índice = (quantidade-1)*2 + acesa.
pub const CANDLE_FIRST: BlockId = BlockId(2200);
pub const CANDLE_LAST: BlockId = BlockId(2207);
pub const CAKE_CANDLE: BlockId = BlockId(2208);
pub const CAKE_CANDLE_LIT: BlockId = BlockId(2209);
/// Flores novas (ordem de `FLOWERS`).
pub const FLOWER_FIRST: BlockId = BlockId(2210);
pub const FLOWER_LAST: BlockId = BlockId(2220);
pub const LAST: BlockId = FLOWER_LAST;

// ---- Itens (2200..=2234) -----------------------------------------

/// Velas coloridas na ordem de `DyeColor::ALL`.
pub const ITEM_CANDLE_COLORED_FIRST: ItemId = ItemId(2200);
/// Flores novas na ordem de `FLOWERS`.
pub const ITEM_FLOWER_FIRST: ItemId = ItemId(2216);
/// Variantes de ensopado por efeito (ordem de `STEW_VARIANTS`).
pub const ITEM_STEW_FIRST: ItemId = ItemId(2227);
pub const ITEM_LAST: ItemId = ItemId(2234);

// ---- Vela ---------------------------------------------------------

/// Estado de um bloco de vela (sem a cor, que é por posição).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandleState {
    /// 1..=4 velas no mesmo bloco.
    pub count: u8,
    pub lit: bool,
}

pub fn candle_block(count: u8, lit: bool) -> BlockId {
    let count = count.clamp(1, 4);
    BlockId(CANDLE_FIRST.0 + u16::from(count - 1) * 2 + u16::from(lit))
}

pub fn candle_state(id: BlockId) -> Option<CandleState> {
    if (CANDLE_FIRST.0..=CANDLE_LAST.0).contains(&id.0) {
        let n = id.0 - CANDLE_FIRST.0;
        Some(CandleState { count: (n / 2 + 1) as u8, lit: n % 2 == 1 })
    } else {
        None
    }
}

pub fn is_candle(id: BlockId) -> bool {
    candle_state(id).is_some()
}

pub fn is_cake_candle(id: BlockId) -> bool {
    id == CAKE_CANDLE || id == CAKE_CANDLE_LIT
}

/// Bloco que guarda cor por posição (vela ou bolo com vela).
pub fn has_candle_color(id: BlockId) -> bool {
    is_candle(id) || is_cake_candle(id)
}

pub fn is_lit_candle(id: BlockId) -> bool {
    candle_state(id).is_some_and(|s| s.lit) || id == CAKE_CANDLE_LIT
}

/// Nível de luz clássico: 3 por vela acesa (1→3, 2→6, 3→9, 4→12);
/// bolo com vela acesa emite 3; apagada emite 0.
pub fn candle_emission(id: BlockId) -> u8 {
    match candle_state(id) {
        Some(s) if s.lit => s.count * 3,
        _ if id == CAKE_CANDLE_LIT => 3,
        _ => 0,
    }
}

/// Item de vela de uma cor (`None` = sem cor, item já existente).
pub fn candle_item(color: Option<DyeColor>) -> ItemId {
    match color {
        None => ITEM_CANDLE,
        Some(c) => ItemId(ITEM_CANDLE_COLORED_FIRST.0 + c as u16),
    }
}

/// Cor de um item de vela: `Some(None)` sem cor, `Some(Some(c))`
/// colorida, `None` se o item não é vela.
pub fn candle_item_color(item: ItemId) -> Option<Option<DyeColor>> {
    if item == ITEM_CANDLE {
        return Some(None);
    }
    let n = item.0.checked_sub(ITEM_CANDLE_COLORED_FIRST.0)?;
    DyeColor::ALL.get(n as usize).map(|c| Some(*c))
}

pub fn is_candle_item(item: ItemId) -> bool {
    candle_item_color(item).is_some()
}

/// Nome interno da vela colorida ("vela vermelha" etc.). A vela sem
/// cor mantém o nome já existente ("vela").
pub fn candle_name(color: DyeColor) -> &'static str {
    match color {
        DyeColor::White => "vela branca",
        DyeColor::Orange => "vela laranja",
        DyeColor::Magenta => "vela magenta",
        DyeColor::LightBlue => "vela azul-clara",
        DyeColor::Yellow => "vela amarela",
        DyeColor::Lime => "vela verde-limao",
        DyeColor::Pink => "vela rosa",
        DyeColor::Gray => "vela cinza",
        DyeColor::LightGray => "vela cinza-clara",
        DyeColor::Cyan => "vela ciano",
        DyeColor::Purple => "vela roxa",
        DyeColor::Blue => "vela azul",
        DyeColor::Brown => "vela marrom",
        DyeColor::Green => "vela verde",
        DyeColor::Red => "vela vermelha",
        DyeColor::Black => "vela preta",
    }
}

/// Identificador clássico da vela colorida (para textura/modelo dos
/// arquivos do David em runtime; nada é embutido).
pub fn candle_asset_id(color: DyeColor) -> &'static str {
    match color {
        DyeColor::White => "white_candle",
        DyeColor::Orange => "orange_candle",
        DyeColor::Magenta => "magenta_candle",
        DyeColor::LightBlue => "light_blue_candle",
        DyeColor::Yellow => "yellow_candle",
        DyeColor::Lime => "lime_candle",
        DyeColor::Pink => "pink_candle",
        DyeColor::Gray => "gray_candle",
        DyeColor::LightGray => "light_gray_candle",
        DyeColor::Cyan => "cyan_candle",
        DyeColor::Purple => "purple_candle",
        DyeColor::Blue => "blue_candle",
        DyeColor::Brown => "brown_candle",
        DyeColor::Green => "green_candle",
        DyeColor::Red => "red_candle",
        DyeColor::Black => "black_candle",
    }
}

// ---- Flores novas e ensopado suspeito -----------------------------

/// Uma flor nova: bloco+item colocável, corante clássico e efeito
/// que ela dá ao ensopado suspeito (efeito, duração em segundos).
#[derive(Clone, Copy, Debug)]
pub struct FlowerDef {
    pub name: &'static str,
    /// Identificador clássico (textura/modelo em runtime).
    pub asset_id: &'static str,
    pub color: [f32; 3],
    /// Corante clássico da flor (1 flor → 1 corante).
    pub dye: DyeColor,
    pub stew: (EffectKind, f32),
}

/// Flores que faltavam para o ensopado clássico. Papoula é a
/// "flor" genérica já existente e dente-de-leão já existia; a rosa
/// do wither não nasce na geração (no clássico vem de morte causada
/// pelo wither — fonte ainda não implementada, ver relatório).
pub const FLOWERS: [FlowerDef; 11] = [
    FlowerDef { name: "orquidea azul", asset_id: "blue_orchid", color: [0.35, 0.62, 0.92], dye: DyeColor::LightBlue, stew: (EffectKind::Saturation, 0.35) },
    FlowerDef { name: "alio", asset_id: "allium", color: [0.72, 0.45, 0.92], dye: DyeColor::Magenta, stew: (EffectKind::FireResistance, 4.0) },
    FlowerDef { name: "tulipa vermelha", asset_id: "red_tulip", color: [0.85, 0.20, 0.18], dye: DyeColor::Red, stew: (EffectKind::Weakness, 9.0) },
    FlowerDef { name: "tulipa laranja", asset_id: "orange_tulip", color: [0.94, 0.52, 0.16], dye: DyeColor::Orange, stew: (EffectKind::Weakness, 9.0) },
    FlowerDef { name: "tulipa branca", asset_id: "white_tulip", color: [0.94, 0.94, 0.90], dye: DyeColor::LightGray, stew: (EffectKind::Weakness, 9.0) },
    FlowerDef { name: "tulipa rosa", asset_id: "pink_tulip", color: [0.95, 0.62, 0.76], dye: DyeColor::Pink, stew: (EffectKind::Weakness, 9.0) },
    FlowerDef { name: "margarida", asset_id: "oxeye_daisy", color: [0.96, 0.94, 0.82], dye: DyeColor::LightGray, stew: (EffectKind::Regeneration, 8.0) },
    // Aciano: no clássico o efeito é salto (jump boost), não pressa.
    FlowerDef { name: "aciano", asset_id: "cornflower", color: [0.35, 0.45, 0.95], dye: DyeColor::Blue, stew: (EffectKind::Leaping, 6.0) },
    FlowerDef { name: "lirio do vale", asset_id: "lily_of_the_valley", color: [0.90, 0.96, 0.88], dye: DyeColor::White, stew: (EffectKind::Poison, 12.0) },
    FlowerDef { name: "rosa do wither", asset_id: "wither_rose", color: [0.22, 0.18, 0.22], dye: DyeColor::Black, stew: (EffectKind::Wither, 8.0) },
    FlowerDef { name: "flor azul-clara", asset_id: "azure_bluet", color: [0.82, 0.88, 0.96], dye: DyeColor::LightGray, stew: (EffectKind::Weakness, 9.0) },
];

pub fn flower_block(index: usize) -> BlockId {
    BlockId(FLOWER_FIRST.0 + index as u16)
}

pub fn flower_item(index: usize) -> ItemId {
    ItemId(ITEM_FLOWER_FIRST.0 + index as u16)
}

pub fn flower_index_of_block(id: BlockId) -> Option<usize> {
    let n = id.0.checked_sub(FLOWER_FIRST.0)? as usize;
    (n < FLOWERS.len()).then_some(n)
}

pub fn flower_index_of_item(item: ItemId) -> Option<usize> {
    let n = item.0.checked_sub(ITEM_FLOWER_FIRST.0)? as usize;
    (n < FLOWERS.len()).then_some(n)
}

pub fn is_new_flower(id: BlockId) -> bool {
    flower_index_of_block(id).is_some()
}

/// Variantes de ensopado por efeito (item distinto por efeito,
/// mesmo nome "ensopado suspeito": o efeito fica oculto, como no
/// clássico). Duração clássica em segundos.
pub const STEW_VARIANTS: [(EffectKind, f32); 8] = [
    (EffectKind::Saturation, 0.35),
    (EffectKind::NightVision, 5.0),
    (EffectKind::FireResistance, 4.0),
    (EffectKind::Weakness, 9.0),
    (EffectKind::Regeneration, 8.0),
    (EffectKind::Leaping, 6.0),
    (EffectKind::Poison, 12.0),
    (EffectKind::Wither, 8.0),
];

pub fn stew_variant_item(effect: EffectKind) -> Option<ItemId> {
    STEW_VARIANTS
        .iter()
        .position(|(e, _)| *e == effect)
        .map(|i| ItemId(ITEM_STEW_FIRST.0 + i as u16))
}

/// Efeito (e duração) de um item de ensopado suspeito; o genérico
/// já existente (1929) não tem efeito.
pub fn stew_effect(item: ItemId) -> Option<(EffectKind, f32)> {
    let n = item.0.checked_sub(ITEM_STEW_FIRST.0)? as usize;
    STEW_VARIANTS.get(n).copied()
}

pub fn is_stew_item(item: ItemId) -> bool {
    item == ITEM_SUSPICIOUS_STEW || stew_effect(item).is_some()
}

/// Ensopado que sai de uma flor: item da variante do efeito dela.
/// `None` se a flor não entra no ensopado clássico.
pub fn stew_from_flower(flower: ItemId) -> Option<ItemId> {
    if let Some(i) = flower_index_of_item(flower) {
        return stew_variant_item(FLOWERS[i].stew.0);
    }
    match flower {
        // Dente-de-leão e orquídea azul: saciedade.
        crate::dye_palette::DANDELION_ITEM => stew_variant_item(EffectKind::Saturation),
        // Papoula ("flor" genérica já existente): visão noturna.
        crate::item::ITEM_FLOWER => stew_variant_item(EffectKind::NightVision),
        _ => None,
    }
}

/// Variante determinística para fontes sem flor definida (saque da
/// arqueologia): qualquer um dos 8 efeitos, como no clássico.
pub fn stew_variant_from_hash(hash: u64) -> ItemId {
    ItemId(ITEM_STEW_FIRST.0 + (hash % STEW_VARIANTS.len() as u64) as u16)
}

// ---- Corda (trela) ------------------------------------------------

/// Âncora da corda de um mob amarrado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeashAnchor {
    Player,
    Fence(IVec3),
}

/// A partir desta distância (blocos) a corda puxa o mob.
pub const LEASH_PULL_DIST: f32 = 6.0;
/// Nesta distância a corda rompe e dropa a trela (clássico ~10).
pub const LEASH_BREAK_DIST: f32 = 10.0;

/// Mobs amarráveis: passivos/domesticáveis. Hostil e chefe nunca.
/// Aldeão/golem e cavalo (frota separada) ficam fora nesta frente.
pub fn leashable(kind: MobKind) -> bool {
    matches!(
        kind,
        MobKind::Pig
            | MobKind::Sheep
            | MobKind::Cow
            | MobKind::Chicken
            | MobKind::Rabbit
            | MobKind::MooshroomRed
            | MobKind::MooshroomBrown
            | MobKind::Wolf
            | MobKind::Cat
            | MobKind::Armadillo
            | MobKind::Camel
            | MobKind::Sniffer
            | MobKind::Squid
            | MobKind::GlowSquid
            | MobKind::Turtle
            | MobKind::Dolphin
            | MobKind::Fox
            | MobKind::PolarBear
            | MobKind::Panda
            | MobKind::Hoglin
            | MobKind::Strider
    )
}

/// Código estável da espécie amarrável no save (não é o discriminante
/// do enum: reordenar `MobKind` não pode quebrar save).
pub fn leash_kind_code(kind: MobKind) -> Option<u16> {
    Some(match kind {
        MobKind::Pig => 0,
        MobKind::Sheep => 1,
        MobKind::Cow => 2,
        MobKind::Chicken => 3,
        MobKind::Rabbit => 4,
        MobKind::MooshroomRed => 5,
        MobKind::MooshroomBrown => 6,
        MobKind::Wolf => 7,
        MobKind::Cat => 8,
        MobKind::Armadillo => 9,
        MobKind::Camel => 10,
        MobKind::Sniffer => 11,
        MobKind::Squid => 12,
        MobKind::GlowSquid => 13,
        MobKind::Turtle => 14,
        MobKind::Dolphin => 15,
        MobKind::Fox => 16,
        MobKind::PolarBear => 17,
        MobKind::Panda => 18,
        MobKind::Hoglin => 19,
        MobKind::Strider => 20,
        _ => return None,
    })
}

pub fn leash_kind_from_code(code: u16) -> Option<MobKind> {
    Some(match code {
        0 => MobKind::Pig,
        1 => MobKind::Sheep,
        2 => MobKind::Cow,
        3 => MobKind::Chicken,
        4 => MobKind::Rabbit,
        5 => MobKind::MooshroomRed,
        6 => MobKind::MooshroomBrown,
        7 => MobKind::Wolf,
        8 => MobKind::Cat,
        9 => MobKind::Armadillo,
        10 => MobKind::Camel,
        11 => MobKind::Sniffer,
        12 => MobKind::Squid,
        13 => MobKind::GlowSquid,
        14 => MobKind::Turtle,
        15 => MobKind::Dolphin,
        16 => MobKind::Fox,
        17 => MobKind::PolarBear,
        18 => MobKind::Panda,
        19 => MobKind::Hoglin,
        20 => MobKind::Strider,
        _ => return None,
    })
}

/// Registro de corda arquivado no `World` para o save: identidade e
/// retrato mínimo do mob, para reanexar ao mob restaurado pelo
/// canal próprio (curral/lobo/tatu/lula) ou recriar o passivo que
/// não persistiria sozinho (gato, coelho etc.).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeashRecord {
    pub mob_id: u64,
    pub kind: MobKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub anchor: LeashAnchor,
}

/// Resultado da física simples da coleira num passo de IA.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeashPull {
    /// Dentro do alcance: IA normal.
    Free,
    /// Puxa em direção à âncora (direção horizontal normalizada e
    /// multiplicador de velocidade, maior quanto mais esticada).
    Pull { dir: Vec3, speed_scale: f32 },
    /// Esticou demais: rompe e dropa a trela.
    Break,
}

pub fn leash_pull(mob_pos: Vec3, anchor_pos: Vec3) -> LeashPull {
    let delta = anchor_pos - mob_pos;
    let dist = delta.length();
    if !dist.is_finite() || dist > LEASH_BREAK_DIST {
        return LeashPull::Break;
    }
    if dist <= LEASH_PULL_DIST {
        return LeashPull::Free;
    }
    let flat = Vec3::new(delta.x, 0.0, delta.z);
    let dir = if flat.length() > 0.001 {
        flat.normalized()
    } else {
        Vec3::ZERO
    };
    // Quanto mais esticada, mais rápido o mob acompanha (sem
    // teleporte: continua colidindo com o mundo no passo normal).
    let speed_scale = 1.0 + (dist - LEASH_PULL_DIST) / (LEASH_BREAK_DIST - LEASH_PULL_DIST) * 1.6;
    LeashPull::Pull { dir, speed_scale }
}

/// Item da corda (já existia como saque: "trela", 1936).
pub const LEAD_ITEM: ItemId = ITEM_LEAD;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vela_corda_ids_dentro_da_faixa_reservada() {
        for raw in CANDLE_FIRST.0..=LAST.0 {
            assert!((2200..=2299).contains(&raw));
        }
        for raw in ITEM_CANDLE_COLORED_FIRST.0..=ITEM_LAST.0 {
            assert!((2200..=2299).contains(&raw));
        }
        assert_eq!(LAST, BlockId(2220));
        assert_eq!(ITEM_LAST, ItemId(2234));
    }

    #[test]
    fn vela_estados_quantidade_acesa_e_luz_classica() {
        for count in 1..=4u8 {
            for lit in [false, true] {
                let id = candle_block(count, lit);
                assert_eq!(candle_state(id), Some(CandleState { count, lit }));
                assert_eq!(candle_emission(id), if lit { count * 3 } else { 0 });
            }
        }
        // 1→3, 2→6, 3→9, 4→12; bolo com vela acesa → 3.
        assert_eq!(candle_emission(candle_block(1, true)), 3);
        assert_eq!(candle_emission(candle_block(4, true)), 12);
        assert_eq!(candle_emission(CAKE_CANDLE_LIT), 3);
        assert_eq!(candle_emission(CAKE_CANDLE), 0);
        assert!(candle_state(CAKE_CANDLE).is_none());
        assert!(has_candle_color(CAKE_CANDLE_LIT));
    }

    #[test]
    fn vela_cores_item_ida_e_volta() {
        assert_eq!(candle_item(None), ITEM_CANDLE);
        assert_eq!(candle_item_color(ITEM_CANDLE), Some(None));
        for color in DyeColor::ALL {
            let item = candle_item(Some(color));
            assert_eq!(candle_item_color(item), Some(Some(color)));
            assert!(is_candle_item(item));
        }
        assert!(!is_candle_item(ITEM_LEAD));
        assert_eq!(candle_item_color(ITEM_LEAD), None);
    }

    #[test]
    fn ensopado_efeito_classico_por_flor() {
        // Dente-de-leão/orquídea azul saciedade, papoula visão
        // noturna, allium resistência ao fogo, tulipas e flor
        // azul-clara fraqueza, margarida regeneração, aciano SALTO
        // (clássico; não pressa), lírio do vale veneno, rosa do
        // wither murcha.
        let casos: [(ItemId, EffectKind, f32); 13] = [
            (crate::dye_palette::DANDELION_ITEM, EffectKind::Saturation, 0.35),
            (crate::item::ITEM_FLOWER, EffectKind::NightVision, 5.0),
            (flower_item(0), EffectKind::Saturation, 0.35),
            (flower_item(1), EffectKind::FireResistance, 4.0),
            (flower_item(2), EffectKind::Weakness, 9.0),
            (flower_item(3), EffectKind::Weakness, 9.0),
            (flower_item(4), EffectKind::Weakness, 9.0),
            (flower_item(5), EffectKind::Weakness, 9.0),
            (flower_item(6), EffectKind::Regeneration, 8.0),
            (flower_item(7), EffectKind::Leaping, 6.0),
            (flower_item(8), EffectKind::Poison, 12.0),
            (flower_item(9), EffectKind::Wither, 8.0),
            (flower_item(10), EffectKind::Weakness, 9.0),
        ];
        for (flor, efeito, duracao) in casos {
            let stew = stew_from_flower(flor).expect("flor do ensopado");
            assert_eq!(stew_effect(stew), Some((efeito, duracao)), "flor {flor:?}");
            assert!(is_stew_item(stew));
        }
        assert_eq!(stew_effect(ITEM_SUSPICIOUS_STEW), None);
        assert!(is_stew_item(ITEM_SUSPICIOUS_STEW));
        // Hash do saque sempre cai numa variante com efeito.
        for h in 0..64u64 {
            assert!(stew_effect(stew_variant_from_hash(h)).is_some());
        }
    }

    #[test]
    fn corda_so_amarrra_passivo_e_domesticavel() {
        for kind in [
            MobKind::Pig, MobKind::Sheep, MobKind::Cow, MobKind::Chicken,
            MobKind::Rabbit, MobKind::MooshroomRed, MobKind::MooshroomBrown,
            MobKind::Wolf, MobKind::Cat, MobKind::Armadillo, MobKind::Camel,
            MobKind::Sniffer, MobKind::Squid, MobKind::GlowSquid,
        ] {
            assert!(leashable(kind), "{kind:?}");
            let code = leash_kind_code(kind).unwrap();
            assert_eq!(leash_kind_from_code(code), Some(kind));
        }
        for kind in [
            MobKind::Zombie, MobKind::Skeleton, MobKind::Creeper,
            MobKind::Villager, MobKind::Golem, MobKind::Enderman,
            MobKind::Witch, MobKind::PiglinBrute, MobKind::ElderGuardian,
            MobKind::Evoker, MobKind::Vex, MobKind::Creaking,
        ] {
            assert!(!leashable(kind), "{kind:?}");
            assert_eq!(leash_kind_code(kind), None);
        }
    }

    #[test]
    fn corda_puxa_a_partir_de_6_e_rompe_a_10() {
        let anchor = Vec3::new(0.0, 64.0, 0.0);
        assert_eq!(leash_pull(Vec3::new(5.9, 64.0, 0.0), anchor), LeashPull::Free);
        assert_eq!(leash_pull(Vec3::new(6.0, 64.0, 0.0), anchor), LeashPull::Free);
        match leash_pull(Vec3::new(8.0, 64.0, 0.0), anchor) {
            LeashPull::Pull { dir, speed_scale } => {
                assert!(dir.x < -0.99 && dir.y == 0.0);
                assert!(speed_scale > 1.0);
            }
            other => panic!("esperava puxar, veio {other:?}"),
        }
        // Mais esticada puxa mais rápido.
        let perto = match leash_pull(Vec3::new(6.5, 64.0, 0.0), anchor) {
            LeashPull::Pull { speed_scale, .. } => speed_scale,
            _ => unreachable!(),
        };
        let longe = match leash_pull(Vec3::new(9.5, 64.0, 0.0), anchor) {
            LeashPull::Pull { speed_scale, .. } => speed_scale,
            _ => unreachable!(),
        };
        assert!(longe > perto);
        assert_eq!(leash_pull(Vec3::new(10.1, 64.0, 0.0), anchor), LeashPull::Break);
        assert_eq!(leash_pull(Vec3::new(f32::NAN, 64.0, 0.0), anchor), LeashPull::Break);
    }

    #[test]
    fn vela_corda_registros_e_tiles() {
        let blocks = crate::block::BlockRegistry::new();
        assert_eq!(blocks.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // ate 3600 (cerco; fauna 3500; vela/corda até 2220)
        for count in 1..=4u8 {
            for lit in [false, true] {
                let def = blocks.get(candle_block(count, lit));
                assert_eq!(def.emission, candle_emission(candle_block(count, lit)));
                assert_eq!(def.drop, Some((crate::item::ITEM_CANDLE, count, count)));
                assert!(!crate::block::is_full_cube(candle_block(count, lit)));
                assert_eq!(crate::block::shape_boxes(candle_block(count, lit)).len(), count as usize);
            }
        }
        assert_eq!(blocks.get(CAKE_CANDLE_LIT).emission, 3);
        for i in 0..FLOWERS.len() {
            assert!(crate::block::is_plant(flower_block(i)));
            assert!(crate::block::is_cross_plant(flower_block(i)));
            assert_eq!(blocks.get(flower_block(i)).drop, Some((flower_item(i), 1, 1)));
        }
        let items = crate::item::ItemRegistry::new();
        let mut ids: Vec<u16> = items.ids().map(|id| id.0).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "item duplicado");
        for color in DyeColor::ALL {
            let def = items.get(candle_item(Some(color))).expect("vela colorida");
            assert_eq!(def.places, Some(candle_block(1, false)));
        }
        assert_eq!(items.get(crate::item::ITEM_CANDLE).unwrap().places,
            Some(candle_block(1, false)));
        for i in 0..FLOWERS.len() {
            assert_eq!(items.get(flower_item(i)).unwrap().places, Some(flower_block(i)));
            assert_eq!(items.item_for_block(flower_block(i)), Some(flower_item(i)));
        }
        for i in 0..STEW_VARIANTS.len() {
            let item = ItemId(ITEM_STEW_FIRST.0 + i as u16);
            let def = items.get(item).expect("variante de ensopado");
            assert_eq!(def.max_stack, 1);
            assert_eq!(def.food.map(|f| (f.hunger, f.saturation)), Some((6, 7.2)));
            assert_eq!(items.food_remainder(item), Some(crate::item::ITEM_BOWL));
        }
        // Tiles novos so no fim do atlas (1144..=1171), +28 depois
        // da ferraria (1099..=1143), sem deslocar existentes.
        assert_eq!(crate::texture::TILE_CANDLE_COLORED_FIRST, (1144+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::TILE_FLOWER_FIRST, (1160+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::TILE_CAKE_CANDLE, (1171+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::TILE_VELA_CORDA_LAST, (1171+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258) // +16 jardim pálido (1172..=1187) +5 fortalezas (1188..=1192) +11 tartaruga (1193..=1203)
    }

    #[test]
    fn vela_corda_receitas_classicas() {
        use crate::crafting::{find_recipe, recipes};
        use crate::item as it;
        let all = recipes();
        let grid = |cells: &[Option<ItemId>]| {
            find_recipe(&all, cells, 3, 3).map(|r| (r.output, r.output_count))
        };
        let n: Option<ItemId> = None;
        // Vela: fio sobre favo de mel.
        assert_eq!(grid(&[Some(it::ITEM_STRING), n, n,
                           Some(it::ITEM_HONEYCOMB), n, n, n, n, n]),
            Some((it::ITEM_CANDLE, 1)));
        // Tingimento: vela sem cor e ja colorida.
        assert_eq!(grid(&[Some(it::ITEM_CANDLE), Some(DyeColor::Red.dye()), n,
                           n, n, n, n, n, n]),
            Some((candle_item(Some(DyeColor::Red)), 1)));
        assert_eq!(grid(&[Some(candle_item(Some(DyeColor::Blue))),
                           Some(DyeColor::Red.dye()), n, n, n, n, n, n, n]),
            Some((candle_item(Some(DyeColor::Red)), 1)));
        // Trela: 4 fios + bola de slime rende 2.
        let f = Some(it::ITEM_STRING);
        assert_eq!(grid(&[f, f, n, f, Some(it::ITEM_SLIME_BALL), n, n, n, f]),
            Some((it::ITEM_LEAD, 2)));
        // Ensopado: tigela + cogumelos + flor (aciano = salto).
        let stew = stew_from_flower(flower_item(7)).unwrap();
        assert_eq!(grid(&[Some(it::ITEM_BOWL), Some(it::ITEM_BROWN_MUSHROOM),
                           Some(it::ITEM_RED_MUSHROOM), Some(flower_item(7)), n, n, n, n, n]),
            Some((stew, 1)));
        assert_eq!(stew_effect(stew), Some((EffectKind::Leaping, 6.0)));
        // Corante da flor nova.
        assert_eq!(grid(&[Some(flower_item(7)), n, n, n, n, n, n, n, n]),
            Some((DyeColor::Blue.dye(), 1)));
    }

    #[test]
    fn ensopado_comer_aplica_efeito_e_devolve_tigela() {
        let items = crate::item::ItemRegistry::new();
        for (flor, efeito, _dur) in [
            (crate::dye_palette::DANDELION_ITEM, EffectKind::Saturation, 0.35),
            (crate::item::ITEM_FLOWER, EffectKind::NightVision, 5.0),
            (flower_item(8), EffectKind::Poison, 12.0),
        ] {
            let stew = stew_from_flower(flor).unwrap();
            let mut survival = crate::survival::SurvivalState::new();
            survival.hunger = 10.0;
            survival.inventory.slots[0] =
                Some(crate::item::ItemStack::new(&items, stew, 1));
            assert!(survival.eat_selected(&items), "come {stew:?}");
            assert!(survival.effects.has(efeito), "efeito {efeito:?}");
            assert_eq!(survival.inventory.slots[0].map(|s| s.item),
                Some(crate::item::ITEM_BOWL));
            assert_eq!(survival.hunger, 16.0);
        }
        // Saciedade: 0,35 s = 7 pulsos de +1 fome/+2 saturacao.
        let stew = stew_from_flower(crate::dye_palette::DANDELION_ITEM).unwrap();
        let mut survival = crate::survival::SurvivalState::new();
        survival.hunger = 4.0;
        survival.saturation = 0.0;
        survival.inventory.slots[0] = Some(crate::item::ItemStack::new(&items, stew, 1));
        assert!(survival.eat_selected(&items));
        assert_eq!(survival.hunger, 10.0); // +6 do ensopado
        for _ in 0..20 { survival.tick(0.05); }
        assert!(!survival.effects.has(EffectKind::Saturation));
        assert_eq!(survival.hunger, 17.0); // +7 dos pulsos
        assert!(survival.saturation > 7.0);
    }

    #[test]
    fn corda_mob_segue_puxa_rompe_e_morre_dropando() {
        let mut world = crate::world::World::new(4242);
        // Chao plano de pedra em y=100.
        for x in -4..24 {
            for z in -4..8 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::STONE);
            }
        }
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut pig = crate::mobs::Mob::new(MobKind::Pig, Vec3::new(8.5, 101.0, 0.5), 77);
        pig.leash = Some(LeashAnchor::Player);
        let mut mobs = vec![pig];
        let start_x = mobs[0].pos.x;
        for _ in 0..40 {
            crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.05);
        }
        assert_eq!(mobs.len(), 1);
        assert!(mobs[0].pos.x < start_x - 0.5, "puxou: {} -> {}", start_x, mobs[0].pos.x);
        assert!(mobs[0].leash.is_some());
        // Longe demais: rompe e reporta o drop.
        mobs[0].pos = Vec3::new(12.5, 101.0, 0.5);
        let outcome = crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.05);
        assert!(mobs[0].leash.is_none());
        assert_eq!(outcome.leash_breaks.len(), 1);
        // Cerca: ancora segura; cerca sumindo rompe.
        world.set_block_quiet(IVec3::new(16, 101, 0), crate::block::OAK_FENCE);
        mobs[0].pos = Vec3::new(8.5, 101.0, 0.5);
        mobs[0].leash = Some(LeashAnchor::Fence(IVec3::new(16, 101, 0)));
        let outcome = crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.05);
        assert!(outcome.leash_breaks.is_empty());
        assert!(mobs[0].leash.is_some());
        world.set_block_quiet(IVec3::new(16, 101, 0), crate::block::AIR);
        let outcome = crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.05);
        assert_eq!(outcome.leash_breaks.len(), 1);
        assert!(mobs[0].leash.is_none());
        // Morte amarrado reporta leashed p/ casca dropar a trela.
        mobs[0].leash = Some(LeashAnchor::Player);
        mobs[0].health = 0.0;
        let outcome = crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.05);
        assert_eq!(outcome.deaths.len(), 1);
        assert!(outcome.deaths[0].leashed);
        // Hostil nao e amarrável (lista fechada).
        assert!(!leashable(MobKind::Zombie));
    }

    #[test]
    fn vela_corda_save_roundtrip_e_sem_dados_nao_forca_v115() {
        use std::collections::HashMap;
        let furnaces = HashMap::new();
        // Sem cor/corda: versao nao e a 115.
        let plain = crate::world::World::new(99);
        let bytes = crate::save::game_to_bytes(&plain, None, &furnaces);
        assert_ne!(crate::save::save_version_of(&bytes),
            Some(crate::save::SAVE_VERSION_VELA_CORDA));
        let back = crate::save::game_from_bytes(&bytes).expect("reabre sem v115");
        assert!(back.world.candle_colors().is_empty());
        assert!(back.world.leash_archive().is_empty());
        // Com vela colorida acesa + corda na cerca: V115 e volta igual.
        let mut world = crate::world::World::new(99);
        let at = IVec3::new(3, 120, 3);
        world.set_block_quiet(at, candle_block(3, true));
        world.set_candle_color(at, Some(DyeColor::Purple));
        let cake_at = IVec3::new(5, 120, 3);
        world.set_block_quiet(cake_at, CAKE_CANDLE_LIT);
        world.set_candle_color(cake_at, Some(DyeColor::Red));
        world.set_leash_archive(vec![LeashRecord {
            mob_id: 12345, kind: MobKind::Cat,
            pos: Vec3::new(3.5, 121.0, 3.5), yaw: 1.25, health: 8.0,
            anchor: LeashAnchor::Fence(IVec3::new(4, 120, 3)),
        }]);
        let bytes = crate::save::game_to_bytes(&world, None, &furnaces);
        assert_eq!(crate::save::save_version_of(&bytes),
            Some(crate::save::SAVE_VERSION_VELA_CORDA));
        let back = crate::save::game_from_bytes(&bytes).expect("reabre v115");
        assert_eq!(back.versao, crate::save::SAVE_VERSION_VELA_CORDA);
        assert_eq!(back.world.get_block(at), candle_block(3, true));
        assert_eq!(back.world.candle_color(at), Some(DyeColor::Purple));
        assert_eq!(back.world.candle_color(cake_at), Some(DyeColor::Red));
        assert_eq!(back.world.leash_archive().len(), 1);
        let record = back.world.leash_archive()[0];
        assert_eq!(record.mob_id, 12345);
        assert_eq!(record.kind, MobKind::Cat);
        assert_eq!(record.anchor, LeashAnchor::Fence(IVec3::new(4, 120, 3)));
        // Corromper um byte do payload quebra o CRC.
        let mut corrupt = bytes.clone();
        let last = corrupt.len() - 20;
        corrupt[last] ^= 0xFF;
        assert!(crate::save::game_from_bytes(&corrupt).is_err());
    }

    #[test]
    fn arqueologia_saque_vela_colorida_e_ensopado_com_efeito() {
        let mut viu_vela = false;
        let mut viu_ensopado = false;
        for x in 0..400 {
            let item = crate::arqueologia::hidden_item(
                7, IVec3::new(x, 64, 0), crate::arqueologia::LootContext::TrailCommon);
            if crate::vela_corda::is_candle_item(item) {
                viu_vela = true;
                assert!(crate::vela_corda::candle_item_color(item).unwrap().is_some(),
                    "vela do saque sai tingida");
            }
            let item = crate::arqueologia::hidden_item(
                7, IVec3::new(x, 64, 0), crate::arqueologia::LootContext::DesertWell);
            if crate::vela_corda::is_stew_item(item) {
                viu_ensopado = true;
                assert!(crate::vela_corda::stew_effect(item).is_some(),
                    "ensopado do saque tem efeito");
            }
        }
        assert!(viu_vela && viu_ensopado);
    }
}
