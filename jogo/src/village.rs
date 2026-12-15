//! Vila, aldeões e comércio contidos (lógica pura, sem janela/GPU).
//!
//! Modelo clássico, nomes/texturas próprios, sem copiar código/assets de
//! terceiros:
//! - Vila determinística por região do mundo: mesma seed + mesma região =
//!   mesma vila, sempre. O plano é calculado em coordenadas de mundo e
//!   cada chunk carimba só a interseção dele, então casa/caminho/plantação
//!   que cruzam a borda do chunk aparecem iguais dos dois lados (sem
//!   costura), igual às árvores da geração.
//! - Rara de propósito: no máximo uma candidata por região de
//!   [`REGION_SIZE`]×[`REGION_SIZE`] blocos, com chance e teste de terreno
//!   (plano o bastante, fora d'água) — a maioria das regiões fica vazia.
//! - Construção do jogador: a vila só entra na **geração** de chunk novo.
//!   Chunk editado (pelo jogador ou vindo do save) nunca é regenerado por
//!   cima (streaming/save preservam `edited`), então a estrutura não
//!   sobrescreve o que já foi construído naquele chunk. Limite honesto:
//!   se a vila cruza vários chunks e só alguns foram editados, os chunks
//!   vizinhos ainda não gerados carimbam a parte deles da vila ao lado da
//!   construção — é o mesmo comportamento de qualquer estrutura gerada.
//! - Save do layout antigo (4 casas cardinais): a migração é explícita
//!   em [`migrate_legacy_village`] — morador, cama, estação e chave de
//!   spawn vão para a casa da mesma profissão no layout novo, com o
//!   destino validado contra os chunks gravados (destino editado
//!   preserva a referência legada válida), sem remover construção
//!   editada nem duplicar ninguém.
//! - Aldeão orientado a dados: profissão ligada a um bloco de trabalho,
//!   nível 1..5 por XP de comércio, ofertas por nível com esmeralda como
//!   moeda, preço que sobe com o uso (demanda) e descanso (restock) de
//!   dia perto da estação de trabalho. Troca é atômica: ou sai o custo e
//!   entra o resultado, ou nada muda — sem duplicar item.
//! - Rotina leve sem pathfinding: de dia passeia pela vila e visita a
//!   estação; de noite volta para a cama e dorme perto dela; hostil perto
//!   faz fugir. Um golem simples por vila ataca hostis próximos. Sem
//!   reprodução/reputação/raid nesta rodada.

use std::collections::{HashMap, HashSet};

use crate::block::{
    bed_block, door_block, gate_block, is_bed, slab_block, stairs_block, trapdoor_block, BlockId, ACACIA_LOG,
    AIR,
    ANVIL, BOOKSHELF, BREWING_STAND, CAULDRON_WATER, CHEST, COBBLESTONE, COBBLESTONE_WALL,
    COMPOSTER, CRAFTING_TABLE, DIRT, DIRT_PATH, FARMLAND, FURNACE, GLASS, GRINDSTONE,
    JUNGLE_LOG, LANTERN,
    LANTERN_HANGING, LECTERN, LOG, MOSSY_COBBLESTONE, OAK_FENCE, PLANKS, CARROT_0,
    MELON_STEM_0, SANDSTONE, SNOW_LAYER, SPRUCE_LOG, SPRUCE_PLANKS, STONE_BRICKS,
    STONE_SLAB_BOTTOM,
    TORCH, WATER, WHEAT_0, WOOL, WOOD_SLAB_BOTTOM,
};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::dimension::Dimension;
use crate::biome::{biome_at, Biome};
use crate::generation::{terrain_height, water_body_at, SEA_LEVEL};
use crate::item::{
    Inventory, ItemId, ItemRegistry, ItemStack, ITEM_APPLE, ITEM_BOOK, ITEM_BREAD, ITEM_COAL,
    ITEM_DIAMOND, ITEM_DIAMOND_PICKAXE, ITEM_DIAMOND_SWORD, ITEM_EMERALD,
    ITEM_GLASS, ITEM_GLOWSTONE_DUST, ITEM_GOLDEN_APPLE, ITEM_GOLD_INGOT, ITEM_GOLD_NUGGET,
    ITEM_IRON_CHESTPLATE, ITEM_IRON_INGOT, ITEM_IRON_PICKAXE, ITEM_LAPIS, ITEM_PAPER,
    ITEM_QUARTZ, ITEM_REDSTONE, ITEM_ROTTEN_FLESH, ITEM_SEEDS, ITEM_SUGAR_CANE, ITEM_WHEAT,
    ITEM_WOOL, ITEM_BOOKSHELF, ITEM_ANVIL, ITEM_CARROT, ITEM_GLASS_BOTTLE, ITEM_MELON_SEEDS,
    ITEM_MELON_SLICE, ITEM_PUFFERFISH,
};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::storage::ChestState;
use crate::world::World;

/// Lado da região de vila (blocos). Uma candidata por região, no máximo.
pub const REGION_SIZE: i32 = 160;
/// Raio aproximado da vila a partir do centro (casas/plantação dentro).
pub const VILLAGE_RADIUS: i32 = 34;
/// Segundos até o descanso das trocas depois do primeiro uso (o descanso
/// só acontece de dia e perto da estação de trabalho).
pub const RESTOCK_SECS: f32 = 240.0;
/// Ofertas por profissão: 2 por nível, níveis 1..5.
pub const OFFERS_PER_PROFESSION: usize = 10;
/// XP de comércio acumulado para cada nível (índice = nível - 1).
pub const LEVEL_XP: [u32; 5] = [0, 10, 30, 70, 150];

fn splitmix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    splitmix(
        seed ^ salt
            ^ (region.0 as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (region.1 as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
    )
}

fn hash_pos(seed: u64, pos: IVec3, salt: u64) -> u64 {
    splitmix(
        seed ^ salt
            ^ (pos.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (pos.y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
            ^ (pos.z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
    )
}

// ---- profissão, dados do aldeão e trocas ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profession {
    Farmer,
    Smith,
    Librarian,
    Cleric,
}

impl Profession {
    pub const ALL: [Profession; 4] = [
        Profession::Farmer,
        Profession::Smith,
        Profession::Librarian,
        Profession::Cleric,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Profession::Farmer => "fazendeiro",
            Profession::Smith => "ferreiro",
            Profession::Librarian => "bibliotecario",
            Profession::Cleric => "clerigo",
        }
    }

    /// Bloco de trabalho que dá (e mantém) a profissão.
    pub fn workstation(self) -> BlockId {
        match self {
            Profession::Farmer => COMPOSTER,
            Profession::Smith => GRINDSTONE,
            Profession::Librarian => LECTERN,
            Profession::Cleric => BREWING_STAND,
        }
    }

    pub fn from_workstation(block: BlockId) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.workstation() == block)
    }

    pub fn id(self) -> u8 {
        match self {
            Profession::Farmer => 0,
            Profession::Smith => 1,
            Profession::Librarian => 2,
            Profession::Cleric => 3,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }
}

/// Estilo construtivo da vila pelo bioma do centro (v13): a mesma
/// planta muda de material — arenito no deserto, pinheiro e neve na
/// taiga, acácia na savana, tronco de selva na selva. Só blocos que
/// já existem no registro; textura/modelo vêm dos arquivos do David
/// em runtime, com fallback procedural, como todo o resto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VillageStyle {
    Carvalho,
    Arenito,
    Pinheiro,
    Acacia,
    Selva,
}

impl VillageStyle {
    pub fn from_biome(biome: Biome) -> Self {
        match biome {
            Biome::Desert | Biome::Beach => VillageStyle::Arenito,
            Biome::SnowyTaiga => VillageStyle::Pinheiro,
            Biome::Savanna => VillageStyle::Acacia,
            Biome::Jungle => VillageStyle::Selva,
            _ => VillageStyle::Carvalho,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            VillageStyle::Carvalho => "carvalho",
            VillageStyle::Arenito => "arenito",
            VillageStyle::Pinheiro => "pinheiro",
            VillageStyle::Acacia => "acacia",
            VillageStyle::Selva => "selva",
        }
    }

    fn wall(self) -> BlockId {
        match self {
            VillageStyle::Arenito => SANDSTONE,
            VillageStyle::Pinheiro => SPRUCE_PLANKS,
            _ => PLANKS,
        }
    }

    fn log(self) -> BlockId {
        match self {
            VillageStyle::Arenito => SANDSTONE,
            VillageStyle::Pinheiro => SPRUCE_LOG,
            VillageStyle::Acacia => ACACIA_LOG,
            VillageStyle::Selva => JUNGLE_LOG,
            VillageStyle::Carvalho => LOG,
        }
    }

    fn floor(self) -> BlockId {
        match self {
            VillageStyle::Arenito => SANDSTONE,
            VillageStyle::Pinheiro => SPRUCE_PLANKS,
            _ => PLANKS,
        }
    }

    /// Escada do telhado: pedra no deserto, madeira no resto.
    fn roof_stone(self) -> bool {
        self == VillageStyle::Arenito
    }

    fn roof_slab(self) -> BlockId {
        if self.roof_stone() {
            STONE_SLAB_BOTTOM
        } else {
            WOOD_SLAB_BOTTOM
        }
    }

    /// Forro sob o telhado (sustenta o anel seguinte).
    fn ceiling(self) -> BlockId {
        match self {
            VillageStyle::Arenito => SANDSTONE,
            _ => SPRUCE_PLANKS,
        }
    }

    /// Telhado plano de lajes (deserto) em vez de quadril de escadas.
    fn flat_roof(self) -> bool {
        self == VillageStyle::Arenito
    }

    /// Neve sobre o telhado (taiga nevada).
    fn snowy_roof(self) -> bool {
        self == VillageStyle::Pinheiro
    }
}

/// Ponto de interesse da vila (v13): cama, estação, praça de reunião,
/// plantação, curral e mercado. A rotina reserva o POI antes de ir —
/// capacidade por tipo, dono único por vaga, expira se o aldeão não
/// chegar (ver [`PoiBook`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PoiKind {
    Bed,
    Workstation,
    Meeting,
    Farm,
    Pen,
    Market,
}

impl PoiKind {
    pub fn name(self) -> &'static str {
        match self {
            PoiKind::Bed => "cama",
            PoiKind::Workstation => "estacao",
            PoiKind::Meeting => "praca",
            PoiKind::Farm => "plantacao",
            PoiKind::Pen => "curral",
            PoiKind::Market => "mercado",
        }
    }

    /// Vagas simultâneas neste POI: cama/estação são de um só (a do
    /// dono), praça recebe a vila, plantação/curral/mercado dividem.
    pub fn capacity(self) -> usize {
        match self {
            PoiKind::Bed | PoiKind::Workstation => 1,
            PoiKind::Meeting => 8,
            PoiKind::Farm => 2,
            PoiKind::Pen => 2,
            PoiKind::Market => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Poi {
    pub kind: PoiKind,
    pub pos: IVec3,
}

/// Livro de reservas de POI (lógica pura, testável sem mundo): quem
/// reservou o quê, até quando. Reserva repetida do mesmo aldeão
/// renova; vaga cheia recusa; expiração libera para outro. É o que
/// impede dois aldeões disputando a mesma cama/estação e a praça
/// virando enxame sem limite.
#[derive(Clone, Debug, Default)]
pub struct PoiBook {
    claims: Vec<(PoiKind, IVec3, u64, f32)>, // tipo, posição, dono, expira em (s do relógio passado)
}

impl PoiBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tenta reservar uma vaga do POI para `owner` até `now + ttl`.
    /// Devolve true se conseguiu (ou já era dele e renovou).
    pub fn claim(&mut self, poi: Poi, owner: u64, now: f32, ttl: f32) -> bool {
        self.expire(now);
        let mut taken = 0usize;
        for claim in self.claims.iter_mut() {
            if claim.0 == poi.kind && claim.1 == poi.pos {
                if claim.2 == owner {
                    claim.3 = now + ttl;
                    return true;
                }
                taken += 1;
            }
        }
        if taken >= poi.kind.capacity() {
            return false;
        }
        self.claims.push((poi.kind, poi.pos, owner, now + ttl));
        true
    }

    pub fn release(&mut self, owner: u64) {
        self.claims.retain(|c| c.2 != owner);
    }

    pub fn expire(&mut self, now: f32) {
        self.claims.retain(|c| c.3 > now);
    }

    pub fn owners(&self, poi: Poi, now: f32) -> Vec<u64> {
        self.claims
            .iter()
            .filter(|c| c.0 == poi.kind && c.1 == poi.pos && c.3 > now)
            .map(|c| c.2)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.claims.len()
    }

    pub fn is_empty(&self) -> bool {
        self.claims.is_empty()
    }
}

/// Nome do nível 1..5 (clássico: novato → mestre).
pub fn level_name(level: u8) -> &'static str {
    match level {
        1 => "novato",
        2 => "aprendiz",
        3 => "oficial",
        4 => "especialista",
        _ => "mestre",
    }
}

/// Nível correspondente ao XP de comércio acumulado.
pub fn level_for_xp(xp: u32) -> u8 {
    let mut level = 1u8;
    for (i, needed) in LEVEL_XP.iter().enumerate() {
        if xp >= *needed {
            level = (i + 1) as u8;
        }
    }
    level
}

/// Estado de comércio/rotina de um aldeão (mora dentro do `Mob`, persiste
/// no save v11). `Copy` de propósito: sem alocação por entidade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VillagerData {
    pub profession: Option<Profession>,
    pub level: u8,
    /// XP de comércio acumulado (define o nível).
    pub xp: u32,
    /// Centro da casa (piso), cama e estação de trabalho.
    pub home: IVec3,
    pub bed: IVec3,
    pub workstation: IVec3,
    pub village_center: IVec3,
    /// Usos de cada oferta desde o último descanso.
    pub uses: [u8; OFFERS_PER_PROFESSION],
    /// Tempo até poder descansar (0 = pode, se for dia e estiver perto
    /// da estação).
    pub restock_timer: f32,
    /// Alvo atual da rotina (passeio/estação/cama), se houver.
    pub target: Option<Vec3>,
    /// POI reservado na rotina atual (v13, transitório — não entra no
    /// save; ao carregar, a rotina reserva de novo).
    pub poi: Option<Poi>,
    /// Segundos restantes da reserva do POI.
    pub poi_timer: f32,
}

impl VillagerData {
    pub fn new(
        profession: Option<Profession>,
        home: IVec3,
        bed: IVec3,
        workstation: IVec3,
        village_center: IVec3,
    ) -> Self {
        Self {
            profession,
            level: 1,
            xp: 0,
            home,
            bed,
            workstation,
            village_center,
            uses: [0; OFFERS_PER_PROFESSION],
            restock_timer: 0.0,
            target: None,
            poi: None,
            poi_timer: 0.0,
        }
    }
}

/// Uma oferta de troca: custo → resultado, destravada no nível dado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TradeOffer {
    pub level: u8,
    pub cost_item: ItemId,
    pub cost_count: u8,
    pub result_item: ItemId,
    pub result_count: u8,
    pub max_uses: u8,
    /// XP de comércio que o aldeão ganha (e orbes para o jogador).
    pub xp: u32,
}

const fn offer(
    level: u8,
    cost_item: ItemId,
    cost_count: u8,
    result_item: ItemId,
    result_count: u8,
    max_uses: u8,
    xp: u32,
) -> TradeOffer {
    TradeOffer { level, cost_item, cost_count, result_item, result_count, max_uses, xp }
}

/// Tabela de trocas por profissão (dados, não código): vender colheita/
/// minério rende esmeralda; esmeralda compra ferramenta/livro/comida.
/// Preços conferidos para não haver laço de lucro infinito comprando e
/// revendendo entre profissões (ex.: pão comprado não volta como trigo).
pub fn trade_offers(profession: Profession) -> [TradeOffer; OFFERS_PER_PROFESSION] {
    match profession {
        Profession::Farmer => [
            offer(1, ITEM_WHEAT, 20, ITEM_EMERALD, 1, 16, 2),
            offer(1, ITEM_EMERALD, 1, ITEM_BREAD, 6, 16, 1),
            offer(2, ITEM_SEEDS, 24, ITEM_EMERALD, 1, 12, 5),
            offer(2, ITEM_EMERALD, 1, ITEM_CARROT, 6, 12, 5),
            offer(3, ITEM_SUGAR_CANE, 12, ITEM_EMERALD, 1, 12, 10),
            offer(3, ITEM_EMERALD, 1, ITEM_MELON_SLICE, 6, 12, 10),
            offer(4, ITEM_WOOL, 12, ITEM_EMERALD, 1, 10, 15),
            offer(4, ITEM_EMERALD, 2, ITEM_GOLDEN_APPLE, 1, 8, 15),
            offer(5, ITEM_WHEAT, 14, ITEM_EMERALD, 1, 12, 20),
            offer(5, ITEM_EMERALD, 3, ITEM_GOLDEN_APPLE, 2, 8, 20),
        ],
        Profession::Smith => [
            offer(1, ITEM_COAL, 15, ITEM_EMERALD, 1, 16, 2),
            offer(1, ITEM_EMERALD, 3, ITEM_IRON_PICKAXE, 1, 8, 2),
            offer(2, ITEM_IRON_INGOT, 4, ITEM_EMERALD, 1, 12, 5),
            offer(2, ITEM_EMERALD, 5, ITEM_IRON_CHESTPLATE, 1, 8, 5),
            offer(3, ITEM_GOLD_INGOT, 3, ITEM_EMERALD, 1, 12, 10),
            offer(3, ITEM_EMERALD, 8, ITEM_DIAMOND_PICKAXE, 1, 6, 10),
            offer(4, ITEM_DIAMOND, 2, ITEM_EMERALD, 1, 10, 15),
            offer(4, ITEM_EMERALD, 10, ITEM_DIAMOND_SWORD, 1, 6, 15),
            offer(5, ITEM_IRON_INGOT, 3, ITEM_EMERALD, 1, 12, 20),
            offer(5, ITEM_EMERALD, 6, ITEM_ANVIL, 1, 6, 20),
        ],
        Profession::Librarian => [
            offer(1, ITEM_PAPER, 24, ITEM_EMERALD, 1, 16, 2),
            offer(1, ITEM_EMERALD, 2, ITEM_BOOK, 1, 12, 2),
            offer(2, ITEM_BOOK, 4, ITEM_EMERALD, 1, 12, 5),
            offer(2, ITEM_EMERALD, 4, ITEM_BOOKSHELF, 1, 8, 5),
            offer(3, ITEM_LAPIS, 8, ITEM_EMERALD, 1, 12, 10),
            offer(3, ITEM_EMERALD, 1, ITEM_GLASS, 4, 16, 10),
            offer(4, ITEM_EMERALD, 8, ITEM_BOOK, 3, 8, 15),
            offer(4, ITEM_EMERALD, 12, ITEM_ANVIL, 1, 6, 15),
            offer(5, ITEM_BOOK, 3, ITEM_EMERALD, 1, 12, 20),
            offer(5, ITEM_EMERALD, 16, ITEM_DIAMOND, 1, 6, 20),
        ],
        Profession::Cleric => [
            offer(1, ITEM_ROTTEN_FLESH, 32, ITEM_EMERALD, 1, 16, 2),
            offer(1, ITEM_EMERALD, 1, ITEM_GLASS_BOTTLE, 3, 16, 2),
            offer(2, ITEM_GOLD_NUGGET, 9, ITEM_EMERALD, 1, 12, 5),
            offer(2, ITEM_EMERALD, 2, ITEM_GLOWSTONE_DUST, 4, 12, 5),
            offer(3, ITEM_QUARTZ, 4, ITEM_EMERALD, 1, 12, 10),
            offer(3, ITEM_EMERALD, 3, ITEM_REDSTONE, 8, 12, 10),
            offer(4, ITEM_EMERALD, 6, ITEM_GOLDEN_APPLE, 1, 8, 15),
            offer(4, ITEM_EMERALD, 8, ITEM_DIAMOND, 1, 6, 15),
            offer(5, ITEM_GOLD_INGOT, 2, ITEM_EMERALD, 1, 12, 20),
            offer(5, ITEM_EMERALD, 4, ITEM_PUFFERFISH, 2, 6, 20),
        ],
    }
}

/// Preço efetivo agora: sobe com o uso desde o último descanso
/// (demanda: +1 a cada 3 usos, teto de 64). Vale para custo em
/// esmeralda e para custo em item vendido ao aldeão.
pub fn effective_cost(data: &VillagerData, offer_index: usize, offer: &TradeOffer) -> u8 {
    let uses = data.uses.get(offer_index).copied().unwrap_or(0) as u16;
    (offer.cost_count as u16 + uses / 3).min(64) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeError {
    NoProfession,
    InvalidOffer,
    LockedLevel,
    SoldOut,
    MissingItems,
    NoRoom,
}

impl TradeError {
    pub fn message(self) -> &'static str {
        match self {
            TradeError::NoProfession => "aldeao sem profissao (precisa de estacao de trabalho)",
            TradeError::InvalidOffer => "oferta invalida",
            TradeError::LockedLevel => "oferta trancada: suba o nivel do aldeao comerciando",
            TradeError::SoldOut => "esgotado: espere o descanso de dia perto da estacao",
            TradeError::MissingItems => "faltam itens para esta troca",
            TradeError::NoRoom => "inventario sem espaco para o resultado",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TradeReceipt {
    pub xp: u32,
    pub leveled_up: bool,
    pub cost_item: ItemId,
    pub cost_count: u8,
    pub result_item: ItemId,
    pub result_count: u8,
}

/// Executa uma troca de forma atômica sobre o inventário do jogador:
/// confere profissão/nível/estoque/custo/espaço numa cópia e só então
/// aplica. Em qualquer erro, inventário e aldeão ficam intactos — é o
/// que garante "sem duplicar item" mesmo com inventário cheio ou
/// resultado que não empilha (ferramenta).
pub fn execute_trade(
    data: &mut VillagerData,
    offer_index: usize,
    inventory: &mut Inventory,
    registry: &ItemRegistry,
) -> Result<TradeReceipt, TradeError> {
    let profession = data.profession.ok_or(TradeError::NoProfession)?;
    let offers = trade_offers(profession);
    let offer = offers.get(offer_index).copied().ok_or(TradeError::InvalidOffer)?;
    if data.level < offer.level {
        return Err(TradeError::LockedLevel);
    }
    if data.uses[offer_index] >= offer.max_uses {
        return Err(TradeError::SoldOut);
    }
    let cost = effective_cost(data, offer_index, &offer);
    if inventory.count_plain_item(offer.cost_item) < cost as u32 {
        return Err(TradeError::MissingItems);
    }
    // Simula na cópia: tirar o custo pode abrir o espaço do resultado.
    let mut simulated = inventory.clone();
    if !simulated.remove_plain_item(offer.cost_item, cost as u32) {
        return Err(TradeError::MissingItems);
    }
    let result = ItemStack::new(registry, offer.result_item, offer.result_count);
    if simulated.add(result, registry).is_some() {
        return Err(TradeError::NoRoom);
    }
    *inventory = simulated;
    data.uses[offer_index] = data.uses[offer_index].saturating_add(1);
    if data.restock_timer <= 0.0 {
        data.restock_timer = RESTOCK_SECS;
    }
    let old_level = data.level;
    data.xp = data.xp.saturating_add(offer.xp);
    data.level = level_for_xp(data.xp).max(old_level);
    Ok(TradeReceipt {
        xp: offer.xp,
        leveled_up: data.level > old_level,
        cost_item: offer.cost_item,
        cost_count: cost,
        result_item: offer.result_item,
        result_count: offer.result_count,
    })
}

/// Descanso das trocas: o relógio corre sempre (mais rápido perto da
/// estação); ao zerar, só descansa **de dia e perto da estação** —
/// senão espera nessas condições. Devolve true se descansou agora
/// (usos zerados, preços de volta ao base).
pub fn tick_restock(
    data: &mut VillagerData,
    dt: f32,
    near_workstation: bool,
    is_day: bool,
) -> bool {
    if data.uses.iter().all(|u| *u == 0) {
        data.restock_timer = 0.0;
        return false;
    }
    if data.restock_timer > 0.0 {
        let speed = if near_workstation { 1.5 } else { 1.0 };
        data.restock_timer = (data.restock_timer - dt.max(0.0) * speed).max(0.0);
    }
    if data.restock_timer <= 0.0 && near_workstation && is_day {
        data.uses = [0; OFFERS_PER_PROFESSION];
        data.restock_timer = 0.0;
        return true;
    }
    false
}

// ---- plano determinístico da vila ----

/// Template construtivo da casa: quatro de profissão (com estação)
/// e três genéricos sem estação, com 2 camas. A forma de cada um é
/// função pura em [`house_template_shape`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HouseTemplate {
    Farmer,
    Smith,
    Library,
    Church,
    Small,
    TwoStory,
    LShape,
}

impl HouseTemplate {
    pub const PROFESSION: [HouseTemplate; 4] = [
        HouseTemplate::Farmer,
        HouseTemplate::Smith,
        HouseTemplate::Library,
        HouseTemplate::Church,
    ];
    pub const GENERIC: [HouseTemplate; 3] = [
        HouseTemplate::Small,
        HouseTemplate::TwoStory,
        HouseTemplate::LShape,
    ];

    pub fn name(self) -> &'static str {
        match self {
            HouseTemplate::Farmer => "casa do fazendeiro",
            HouseTemplate::Smith => "ferraria",
            HouseTemplate::Library => "biblioteca",
            HouseTemplate::Church => "igreja",
            HouseTemplate::Small => "casa pequena",
            HouseTemplate::TwoStory => "casa de dois andares",
            HouseTemplate::LShape => "casa em L",
        }
    }

    pub fn profession(self) -> Option<Profession> {
        match self {
            HouseTemplate::Farmer => Some(Profession::Farmer),
            HouseTemplate::Smith => Some(Profession::Smith),
            HouseTemplate::Library => Some(Profession::Librarian),
            HouseTemplate::Church => Some(Profession::Cleric),
            _ => None,
        }
    }

    /// Raio aproximado da pegada (para distância mínima no layout;
    /// fazendeiro inclui a plantação anexa atrás da casa).
    fn footprint_radius(self) -> i32 {
        match self {
            HouseTemplate::Farmer => 8,
            HouseTemplate::Smith | HouseTemplate::Church => 6,
            _ => 5,
        }
    }
}

/// Área comum da vila num quadrante diagonal (plantação/curral/
/// mercado): centro e portão/entrada voltado para a praça, ligados
/// por caminho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaPlan {
    pub kind: PoiKind,
    pub center: IVec3,
    /// Portão da cerca (ou entrada da barraca), no nível do piso+1.
    pub gate: IVec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HousePlan {
    pub template: HouseTemplate,
    /// Profissão do morador; `None` nas casas genéricas (sem estação).
    pub profession: Option<Profession>,
    /// Centro do piso da casa.
    pub center: IVec3,
    /// Direção da porta (0 norte, 1 sul, 2 leste, 3 oeste).
    pub facing: u8,
    /// Porta (metade de baixo), virada para o caminho do braço.
    pub door: IVec3,
    /// Primeira cama (compatibilidade); `beds` traz todas.
    pub bed: IVec3,
    pub beds: Vec<IVec3>,
    /// Estação de trabalho do template de profissão, se houver.
    pub workstation: Option<IVec3>,
    pub chest: IVec3,
    pub spawn: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VillagePlan {
    pub region: (i32, i32),
    /// Centro da praça (x, y do piso, z).
    pub center: IVec3,
    /// Estilo construtivo pelo bioma do centro (v13).
    pub style: VillageStyle,
    pub houses: Vec<HousePlan>,
    /// Áreas comuns dos quadrantes (0–2 plantações, curral e mercado
    /// opcionais, rotacionadas pela seed).
    pub areas: Vec<AreaPlan>,
    /// Baús fora das casas (mercado, ferraria): mesmo saque único.
    pub extra_chests: Vec<IVec3>,
    /// Pontos de interesse reserváveis da rotina (v13).
    pub pois: Vec<Poi>,
    /// Todos os blocos da vila em coordenadas de mundo (inclui ar para
    /// limpar árvore/planta de dentro das estruturas).
    pub placements: Vec<(IVec3, BlockId)>,
}

impl VillagePlan {
    pub fn chests(&self) -> Vec<IVec3> {
        self.houses
            .iter()
            .map(|h| h.chest)
            .chain(self.extra_chests.iter().copied())
            .collect()
    }

    pub fn poi(&self, kind: PoiKind) -> Option<Poi> {
        self.pois.iter().copied().find(|p| p.kind == kind)
    }
}

/// Região (grade de [`REGION_SIZE`]) de um ponto do mundo.
pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

/// Centro candidato da região, antes do teste de terreno/chance.
/// Margem garante a vila inteira dentro da região (sem invadir a
/// vizinha, então duas vilas nunca se sobrepõem).
fn candidate_center(seed: u64, region: (i32, i32), attempt: u64) -> (i32, i32) {
    let margin = VILLAGE_RADIUS + 8;
    let span = (REGION_SIZE - margin * 2).max(1) as u64;
    let h = hash_region(seed, region, 0xA11A_6E00 + attempt * 0x9E37);
    let ox = margin + (h % span) as i32;
    let oz = margin + ((h >> 24) % span) as i32;
    (region.0 * REGION_SIZE + ox, region.1 * REGION_SIZE + oz)
}

/// Terreno serve para vila? Amostra a área: fora d'água, sem montanha
/// e com desnível contido (casa tem fundação, mas penhasco não vira vila).
fn terrain_suitable(seed: u64, cx: i32, cz: i32) -> Option<i32> {
    let center_h = terrain_height(seed, cx, cz);
    if !(SEA_LEVEL + 2..=SEA_LEVEL + 26).contains(&center_h) {
        return None;
    }
    // Vila não nasce dentro de rio/lago nem em montanha: planície,
    // várzea alta e costa são o lugar dela (perto da água, não nela).
    if water_body_at(seed, cx, cz).is_some()
        || biome_at(seed, cx, cz) == Biome::Mountains
    {
        return None;
    }
    // Amostra o raio inteiro da vila (34) de 4 em 4 e exige desnivel
    // contido de verdade. Antes: +-24 de 6 em 6 aceitando 11 de
    // desnivel -- o raio real chegava a 13, o achatamento so limpava
    // 5-9 acima do piso e a vila nascia dentro de uma fenda de pedra
    // com paredes verticais ao redor (foto do David).
    let mut min_h = i32::MAX;
    let mut max_h = i32::MIN;
    for dz in (-VILLAGE_RADIUS..=VILLAGE_RADIUS).step_by(4) {
        for dx in (-VILLAGE_RADIUS..=VILLAGE_RADIUS).step_by(4) {
            if dx * dx + dz * dz > VILLAGE_RADIUS * VILLAGE_RADIUS {
                continue;
            }
            let h = terrain_height(seed, cx + dx, cz + dz);
            if water_body_at(seed, cx + dx, cz + dz).is_some() {
                return None;
            }
            min_h = min_h.min(h);
            max_h = max_h.max(h);
        }
    }
    if min_h < SEA_LEVEL + 1 || max_h - min_h > 8 {
        return None;
    }
    Some(center_h)
}

/// Centro da vila da região, se houver — versão barata (só chance +
/// terreno, sem montar o plano) para F3, supressão de árvore e
/// pré-checagem de chunk.
pub fn village_center(seed: u64, region: (i32, i32)) -> Option<IVec3> {
    // Cache por região: o teste de terreno amostra a área inteira e
    // isto é chamado por coluna de árvore e por chunk — sem cache,
    // gerar chunk perto de região candidata custava ordens de
    // magnitude a mais que o chunk em si.
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(u64, i32, i32), Option<IVec3>>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (seed, region.0, region.1);
    if let Some(hit) = cache.lock().unwrap().get(&key) {
        return *hit;
    }
    let found = village_center_uncached(seed, region);
    let mut guard = cache.lock().unwrap();
    if guard.len() > 4096 {
        guard.clear();
    }
    guard.insert(key, found);
    found
}

fn village_center_uncached(seed: u64, region: (i32, i32)) -> Option<IVec3> {
    // Chance da região ter candidata (raridade): ~30% tentam e o
    // terreno filtra o resto. Com a continentalidade dos biomas o
    // terreno ficou mais alto/plano e a chance antiga (85%) gerava
    // 63 vilas em 144 regiões; 30% volta à raridade original
    // (~20/144, espaçamento médio de ~400 blocos).
    if hash_region(seed, region, 0xA11A_6E01) % 100 >= 30 {
        return None;
    }
    // A vila procura o lugar dentro da região (planície/várzea
    // plana perto da água), não aceita o primeiro ponto cego: até 12
    // candidatos determinísticos, o primeiro que o terreno aprova
    // (12 porque o teste de desnivel ficou mais rigoroso).
    // Com o relevo geográfico (rio, montanha, costa), um candidato
    // só fazia a vila quase sumir do mundo.
    for attempt in 0..12u64 {
        let (cx, cz) = candidate_center(seed, region, attempt);
        if let Some(base_y) = terrain_suitable(seed, cx, cz) {
            return Some(IVec3::new(cx, base_y, cz));
        }
    }
    None
}

/// Plano da vila da região, se houver (chance + terreno). Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn village_plan(seed: u64, region: (i32, i32)) -> Option<VillagePlan> {
    let center = village_center(seed, region)?;
    Some(build_plan(seed, region, center.x, center.y, center.z))
}

/// Vila mais perto de um ponto (para o F3 ajudar a achar): procura nas
/// regiões ao redor e devolve (centro, distância horizontal).
pub fn nearest_village(seed: u64, x: i32, z: i32) -> Option<(IVec3, f32)> {
    let (rx, rz) = region_of(x, z);
    let mut best: Option<(IVec3, f32)> = None;
    for dz in -4i32..=4 {
        for dx in -4i32..=4 {
            if let Some(center) = village_center(seed, (rx + dx, rz + dz)) {
                let ddx = (center.x - x) as f32;
                let ddz = (center.z - z) as f32;
                let dist = (ddx * ddx + ddz * ddz).sqrt();
                if best.map(|(_, bd)| dist < bd).unwrap_or(true) {
                    best = Some((center, dist));
                }
            }
        }
    }
    best
}

/// Planos que intersectam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<VillagePlan> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - VILLAGE_RADIUS, oz - VILLAGE_RADIUS);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + VILLAGE_RADIUS, oz + CHUNK_SIZE + VILLAGE_RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            // Pré-checagem barata pelo centro: só monta o plano de
            // vila que realmente alcança este chunk.
            if let Some(center) = village_center(seed, (rx, rz)) {
                let dx = (center.x - (ox + CHUNK_SIZE / 2)).abs();
                let dz = (center.z - (oz + CHUNK_SIZE / 2)).abs();
                if dx <= VILLAGE_RADIUS + CHUNK_SIZE && dz <= VILLAGE_RADIUS + CHUNK_SIZE {
                    if let Some(plan) = village_plan(seed, (rx, rz)) {
                        out.push(plan);
                    }
                }
            }
        }
    }
    out
}

/// Carimba a parte das vilas que cai neste chunk (geração de chunk novo
/// apenas — chunk editado nunca passa por aqui, ver topo do módulo).
pub fn apply_villages_to_chunk(seed: u64, chunk: &mut Chunk) {
    let (ox, oz) = chunk.pos.origin();
    for plan in plans_intersecting_chunk(seed, chunk.pos) {
        for (pos, block) in &plan.placements {
            let (lx, lz) = (pos.x - ox, pos.z - oz);
            if Chunk::in_bounds(lx, pos.y, lz) {
                chunk.set(lx, pos.y, lz, *block);
            }
        }
    }
}

/// Há vila perto deste ponto? (Suprimir árvore dentro da vila.)
pub fn village_near(seed: u64, x: i32, z: i32) -> bool {
    let (rx, rz) = region_of(x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(center) = village_center(seed, (rx + dx, rz + dz)) {
                let ddx = center.x - x;
                let ddz = center.z - z;
                if ddx * ddx + ddz * ddz <= (VILLAGE_RADIUS + 4) * (VILLAGE_RADIUS + 4) {
                    return true;
                }
            }
        }
    }
    false
}

struct PlanBuilder {
    seed: u64,
    placements: Vec<(IVec3, BlockId)>,
}

impl PlanBuilder {
    fn put(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        self.placements.push((IVec3::new(x, y, z), block));
    }

    /// Coluna achatada: fundação de terra até o terreno real (sem
    /// flutuar sobre encosta), piso em `floor_y` e ar limpo acima
    /// até passar do terreno (sem enterrar a construção na encosta:
    /// limpar so `clear_up` deixava parede de pedra dentro da vila
    /// onde o terreno passava do piso + clear_up).
    fn flatten(&mut self, x: i32, z: i32, floor_y: i32, floor: BlockId, clear_up: i32) {
        let ground = terrain_height(self.seed, x, z);
        let foundation_from = (floor_y - 4).min(ground - 1).max(floor_y - 20);
        for y in foundation_from..floor_y {
            self.put(x, y, z, DIRT);
        }
        self.put(x, floor_y, z, floor);
        let clear_to = (floor_y + clear_up).max(ground + 1).min(floor_y + 24);
        for y in (floor_y + 1)..=clear_to {
            self.put(x, y, z, AIR);
        }
    }
}

/// Poste de lanterna (v13): cerca como poste, lanterna em pé em cima
/// (luz 15 da v12) — substitui a lamparina de redstone dos postes.
fn lantern_post(b: &mut PlanBuilder, x: i32, ground_y: i32, z: i32) {
    for fy in (ground_y - 3)..ground_y {
        b.put(x, fy, z, DIRT);
    }
    b.put(x, ground_y, z, COBBLESTONE);
    b.put(x, ground_y + 1, z, OAK_FENCE);
    b.put(x, ground_y + 2, z, OAK_FENCE);
    b.put(x, ground_y + 3, z, LANTERN);
    b.put(x, ground_y + 4, z, AIR);
}

/// Cerca retangular com portão (v13) ao redor de uma área achatada:
/// perímetro de cerca sobre o piso `floor_y`, portão fechado no lado
/// voltado para a praça (`gate_side`: 0 norte, 1 sul, 2 leste,
/// 3 oeste — o lado onde o portão fica), lanternas nos cantos sobre
/// a cerca. Devolve a posição do portão.
fn fenced_area(
    b: &mut PlanBuilder,
    cx: i32,
    cz: i32,
    floor_y: i32,
    half_x: i32,
    half_z: i32,
    gate_side: u8,
) -> IVec3 {
    let mut gate = IVec3::new(cx, floor_y + 1, cz);
    for dz in -half_z..=half_z {
        for dx in -half_x..=half_x {
            if dx.abs() != half_x && dz.abs() != half_z {
                continue;
            }
            let (x, z) = (cx + dx, cz + dz);
            let is_gate = match gate_side {
                0 => dz == -half_z && dx == 0,
                1 => dz == half_z && dx == 0,
                2 => dx == half_x && dz == 0,
                _ => dx == -half_x && dz == 0,
            };
            if is_gate {
                // Portão fechado, painel no eixo de quem entra.
                b.put(x, floor_y + 1, z, gate_block(false, gate_side));
                gate = IVec3::new(x, floor_y + 1, z);
            } else {
                b.put(x, floor_y + 1, z, OAK_FENCE);
            }
            b.put(x, floor_y + 2, z, AIR);
        }
    }
    // Lanternas nos quatro cantos, em pé sobre a cerca.
    for (dx, dz) in [
        (-half_x, -half_z),
        (half_x, -half_z),
        (-half_x, half_z),
        (half_x, half_z),
    ] {
        b.put(cx + dx, floor_y + 2, cz + dz, LANTERN);
    }
    gate
}

impl PlanBuilder {
    /// Coluna de caminho com fundação e limpeza acima do terreno.
    fn path_column(&mut self, x: i32, z: i32, y: i32) {
        let ground = terrain_height(self.seed, x, z);
        for fy in (y - 3).min(ground - 1).max(y - 20)..y {
            self.put(x, fy, z, DIRT);
        }
        self.put(x, y, z, DIRT_PATH);
        for fy in (y + 1)..=(y + 2).max(ground + 1).min(y + 24) {
            self.put(x, fy, z, AIR);
        }
    }

    /// Caminho em L de `from` até `to` (primeiro no eixo X, depois
    /// no Z), altura suavizada a no máximo 1 por passo a partir de
    /// `start_y` — sem fosso onde o terreno cai.
    fn path_line(&mut self, from: (i32, i32), to: (i32, i32), start_y: i32) {
        let mut y = start_y;
        let mut x = from.0;
        let mut z = from.1;
        let step = |b: &mut PlanBuilder, x: i32, z: i32, y: &mut i32| {
            *y += (terrain_height(b.seed, x, z) - *y).clamp(-1, 1);
            b.path_column(x, z, *y);
        };
        step(self, x, z, &mut y);
        while x != to.0 {
            x += (to.0 - x).signum();
            step(self, x, z, &mut y);
        }
        while z != to.1 {
            z += (to.1 - z).signum();
            step(self, x, z, &mut y);
        }
    }
}

/// Plantação cercada 11×9 num quadrante: terra arada, canal com
/// passarelas, cerca com portão para a praça. Devolve (portão, baú).
fn build_farm(
    b: &mut PlanBuilder,
    seed: u64,
    fx: i32,
    fz: i32,
    gate_side: u8,
) -> (IVec3, IVec3) {
    let farm_y = terrain_height(seed, fx, fz);
    for dz in -3..=3 {
        for dx in -4..=4 {
            let (x, z) = (fx + dx, fz + dz);
            if dz == 0 {
                b.flatten(x, z, farm_y - 1, DIRT, 3);
                b.put(x, farm_y, z, WATER);
                if dx == -2 || dx == 2 {
                    b.put(x, farm_y + 1, z, trapdoor_block(true, false, 0));
                }
            } else {
                b.flatten(x, z, farm_y, FARMLAND, 3);
                let stage = (hash_pos(seed, IVec3::new(x, farm_y, z), 0xFA12) % 4) as u16;
                let base = match dz {
                    -1 => CARROT_0,
                    1 => MELON_STEM_0,
                    _ => WHEAT_0,
                };
                b.put(x, farm_y + 1, z, BlockId(base.0 + stage));
            }
        }
    }
    for dz in -4i32..=4 {
        for dx in -5i32..=5 {
            if dx.abs() == 5 || dz.abs() == 4 {
                b.flatten(fx + dx, fz + dz, farm_y, DIRT_PATH, 3);
            }
        }
    }
    let gate = fenced_area(b, fx, fz, farm_y, 5, 4, gate_side);
    b.put(fx - 4, farm_y + 1, fz - 3, COMPOSTER);
    b.put(fx + 4, farm_y + 1, fz - 3, CHEST);
    (gate, IVec3::new(fx + 4, farm_y + 1, fz - 3))
}

/// Curral cercado num quadrante: cocho, feno, abrigo de lajes.
/// Devolve o portão.
fn build_pen(
    b: &mut PlanBuilder,
    seed: u64,
    px: i32,
    pz: i32,
    gate_side: u8,
    style: VillageStyle,
) -> IVec3 {
    let pen_y = terrain_height(seed, px, pz);
    for dz in -3..=3 {
        for dx in -4..=4 {
            let floor = if (dx + dz) % 3 == 0 { DIRT_PATH } else { DIRT };
            b.flatten(px + dx, pz + dz, pen_y, floor, 4);
        }
    }
    for dz in -4i32..=4 {
        for dx in -5i32..=5 {
            if dx.abs() == 5 || dz.abs() == 4 {
                b.flatten(px + dx, pz + dz, pen_y, DIRT_PATH, 3);
            }
        }
    }
    let gate = fenced_area(b, px, pz, pen_y, 5, 4, gate_side);
    b.put(px - 3, pen_y + 1, pz - 2, CAULDRON_WATER);
    b.put(px + 3, pen_y + 1, pz + 2, BlockId(WHEAT_0.0 + 3));
    b.put(px + 2, pen_y + 1, pz + 2, BlockId(WHEAT_0.0 + 3));
    for (dx, dz) in [(-2, -3), (0, -3), (-2, -1), (0, -1)] {
        b.put(px + dx, pen_y + 1, pz + dz, OAK_FENCE);
        b.put(px + dx, pen_y + 2, pz + dz, OAK_FENCE);
    }
    for dz in -3..=-1 {
        for dx in -2..=0 {
            b.put(px + dx, pen_y + 3, pz + dz, style.roof_slab());
        }
    }
    b.put(px - 1, pen_y + 2, pz - 2, LANTERN_HANGING);
    gate
}

/// Barraca de mercado num quadrante: postes, toldo de lã, balcão,
/// baú. Devolve (entrada voltada para a praça, baú).
fn build_market(
    b: &mut PlanBuilder,
    seed: u64,
    mx: i32,
    mz: i32,
    entrance_side: i32,
) -> (IVec3, IVec3) {
    let market_y = terrain_height(seed, mx, mz);
    for dz in -2..=2 {
        for dx in -3..=3 {
            b.flatten(mx + dx, mz + dz, market_y, DIRT_PATH, 4);
        }
    }
    for (dx, dz) in [(-2, -1), (2, -1), (-2, 1), (2, 1)] {
        b.put(mx + dx, market_y + 1, mz + dz, OAK_FENCE);
        b.put(mx + dx, market_y + 2, mz + dz, OAK_FENCE);
    }
    for dz in -1..=1 {
        for dx in -2..=2 {
            b.put(mx + dx, market_y + 3, mz + dz, WOOL);
        }
    }
    for dx in -1..=1 {
        b.put(mx + dx, market_y + 1, mz + 1, trapdoor_block(false, false, 0));
    }
    b.put(mx, market_y + 1, mz - 1, CHEST);
    b.put(mx, market_y + 2, mz, LANTERN_HANGING);
    (
        IVec3::new(mx + entrance_side * 3, market_y + 1, mz),
        IVec3::new(mx, market_y + 1, mz - 1),
    )
}

/// Distância de um ponto ao segmento (para casa não nascer sobre o
/// caminho de uma área).
fn dist_to_segment(p: (i32, i32), a: (i32, i32), b: (i32, i32)) -> f32 {
    let (px, pz) = (p.0 as f32, p.1 as f32);
    let (ax, az) = (a.0 as f32, a.1 as f32);
    let (bx, bz) = (b.0 as f32, b.1 as f32);
    let (dx, dz) = (bx - ax, bz - az);
    let len2 = dx * dx + dz * dz;
    let t = if len2 == 0.0 {
        0.0
    } else {
        ((px - ax) * dx + (pz - az) * dz) / len2
    }
    .clamp(0.0, 1.0);
    let (qx, qz) = (ax + t * dx - px, az + t * dz - pz);
    (qx * qx + qz * qz).sqrt()
}

fn build_plan(seed: u64, region: (i32, i32), cx: i32, base_y: i32, cz: i32) -> VillagePlan {
    let mut b = PlanBuilder { seed, placements: Vec::new() };
    let style = VillageStyle::from_biome(biome_at(seed, cx, cz));
    let mut extra_chests: Vec<IVec3> = Vec::new();
    let mut pois: Vec<Poi> = vec![Poi {
        kind: PoiKind::Meeting,
        pos: IVec3::new(cx, base_y + 1, cz),
    }];
    let region_hash = hash_region(seed, region, 0xA11A_6E02);

    // ---- áreas dos quadrantes: rotacionadas e opcionais ----
    // Ordem base girada pela seed; 0–2 plantações (a primeira pode
    // faltar, a segunda é sorteio), curral e mercado opcionais.
    #[derive(Clone, Copy, PartialEq)]
    enum AreaKind {
        Farm,
        Pen,
        Market,
        SecondFarm,
    }
    let quadrants: [(i32, i32); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
    let rotation = (region_hash % 4) as usize;
    let base_kinds = [
        AreaKind::Farm,
        AreaKind::Pen,
        AreaKind::Market,
        AreaKind::SecondFarm,
    ];
    struct AreaSpot {
        kind: PoiKind,
        qx: i32,
        center: (i32, i32),
        gate_front: (i32, i32),
    }
    let mut area_spots: Vec<AreaSpot> = Vec::new();
    for (i, kind) in base_kinds.into_iter().enumerate() {
        let present = match kind {
            AreaKind::Farm => region_hash % 4 != 0,
            AreaKind::SecondFarm => (region_hash >> 8) % 2 == 0,
            AreaKind::Pen => (region_hash >> 16) % 5 != 0,
            AreaKind::Market => (region_hash >> 24) % 5 != 2,
        };
        if !present {
            continue;
        }
        let (qx, qz) = quadrants[(i + rotation) % 4];
        let center = (cx + qx * 14, cz + qz * 14);
        let poi_kind = match kind {
            AreaKind::Farm | AreaKind::SecondFarm => PoiKind::Farm,
            AreaKind::Pen => PoiKind::Pen,
            AreaKind::Market => PoiKind::Market,
        };
        // Frente do portão/entrada: um passo fora da cerca/piso, no
        // lado voltado para a praça (eixo X).
        let front_dist = if poi_kind == PoiKind::Market { 4 } else { 6 };
        let gate_front = (center.0 - qx * front_dist, center.1);
        area_spots.push(AreaSpot {
            kind: poi_kind,
            qx,
            center,
            gate_front,
        });
    }

    // ---- casas ao longo dos braços ----
    // Candidatas: 4 braços × 2 lados × 4 distâncias, com jitter ao
    // longo do braço; ordem embaralhada pela seed, seleção com
    // distância mínima entre centros e longe das áreas/caminhos
    // delas. Alvo 6–10 casas; as 4 primeiras são os templates de
    // profissão (ordem girada), o resto genéricos em ciclo.
    let target_houses = 6 + (region_hash >> 32) % 5;
    let arms: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
    let mut candidates: Vec<(u64, i32, i32, u8, (i32, i32))> = Vec::new();
    for (arm_i, (ax, az)) in arms.into_iter().enumerate() {
        let (px, pz) = (-az, ax); // perpendicular ao braço
        for side in [-1i32, 1] {
            for (slot, dist) in [11i32, 17, 23, 28].into_iter().enumerate() {
                let h = hash_region(
                    seed,
                    region,
                    0xCA5A_0000 + (arm_i as u64) * 64 + ((side + 1) as u64) * 8 + slot as u64,
                );
                let jitter = (h % 3) as i32 - 1;
                let d = dist + jitter;
                let hx = cx + ax * d + px * side * 7;
                let hz = cz + az * d + pz * side * 7;
                // Porta virada para o eixo do braço.
                let facing = facing_of(-px * side, -pz * side);
                // Ponto do braço em frente à porta (início do ramal).
                let arm_point = (cx + ax * d, cz + az * d);
                candidates.push((h, hx, hz, facing, arm_point));
            }
        }
    }
    candidates.sort_by_key(|c| c.0);
    let generic_rotation = (region_hash >> 40) as usize % 3;
    let mut house_spots: Vec<(i32, i32, u8, HouseTemplate, (i32, i32))> = Vec::new();
    // Dois passes: o primeiro respeita áreas e caminhos delas; se
    // ele não fechar 6 casas (quadrantes cheios), o segundo relaxa
    // só a folga das áreas — distância mínima entre casas nunca cai.
    for pass in 0..2 {
        for (_, hx, hz, facing, arm_point) in &candidates {
            let (hx, hz, facing, arm_point) = (*hx, *hz, *facing, *arm_point);
            let goal = if pass == 0 { target_houses } else { 6 };
            if house_spots.len() as u64 >= goal {
                break;
            }
            if house_spots
                .iter()
                .any(|(ox, oz, _, _, _)| *ox == hx && *oz == hz)
            {
                continue;
            }
            let template = if house_spots.len() < 4 {
                HouseTemplate::PROFESSION[(house_spots.len() + rotation) % 4]
            } else {
                HouseTemplate::GENERIC
                    [(house_spots.len() - 4 + generic_rotation) % 3]
            };
            let radius = template.footprint_radius();
            // Distância mínima entre centros de casa.
            if house_spots.iter().any(|(ox, oz, _, _, _)| {
                let (dx, dz) = (hx - ox, hz - oz);
                dx * dx + dz * dz < 100
            }) {
                continue;
            }
            // Longe das áreas e do caminho em L de cada uma (praça →
            // frente do portão), para a casa não tampar a ligação.
            let area_clear = if pass == 0 { radius + 6 } else { radius + 4 };
            let path_clear = if template == HouseTemplate::Farmer {
                6.0
            } else {
                5.0
            };
            let blocked = area_spots.iter().any(|area| {
                let (dx, dz) = (hx - area.center.0, hz - area.center.1);
                dx * dx + dz * dz < area_clear * area_clear
                    || (pass == 0
                        && (dist_to_segment(
                            (hx, hz),
                            (area.gate_front.0, cz),
                            area.gate_front,
                        ) < path_clear
                            || dist_to_segment((hx, hz), (cx, cz), (area.gate_front.0, cz))
                                < path_clear))
            });
            if blocked {
                continue;
            }
            house_spots.push((hx, hz, facing, template, arm_point));
        }
    }

    // ---- caminhos: braços em cruz (largura 2) ----
    for (axis_x, sign) in [(true, 1), (true, -1), (false, 1), (false, -1)] {
        let mut y = base_y;
        for d in 5..=30 {
            let (x, z) = if axis_x {
                (cx + sign * d, cz)
            } else {
                (cx, cz + sign * d)
            };
            y += (terrain_height(seed, x, z) - y).clamp(-1, 1);
            b.path_column(x, z, y);
            if axis_x {
                b.path_column(x, z + 1, y);
            } else {
                b.path_column(x + 1, z, y);
            }
            if d == 11 {
                let (lx, lz) = if axis_x { (x, z - 1) } else { (x - 1, z) };
                lantern_post(&mut b, lx, y, lz);
            }
        }
    }
    // Ramal de cada casa: do eixo do braço até o degrau da porta.
    for (hx, hz, facing, _, arm_point) in &house_spots {
        let (fx, fz) = crate::block::facing_offset(*facing);
        let step = (hx + fx * 3, hz + fz * 3);
        b.path_line(*arm_point, step, terrain_height(seed, arm_point.0, arm_point.1));
    }
    // Caminho de cada área: praça → frente do portão/entrada.
    for area in &area_spots {
        b.path_line((cx, cz), area.gate_front, base_y);
    }

    // ---- praça 9×9 com poço (como na v13) ----
    for dz in -4i32..=4 {
        for dx in -4i32..=4 {
            let ring = dx.abs().max(dz.abs());
            let floor = if ring == 4 || ring == 2 {
                COBBLESTONE
            } else if ring == 3 && (dx + dz) % 3 == 0 {
                MOSSY_COBBLESTONE
            } else {
                DIRT_PATH
            };
            b.flatten(cx + dx, cz + dz, base_y, floor, 5);
        }
    }
    for dz in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dz == 0 {
                b.put(cx, base_y, cz, COBBLESTONE);
                b.put(cx, base_y + 1, cz, WATER);
            } else {
                b.put(cx + dx, base_y + 1, cz + dz, COBBLESTONE_WALL);
            }
        }
    }
    for (dx, dz) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        b.put(cx + dx, base_y + 2, cz + dz, style.log());
        b.put(cx + dx, base_y + 3, cz + dz, style.log());
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            // O ornamento de cima precisa tocar o miolo da cobertura,
            // mas o restante do telhado conserva o beiral de meia-laje.
            let center = dx == 0 && dz == 0;
            b.put(cx + dx, base_y + 4, cz + dz,
                slab_block(style.roof_stone(), if center { 2 } else { 0 }));

        }
    }
    b.put(cx, base_y + 3, cz, LANTERN_HANGING);
    b.put(cx, base_y + 5, cz, style.roof_slab());
    for (dx, dz) in [(-5, -5), (5, -5), (-5, 5), (5, 5)] {
        let (x, z) = (cx + dx, cz + dz);
        let h = terrain_height(seed, x, z).clamp(base_y - 1, base_y + 1);
        lantern_post(&mut b, x, h, z);
    }
    for (dx, dz, facing) in [(0, -3, 1u8), (0, 3, 0), (-3, 0, 2), (3, 0, 3)] {
        b.put(cx + dx, base_y + 1, cz + dz, stairs_block(false, facing));
    }

    // ---- áreas dos quadrantes ----
    let mut areas: Vec<AreaPlan> = Vec::new();
    for area in &area_spots {
        let (ax, az) = area.center;
        // Portão no lado voltado para a praça (eixo X).
        let gate_side = if area.qx > 0 { 3 } else { 2 };
        let gate = match area.kind {
            PoiKind::Farm => {
                let (gate, chest) = build_farm(&mut b, seed, ax, az, gate_side);
                extra_chests.push(chest);
                gate
            }
            PoiKind::Pen => build_pen(&mut b, seed, ax, az, gate_side, style),
            _ => {
                let (gate, chest) = build_market(&mut b, seed, ax, az, -area.qx);
                extra_chests.push(chest);
                gate
            }
        };
        let area_y = terrain_height(seed, ax, az);
        pois.push(Poi {
            kind: area.kind,
            pos: IVec3::new(ax, area_y + 1, az),
        });
        areas.push(AreaPlan {
            kind: area.kind,
            center: IVec3::new(ax, area_y, az),
            gate,
        });
    }

    // ---- casas ----
    let mut houses = Vec::new();
    for (hx, hz, facing, template, _) in house_spots {
        let hy = terrain_height(seed, hx, hz);
        let house = build_house(&mut b, hx, hy, hz, facing, template, style);
        for bed in &house.beds {
            pois.push(Poi { kind: PoiKind::Bed, pos: *bed });
        }
        if let Some(ws) = house.workstation {
            pois.push(Poi { kind: PoiKind::Workstation, pos: ws });
        }
        houses.push(house);
    }

    // Deduplica mantendo a última escrita por posição: plano final é
    // o que o chunk carimba, sem costura entre chunks.
    let mut seen = HashSet::new();
    let mut placements: Vec<(IVec3, BlockId)> = Vec::new();
    for (pos, block) in b.placements.into_iter().rev() {
        if seen.insert(pos) {
            placements.push((pos, block));
        }
    }
    placements.reverse();

    VillagePlan {
        region,
        center: IVec3::new(cx, base_y, cz),
        style,
        houses,
        areas,
        extra_chests,
        pois,
        placements,
    }
}

// ---- forma pura dos templates de casa ----

/// Forma local de um template: coordenadas (a = direita, y = altura
/// sobre o piso, bb = frente, porta em bb = frente). Função pura —
/// mesmo template/estilo/facing = mesma forma, sem seed nem terreno.
/// O carimbo no mundo (rotação, fundação, achatamento) é do
/// `build_house`; aqui só mora o desenho da construção.
#[derive(Clone, Debug, PartialEq)]
pub struct HouseShape {
    pub placements: Vec<(IVec3, BlockId)>,
    pub beds: Vec<IVec3>,
    pub workstation: Option<IVec3>,
    pub chest: IVec3,
    pub door: IVec3,
}

struct ShapeBuilder {
    placements: Vec<(IVec3, BlockId)>,
}

impl ShapeBuilder {
    fn put(&mut self, a: i32, y: i32, bb: i32, block: BlockId) {
        self.placements.push((IVec3::new(a, y, bb), block));
    }
}

/// Pegada retangular (meia-largura, fundo, frente) de cada template;
/// a casa em L soma uma ala ao retângulo principal.
fn template_rect(template: HouseTemplate) -> (i32, i32, i32, i32) {
    // (half_w, back, front, wall_h)
    match template {
        HouseTemplate::Smith => (3, 2, 2, 3),
        HouseTemplate::Library => (2, 2, 2, 4),
        HouseTemplate::Church => (2, 3, 2, 4),
        HouseTemplate::TwoStory => (2, 2, 2, 6),
        _ => (2, 2, 2, 3),
    }
}

fn in_footprint(template: HouseTemplate, a: i32, bb: i32) -> bool {
    let (half_w, back, front, _) = template_rect(template);
    if a.abs() <= half_w && (-back..=front).contains(&bb) {
        return true;
    }
    // Ala da casa em L, à direita e recuada.
    template == HouseTemplate::LShape && (3..=5).contains(&a) && (-2..=1).contains(&bb)
}

/// Forma pura do template no estilo da vila, porta virada para
/// `facing`. Interior varia por template: estação e extras de
/// profissão, 2 camas e móvel próprio nos genéricos.
pub fn house_template_shape(
    template: HouseTemplate,
    style: VillageStyle,
    facing: u8,
) -> HouseShape {
    house_shape_with_roof(template, style, facing, HouseRoof::Hip)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HouseRoof { Hip, Gable, Flat }

/// Varia a silhueta dentro da pegada e do envelope do template. O
/// índice, as paredes, porta, camas, baú e estação são invariantes.
fn house_roof(seed: u64, center: IVec3, template: HouseTemplate, style: VillageStyle) -> HouseRoof {
    if style.flat_roof() || !matches!(template, HouseTemplate::Small | HouseTemplate::TwoStory) {
        return HouseRoof::Hip;
    }
    match hash_pos(seed, center, 0xB536_2007) % 5 {
        0 => HouseRoof::Flat,
        1 | 2 => HouseRoof::Gable,
        _ => HouseRoof::Hip,
    }
}

fn house_shape_with_roof(
    template: HouseTemplate,
    style: VillageStyle,
    facing: u8,
    roof: HouseRoof,
) -> HouseShape {
    let (half_w, back, front, wall_h) = template_rect(template);
    let mut b = ShapeBuilder { placements: Vec::new() };

    // Piso da pegada (borda de pedregulho, miolo do estilo) + calçada
    // de terra batida ao redor, exceto onde há anexo (plantação do
    // fazendeiro atrás, varanda da ferraria ao lado, ala do L).
    for bb in -(back + 1)..=(front + 1) {
        for a in -(half_w + 1)..=(half_w + 1) {
            if in_footprint(template, a, bb) {
                let edge = !in_footprint(template, a - 1, bb)
                    || !in_footprint(template, a + 1, bb)
                    || !in_footprint(template, a, bb - 1)
                    || !in_footprint(template, a, bb + 1);
                b.put(a, 0, bb, if edge { COBBLESTONE } else { style.floor() });
            } else if template != HouseTemplate::Farmer || bb <= front {
                // Calçada; atrás do fazendeiro entra a plantação anexa.
                if !(bb == front + 1 && a == 0) {
                    b.put(a, 0, bb, DIRT_PATH);
                }
            }
        }
    }
    if template == HouseTemplate::LShape {
        for bb in -3..=2 {
            for a in 2..=6 {
                if in_footprint(template, a, bb) {
                    let edge = !in_footprint(template, a - 1, bb)
                        || !in_footprint(template, a + 1, bb)
                        || !in_footprint(template, a, bb - 1)
                        || !in_footprint(template, a, bb + 1);
                    b.put(a, 0, bb, if edge { COBBLESTONE } else { style.floor() });
                } else if a >= 3 {
                    b.put(a, 0, bb, DIRT_PATH);
                }
            }
        }
    }
    // Degrau da porta + lanterna ao lado.
    b.put(0, 0, front + 1, COBBLESTONE);
    b.put(1, 1, front + 1, OAK_FENCE);
    b.put(1, 2, front + 1, LANTERN);

    // Paredes do perímetro da pegada (a ala do L se liga ao miolo
    // porque a célula de junção tem vizinhos dentro dos dois lados).
    let a_max = if template == HouseTemplate::LShape { 5 } else { half_w };
    for level in 1..=wall_h {
        for bb in -back..=front {
            for a in -half_w..=a_max {
                if !in_footprint(template, a, bb) {
                    continue;
                }
                let perimeter = !in_footprint(template, a - 1, bb)
                    || !in_footprint(template, a + 1, bb)
                    || !in_footprint(template, a, bb - 1)
                    || !in_footprint(template, a, bb + 1);
                if !perimeter {
                    continue;
                }
                if bb == front && a == 0 && level <= 2 {
                    continue; // porta, abaixo
                }
                let corner = (a.abs() == half_w && bb.abs() == 2)
                    || (template == HouseTemplate::LShape && a == 5 && (bb == -2 || bb == 1));
                let window = (level == 2
                    && ((bb == front && a.abs() == 1) || (a.abs() == half_w && bb == 0)))
                    || (template == HouseTemplate::Church
                        && level == 3
                        && a.abs() == half_w
                        && bb <= 0)
                    || (template == HouseTemplate::Library
                        && level == 3
                        && bb == front
                        && a.abs() == 1)
                    || (template == HouseTemplate::TwoStory
                        && level == 5
                        && ((bb == front && a.abs() == 1) || (a.abs() == half_w && bb == 0)));
                let block = if corner {
                    style.log()
                } else if window {
                    GLASS
                } else if template == HouseTemplate::Church && bb == -back {
                    STONE_BRICKS
                } else {
                    style.wall()
                };
                b.put(a, level, bb, block);
            }
        }
    }
    b.put(0, 1, front, door_block(false, false, facing));
    b.put(0, 2, front, door_block(true, false, facing));

    // Telhado: plano de lajes no deserto; quadril concêntrico de
    // escadas no resto (anéis assentados no forro), neve na taiga.
    let roof_y = wall_h + 1;
    if style.flat_roof() {
        for bb in -(back + 1)..=(front + 1) {
            for a in -(half_w + 1)..=(half_w + 1) {
                let edge = a.abs() == half_w + 1 || bb.abs() == back + 1 || bb == front + 1;
                b.put(a, roof_y, bb, if edge { style.roof_slab() } else { style.ceiling() });
            }
        }
        b.put(-half_w, roof_y + 1, -1, CAULDRON_WATER);
    } else if roof == HouseRoof::Flat {
        // Terraço contínuo, com o beiral ligado à área sólida. A
        // moldura é baixa e mantém a mesma altura máxima da casa.
        for bb in -(back+1)..=(front+1) {
            for a in -(half_w+1)..=(half_w+1) {
                let edge = a.abs() > half_w || !(-back..=front).contains(&bb);
                b.put(a, roof_y, bb, if edge { style.roof_slab() } else { style.ceiling() });
                if !edge && (a.abs()==half_w || bb == -back || bb==front) {
                    b.put(a, roof_y+1, bb, if style.snowy_roof() { SNOW_LAYER } else { style.roof_slab() });
                }
            }
        }
    } else if roof == HouseRoof::Gable {
        // Duas águas, com cumeeira inteira e fechamento das
        // empenas. As escadas apoiam no forro/arremate anterior;
        // o topo não tem uma laje de ornamento sem contato.
        let (fx, fz) = crate::block::facing_offset(facing);
        let (rx, rz) = (-fz, fx);
        for bb in -(back+1)..=(front+1) {
            for a in -(half_w+1)..=(half_w+1) {
                b.put(a, roof_y, bb, style.ceiling());
            }
        }
        for bb in -back..=front {
            for a in -half_w..=half_w {
                let row=1+half_w-a.abs();
                for yy in 1..row {
                    b.put(a, roof_y+yy, bb, style.wall());
                }
                b.put(a, roof_y+row, bb, if a==0 {
                    style.roof_slab()
                } else {
                    stairs_block(false, facing_of(-a.signum()*rx,-a.signum()*rz))
                });
            }
        }
    } else {
        // Escada do anel aponta para o centro da casa: direção local
        // (da, dbb) convertida para facing do mundo pela rotação.
        let (fx, fz) = crate::block::facing_offset(facing);
        let (rx, rz) = (-fz, fx);
        let stair_facing = |da: i32, dbb: i32| {
            facing_of(rx * da + fx * dbb, rz * da + fz * dbb)
        };
        let mut level = 0;
        loop {
            let ra = half_w + 1 - level;
            let rb = back + 1 - level;
            if ra < 0 || rb < 0 {
                break;
            }
            for bb in -rb..=(front + 1 - level) {
                for a in -ra..=ra {
                    if a.abs() == ra || bb == -rb || bb == front + 1 - level {
                        let (da, dbb) = if bb.abs() >= a.abs() {
                            (0, -bb.signum())
                        } else {
                            (-a.signum(), 0)
                        };
                        b.put(
                            a,
                            roof_y + level,
                            bb,
                            stairs_block(style.roof_stone(), stair_facing(da, dbb)),
                        );
                        if style.snowy_roof() {
                            b.put(a, roof_y + level + 1, bb, SNOW_LAYER);
                        }
                    } else {
                        b.put(a, roof_y + level, bb, style.ceiling());
                    }
                }
            }
            if ra <= 1 && rb <= 1 {
                break;
            }
            level += 1;
        }
        b.put(0, roof_y + level + 1, 0, style.roof_slab());
        for (a, bb) in [(-half_w, -back), (half_w, -back), (-half_w, front), (half_w, front)] {
            b.put(a, roof_y, bb, style.log());
        }
    }
    if template == HouseTemplate::LShape {
        // Telhado de lajes sobre a ala.
        for bb in -3..=2 {
            for a in 2..=6 {
                b.put(a, roof_y, bb, style.roof_slab());
            }
        }
    }

    // Interior e anexos por template.
    let bed_facing = opposite_facing(facing);
    let mut beds = Vec::new();
    let mut bed = |b: &mut ShapeBuilder, a: i32, y: i32, bb: i32| {
        b.put(a, y, bb, bed_block(false, bed_facing));
        b.put(a, y, bb - 1, bed_block(true, bed_facing));
        beds.push(IVec3::new(a, y, bb));
    };
    let mut workstation = None;
    let chest;
    match template {
        HouseTemplate::Farmer => {
            bed(&mut b, -1, 1, 0);
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            b.put(1, 1, 1, TORCH);
            // Passagem real de trabalho: porta da casa e um vão
            // voltado à casa (aldeões não abrem portões de cerca).
            let back_door=opposite_facing(facing);
            b.put(0,1,-2,door_block(false,false,back_door));
            b.put(0,2,-2,door_block(true,false,back_door));
            b.put(0,0,-3,DIRT_PATH);
            // Plantação anexa atrás da casa com composteira no
            // mesmo endereço do template anterior.
            for bb in -7i32..=-4 {
                for a in -2i32..=2 {
                    if a.abs() == 2 || bb == -7 || bb == -4 {
                        b.put(a, 0, bb, DIRT_PATH);
                        if a == 0 && bb == -4 {
                            b.put(a, 1, bb, AIR);
                        } else {
                            b.put(a, 1, bb, OAK_FENCE);
                        }
                    } else if a == 0 {
                        // Uma travessia seca conecta a abertura à
                        // lateral da composteira. A segunda célula do
                        // canal continua irrigando as duas fileiras.
                        b.put(a, 0, bb, if bb == -5 { DIRT_PATH } else { WATER });
                    } else {
                        b.put(a, 0, bb, FARMLAND);
                        let crop = if bb == -5 { CARROT_0 } else { WHEAT_0 };
                        b.put(a, 1, bb, BlockId(crop.0 + 2));
                    }
                }
            }
            b.put(-1, 1, -6, COMPOSTER);
            // A composteira ocupa a célula de plantio do canto.
            workstation = Some(IVec3::new(-1, 1, -6));
            b.put(2, 2, -7, LANTERN);
        }
        HouseTemplate::Smith => {
            bed(&mut b, -2, 1, 0);
            b.put(2, 1, 1, CHEST);
            chest = IVec3::new(2, 1, 1);
            b.put(-2, 1, 1, TORCH);
            // Ferraria aberta ao lado: piso, postes, telhado de lajes,
            // forja, bigorna e rebolo (estação) sob a cobertura.
            for bb in -2..=2 {
                for a in 4..=6 {
                    b.put(a, 0, bb, COBBLESTONE);
                }
            }
            for (a, bb) in [(4, -2), (6, -2), (4, 2), (6, 2)] {
                b.put(a, 1, bb, OAK_FENCE);
                b.put(a, 2, bb, OAK_FENCE);
            }
            for bb in -3..=3 {
                for a in 3..=7 {
                    b.put(a, 3, bb, style.roof_slab());
                }
            }
            b.put(5, 1, -1, FURNACE);
            b.put(5, 1, 0, ANVIL);
            b.put(5, 1, 1, GRINDSTONE);
            workstation = Some(IVec3::new(5, 1, 1));
            b.put(6, 2, 0, LANTERN_HANGING);
            // Chaminé de pedregulho no canto do fundo.
            for y in 1..=(roof_y + 2) {
                b.put(half_w, y, -back, COBBLESTONE);
            }
            b.put(half_w, roof_y + 3, -back, COBBLESTONE_WALL);
        }
        HouseTemplate::Library => {
            bed(&mut b, -1, 1, 0);
            b.put(1, 1, 0, LECTERN);
            workstation = Some(IVec3::new(1, 1, 0));
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            for a in [0, 1] {
                b.put(a, 1, -2, BOOKSHELF);
                b.put(a, 2, -2, BOOKSHELF);
            }
            b.put(-1, 2, -2, BOOKSHELF);
            b.put(0, wall_h, 0, LANTERN_HANGING);
        }
        HouseTemplate::Church => {
            bed(&mut b, -1, 1, 0);
            b.put(1, 1, 0, BREWING_STAND);
            workstation = Some(IVec3::new(1, 1, 0));
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            // Bancos da nave e lanterna pendurada.
            let pew_facing = opposite_facing(facing);
            for bb in [-1] {
                b.put(-1, 1, bb, stairs_block(false, pew_facing));
                b.put(1, 1, bb, stairs_block(false, pew_facing));
            }
            b.put(0, wall_h, 0, LANTERN_HANGING);
            // Torre atrás da nave: tijolos de pedra, janelas no alto,
            // chapéu de lajes e lanterna no topo.
            for bb in -6..=-4 {
                for a in -1..=1 {
                    b.put(a, 0, bb, COBBLESTONE);
                }
            }
            for y in 1..=9 {
                for bb in -6i32..=-4 {
                    for a in -1i32..=1 {
                        if a == 0 && bb == -5 {
                            continue; // miolo oco da torre
                        }
                        let window = (6..=7).contains(&y)
                            && ((a == 0 && (bb == -6 || bb == -4))
                                || (bb == -5 && a.abs() == 1));
                        b.put(a, y, bb, if window { GLASS } else { STONE_BRICKS });
                    }
                }
            }
            for bb in -7..=-3 {
                for a in -2i32..=2 {
                    // Núcleo que sustenta o topo; só o beiral fica
                    // com meia-laje para manter a silhueta.
                    let core = a.abs() <= 1 && (-6..=-4).contains(&bb);
                    b.put(a, 10, bb, slab_block(style.roof_stone(), if core { 2 } else { 0 }));
                }
            }
            for bb in -6..=-4 {
                for a in -1..=1 {
                    // A lanterna de pé precisa de laje inteira sob
                    // a base; as outras oito preservam o recorte.
                    let lantern_base = a == 0 && bb == -5;
                    b.put(a, 11, bb, slab_block(style.roof_stone(), if lantern_base { 2 } else { 0 }));
                }
            }
            b.put(0, 12, -5, LANTERN);
        }
        HouseTemplate::Small => {
            bed(&mut b, -1, 1, 0);
            bed(&mut b, 1, 1, 0);
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            // Mesinha de cerca + laje e tocha.
            b.put(1, 1, 1, OAK_FENCE);
            b.put(1, 2, 1, WOOD_SLAB_BOTTOM);
            b.put(0, 1, 0, TORCH);
        }
        HouseTemplate::TwoStory => {
            // Piso do andar de cima com vão de escada à direita.
            for bb in -1..=1 {
                for a in -1..=1 {
                    if a == 1 {
                        continue; // vão da escada
                    }
                    b.put(a, 4, bb, style.floor());
                }
            }
            let (fx, fz) = crate::block::facing_offset(facing);
            let (rx, rz) = (-fz, fx);
            let up = facing_of(-fx, -fz); // sobe para o fundo
            let _ = (rx, rz);
            b.put(1, 1, 1, stairs_block(false, up));
            b.put(1, 2, 0, stairs_block(false, up));
            b.put(1, 3, -1, stairs_block(false, up));
            bed(&mut b, -1, 5, 0);
            bed(&mut b, 0, 5, 0); // sobre piso, não no vão da escada
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            b.put(-1, 1, 0, CRAFTING_TABLE);
            b.put(0, 1, 1, TORCH);
            b.put(0, 5, 1, TORCH);
        }
        HouseTemplate::LShape => {
            bed(&mut b, -1, 1, 0);
            bed(&mut b, 4, 1, 0);
            b.put(-1, 1, 1, CHEST);
            chest = IVec3::new(-1, 1, 1);
            b.put(5, 1, -1, BOOKSHELF);
            b.put(1, 1, 1, TORCH);
        }
    }

    // Deduplica mantendo a última escrita (anexo sobre calçada etc.).
    let mut seen = HashSet::new();
    let mut placements: Vec<(IVec3, BlockId)> = Vec::new();
    for (pos, block) in b.placements.into_iter().rev() {
        if seen.insert(pos) {
            placements.push((pos, block));
        }
    }
    placements.reverse();
    HouseShape {
        placements,
        beds,
        workstation,
        chest,
        door: IVec3::new(0, 1, front),
    }
}

/// Carimba a forma do template no mundo: gira para `facing`, achata
/// cada coluna do piso (fundação + limpeza acima) e devolve o plano
/// da casa com posições de mundo.
fn build_house(
    b: &mut PlanBuilder,
    hx: i32,
    hy: i32,
    hz: i32,
    facing: u8,
    template: HouseTemplate,
    style: VillageStyle,
) -> HousePlan {
    let roof = house_roof(b.seed, IVec3::new(hx,hy,hz), template, style);
    let shape = house_shape_with_roof(template, style, facing, roof);
    let (fx, fz) = crate::block::facing_offset(facing);
    let (rx, rz) = (-fz, fx);
    let world = |p: IVec3| IVec3::new(hx + rx * p.x + fx * p.z, hy + p.y, hz + rz * p.x + fz * p.z);
    // Primeiro achata as colunas do piso; depois o resto por cima.
    for (pos, block) in &shape.placements {
        if pos.y == 0 {
            let w = world(*pos);
            b.flatten(w.x, w.z, hy, *block, 13);
        }
    }
    for (pos, block) in &shape.placements {
        if pos.y > 0 {
            let w = world(*pos);
            b.put(w.x, w.y, w.z, *block);
        }
    }
    let beds: Vec<IVec3> = shape.beds.iter().map(|p| world(*p)).collect();
    HousePlan {
        template,
        profession: template.profession(),
        center: IVec3::new(hx, hy, hz),
        facing,
        door: world(shape.door),
        bed: beds[0],
        beds,
        workstation: shape.workstation.map(world),
        chest: world(shape.chest),
        spawn: Vec3::new(hx as f32 + 0.5, hy as f32 + 1.0, hz as f32 + 0.5),
    }
}

fn opposite_facing(facing: u8) -> u8 {
    match facing % 4 {
        0 => 1,
        1 => 0,
        2 => 3,
        _ => 2,
    }
}

fn facing_of(dx: i32, dz: i32) -> u8 {
    if dx > 0 {
        2
    } else if dx < 0 {
        3
    } else if dz > 0 {
        1
    } else {
        0
    }
}

/// Saque modesto do baú da casa, determinístico por seed+posição:
/// comida e material básico, esmeralda só de vez em quando.
pub fn chest_loot(seed: u64, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    let h = hash_pos(seed, pos, 0x1007);
    if let Some(data) = crate::vanilla_data::global() {
        if let Some(loot) = data.chest_loot_roll(
            crate::vanilla_loot::ChestLootKind::VillageHouse,
            h,
            registry,
        ) {
            return loot;
        }
    }
    let mut loot = vec![
        ItemStack::new(registry, ITEM_BREAD, 2 + (h % 3) as u8),
        ItemStack::new(registry, ITEM_WHEAT, 3 + ((h >> 4) % 5) as u8),
        ItemStack::new(registry, ITEM_COAL, 2 + ((h >> 8) % 4) as u8),
    ];
    if h % 3 == 0 {
        loot.push(ItemStack::new(registry, ITEM_APPLE, 1 + ((h >> 12) % 2) as u8));
    }
    if h % 4 == 0 {
        loot.push(ItemStack::new(registry, ITEM_BOOK, 1));
    }
    if h % 5 == 0 {
        loot.push(ItemStack::new(registry, ITEM_GOLD_NUGGET, 2));
    }
    if h % 4 == 1 {
        loot.push(ItemStack::new(registry, ITEM_EMERALD, 1));
    }
    if h % 3 == 1 {
        loot.push(ItemStack::new(registry, ITEM_CARROT, 2 + ((h >> 16) % 3) as u8));
    }
    if h % 5 == 2 {
        loot.push(ItemStack::new(registry, ITEM_MELON_SEEDS, 2));
    }
    loot
}

// ---- estado persistente e ativação (spawn sem duplicar) ----

/// Índice de spawn da primeira casa. Casas ocupam
/// `HOUSE_SPAWN_BASE + índice` (6–10 casas: 16–25) e o golem mora em
/// [`GOLEM_SPAWN_INDEX`], fora do espaço de índices de casa — com
/// mais de 4 casas, a chave antiga do golem (4) colidiria com a
/// quinta casa.
pub const HOUSE_SPAWN_BASE: u8 = 16;
/// Índice de spawn do golem (um por vila), fora das casas.
pub const GOLEM_SPAWN_INDEX: u8 = 255;

/// O que já foi materializado da vila: quais aldeões/golem já nasceram
/// (chave = região + índice de spawn) e quais baús já tiveram o saque
/// entregue. Persiste no save v11 — é o que impede aldeão duplicado ao
/// sair/voltar e baú de saque reenchendo depois de esvaziado/quebrado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VillageState {
    pub spawned: HashSet<(i32, i32, u8)>,
    pub claimed_chests: HashSet<IVec3>,
}

/// Resultado da migração de layout legado (ver
/// [`migrate_legacy_village`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegacyMigrationReport {
    pub keys_migrated: usize,
    pub villagers_rehomed: usize,
    /// Morador cuja cama de destino estava editada no chunk gravado
    /// e cuja cama legada ainda existe: referência legada preservada
    /// em vez de apontar para a obra do jogador.
    pub villagers_preserved: usize,
    pub golems_rehomed: usize,
}

/// Profissão da casa legada `index` (0–3) da região: no layout
/// antigo as 4 casas ficavam nos pontos cardeais e a profissão
/// girava com a mesma rotação que o layout novo usa para ordenar os
/// templates de profissão (`hash_region(..., 0xA11A_6E02) % 4`).
fn legacy_profession(seed: u64, region: (i32, i32), index: u8) -> Option<Profession> {
    if index >= 4 {
        return None;
    }
    let rotation = (hash_region(seed, region, 0xA11A_6E02) % 4) as usize;
    Some(Profession::ALL[(index as usize + rotation) % 4])
}

/// Baú da casa legada `index`: centro cardinal a 16 do centro da
/// praça, baú no canto local (-1, +1) perto da porta. Só serve para
/// reconhecer um saque já entregue no layout antigo e não reencher
/// o baú da casa nova equivalente.
fn legacy_house_chest(seed: u64, center: IVec3, index: u8) -> Option<IVec3> {
    let (ox, oz, facing) = match index {
        0 => (0, -16, 1u8),
        1 => (0, 16, 0),
        2 => (-16, 0, 2),
        3 => (16, 0, 3),
        _ => return None,
    };
    let (hx, hz) = (center.x + ox, center.z + oz);
    let hy = terrain_height(seed, hx, hz);
    let (fx, fz) = crate::block::facing_offset(facing);
    let (rx, rz) = (-fz, fx);
    Some(IVec3::new(hx - rx + fx, hy + 1, hz - rz + fz))
}

/// Há referência legada para migrar? Chave de spawn antiga (< 16) ou
/// morador com ID do espaço antigo (índices 0–4). Barato de propósito:
/// a ativação chama isto a cada segundo e só paga o plano da vila
/// quando há legado de verdade. Save carregado passa pela migração
/// completa em `save::game_from_bytes`, então em sessão referência
/// velha só aparece se o estado foi montado fora do save.
fn has_legacy_village_refs(seed: u64, state: &VillageState, mobs: &[Mob]) -> bool {
    if state.spawned.iter().any(|(_, _, index)| *index < HOUSE_SPAWN_BASE) {
        return true;
    }
    mobs.iter().any(|mob| {
        let center = mob
            .villager
            .map(|data| data.village_center)
            .or(mob.home_center);
        match center {
            Some(center) => {
                let region = region_of(center.x, center.z);
                (0..=4u8).any(|index| mob.id == entity_id(seed, region, index))
            }
            None => false,
        }
    })
}

/// Bloco realmente gravado numa posição, se o chunk dela está no
/// save/residente. `None` = chunk ausente: ele ainda vai regenerar
/// do plano novo, então posição do plano é destino garantido. É a
/// distinção que faltava quando o destino já estava editado: plano
/// não garante bloco em chunk gravado.
fn saved_block(world: &World, pos: IVec3) -> Option<BlockId> {
    // Consulta local, sem depender de `World::is_resident` (água #20):
    // esta frente compila isolada sobre a main.
    ((0..WORLD_HEIGHT).contains(&pos.y)
        && world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_some())
    .then(|| world.get_block(pos))
}

/// Cama de destino utilizável: chunk ausente regenera a cama do
/// plano; chunk gravado só serve se o bloco lá ainda é cama (obra
/// do jogador por cima invalida o destino, nunca é sobrescrita).
fn destination_bed_valid(world: &World, bed: IVec3) -> bool {
    saved_block(world, bed).is_none_or(is_bed)
}

/// Estação de destino utilizável, mesma regra da cama.
fn destination_workstation_valid(world: &World, pos: IVec3, profession: Profession) -> bool {
    saved_block(world, pos).is_none_or(|block| block == profession.workstation())
}

/// Migra uma vila de save do layout antigo (4 casas cardinais,
/// chaves 0–3, golem 4) para o layout atual (6–10 casas), sem
/// remover construção nem duplicar morador.
///
/// Por que não conservar o layout antigo por região: o save não
/// marca versão de layout por região e a geração de chunk é função
/// pura de seed+posição — conservar exigiria persistir a versão e
/// enfiar estado na geração/streaming. A migração explícita fecha o
/// mesmo bloqueante com o que já persiste:
///
/// - Chave legada `i` vira a chave da casa **da mesma profissão** no
///   plano novo (não `16 + i` cego: o índice novo é outra casa, em
///   outro lugar). Golem 4 vira 255; índices 5–15 nunca existiram e
///   são descartados.
/// - Aldeão cuja cama/casa não existem no plano novo (referência do
///   layout antigo — cama/casa nunca mudam depois do spawn, então
///   referência fora do plano só pode ser legada) é realojado na
///   casa da profissão dele: casa, cama, estação e centro passam a
///   apontar para blocos reais, e o corpo vai para o spawn da casa
///   nova se ele estiver livre (a posição antiga pode cair dentro
///   de parede/terreno do layout novo). ID, profissão, nível, XP,
///   usos e descanso são preservados — comércio não reseta.
/// - Destino é validado contra os chunks gravados (`world`), não só
///   contra o plano: chunk ausente regenera do plano e é destino
///   garantido, mas chunk gravado só serve se o bloco de destino
///   ainda é cama/estação de verdade. Se a cama da profissão foi
///   editada (ex.: pedregulho de obra do jogador no lugar dela) e a
///   cama legada ainda existe no chunk gravado, a referência legada
///   válida é preservada — casa, cama e corpo ficam onde estão.
///   Sem cama legada válida, realoja numa cama livre realmente
///   válida de casa genérica (ou qualquer casa), mantendo a estação
///   da profissão se ela for válida; estação de destino editada
///   preserva a estação legada válida, e sem nenhuma estação válida
///   a referência antiga fica como está. Sem cama válida em lugar
///   nenhum, nada é inventado nem sobrescrito: a referência legada
///   permanece e a casa da profissão é marcada como nascida para a
///   ativação não duplicar o morador na casa editada.
/// - Baú de casa legada já saqueado marca o baú da casa nova da
///   mesma profissão como entregue: saque não duplica.
/// - Chunk editado não é tocado aqui nem na regeneração: construção
///   do jogador (e pedaço editado da vila antiga) continua onde
///   está; só a ligação morador↔casa muda quando há destino real.
///
/// Idempotente: depois de migrado, chaves são >= 16 e toda cama/casa
/// está no plano ou preservada porque o destino segue editado —
/// rodar de novo decide o mesmo e não muda nada (se o jogador
/// restaurar a cama de destino, a próxima leitura realoja). Sem
/// subir a versão do save: o estado migrado grava no mesmo v16.
/// Limite honesto: save já migrado e regravado, aberto num binário
/// antigo (layout de 4 casas), pode renascer aldeão — downgrade não
/// é suportado.
pub fn migrate_legacy_village(
    seed: u64,
    world: &World,
    state: &mut VillageState,
    mobs: &mut [Mob],
) -> LegacyMigrationReport {
    let mut report = LegacyMigrationReport::default();
    // Regiões candidatas: chave legada ou morador (aldeão/golem)
    // apontando para alguma vila. Ordenado para determinismo.
    let mut regions: Vec<(i32, i32)> = state
        .spawned
        .iter()
        .filter(|(_, _, index)| *index < HOUSE_SPAWN_BASE)
        .map(|(rx, rz, _)| (*rx, *rz))
        .collect();
    for mob in mobs.iter() {
        if let Some(center) = mob
            .villager
            .map(|data| data.village_center)
            .or(mob.home_center)
        {
            regions.push(region_of(center.x, center.z));
        }
    }
    regions.sort();
    regions.dedup();

    for region in regions {
        let Some(plan) = village_plan(seed, region) else {
            // Sem vila no plano atual não há casa para onde migrar:
            // deixa o estado como está (centro/chance/terreno são os
            // mesmos do layout antigo, então vila que existia continua
            // existindo; isto é só guarda contra estado inconsistente).
            continue;
        };
        let house_of_profession = |profession: Profession| {
            plan.houses
                .iter()
                .position(|house| house.profession == Some(profession))
        };

        // Realoja aldeão com referência fora do plano (legado). O
        // centro da praça é o mesmo nos dois layouts, então exigir
        // `village_center == plan.center` separa morador legado de
        // aldeão sintético/estranho à vila, que não é tocado.
        // Ordem por ID: determinístico mesmo com vários legados.
        let mut stale: Vec<usize> = mobs
            .iter()
            .enumerate()
            .filter(|(_, mob)| {
                mob.villager.is_some_and(|data| {
                    data.village_center == plan.center
                        && !plan.houses.iter().any(|house| house.beds.contains(&data.bed))
                        && !plan.houses.iter().any(|house| house.center == data.home)
                })
            })
            .map(|(i, _)| i)
            .collect();
        stale.sort_by_key(|i| mobs[*i].id);

        // Cama/estação com dono válido (morador fora da lista de
        // legados) não é tomada por realojado nem por preservado.
        let mut claimed_beds: HashSet<IVec3> = HashSet::new();
        let mut claimed_workstations: HashSet<IVec3> = HashSet::new();
        for (i, mob) in mobs.iter().enumerate() {
            if stale.contains(&i) {
                continue;
            }
            if let Some(data) = mob.villager {
                if data.village_center == plan.center {
                    claimed_beds.insert(data.bed);
                    if data.profession.is_some() {
                        claimed_workstations.insert(data.workstation);
                    }
                }
            }
        }
        for i in stale {
            let data = mobs[i].villager.expect("aldeão filtrado acima");
            // Profissão atual; se perdeu a profissão (estação sumiu
            // com XP 0), recupera a da casa legada pelo ID — sem
            // restaurar a profissão à força, só para escolher a casa
            // e a estação que a rotina pode reclamar de novo.
            let profession = data.profession.or_else(|| {
                (0..4u8)
                    .find(|index| mobs[i].id == entity_id(seed, region, *index))
                    .and_then(|index| legacy_profession(seed, region, index))
            });
            // Estação resolvida contra o chunk gravado, independente
            // da cama: a da profissão se o bloco de destino é (ou
            // regenera como) a estação; senão a legada se ela ainda
            // existe gravada; senão a referência antiga fica — nunca
            // aponta para obra do jogador nem estação de outro dono.
            let workstation = match profession {
                Some(profession) => {
                    let plan_workstation = house_of_profession(profession)
                        .and_then(|hi| plan.houses[hi].workstation);
                    match plan_workstation {
                        Some(pos)
                            if !claimed_workstations.contains(&pos)
                                && destination_workstation_valid(world, pos, profession) =>
                        {
                            pos
                        }
                        // Destino editado/ocupado: fica a referência
                        // legada — válida se o bloco gravado ainda é
                        // a estação, e sem destino válido é o que há
                        // sem inventar nem apontar para a obra.
                        _ => data.workstation,
                    }
                }
                None => data.workstation,
            };
            if profession.is_some() {
                claimed_workstations.insert(workstation);
            }
            // Casa da profissão marcada como nascida em qualquer
            // desfecho: a ativação não duplica o morador na casa de
            // destino (editada ou não) nem na genérica ocupada.
            if let Some(house_index) = profession.and_then(house_of_profession) {
                state
                    .spawned
                    .insert((region.0, region.1, HOUSE_SPAWN_BASE + house_index as u8));
            }

            // Cama alvo livre E realmente válida no chunk gravado
            // (chunk ausente regenera do plano). Plano sozinho não
            // basta: destino editado não é cama.
            let pick = |want_profession: Option<Option<Profession>>| {
                plan.houses.iter().enumerate().find_map(|(hi, house)| {
                    if let Some(want) = want_profession {
                        if house.profession != want {
                            return None;
                        }
                    }
                    house
                        .beds
                        .iter()
                        .find(|bed| {
                            !claimed_beds.contains(bed) && destination_bed_valid(world, **bed)
                        })
                        .map(|bed| (hi, *bed))
                })
            };
            // Ordem: casa da profissão válida; cama legada ainda
            // existente no chunk gravado (preserva casa/cama/corpo);
            // cama genérica/qualquer válida; sem destino válido,
            // referência legada fica como está.
            let profession_target = profession.and_then(|p| pick(Some(Some(p))));
            let legacy_bed_valid = !claimed_beds.contains(&data.bed)
                && saved_block(world, data.bed).is_some_and(is_bed);
            let target = match profession_target {
                Some(target) => Some(target),
                None if legacy_bed_valid => None,
                None => pick(Some(None)).or_else(|| pick(None)),
            };
            match target {
                Some((house_index, bed)) => {
                    let house = &plan.houses[house_index];
                    claimed_beds.insert(bed);
                    state
                        .spawned
                        .insert((region.0, region.1, HOUSE_SPAWN_BASE + house_index as u8));
                    // Corpo só teleporta para spawn livre no chunk
                    // gravado; spawn editado/sólido mantém o corpo
                    // onde está em vez de enterrar na obra.
                    let feet = house.spawn.block_pos();
                    let spawn_free = !world.is_solid(feet)
                        && !world.is_solid(IVec3::new(feet.x, feet.y + 1, feet.z));
                    let mob = &mut mobs[i];
                    if spawn_free {
                        mob.pos = house.spawn;
                        mob.vel = Vec3::ZERO;
                    }
                    mob.home_center = Some(plan.center);
                    if let Some(data) = mob.villager.as_mut() {
                        data.home = house.center;
                        data.bed = bed;
                        data.workstation = workstation;
                        data.village_center = plan.center;
                        data.target = None;
                        data.poi = None;
                        data.poi_timer = 0.0;
                    }
                    report.villagers_rehomed += 1;
                }
                None => {
                    // Preservado (cama legada válida) ou sem destino
                    // válido: casa/cama/corpo não mudam, só a estação
                    // já resolvida acima. Não inventa cama, não
                    // sobrescreve obra, não duplica morador.
                    claimed_beds.insert(data.bed);
                    let mob = &mut mobs[i];
                    mob.home_center = Some(plan.center);
                    if let Some(data) = mob.villager.as_mut() {
                        data.workstation = workstation;
                        data.village_center = plan.center;
                        data.target = None;
                        data.poi = None;
                        data.poi_timer = 0.0;
                    }
                    if legacy_bed_valid {
                        report.villagers_preserved += 1;
                    }
                }
            }
        }

        // Golem legado: centro da praça é o mesmo nos dois layouts,
        // só garante a referência atualizada.
        for mob in mobs.iter_mut() {
            if mob.kind == MobKind::Golem
                && mob.id == entity_id(seed, region, 4)
                && mob.home_center != Some(plan.center)
            {
                mob.home_center = Some(plan.center);
                report.golems_rehomed += 1;
            }
        }

        // Chaves legadas -> casa da mesma profissão / golem.
        let legacy: Vec<u8> = state
            .spawned
            .iter()
            .filter(|(rx, rz, index)| (*rx, *rz) == region && *index < HOUSE_SPAWN_BASE)
            .map(|(_, _, index)| *index)
            .collect();
        for index in legacy {
            state.spawned.remove(&(region.0, region.1, index));
            report.keys_migrated += 1;
            if index == 4 {
                state.spawned.insert((region.0, region.1, GOLEM_SPAWN_INDEX));
            } else if let Some(profession) = legacy_profession(seed, region, index) {
                if let Some(house_index) = house_of_profession(profession) {
                    state.spawned.insert((
                        region.0,
                        region.1,
                        HOUSE_SPAWN_BASE + house_index as u8,
                    ));
                    // Saque da casa antiga já entregue não reenche a nova.
                    if let Some(old_chest) = legacy_house_chest(seed, plan.center, index) {
                        if state.claimed_chests.contains(&old_chest) {
                            state
                                .claimed_chests
                                .insert(plan.houses[house_index].chest);
                        }
                    }
                }
            }
            // Índice 5–15: nunca existiu; descartado acima.
        }
    }
    report
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivationReport {
    pub villagers_spawned: usize,
    pub golems_spawned: usize,
    pub chests_filled: usize,
}

fn entity_id(seed: u64, region: (i32, i32), index: u8) -> u64 {
    hash_region(seed, region, 0xE171_7000 + index as u64) | 1
}

/// Materializa aldeões/golem/saque das vilas perto do jogador, uma vez
/// só por casa/baú (ver [`VillageState`]). Só nasce quem está em chunk
/// carregado; o resto espera a aproximação. Chamado de tempos em tempos
/// pela casca (não por frame).
pub fn activate_villages(
    seed: u64,
    world: &World,
    state: &mut VillageState,
    mobs: &mut Vec<Mob>,
    chests: &mut HashMap<IVec3, ChestState>,
    player_pos: Vec3,
    registry: &ItemRegistry,
) -> ActivationReport {
    activate_villages_with_plan(seed,world,state,mobs,chests,player_pos,registry,|_|{})
}

pub fn activate_villages_with_plan(
    seed: u64, world: &World, state: &mut VillageState,
    mobs: &mut Vec<Mob>, chests: &mut HashMap<IVec3, ChestState>,
    player_pos: Vec3, registry: &ItemRegistry, mut on_plan: impl FnMut(&VillagePlan),
) -> ActivationReport {
    let mut report = ActivationReport::default();
    // Save antigo entra migrado na leitura; aqui só cobre estado
    // montado fora do save com referência legada (gate barato).
    if has_legacy_village_refs(seed, state, mobs) {
        migrate_legacy_village(seed, world, state, mobs);
    }
    if world.dimension != Dimension::Overworld {
        return report;
    }
    let (rx, rz) = region_of(player_pos.x.floor() as i32, player_pos.z.floor() as i32);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let region = (rx + dx, rz + dz);
            let Some(plan) = village_plan(seed, region) else {
                continue;
            };
            let ddx = plan.center.x as f32 - player_pos.x;
            let ddz = plan.center.z as f32 - player_pos.z;
            if ddx * ddx + ddz * ddz > 96.0 * 96.0 {
                continue;
            }
            on_plan(&plan);
            // Saque dos baús (casas + mercado/plantação, v13): uma vez
            // só, e nunca por cima de baú que já tem estado.
            for chest_pos in plan.chests() {
                if !state.claimed_chests.contains(&chest_pos)
                    && world.contains_chunk(ChunkPos::from_world(chest_pos.x, chest_pos.z))
                {
                    state.claimed_chests.insert(chest_pos);
                    if !chests.contains_key(&chest_pos)
                        && world.get_block(chest_pos) == CHEST
                    {
                        let mut chest = ChestState::new();
                        for stack in chest_loot(seed, chest_pos, registry) {
                            let _ = chest.add(stack, registry);
                        }
                        chests.insert(chest_pos, chest);
                        report.chests_filled += 1;
                    }
                }
            }
            for (i, house) in plan.houses.iter().enumerate() {
                let index = HOUSE_SPAWN_BASE + i as u8;
                let key = (region.0, region.1, index);
                if state.spawned.contains(&key) {
                    continue;
                }
                if !world.contains_chunk(ChunkPos::from_world(house.center.x, house.center.z)) {
                    continue;
                }
                state.spawned.insert(key);
                let id = entity_id(seed, region, index);
                if mobs.iter().any(|m| m.id == id) {
                    continue; // já existe (save restaurado): não duplica
                }
                let mut mob = Mob::new(MobKind::Villager, house.spawn, id);
                mob.id = id;
                mob.villager = Some(VillagerData::new(
                    house.profession,
                    house.center,
                    house.bed,
                    house.workstation.unwrap_or(house.center),
                    plan.center,
                ));
                mob.home_center = Some(plan.center);
                mobs.push(mob);
                report.villagers_spawned += 1;
            }
            // Um golem por vila, na praça.
            let key = (region.0, region.1, GOLEM_SPAWN_INDEX);
            if !state.spawned.contains(&key)
                && world.contains_chunk(ChunkPos::from_world(plan.center.x, plan.center.z))
            {
                state.spawned.insert(key);
                let id = entity_id(seed, region, GOLEM_SPAWN_INDEX);
                if !mobs.iter().any(|m| m.id == id) {
                    let pos = Vec3::new(
                        plan.center.x as f32 + 2.5,
                        plan.center.y as f32 + 1.0,
                        plan.center.z as f32 + 0.5,
                    );
                    let mut mob = Mob::new(MobKind::Golem, pos, id);
                    mob.id = id;
                    mob.home_center = Some(plan.center);
                    mobs.push(mob);
                    report.golems_spawned += 1;
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod roof_variants {
    use super::*;
    #[test]
    fn telhados_variam_sem_mover_porta_cama_estacao_ou_bau() {
       for template in [HouseTemplate::Small,HouseTemplate::TwoStory] {
        for style in [VillageStyle::Carvalho,VillageStyle::Pinheiro,VillageStyle::Acacia] {
         for facing in 0..4 {
          let old=house_shape_with_roof(template,style,facing,HouseRoof::Hip);
          let gable=house_shape_with_roof(template,style,facing,HouseRoof::Gable);
          let flat=house_shape_with_roof(template,style,facing,HouseRoof::Flat);
          let wall=template_rect(template).3;
          let prior:HashMap<_,_>=old.placements.iter().copied().filter(|(p,_)|p.y<=wall).collect();
          for new in [&gable,&flat] {
           assert_ne!(new.placements,old.placements);
           assert_eq!((&new.beds,new.chest,new.workstation,new.door),(&old.beds,old.chest,old.workstation,old.door));
           assert_eq!(new.placements.iter().copied().filter(|(p,_)|p.y<=wall).collect::<HashMap<_,_>>(),prior);
          }
          assert_ne!(flat.placements,gable.placements);
          let max=|s:&HouseShape|s.placements.iter().map(|(p,_)|p.y).max().unwrap();
          assert!(max(&flat)<max(&gable)&&max(&gable)<=max(&old)+1);
         }
        }
       }
    }
}
