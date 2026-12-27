//! Arqueologia vanilla (Java 1.21.1): pincel escavando areia e
//! cascalho suspeitos, fragmentos de cerâmica, vaso decorado,
//! ruínas de trilha enterradas e poço do deserto. Código e desenho
//! próprios, sem assets (o pacote local do jogador pode sobrescrever
//! os tiles pelos nomes vanilla em `texpack.rs`).
//!
//! IDs de bloco a partir de 1900 (1800s estruturas restantes);
//! itens a partir de 1900 em `item.rs`; tiles a partir de 1044 no
//! fim do atlas em `texture.rs` (depois dos mobs novos,
//! 1024..=1043), sem deslocar índice existente.
//!
//! O item escondido de cada bloco suspeito é determinístico por
//! (seed do mundo, posição, contexto de saque): o contexto vai
//! codificado no próprio ID do bloco (6 contextos × 4 estágios de
//! escavação = 1900..=1923), então não há estado extra para salvar
//! — o bloco no chunk já carrega contexto e estágio. Escavar até o
//! fim revela o item e o bloco vira areia/cascalho comum, como no
//! clássico; quebrar (ou deixar cair) antes perde o item para
//! sempre: o bloco não dropa nada, nem com Toque Suave.
//!
//! Contextos e tabelas (pesos do clássico):
//! - Templo do deserto (areia): diamante/esmeralda/TNT/pólvora e
//!   fragmentos arqueiro/mineiro/prêmio/caveira, 1/8 cada.
//! - Poço do deserto (areia): braços erguidos/cervejeiro 2/8;
//!   tijolo/esmeralda/graveto/ensopado suspeito 1/8.
//! - Ruína oceânica quente (areia): ovo de farejador e fragmentos
//!   pescador/abrigo/focinho 1/15; machado de ferro 1/15; carvão,
//!   esmeralda, trigo, enxada de madeira e pepita de ouro 2/15.
//! - Ruína oceânica fria (cascalho): fragmentos lâmina/explorador/
//!   enlutado/fartura 1/15; resto como a quente, sem o ovo.
//! - Ruínas de trilha comum (cascalho): materiais do dia a dia
//!   (corantes, vela, tijolo, argila, trigo, esmeralda...).
//! - Ruínas de trilha rara (cascalho): 7 fragmentos exclusivos,
//!   4 moldes de enfeite de armadura e o disco Relic, 1/12 cada.
//!
//! O pincel já existia (receita pena + cobre + graveto em
//! `crafting.rs`, durabilidade 64 em `armadillo.rs`); aqui ele ganha
//! o uso principal: escavar. Cada bloco escavado até o fim gasta 1
//! de durabilidade, como no clássico.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{biome_at, Biome};
use crate::block::{BlockId, AIR, COBBLESTONE, DIRT, GRAVEL, SAND, SANDSTONE, STONE_BRICKS, WATER};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::estruturas_restantes::{CHISELED_SANDSTONE, CUT_SANDSTONE, ORANGE_TERRACOTTA, SMOOTH_SANDSTONE};
use crate::generation::{terrain_height, SEA_LEVEL};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::world::World;

// ---- Blocos (1900..=1929) -------------------------------------------------

/// Contexto de saque de um bloco suspeito. A ordem define os IDs:
/// base = 1900 + contexto × 4 estágios.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LootContext {
    DesertPyramid,
    DesertWell,
    OceanWarm,
    OceanCold,
    TrailCommon,
    TrailRare,
}

impl LootContext {
    pub const ALL: [LootContext; 6] = [
        LootContext::DesertPyramid,
        LootContext::DesertWell,
        LootContext::OceanWarm,
        LootContext::OceanCold,
        LootContext::TrailCommon,
        LootContext::TrailRare,
    ];
    /// Areia suspeita (deserto/água quente) ou cascalho suspeito.
    pub fn is_sand(self) -> bool {
        matches!(
            self,
            LootContext::DesertPyramid | LootContext::DesertWell | LootContext::OceanWarm
        )
    }
    fn salt(self) -> u64 {
        match self {
            LootContext::DesertPyramid => 0xA9C1_0001,
            LootContext::DesertWell => 0xA9C1_0002,
            LootContext::OceanWarm => 0xA9C1_0003,
            LootContext::OceanCold => 0xA9C1_0004,
            LootContext::TrailCommon => 0xA9C1_0005,
            LootContext::TrailRare => 0xA9C1_0006,
        }
    }
}

/// Primeiro bloco suspeito (areia do templo, estágio 0).
pub const SUSPICIOUS_FIRST: BlockId = BlockId(1900);
/// Estágios de escavação por contexto (0 intacto .. 3 quase).
pub const DUSTED_STAGES: u16 = 4;
/// Vaso decorado colocado (craftável com 4 fragmentos/tijolos).
pub const DECORATED_POT: BlockId = BlockId(1924);
/// Tijolos de lama (ruínas de trilha).
pub const MUD_BRICKS: BlockId = BlockId(1925);
/// Lama compactada.
pub const PACKED_MUD: BlockId = BlockId(1926);
/// Terracota comum (sem cor).
pub const TERRACOTTA: BlockId = BlockId(1927);
/// Terra grossa (enchimento das ruínas de trilha).
pub const COARSE_DIRT: BlockId = BlockId(1928);
/// Lama (terra molhada; base da lama compactada).
pub const MUD: BlockId = BlockId(1929);
pub const LAST: BlockId = MUD;

/// Bloco suspeito do contexto no estágio dado (0..=3).
pub fn suspicious(ctx: LootContext, stage: u8) -> BlockId {
    BlockId(SUSPICIOUS_FIRST.0 + ctx as u16 * DUSTED_STAGES + stage.min(3) as u16)
}

/// (contexto, estágio) se o bloco for areia/cascalho suspeito.
pub fn suspicious_info(id: BlockId) -> Option<(LootContext, u8)> {
    let raw = id.0.checked_sub(SUSPICIOUS_FIRST.0)?;
    if raw >= LootContext::ALL.len() as u16 * DUSTED_STAGES {
        return None;
    }
    Some((
        LootContext::ALL[(raw / DUSTED_STAGES) as usize],
        (raw % DUSTED_STAGES) as u8,
    ))
}

pub fn is_suspicious(id: BlockId) -> bool {
    suspicious_info(id).is_some()
}

pub fn is_arqueologia_block(id: BlockId) -> bool {
    (SUSPICIOUS_FIRST.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    if let Some((ctx, _)) = suspicious_info(id) {
        return Some(if ctx.is_sand() {
            "suspicious_sand"
        } else {
            "suspicious_gravel"
        });
    }
    Some(match id {
        DECORATED_POT => "decorated_pot",
        MUD_BRICKS => "mud_bricks",
        PACKED_MUD => "packed_mud",
        TERRACOTTA => "terracotta",
        COARSE_DIRT => "coarse_dirt",
        MUD => "mud",
        _ => return None,
    })
}

// ---- Fragmentos de cerâmica ----------------------------------------------

/// Os 23 fragmentos do clássico: (nome em pt-BR sem acento, nome
/// vanilla). 20 vêm da escavação; fluxo/rajada/raspagem são das
/// câmaras de desafio (vasos prontos), ainda sem fonte aqui — mas o
/// item existe e serve no vaso decorado como qualquer outro.
pub const SHERDS: [(&str, &str); 23] = [
    ("fragmento pescador", "angler"),
    ("fragmento arqueiro", "archer"),
    ("fragmento bracos erguidos", "arms_up"),
    ("fragmento lamina", "blade"),
    ("fragmento cervejeiro", "brewer"),
    ("fragmento queimadura", "burn"),
    ("fragmento perigo", "danger"),
    ("fragmento explorador", "explorer"),
    ("fragmento fluxo", "flow"),
    ("fragmento amigo", "friend"),
    ("fragmento rajada", "guster"),
    ("fragmento coracao", "heart"),
    ("fragmento coracao partido", "heartbreak"),
    ("fragmento uivo", "howl"),
    ("fragmento mineiro", "miner"),
    ("fragmento enlutado", "mourner"),
    ("fragmento fartura", "plenty"),
    ("fragmento premio", "prize"),
    ("fragmento raspagem", "scrape"),
    ("fragmento feixe", "sheaf"),
    ("fragmento abrigo", "shelter"),
    ("fragmento caveira", "skull"),
    ("fragmento focinho", "snort"),
];

/// Item do fragmento pelo nome vanilla (índice na tabela acima).
pub fn sherd_item(vanilla: &str) -> ItemId {
    let idx = SHERDS
        .iter()
        .position(|(_, name)| *name == vanilla)
        .expect("fragmento conhecido");
    ItemId(crate::item::ITEM_SHERD_FIRST.0 + idx as u16)
}

pub fn is_sherd(item: ItemId) -> bool {
    (crate::item::ITEM_SHERD_FIRST.0
        ..crate::item::ITEM_SHERD_FIRST.0 + SHERDS.len() as u16)
        .contains(&item.0)
}

/// Ingrediente válido do vaso decorado: fragmento ou tijolo.
pub fn is_pot_ingredient(item: ItemId) -> bool {
    is_sherd(item) || item == crate::item::ITEM_BRICK
}

// ---- Tabelas de saque -----------------------------------------------------

/// Tabela ponderada do contexto (item, peso). Um item por bloco.
pub fn loot_table(ctx: LootContext) -> Vec<(ItemId, u32)> {
    use crate::dye_palette::DyeColor;
    use crate::item::*;
    match ctx {
        LootContext::DesertPyramid => vec![
            (ITEM_DIAMOND, 1),
            (ITEM_EMERALD, 1),
            (ITEM_TNT, 1),
            (ITEM_GUNPOWDER, 1),
            (sherd_item("archer"), 1),
            (sherd_item("miner"), 1),
            (sherd_item("prize"), 1),
            (sherd_item("skull"), 1),
        ],
        LootContext::DesertWell => vec![
            (sherd_item("arms_up"), 2),
            (sherd_item("brewer"), 2),
            (ITEM_BRICK, 1),
            (ITEM_EMERALD, 1),
            (ITEM_STICK, 1),
            (ITEM_SUSPICIOUS_STEW, 1),
        ],
        LootContext::OceanWarm => vec![
            (ITEM_COAL, 2),
            (ITEM_EMERALD, 2),
            (ITEM_WHEAT, 2),
            (ITEM_WOODEN_HOE, 2),
            (ITEM_GOLD_NUGGET, 2),
            (ITEM_IRON_AXE, 1),
            (ITEM_SNIFFER_EGG, 1),
            (sherd_item("angler"), 1),
            (sherd_item("shelter"), 1),
            (sherd_item("snort"), 1),
        ],
        LootContext::OceanCold => vec![
            (ITEM_COAL, 2),
            (ITEM_EMERALD, 2),
            (ITEM_WHEAT, 2),
            (ITEM_WOODEN_HOE, 2),
            (ITEM_GOLD_NUGGET, 2),
            (ITEM_IRON_AXE, 1),
            (sherd_item("blade"), 1),
            (sherd_item("explorer"), 1),
            (sherd_item("mourner"), 1),
            (sherd_item("plenty"), 1),
        ],
        LootContext::TrailRare => vec![
            (sherd_item("burn"), 1),
            (sherd_item("danger"), 1),
            (sherd_item("friend"), 1),
            (sherd_item("heart"), 1),
            (sherd_item("heartbreak"), 1),
            (sherd_item("howl"), 1),
            (sherd_item("sheaf"), 1),
            (ITEM_TRIM_WAYFINDER, 1),
            (ITEM_TRIM_RAISER, 1),
            (ITEM_TRIM_SHAPER, 1),
            (ITEM_TRIM_HOST, 1),
            (ITEM_RELIC_DISC, 1),
        ],
        // Comum: vela sai colorida (cor sorteada em hidden_item,
        // como no clássico); painel de vidro tingido ainda é vidro
        // comum. Pesos 2 = achado comum,
        // 1 = metade da chance, como na tabela original.
        LootContext::TrailCommon => vec![
            (ITEM_EMERALD, 2),
            (ITEM_BRICK, 2),
            (ITEM_CLAY_BALL, 2),
            (ITEM_WHEAT, 2),
            (ITEM_WOODEN_HOE, 2),
            (DyeColor::Blue.dye(), 2),
            (DyeColor::LightBlue.dye(), 2),
            (DyeColor::Orange.dye(), 2),
            (DyeColor::White.dye(), 2),
            (DyeColor::Yellow.dye(), 2),
            (DyeColor::Brown.dye(), 2),
            (DyeColor::Green.dye(), 2),
            (DyeColor::Purple.dye(), 2),
            (DyeColor::Red.dye(), 2),
            (ITEM_CANDLE, 2),
            (ITEM_COAL, 1),
            (ITEM_GOLD_NUGGET, 1),
            (ITEM_GLASS, 1),
            (ITEM_OAK_HANGING_SIGN, 1),
            (ITEM_FLOWER_POT, 1),
            (ITEM_LEAD, 1),
            (ITEM_STRING, 1),
            (ITEM_SEEDS, 1),
            (ITEM_BEETROOT_SEEDS, 1),
            (ITEM_DEAD_BUSH, 1),
        ],
    }
}

fn hash_pos(seed: u64, pos: IVec3, salt: u64) -> u64 {
    let mut h = seed
        ^ salt
        ^ (pos.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Item escondido no bloco suspeito desta posição: determinístico
/// por (seed, posição, contexto) — recarregar o mundo não muda o
/// achado, e dois blocos vizinhos sorteiam independente.
pub fn hidden_item(seed: u64, pos: IVec3, ctx: LootContext) -> ItemId {
    let table = loot_table(ctx);
    let total: u64 = table.iter().map(|(_, w)| *w as u64).sum();
    let hash = hash_pos(seed, pos, ctx.salt());
    let mut roll = hash % total;
    for (item, weight) in table {
        if roll < weight as u64 {
            // Vela do saque sai tingida e ensopado sai com efeito,
            // determinístico pela mesma posição (clássico).
            if item == crate::item::ITEM_CANDLE {
                let color = crate::dye_palette::DyeColor::ALL[(hash >> 16) as usize % 16];
                return crate::vela_corda::candle_item(Some(color));
            }
            if item == crate::item::ITEM_SUSPICIOUS_STEW {
                return crate::vela_corda::stew_variant_from_hash(hash >> 16);
            }
            return item;
        }
        roll -= weight as u64;
    }
    unreachable!("roll dentro do total da tabela")
}

// ---- Escavação ------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushOutcome {
    /// Não é bloco suspeito: nada acontece.
    NotSuspicious,
    /// Avançou um estágio de escavação (1..=3).
    Advanced { stage: u8 },
    /// Terminou: o bloco virou areia/cascalho comum e o item
    /// escondido foi revelado (a casca dropa o item e gasta 1 do
    /// pincel).
    Revealed { ctx: LootContext, item: ItemId },
}

/// Um passo de pincel no bloco da posição. Segurar o botão direito
/// repete o passo (a casca ritma); soltar no meio mantém o estágio
/// (o clássico regride devagar — simplificação contida, o estágio
/// fica no bloco e persiste no save como qualquer voxel).
pub fn brush_step(world: &mut World, seed: u64, pos: IVec3) -> BrushOutcome {
    let Some((ctx, stage)) = suspicious_info(world.get_block(pos)) else {
        return BrushOutcome::NotSuspicious;
    };
    if stage < 3 {
        world.set_block(pos, suspicious(ctx, stage + 1));
        BrushOutcome::Advanced { stage: stage + 1 }
    } else {
        world.set_block(pos, if ctx.is_sand() { SAND } else { GRAVEL });
        BrushOutcome::Revealed {
            ctx,
            item: hidden_item(seed, pos, ctx),
        }
    }
}

// ---- Estruturas: ruínas de trilha e poço do deserto -----------------------

pub const REGION_SIZE: i32 = 256;
/// Meia-pegada máxima a partir do centro; pré-checagem de chunk.
pub const RADIUS: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArqueologiaKind {
    TrailRuins,
    DesertWell,
}

impl ArqueologiaKind {
    pub const ALL: [ArqueologiaKind; 2] = [
        ArqueologiaKind::TrailRuins,
        ArqueologiaKind::DesertWell,
    ];
    pub fn name(self) -> &'static str {
        match self {
            ArqueologiaKind::TrailRuins => "RUINAS DE TRILHA",
            ArqueologiaKind::DesertWell => "POCO DO DESERTO",
        }
    }
    fn salt(self) -> u64 {
        match self {
            ArqueologiaKind::TrailRuins => 0x7A11_0000,
            ArqueologiaKind::DesertWell => 0xDE5E_3700,
        }
    }
    fn try_pct(self) -> u64 {
        match self {
            ArqueologiaKind::TrailRuins => 70,
            ArqueologiaKind::DesertWell => 60,
        }
    }
    fn search_radius(self) -> i32 {
        match self {
            ArqueologiaKind::TrailRuins => 64,
            ArqueologiaKind::DesertWell => 64,
        }
    }
}

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    crate::structures::hash_region(seed, region, salt)
}

pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut h = self.0;
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

fn candidate(seed: u64, region: (i32, i32), kind: ArqueologiaKind) -> (i32, i32, u8) {
    let h = hash_region(seed, region, kind.salt());
    let margin = RADIUS + 6;
    let span = REGION_SIZE - 2 * margin;
    let cx = region.0 * REGION_SIZE + margin + (h % span as u64) as i32;
    let cz = region.1 * REGION_SIZE + margin + ((h >> 24) % span as u64) as i32;
    (cx, cz, ((h >> 48) % 4) as u8)
}

/// Centro válido nesta região, se houver (chance + bioma/terreno,
/// com busca local determinística como nas estruturas restantes).
pub fn arqueologia_center(
    seed: u64,
    region: (i32, i32),
    kind: ArqueologiaKind,
) -> Option<(IVec3, u8)> {
    if hash_region(seed, region, kind.salt() ^ 0x01) % 100 >= kind.try_pct() {
        return None;
    }
    let (cx0, cz0, facing) = candidate(seed, region, kind);
    let r = kind.search_radius();
    let mut offsets: Vec<(i32, i32)> = Vec::new();
    let mut d = -r;
    while d <= r {
        let mut e = -r;
        while e <= r {
            offsets.push((d, e));
            e += 16;
        }
        d += 16;
    }
    offsets.sort_by_key(|(dx, dz)| dx * dx + dz * dz);
    for (ox, oz) in offsets {
        let (cx, cz) = (cx0 + ox, cz0 + oz);
        if let Some(center) = center_at(seed, cx, cz, kind) {
            return Some((center, facing));
        }
    }
    None
}

fn center_at(seed: u64, cx: i32, cz: i32, kind: ArqueologiaKind) -> Option<IVec3> {
    let h = terrain_height(seed, cx, cz);
    let biome = biome_at(seed, cx, cz);
    let slope_ok = |max_diff: i32, r: i32| {
        [(-r, -r), (r, -r), (-r, r), (r, r), (0, -r), (0, r), (-r, 0), (r, 0)]
            .iter()
            .all(|(dx, dz)| (terrain_height(seed, cx + dx, cz + dz) - h).abs() <= max_diff)
    };
    match kind {
        // Clássico: taiga/taiga nevada/mata antiga/selva. Aqui a
        // floresta e a floresta escura fazem o papel da mata antiga.
        ArqueologiaKind::TrailRuins => {
            (matches!(
                biome,
                Biome::SnowyTaiga | Biome::Jungle | Biome::Forest | Biome::DarkForest
            ) && h > SEA_LEVEL + 1
                && slope_ok(5, 8))
            .then_some(IVec3::new(cx, h, cz))
        }
        ArqueologiaKind::DesertWell => {
            (biome == Biome::Desert && h > SEA_LEVEL + 1 && slope_ok(3, 4))
                .then_some(IVec3::new(cx, h, cz))
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArqueologiaPlan {
    pub kind: ArqueologiaKind,
    pub center: IVec3,
    pub facing: u8,
    pub placements: Vec<(IVec3, BlockId)>,
}

struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    center: IVec3,
    facing: u8,
}

impl Builder {
    fn world(&self, dx: i32, dy: i32, dz: i32) -> IVec3 {
        let (rx, rz) = match self.facing {
            0 => (dx, dz),
            1 => (-dx, -dz),
            2 => (-dz, dx),
            _ => (dz, -dx),
        };
        IVec3::new(self.center.x + rx, self.center.y + dy, self.center.z + rz)
    }
    fn put(&mut self, dx: i32, dy: i32, dz: i32, prio: u8, block: BlockId) {
        let pos = self.world(dx, dy, dz);
        let entry = self.cells.entry(pos).or_insert((0, AIR));
        if prio >= entry.0 {
            *entry = (prio, block);
        }
    }
    fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, prio: u8, block: BlockId) {
        for dz in z0..=z1 {
            for dx in x0..=x1 {
                for dy in y0..=y1 {
                    self.put(dx, dy, dz, prio, block);
                }
            }
        }
    }
    fn walls(&mut self, cx: i32, cz: i32, hx: i32, hz: i32, y0: i32, y1: i32, prio: u8, block: BlockId) {
        for dx in -hx..=hx {
            for dy in y0..=y1 {
                self.put(cx + dx, dy, cz - hz, prio, block);
                self.put(cx + dx, dy, cz + hz, prio, block);
            }
        }
        for dz in -hz..=hz {
            for dy in y0..=y1 {
                self.put(cx - hx, dy, cz + dz, prio, block);
                self.put(cx + hx, dy, cz + dz, prio, block);
            }
        }
    }
}

/// Plano completo da estrutura da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn arqueologia_plan(
    seed: u64,
    region: (i32, i32),
    kind: ArqueologiaKind,
) -> Option<ArqueologiaPlan> {
    let (center, facing) = arqueologia_center(seed, region, kind)?;
    let mut rng = Rng(hash_region(seed, region, kind.salt() ^ 0xB10C));
    let mut b = Builder {
        cells: HashMap::new(),
        center,
        facing,
    };
    match kind {
        ArqueologiaKind::TrailRuins => build_trail_ruins(&mut b, &mut rng),
        ArqueologiaKind::DesertWell => build_desert_well(&mut b, &mut rng),
    }
    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, block))| (pos, block)).collect();
    placements.sort_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(ArqueologiaPlan {
        kind,
        center,
        facing,
        placements,
    })
}

/// Enchimento enterrado das ruínas: cascalho/terra/terra grossa
/// misturados (é cavando isso que se acha a ruína).
fn buried_fill(rng: &mut Rng) -> BlockId {
    match rng.next() % 10 {
        0..=4 => GRAVEL,
        5..=7 => DIRT,
        _ => COARSE_DIRT,
    }
}

/// Ruínas de trilha: torre central de tijolos de lama/terracota
/// espiando na superfície, estrada de pedregulho/tijolos de pedra
/// enterrada e três construções de tijolos de lama soterradas,
/// cada uma com 6 cascalhos suspeitos comuns e 3 raros no
/// enchimento (como no clássico), vaso decorado numa delas.
/// Tudo abaixo de dy=0, menos o topo da torre.
fn build_trail_ruins(b: &mut Builder, rng: &mut Rng) {
    // Torre central 5×5: paredes de tijolos de lama com faixa de
    // terracota, do piso enterrado (dy=-6) ao topo que espia
    // (dy=+2); interior cheio de enchimento com suspeitos comuns.
    b.fill(-2, 2, -7, -7, -2, 2, 2, PACKED_MUD);
    for dy in -6..=1 {
        let wall = if dy == 0 { ORANGE_TERRACOTTA } else { MUD_BRICKS };
        b.walls(0, 0, 2, 2, dy, dy, 4, wall);
    }
    b.fill(-2, 2, 2, 2, -2, 2, 4, TERRACOTTA);
    b.put(0, 3, 0, 4, MUD_BRICKS);
    for dz in -1i32..=1 {
        for dx in -1i32..=1 {
            for dy in -6..=0 {
                let blk = if rng.chance(18) {
                    suspicious(LootContext::TrailCommon, 0)
                } else {
                    buried_fill(rng)
                };
                b.put(dx, dy, dz, 3, blk);
            }
        }
    }
    // Estrada enterrada ao longo do eixo local X (dy=-3), com
    // enchimento por cima e suspeitos comuns espalhados nela.
    for dx in -13i32..=13 {
        for dz in -1i32..=1 {
            let road = if (dx + dz).rem_euclid(3) == 0 {
                STONE_BRICKS
            } else {
                COBBLESTONE
            };
            b.put(dx, -3, dz, 3, road);
            for dy in -2..=0 {
                let blk = if dy == -2 && rng.chance(10) {
                    suspicious(LootContext::TrailCommon, 0)
                } else {
                    buried_fill(rng)
                };
                b.put(dx, dy, dz, 2, blk);
            }
        }
    }
    // Três construções soterradas 7×7 ao redor da torre.
    for (i, (cx, cz)) in [(-9, -8), (9, -8), (0, 10)].into_iter().enumerate() {
        // Piso de lama compactada e paredes de tijolos de lama com
        // cantos de terracota; teto parcial quebrado.
        b.fill(cx - 3, cx + 3, -7, -7, cz - 3, cz + 3, 2, PACKED_MUD);
        b.walls(cx, cz, 3, 3, -6, -4, 4, MUD_BRICKS);
        for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
            b.fill(cx + dx, cx + dx, -6, -3, cz + dz, cz + dz, 5, TERRACOTTA);
        }
        for dz in -3i32..=3 {
            for dx in -3i32..=3 {
                if rng.chance(55) {
                    b.put(cx + dx, -3, cz + dz, 4, MUD_BRICKS);
                }
            }
        }
        // Interior soterrado: enchimento com exatamente 6 comuns e
        // 3 raros em células sorteadas sem repetição.
        let mut cells: Vec<(i32, i32, i32)> = Vec::new();
        for dz in -2i32..=2 {
            for dx in -2i32..=2 {
                for dy in -6..=-4 {
                    cells.push((cx + dx, dy, cz + dz));
                }
            }
        }
        // Embaralha determinístico (Fisher-Yates com o rng do plano).
        for k in (1..cells.len()).rev() {
            let j = (rng.next() % (k as u64 + 1)) as usize;
            cells.swap(k, j);
        }
        for (n, (x, y, z)) in cells.into_iter().enumerate() {
            let blk = match n {
                0..=2 => suspicious(LootContext::TrailRare, 0),
                3..=8 => suspicious(LootContext::TrailCommon, 0),
                _ => buried_fill(rng),
            };
            b.put(x, y, z, 3, blk);
        }
        // Cobertura de terra/cascalho até a superfície (soterrado).
        for dz in -4i32..=4 {
            for dx in -4i32..=4 {
                for dy in -2..=0 {
                    let blk = buried_fill(rng);
                    b.put(cx + dx, dy, cz + dz, 1, blk);
                }
            }
        }
        // Vaso decorado esquecido na primeira construção (o
        // clássico espalha vasos pelas ruínas).
        if i == 0 {
            b.put(cx, -6, cz, 6, DECORATED_POT);
        }
    }
    // Manto de enchimento ao redor da torre até a superfície,
    // sem tapar o topo que espia.
    for dz in -4i32..=4 {
        for dx in -4i32..=4 {
            if dx.abs() <= 2 && dz.abs() <= 2 {
                continue;
            }
            for dy in -2..=0 {
                let blk = buried_fill(rng);
                b.put(dx, dy, dz, 1, blk);
            }
        }
    }
}

/// Poço do deserto: plataforma de arenito 5×5 com água no centro,
/// pilares nos cantos e telhado de arenito liso com entalhe; dois
/// blocos de areia suspeita sob a água (o clássico esconde o saque
/// ali — é preciso mergulhar o pincel).
fn build_desert_well(b: &mut Builder, rng: &mut Rng) {
    let _ = rng;
    // Fundação e areia suspeita sob o centro.
    b.fill(-2, 2, -2, -2, -2, 2, 2, SANDSTONE);
    b.put(0, -1, 0, 5, suspicious(LootContext::DesertWell, 0));
    b.put(1, -1, 0, 5, suspicious(LootContext::DesertWell, 0));
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            if (dx, dz) == (0, -1) || (dx, dz) == (1, -1) {
                continue;
            }
            if !(dx == 0 && dz == 0) && !(dx == 1 && dz == 0) {
                b.put(dx, -1, dz, 3, SAND);
            }
        }
    }
    // Plataforma com a água no centro (2 células sobre o suspeito).
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            let blk = if (dx == 0 || dx == 1) && dz == 0 {
                WATER
            } else if dx.abs() == 2 && dz.abs() == 2 {
                CUT_SANDSTONE
            } else {
                SANDSTONE
            };
            b.put(dx, 0, dz, 4, blk);
        }
    }
    // Pilares dos cantos e telhado.
    for (dx, dz) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
        b.fill(dx, dx, 1, 2, dz, dz, 4, CUT_SANDSTONE);
    }
    b.fill(-2, 2, 3, 3, -2, 2, 4, SMOOTH_SANDSTONE);
    b.put(0, 4, 0, 4, CHISELED_SANDSTONE);
}

type PlanCache = HashMap<(u64, (i32, i32), ArqueologiaKind), Option<Arc<ArqueologiaPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(
    seed: u64,
    region: (i32, i32),
    kind: ArqueologiaKind,
) -> Option<Arc<ArqueologiaPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region, kind)) {
        return plan.clone();
    }
    let plan = arqueologia_plan(seed, region, kind).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert((seed, region, kind), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<ArqueologiaPlan>> {
    let (ox, oz) = pos.origin();
    let margin = RADIUS + 64;
    let (rx0, rz0) = region_of(ox - margin, oz - margin);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + margin, oz + CHUNK_SIZE + margin);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            for kind in ArqueologiaKind::ALL {
                let (cx, cz, _) = candidate(seed, (rx, rz), kind);
                let dx = (cx - (ox + CHUNK_SIZE / 2)).abs();
                let dz = (cz - (oz + CHUNK_SIZE / 2)).abs();
                let reach = RADIUS + CHUNK_SIZE + kind.search_radius();
                if dx <= reach && dz <= reach {
                    if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                        out.push(plan);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockRegistry, GRAVEL as GRAVEL_BLOCK, SAND as SAND_BLOCK};

    #[test]
    fn ids_e_contextos_na_faixa_1900() {
        assert_eq!(SUSPICIOUS_FIRST.0, 1900);
        assert_eq!(LAST.0, 1929);
        for ctx in LootContext::ALL {
            for stage in 0..=3u8 {
                let id = suspicious(ctx, stage);
                assert_eq!(suspicious_info(id), Some((ctx, stage)));
                assert!(vanilla_name(id).is_some());
            }
        }
        assert_eq!(suspicious_info(BlockId(1899)), None);
        assert_eq!(suspicious_info(DECORATED_POT), None);
        for raw in 1900..=1929u16 {
            assert!(is_arqueologia_block(BlockId(raw)));
            assert!(vanilla_name(BlockId(raw)).is_some(), "sem nome vanilla: {raw}");
        }
        let registry = BlockRegistry::new();
        assert_eq!(registry.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // cerco ate 3600 (fauna 3500) // até 3003 (betula; cobre até 2982)
        // Suspeito não dropa nada (quebrar perde o item escondido).
        for ctx in LootContext::ALL {
            assert!(registry.get(suspicious(ctx, 0)).drop.is_none());
        }
        assert_eq!(
            registry.get(DECORATED_POT).drop,
            Some((crate::item::ITEM_DECORATED_POT, 1, 1))
        );
    }

    #[test]
    fn escavacao_em_estagios_revela_e_vira_comum() {
        let seed = 20261223u64;
        let mut world = World::new(seed);
        let pos = IVec3::new(3, 70, -5);
        world.set_block_quiet(pos, suspicious(LootContext::OceanWarm, 0));
        let expected = hidden_item(seed, pos, LootContext::OceanWarm);
        for stage in 1..=3u8 {
            assert_eq!(
                brush_step(&mut world, seed, pos),
                BrushOutcome::Advanced { stage }
            );
            assert_eq!(
                world.get_block(pos),
                suspicious(LootContext::OceanWarm, stage)
            );
        }
        assert_eq!(
            brush_step(&mut world, seed, pos),
            BrushOutcome::Revealed {
                ctx: LootContext::OceanWarm,
                item: expected
            }
        );
        assert_eq!(world.get_block(pos), SAND_BLOCK);
        // Depois de revelado, pincelar de novo não faz nada.
        assert_eq!(brush_step(&mut world, seed, pos), BrushOutcome::NotSuspicious);
        // Cascalho vira cascalho comum.
        let pos2 = IVec3::new(4, 70, -5);
        world.set_block_quiet(pos2, suspicious(LootContext::TrailRare, 3));
        assert!(matches!(
            brush_step(&mut world, seed, pos2),
            BrushOutcome::Revealed { .. }
        ));
        assert_eq!(world.get_block(pos2), GRAVEL_BLOCK);
    }

    #[test]
    fn item_escondido_deterministico_e_nas_tabelas() {
        let seed = 99u64;
        for ctx in LootContext::ALL {
            let table = loot_table(ctx);
            let total: u32 = table.iter().map(|(_, w)| w).sum();
            // Pesos totais das tabelas do clássico.
            let expected_total = match ctx {
                LootContext::DesertPyramid => 8,
                LootContext::DesertWell => 8,
                LootContext::OceanWarm | LootContext::OceanCold => 15,
                LootContext::TrailRare => 12,
                LootContext::TrailCommon => 40,
            };
            assert_eq!(total, expected_total, "{ctx:?}");
            let mut seen = std::collections::HashSet::new();
            for i in 0..400 {
                let pos = IVec3::new(i * 7 - 1000, 64, i * 13 - 500);
                let item = hidden_item(seed, pos, ctx);
                // Determinismo: mesma entrada, mesmo item.
                assert_eq!(item, hidden_item(seed, pos, ctx));
                // Vela sai tingida e ensopado com efeito: variantes
                // do item da tabela contam como dentro dela.
                let na_tabela = table.iter().any(|(t, _)| *t == item)
                    || (crate::vela_corda::is_candle_item(item)
                        && table.iter().any(|(t, _)| *t == crate::item::ITEM_CANDLE))
                    || (crate::vela_corda::is_stew_item(item)
                        && table.iter().any(|(t, _)| *t == crate::item::ITEM_SUSPICIOUS_STEW));
                assert!(na_tabela, "{ctx:?} fora da tabela");
                seen.insert(item.0);
            }
            // A varredura alcança a tabela quase toda (não é um item só).
            assert!(seen.len() >= table.len() - 2, "{ctx:?}: {} itens vistos", seen.len());
        }
        // Ovo de farejador só na ruína quente, como no clássico.
        for ctx in LootContext::ALL {
            let has_egg = loot_table(ctx)
                .iter()
                .any(|(item, _)| *item == crate::item::ITEM_SNIFFER_EGG);
            assert_eq!(has_egg, ctx == LootContext::OceanWarm, "{ctx:?}");
        }
        // Fragmentos exclusivos de cada sítio.
        let sherds_of = |ctx| {
            loot_table(ctx)
                .into_iter()
                .filter(|(item, _)| is_sherd(*item))
                .count()
        };
        assert_eq!(sherds_of(LootContext::DesertPyramid), 4);
        assert_eq!(sherds_of(LootContext::DesertWell), 2);
        assert_eq!(sherds_of(LootContext::OceanWarm), 3);
        assert_eq!(sherds_of(LootContext::OceanCold), 4);
        assert_eq!(sherds_of(LootContext::TrailRare), 7);
        assert_eq!(sherds_of(LootContext::TrailCommon), 0);
    }

    fn first(seed: u64, kind: ArqueologiaKind) -> ArqueologiaPlan {
        for rz in -12..=12 {
            for rx in -12..=12 {
                if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                    return (*plan).clone();
                }
            }
        }
        panic!("nenhuma {kind:?} em 25x25 regiões");
    }

    #[test]
    fn ruinas_de_trilha_enterradas_com_suspeitos_e_vaso() {
        let seed = 20261223u64;
        let plan = first(seed, ArqueologiaKind::TrailRuins);
        // Determinismo do plano.
        let again = arqueologia_plan(seed, region_of(plan.center.x, plan.center.z), ArqueologiaKind::TrailRuins);
        assert!(again.is_some());
        let count = |pred: &dyn Fn(BlockId) -> bool| {
            plan.placements.iter().filter(|(_, id)| pred(*id)).count()
        };
        let rare = count(&|id| suspicious_info(id).map(|(c, _)| c) == Some(LootContext::TrailRare));
        let common = count(&|id| suspicious_info(id).map(|(c, _)| c) == Some(LootContext::TrailCommon));
        // 3 construções × 3 raros; comuns: 3×6 + torre/estrada.
        assert_eq!(rare, 9, "raros nas ruínas");
        assert!(common >= 18, "comuns nas ruínas: {common}");
        assert!(count(&|id| id == DECORATED_POT) >= 1);
        assert!(count(&|id| id == MUD_BRICKS) > 50);
        // Enterrado: quase tudo abaixo da superfície; só o topo da
        // torre espia (dy>0 são poucos blocos).
        let above = plan
            .placements
            .iter()
            .filter(|(p, _)| p.y > plan.center.y)
            .count();
        assert!(above <= 45, "blocos acima da superfície: {above}");
        let below = plan
            .placements
            .iter()
            .filter(|(p, _)| p.y < plan.center.y)
            .count();
        assert!(below > 500, "ruína enterrada de verdade: {below}");
        // Pegada dentro do raio.
        for (p, _) in &plan.placements {
            assert!((p.x - plan.center.x).abs() <= RADIUS);
            assert!((p.z - plan.center.z).abs() <= RADIUS);
        }
    }

    #[test]
    fn poco_do_deserto_com_areia_suspeita_sob_a_agua() {
        let seed = 20261223u64;
        let plan = first(seed, ArqueologiaKind::DesertWell);
        let suspicious_cells: Vec<IVec3> = plan
            .placements
            .iter()
            .filter(|(_, id)| {
                suspicious_info(*id).map(|(c, _)| c) == Some(LootContext::DesertWell)
            })
            .map(|(p, _)| *p)
            .collect();
        assert_eq!(suspicious_cells.len(), 2);
        let at = |pos: IVec3| {
            plan.placements
                .iter()
                .find(|(p, _)| *p == pos)
                .map(|(_, id)| *id)
        };
        for pos in suspicious_cells {
            // Água logo acima do bloco suspeito.
            assert_eq!(at(IVec3::new(pos.x, pos.y + 1, pos.z)), Some(WATER));
        }
        assert_eq!(biome_at(seed, plan.center.x, plan.center.z), Biome::Desert);
    }

    #[test]
    fn vaso_decorado_com_4_fragmentos_ou_tijolos() {
        use crate::crafting::{find_recipe, recipes, CraftingGrid};
        use crate::item::{ItemRegistry, ItemStack, ITEM_BRICK, ITEM_DECORATED_POT};
        let recipes = recipes();
        let items = ItemRegistry::new();
        let grid_of = |cells: [Option<crate::item::ItemId>; 9]| {
            find_recipe(&recipes, &cells, 3, 3).map(|r| r.output)
        };
        let a = Some(sherd_item("archer"));
        let b = Some(sherd_item("heart"));
        let brick = Some(ITEM_BRICK);
        // Cruz de fragmentos misturados, de tijolos e mista.
        assert_eq!(
            grid_of([None, a, None, b, None, a, None, b, None]),
            Some(ITEM_DECORATED_POT)
        );
        assert_eq!(
            grid_of([None, brick, None, brick, None, brick, None, brick, None]),
            Some(ITEM_DECORATED_POT)
        );
        assert_eq!(
            grid_of([None, a, None, brick, None, b, None, brick, None]),
            Some(ITEM_DECORATED_POT)
        );
        // Centro ou canto ocupado, ou faltando um: nao casa.
        assert_ne!(
            grid_of([None, a, None, b, a, a, None, b, None]),
            Some(ITEM_DECORATED_POT)
        );
        assert_ne!(
            grid_of([a, a, None, b, None, a, None, b, None]),
            Some(ITEM_DECORATED_POT)
        );
        assert_ne!(
            grid_of([None, a, None, b, None, a, None, None, None]),
            Some(ITEM_DECORATED_POT)
        );
        // Craft de verdade consome 1 de cada celula.
        let mut grid = CraftingGrid::new(3, 3);
        for (i, item) in [a, b, a, b].into_iter().enumerate() {
            let cell = [1, 3, 5, 7][i];
            grid.cells[cell] = item.map(|id| ItemStack::new(&items, id, 2));
        }
        let out = grid.craft_once(&recipes, &items).unwrap();
        assert_eq!((out.item, out.count), (ITEM_DECORATED_POT, 1));
        for cell in [1, 3, 5, 7] {
            assert_eq!(grid.cells[cell].map(|s| s.count), Some(1));
        }
        // Pincel: receita pena/cobre/graveto continua de pe.
        let feather = Some(crate::item::ITEM_FEATHER);
        let copper = Some(crate::item::ITEM_COPPER_INGOT);
        let stick = Some(crate::item::ITEM_STICK);
        assert_eq!(
            grid_of([feather, None, None, copper, None, None, stick, None, None]),
            Some(crate::item::ITEM_BRUSH)
        );
    }

    #[test]
    fn templo_e_ruina_oceanica_tem_suspeitos_do_contexto() {
        let seed = 20261223u64;
        // Templo do deserto: sala de arqueologia com areia suspeita.
        let mut temple = None;
        'scan: for rz in -12..=12 {
            for rx in -12..=12 {
                if let Some(plan) = crate::structures::structure_plan(
                    seed,
                    (rx, rz),
                    crate::structures::StructureKind::DesertTemple,
                ) {
                    temple = Some(plan);
                    break 'scan;
                }
            }
        }
        let temple = temple.expect("nenhum templo em 25x25 regioes");
        let n = temple
            .placements
            .iter()
            .filter(|(_, id)| {
                suspicious_info(*id).map(|(c, _)| c) == Some(LootContext::DesertPyramid)
            })
            .count();
        assert_eq!(n, 7, "areias suspeitas na sala do templo");
        // Ruina oceanica quente e fria: contexto certo do material.
        let mut warm_seen = false;
        let mut cold_seen = false;
        for rz in -12..=12 {
            for rx in -12..=12 {
                let Some(plan) = crate::estruturas_restantes::restante_plan(
                    seed,
                    (rx, rz),
                    crate::estruturas_restantes::RestanteKind::OceanRuin,
                ) else {
                    continue;
                };
                let ctx = if plan.warm {
                    LootContext::OceanWarm
                } else {
                    LootContext::OceanCold
                };
                let n = plan
                    .placements
                    .iter()
                    .filter(|(_, id)| suspicious_info(*id).map(|(c, _)| c) == Some(ctx))
                    .count();
                assert_eq!(n, 9, "suspeitos na ruina oceanica");
                if plan.warm {
                    warm_seen = true;
                } else {
                    cold_seen = true;
                }
            }
        }
        assert!(warm_seen && cold_seen, "quente {warm_seen} fria {cold_seen}");
    }

    #[test]
    fn geracao_carimba_ruinas_e_poco_no_chunk() {
        let seed = 20261223u64;
        for kind in ArqueologiaKind::ALL {
            let plan = first(seed, kind);
            let chunk_pos = crate::chunk::ChunkPos::from_world(plan.center.x, plan.center.z);
            let chunk = crate::generation::generate_chunk(seed, chunk_pos);
            let (ox, oz) = chunk_pos.origin();
            let mut stamped = 0;
            for (pos, id) in &plan.placements {
                let (lx, lz) = (pos.x - ox, pos.z - oz);
                if crate::chunk::Chunk::in_bounds(lx, pos.y, lz)
                    && chunk.get(lx, pos.y, lz) == *id
                {
                    stamped += 1;
                }
            }
            assert!(stamped > 20, "{kind:?}: so {stamped} blocos carimbados");
        }
    }

    #[test]
    fn quebrar_ou_derrubar_suspeito_perde_o_item() {
        use crate::item::ItemRegistry;
        let registry = BlockRegistry::new();
        let items = ItemRegistry::new();
        let pos = IVec3::new(0, 70, 0);
        let id = suspicious(LootContext::TrailRare, 2);
        // Quebra manual: nenhum drop (nem o bloco, nem o escondido).
        let drops = crate::survival::block_drops_with(
            None,
            id,
            registry.get(id),
            pos,
            None,
            &items,
            None,
            true,
        );
        assert!(drops.is_empty());
        // Queda: sem apoio, o bloco cai e quebra ao pousar.
        let mut world = World::new(7);
        for x in -2..=2 {
            for z in -2..=2 {
                world.set_block_quiet(IVec3::new(x, 60, z), crate::block::STONE);
            }
        }
        world.set_block_quiet(IVec3::new(0, 64, 0), id);
        let mut falling = crate::falling_blocks::FallingBlocks::new();
        falling.notify_edit(&world, IVec3::new(0, 64, 0));
        let mut drops = Vec::new();
        for _ in 0..200 {
            let out = falling.tick(&mut world);
            drops.extend(out.drops);
            if world.get_block(IVec3::new(0, 64, 0)).is_air()
                && falling.active().is_empty()
            {
                break;
            }
        }
        assert!(world.get_block(IVec3::new(0, 64, 0)).is_air());
        // Nao recolocou no pouso: o voxel acima da pedra segue ar e
        // o drop de queda e do bloco suspeito (a casca o descarta).
        assert!(world.get_block(IVec3::new(0, 61, 0)).is_air());
        assert!(drops.iter().all(|d| is_suspicious(d.block)));
    }
}

