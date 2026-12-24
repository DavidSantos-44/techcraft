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
    bed_block, door_block, gate_block, stairs_block, trapdoor_block, BlockId, ACACIA_LOG, AIR,
    ANVIL, BOOKSHELF, BREWING_STAND, CAULDRON_WATER, CHEST, COBBLESTONE, COBBLESTONE_WALL,
    COMPOSTER, DIRT, DIRT_PATH, FARMLAND, FURNACE, GLASS, GRINDSTONE, JUNGLE_LOG, LANTERN,
    LANTERN_HANGING, LECTERN, LOG, MOSSY_COBBLESTONE, OAK_FENCE, PLANKS, CARROT_0,
    MELON_STEM_0, SANDSTONE, SNOW_LAYER, SPRUCE_LOG, SPRUCE_PLANKS, STONE_SLAB_BOTTOM,
    TORCH, WATER, WHEAT_0, WOOL, WOOD_SLAB_BOTTOM, BEETROOT_0,
};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE};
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
        match workstation_candidate(block) {
            Some(WorkstationCandidate::Implemented(profession)) => Some(profession),
            _ => None,
        }
    }

    pub fn matches_workstation(self, block: BlockId) -> bool {
        Self::from_workstation(block) == Some(self)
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

/// A physically recognized vanilla POI need not be a supported
/// profession. Pending candidates cannot be acquired, saved or restocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkstationCandidate {
    Implemented(Profession),
    FishermanPending,
}
pub fn workstation_candidate(block: BlockId) -> Option<WorkstationCandidate> {
    use Profession::*;
    use WorkstationCandidate::*;
    match block {
        COMPOSTER => Some(Implemented(Farmer)),
        GRINDSTONE => Some(Implemented(Smith)),
        LECTERN => Some(Implemented(Librarian)),
        BREWING_STAND => Some(Implemented(Cleric)),
        id if crate::barrel::is_barrel(id) => Some(FishermanPending),
        _ => None,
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
    /// Somente candidato com relógio VRC2; saves legados começam None.
    pub daily_restock: Option<crate::village_restock::DailyRestock>,
    /// Alvo atual da rotina (passeio/estação/cama), se houver.
    pub target: Option<Vec3>,
    /// POI reservado na rotina atual (v13, transitório — não entra no
    /// save; ao carregar, a rotina reserva de novo).
    pub poi: Option<Poi>,
    /// Segundos restantes da reserva do POI.
    pub poi_timer: f32,
    /// Cadência transitória para recuperar POIs ausentes; não gravada.
    pub claim_timer: f32,
    /// Prefixo de rota e espera de nova busca, transitórios.
    pub poi_route: Option<crate::village_nav::RoutePrefix>,
    pub poi_route_retry:f32,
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
            daily_restock: None,
            target: None,
            poi: None,
            poi_timer: 0.0,
            claim_timer:0.0,
            poi_route:None,
            poi_route_retry:0.,
        }
    }
}

/// Uma oferta de troca: custo → resultado, destravada no nível dado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TradeOffer {
    pub level: u8,
    pub cost_item: ItemId,
    pub cost_count: u8,
    /// Segunda entrada independente (livro + esmeraldas em negociação futura).
    pub second_cost: Option<(ItemId,u8)>,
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
    TradeOffer { level, cost_item, cost_count, second_cost: None, result_item, result_count, max_uses, xp }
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
            offer(2, ITEM_EMERALD, 7, crate::item::ITEM_CHAINMAIL_LEGGINGS, 1, 12, 5),
            offer(3, ITEM_GOLD_INGOT, 3, ITEM_EMERALD, 1, 12, 10),
            offer(3, ITEM_EMERALD, 8, ITEM_DIAMOND_PICKAXE, 1, 6, 10),
            offer(4, ITEM_DIAMOND, 2, ITEM_EMERALD, 1, 10, 15),
            offer(4, ITEM_EMERALD, 10, ITEM_DIAMOND_SWORD, 1, 6, 15),
            offer(5, ITEM_EMERALD, 11, ITEM_IRON_CHESTPLATE, 1, 12, 30),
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
    let (offer,cost)=trade_quote(data,offer_index)?;
    let mut simulated=inventory.clone();
    if !simulated.remove_plain_item(offer.cost_item,cost as u32)
        || offer.second_cost.is_some_and(|(item,count)|!simulated.remove_plain_item(item,count as u32))
    {
        return Err(TradeError::MissingItems);
    }
    let result=ItemStack::new(registry,offer.result_item,offer.result_count);
    if simulated.add(result,registry).is_some(){return Err(TradeError::NoRoom);}
    *inventory=simulated;
    Ok(record_trade(data,offer_index,offer,cost))
}

pub(crate) fn trade_quote(data:&VillagerData,index:usize)->Result<(TradeOffer,u8),TradeError>{
    let p=data.profession.ok_or(TradeError::NoProfession)?;
    let offer=trade_offers(p).get(index).copied().ok_or(TradeError::InvalidOffer)?;
    if data.level<offer.level{return Err(TradeError::LockedLevel);}
    if data.uses[index]>=offer.max_uses{return Err(TradeError::SoldOut);}
    Ok((offer,effective_cost(data,index,&offer)))
}

/// Só após os dois custos e destino do resultado estarem confirmados.
pub(crate) fn record_trade(data:&mut VillagerData,offer_index:usize,offer:TradeOffer,cost:u8)->TradeReceipt{
    data.uses[offer_index] = data.uses[offer_index].saturating_add(1);
    if data.restock_timer <= 0.0 {
        data.restock_timer = RESTOCK_SECS;
    }
    let old_level = data.level;
    data.xp = data.xp.saturating_add(offer.xp);
    data.level = level_for_xp(data.xp).max(old_level);
    TradeReceipt {
        xp: offer.xp,
        leveled_up: data.level > old_level,
        cost_item: offer.cost_item,
        cost_count: cost,
        result_item: offer.result_item,
        result_count: offer.result_count,
    }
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
    tick_restock_when(data, dt, is_day, |_| near_workstation)
}

/// Só consulta o bloco de trabalho se existe estoque a repor.
pub(crate) fn tick_restock_when(
    data: &mut VillagerData,
    dt: f32,
    is_day: bool,
    at_workstation: impl FnOnce(&VillagerData) -> bool,
) -> bool {
    if data.uses.iter().all(|u| *u == 0) {
        data.restock_timer = 0.0;
        return false;
    }
    let near_workstation = at_workstation(data);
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

#[derive(Clone, Debug, PartialEq)]
pub struct HousePlan {
    pub profession: Profession,
    /// Centro do piso da casa.
    pub center: IVec3,
    /// Direção da porta (0 norte, 1 sul, 2 leste, 3 oeste).
    pub facing: u8,
    pub bed: IVec3,
    pub workstation: IVec3,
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

    fn support_column(&mut self, x:i32, z:i32, floor_y:i32) {
        let ground = terrain_height(self.seed,x,z);
        // Não altere as colunas vizinhas nem escave terreno.
        for y in (floor_y-3).min(ground).max(0)..floor_y {
            self.put(x,y,z,DIRT);
        }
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
    b.support_column(x,z,ground_y);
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

fn build_plan(seed: u64, region: (i32, i32), cx: i32, base_y: i32, cz: i32) -> VillagePlan {
    let mut b = PlanBuilder { seed, placements: Vec::new() };
    let style = VillageStyle::from_biome(biome_at(seed, cx, cz));
    let mut extra_chests: Vec<IVec3> = Vec::new();
    let mut pois: Vec<Poi> = vec![Poi {
        kind: PoiKind::Meeting,
        pos: IVec3::new(cx, base_y + 1, cz),
    }];

    // Caminhos em cruz (largura 2) ligando casas à praça, com altura
    // suavizada a partir da praça: a altura muda no máximo 1 por
    // passo e cada coluna tem fundação de terra. Antes cada coluna
    // seguia o terreno cru — onde o terreno caía 2+, abria um fosso
    // no meio do caminho (foto do David) e o aldeão pulava/flutuava.
    let path_column = |b: &mut PlanBuilder, x: i32, z: i32, y: i32| {
        let ground = terrain_height(seed, x, z);
        for fy in (y - 3).min(ground - 1).max(y - 20)..y {
            b.put(x, fy, z, DIRT);
        }
        b.put(x, y, z, DIRT_PATH);
        // Limpa ate passar do terreno: caminho cortando encosta sem
        // limpar virava tunel/parede no meio da vila.
        for fy in (y + 1)..=(y + 2).max(ground + 1).min(y + 24) {
            b.put(x, fy, z, AIR);
        }
    };
    for (axis_x, sign) in [(true, 1), (true, -1), (false, 1), (false, -1)] {
        let mut y = base_y;
        for d in 5..=21 {
            let (x, z) = if axis_x {
                (cx + sign * d, cz)
            } else {
                (cx, cz + sign * d)
            };
            let target = terrain_height(seed, x, z);
            y += (target - y).clamp(-1, 1);
            // As duas colunas da largura compartilham a altura.
            path_column(&mut b, x, z, y);
            if axis_x {
                path_column(&mut b, x, z + 1, y);
            } else {
                path_column(&mut b, x + 1, z, y);
            }
            // Poste de lanterna a meio caminho de cada braço (v13),
            // fora da largura do caminho.
            if d == 11 {
                let (lx, lz) = if axis_x { (x, z - 1) } else { (x - 1, z) };
                lantern_post(&mut b, lx, y, lz);
            }
        }
    }
    // Caminhos diagonais para plantação (SE), curral (SW) e mercado
    // (NE), mesma suavização de altura.
    for (sx, sz, upto) in [(1, 1, 9), (-1, 1, 9), (1, -1, 8)] {
        let mut y = base_y;
        for d in 5..=upto {
            let (x, z) = (cx + sx * d, cz + sz * d);
            y += (terrain_height(seed, x, z) - y).clamp(-1, 1);
            path_column(&mut b, x, z, y);
        }
    }

    // Praça 9×9 achatada: miolo de terra batida, borda e anel do poço
    // de pedregulho (antes xadrez caminho/pedregulho, que lia como
    // grade crua na foto).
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
    // Poço (v13): anel de muro de pedregulho com água visível dentro,
    // postes de tronco do estilo nos cantos, telhadinho de lajes e
    // lanterna pendurada no centro — o ponto de reunião da vila.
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
            let roof = if dx == 0 && dz == 0 {
                // A base da cumeeira de uma laje acima toca agora o
                // teto; a lanterna continua tocando a face inferior.
                crate::block::slab_block(style.roof_stone(), 2)
            } else { style.roof_slab() };
            b.put(cx + dx, base_y + 4, cz + dz, roof);
        }
    }
    b.put(cx, base_y + 3, cz, LANTERN_HANGING);
    // Sino da vila (cerco, porte PR #156) no canto da praca:
    // botao direito destaca os invasores perto (cerco.rs).
    b.put(cx + 2, base_y + 1, cz + 2, crate::cerco::BLOCO_SINO);
    b.put(cx, base_y + 5, cz, style.roof_slab());

    // Postes de lanterna nos cantos da praça (v13).
    for (dx, dz) in [(-5, -5), (5, -5), (-5, 5), (5, 5)] {
        let (x, z) = (cx + dx, cz + dz);
        let h = terrain_height(seed, x, z).clamp(base_y - 1, base_y + 1);
        lantern_post(&mut b, x, h, z);
    }
    // Bancos da praça: escadas viradas para o poço nos quatro lados.
    for (dx, dz, facing) in [(0, -3, 1u8), (0, 3, 0), (-3, 0, 2), (3, 0, 3)] {
        b.put(cx + dx, base_y + 1, cz + dz, stairs_block(false, facing));
    }

    // Plantação cercada 11×9 no quadrante sudeste (v13): terra arada,
    // canal de irrigação no meio com alçapões de passarela, trigo na
    // maioria das fileiras, cenoura e caule de melancia, cerca com
    // portão virado para a praça e lanternas nos cantos.
    let (fx, fz) = (cx + 13, cz + 13);
    let farm_y = terrain_height(seed, fx, fz);
    for dz in -3..=3 {
        for dx in -4..=4 {
            let (x, z) = (fx + dx, fz + dz);
            if dz == 0 {
                b.flatten(x, z, farm_y - 1, DIRT, 3);
                b.put(x, farm_y, z, WATER);
                // Passarelas de alçapão sobre o canal.
                if dx == -2 || dx == 2 {
                    b.put(x, farm_y + 1, z, trapdoor_block(true, false, 0));
                }
            } else {
                b.flatten(x, z, farm_y, FARMLAND, 3);
                let stage = (hash_pos(seed, IVec3::new(x, farm_y, z), 0xFA12) % 4) as u16;
                let base = match dz {
                    -1 => CARROT_0,
                    1 => MELON_STEM_0,
                    2 => BEETROOT_0,
                    _ => WHEAT_0,
                };
                // Uma muda madura garantida para também haver
                // colheita inicial em mundos novos (não altera casas).
                let stage=if base==BEETROOT_0 && dx==0 {3}else{stage};
                b.put(x, farm_y + 1, z, BlockId(base.0 + stage));
            }
        }
    }
    // Anel de terra batida entre a plantação e a cerca.
    for dz in -4i32..=4 {
        for dx in -5i32..=5 {
            if dx.abs() == 5 || dz.abs() == 4 {
                b.flatten(fx + dx, fz + dz, farm_y, DIRT_PATH, 3);
            }
        }
    }
    fenced_area(&mut b, fx, fz, farm_y, 5, 4, 0);
    // Composteira e baú de colheita dentro da cerca.
    b.put(fx - 4, farm_y + 1, fz - 3, COMPOSTER);
    b.put(fx + 4, farm_y + 1, fz - 3, CHEST);
    extra_chests.push(IVec3::new(fx + 4, farm_y + 1, fz - 3));
    pois.push(Poi { kind: PoiKind::Farm, pos: IVec3::new(fx, farm_y + 1, fz) });

    // Curral cercado no quadrante sudoeste (v13): cerca com portão
    // para a praça, cocho de água, feno de trigo maduro, abrigo de
    // lajes sobre postes de cerca e lanterna pendurada.
    let (px, pz) = (cx - 13, cz + 13);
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
    fenced_area(&mut b, px, pz, pen_y, 5, 4, 0);
    b.put(px - 3, pen_y + 1, pz - 2, CAULDRON_WATER);
    b.put(px + 3, pen_y + 1, pz + 2, BlockId(WHEAT_0.0 + 3));
    b.put(px + 2, pen_y + 1, pz + 2, BlockId(WHEAT_0.0 + 3));
    // Abrigo: postes de cerca + lajes, lanterna pendurada embaixo.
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
    pois.push(Poi { kind: PoiKind::Pen, pos: IVec3::new(px, pen_y + 1, pz) });

    // Barraca de mercado no quadrante nordeste (v13): postes de
    // cerca, toldo de lã, balcão de alçapões, baú e lanterna
    // pendurada. POI de mercado para a rotina do dia.
    let (mx, mz) = (cx + 12, cz - 12);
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
    extra_chests.push(IVec3::new(mx, market_y + 1, mz - 1));
    b.put(mx, market_y + 2, mz, LANTERN_HANGING);
    pois.push(Poi { kind: PoiKind::Market, pos: IVec3::new(mx, market_y + 1, mz) });

    // Quatro casas nos pontos cardeais, porta virada para a praça, uma
    // profissão em cada (ordem gira com a seed da região). Tamanho e
    // extras variam por profissão (v13, ver build_house).
    let rotation = (hash_region(seed, region, 0xA11A_6E02) % 4) as usize;
    let house_spots: [(i32, i32, u8); 4] = [
        (0, -16, 1),  // norte da praça, porta para o sul
        (0, 16, 0),   // sul, porta para o norte
        (-16, 0, 2),  // oeste, porta para o leste
        (16, 0, 3),   // leste, porta para o oeste
    ];
    let mut houses = Vec::new();
    for (i, (ox, oz, facing)) in house_spots.into_iter().enumerate() {
        let profession = Profession::ALL[(i + rotation) % 4];
        let hx = cx + ox;
        let hz = cz + oz;
        let hy = terrain_height(seed, hx, hz);
        let house = build_house(&mut b, hx, hy, hz, facing, profession, style);
        pois.push(Poi { kind: PoiKind::Bed, pos: house.bed });
        pois.push(Poi { kind: PoiKind::Workstation, pos: house.workstation });
        houses.push(house);
    }

    // Deduplica mantendo a última escrita por posição (casa sobre
    // caminho, praça sobre caminho etc.): plano final é o que o chunk
    // carimba, sem trabalho repetido.
    let mut seen = std::collections::HashSet::new();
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
        extra_chests,
        pois,
        placements,
    }
}

/// Casa da vila (v13): tamanho e extras por profissão, material pelo
/// estilo do bioma. Fazendeiro: 5×5 com varanda de cerca e lanterna.
/// Ferreiro: 7×5 com chaminé de pedregulho, fornalha e bigorna fora.
/// Bibliotecário: 5×5 alta (4 de parede) com estantes. Clérigo: 5×5
/// com caldeirão de água e muro baixo no jardim. Coordenadas locais:
/// `a` = direita (-half_w..half_w), `bb` = frente (-2..2, porta em
/// bb=2). Telhado em quadril de escadas ou plano de lajes (deserto),
/// neve por cima na taiga.
fn build_house(
    b: &mut PlanBuilder,
    hx: i32,
    hy: i32,
    hz: i32,
    facing: u8,
    profession: Profession,
    style: VillageStyle,
) -> HousePlan {
    let (fx, fz) = crate::block::facing_offset(facing);
    // Direita = frente girada 90° no sentido horário visto de cima.
    let (rx, rz) = (-fz, fx);
    let at = |a: i32, bb: i32| (hx + rx * a + fx * bb, hz + rz * a + fz * bb);
    let half_w = if profession == Profession::Smith { 3 } else { 2 };
    let wall_h = if profession == Profession::Librarian { 4 } else { 3 };

    // Piso + fundação + limpeza do interior. A borda do piso é de
    // pedregulho (soleira/fundação visível) e o miolo do estilo.
    for bb in -2i32..=2 {
        for a in -half_w..=half_w {
            let (x, z) = at(a, bb);
            let floor = if a.abs() == half_w || bb.abs() == 2 {
                COBBLESTONE
            } else {
                style.floor()
            };
            b.flatten(x, z, hy, floor, 9);
        }
    }
    // Calçada de terra batida ao redor da casa, no nível do piso e
    // com fundação — a casa assenta no terreno em vez de flutuar
    // sobre a areia/grama do lado mais baixo.
    for bb in -3i32..=3 {
        for a in -(half_w + 1)..=(half_w + 1) {
            if a.abs() != half_w + 1 && bb.abs() != 3 {
                continue;
            }
            if bb == 3 && a == 0 {
                continue; // degrau da porta, abaixo
            }
            let (x, z) = at(a, bb);
            b.support_column(x,z,hy);
            b.put(x, hy, z, DIRT_PATH);
            b.put(x, hy + 1, z, AIR);
            b.put(x, hy + 2, z, AIR);
        }
    }
    // Paredes: cantos de tronco do estilo, resto parede do estilo;
    // porta na frente, janelas na frente e nas laterais.
    for level in 1..=wall_h {
        for bb in -2i32..=2 {
            for a in -half_w..=half_w {
                if a.abs() != half_w && bb.abs() != 2 {
                    continue; // interior
                }
                let (x, z) = at(a, bb);
                let corner = a.abs() == half_w && bb.abs() == 2;
                let block = if corner {
                    style.log()
                } else if bb == 2 && a == 0 && level <= 2 {
                    continue; // porta, abaixo
                } else if level == 2
                    && ((bb == 2 && a.abs() == 1) || (a.abs() == half_w && bb == 0))
                {
                    GLASS
                } else {
                    style.wall()
                };
                b.put(x, hy + level, z, block);
            }
        }
    }
    // Porta fechada virada para a praça + degrau de pedregulho.
    let (dx, dz) = at(0, 2);
    b.put(dx, hy + 1, dz, door_block(false, false, facing));
    b.put(dx, hy + 2, dz, door_block(true, false, facing));
    let (sx, sz) = at(0, 3);
    b.support_column(sx,sz,hy);
    b.put(sx, hy, sz, COBBLESTONE);
    b.put(sx, hy + 1, sz, AIR);
    b.put(sx, hy + 2, sz, AIR);
    // Lanterna ao lado da porta, em pé sobre cerca (v13).
    let (lx, lz) = at(1, 3);
    b.put(lx, hy + 1, lz, OAK_FENCE);
    b.put(lx, hy + 2, lz, LANTERN);

    // Telhado. Plano de lajes no deserto; quadril concêntrico de
    // escadas no resto, cada anel assentado no forro do nível de
    // baixo — nada flutua nem sai do eixo da casa. Neve por cima na
    // taiga nevada.
    let roof_y = hy + wall_h + 1;
    if style.flat_roof() {
        for bb in -3i32..=3 {
            for a in -(half_w + 1)..=(half_w + 1) {
                let (x, z) = at(a, bb);
                let edge = a.abs() == half_w + 1 || bb.abs() == 3;
                b.put(
                    x,
                    roof_y,
                    z,
                    if edge { style.roof_slab() } else { style.ceiling() },
                );
            }
        }
        // Caixa d'água do deserto: caldeirão no telhado.
        let (wx, wz) = at(-half_w, -1);
        b.put(wx, roof_y + 1, wz, CAULDRON_WATER);
    } else {
        let stair_toward_center = |a: i32, bb: i32| -> u8 {
            if bb.abs() >= a.abs() {
                if bb > 0 {
                    opposite_facing(facing)
                } else {
                    facing
                }
            } else if a > 0 {
                facing_of(-rx, -rz)
            } else {
                facing_of(rx, rz)
            }
        };
        // Anéis encolhendo até sobrar só a cumeeira.
        let mut level = 0;
        loop {
            let ra = half_w + 1 - level;
            let rb = 3 - level;
            if ra < 0 || rb < 0 {
                break;
            }
            for bb in -rb..=rb {
                for a in -ra..=ra {
                    let (x, z) = at(a, bb);
                    if a.abs() == ra || bb.abs() == rb {
                        b.put(
                            x,
                            roof_y + level,
                            z,
                            stairs_block(style.roof_stone(), stair_toward_center(a, bb)),
                        );
                        if style.snowy_roof() {
                            b.put(x, roof_y + level + 1, z, SNOW_LAYER);
                        }
                    } else {
                        b.put(x, roof_y + level, z, style.ceiling());
                    }
                }
            }
            if ra <= 1 && rb <= 1 {
                break;
            }
            level += 1;
        }
        b.put(hx, roof_y + level + 1, hz, style.roof_slab());
        // Vigas de tronco sob os cantos do beiral (apoio visual).
        for (a, bb) in [(-half_w, -2), (half_w, -2), (-half_w, 2), (half_w, 2)] {
            let (x, z) = at(a, bb);
            b.put(x, roof_y, z, style.log());
        }
    }

    // Interior: cama no fundo esquerdo, estação no fundo direito, baú
    // perto da porta, tocha no canto.
    let (bed_x, bed_z) = at(-1, -1);
    let (head_x, head_z) = at(-1, -2);
    let bed_facing = opposite_facing(facing);
    b.put(bed_x, hy + 1, bed_z, bed_block(false, bed_facing));
    b.put(head_x, hy + 1, head_z, bed_block(true, bed_facing));
    let (ws_x, ws_z) = at(1, -1);
    b.put(ws_x, hy + 1, ws_z, profession.workstation());
    let (chest_x, chest_z) = at(-1, 1);
    b.put(chest_x, hy + 1, chest_z, CHEST);
    let (torch_x, torch_z) = at(1, 1);
    b.put(torch_x, hy + 1, torch_z, TORCH);

    // Extras por profissão (v13).
    match profession {
        Profession::Farmer => {
            // Varanda: cerca dos dois lados da porta + composteira.
            for a in [-2, 2] {
                let (x, z) = at(a, 3);
                b.put(x, hy + 1, z, OAK_FENCE);
            }
            let (x, z) = at(-2, 3);
            b.put(x, hy + 2, z, LANTERN);
            let (x, z) = at(2, 1);
            b.put(x, hy + 1, z, COMPOSTER);
        }
        Profession::Smith => {
            // Chaminé de pedregulho subindo pelo fundo, fornalha e
            // bigorna do lado de fora, sob o beiral.
            let (x, z) = at(half_w, -2);
            for y in (hy + 1)..=(roof_y + 2) {
                b.put(x, y, z, COBBLESTONE);
            }
            b.put(x, roof_y + 3, z, COBBLESTONE_WALL);
            let (x, z) = at(-half_w - 1, 1);
            b.put(x, hy + 1, z, FURNACE);
            let (x, z) = at(-half_w - 1, 0);
            b.put(x, hy + 1, z, ANVIL);
            let (x, z) = at(half_w, 1);
            b.put(x, hy + 1, z, COBBLESTONE_WALL);
            b.put(x, hy + 2, z, LANTERN);
        }
        Profession::Librarian => {
            // Estantes no fundo e atril extra; lanterna pendurada do
            // forro (parede alta pede luz no meio).
            for a in [-1, 0] {
                let (x, z) = at(a, -2);
                // Não apaga a cabeceira da cama em (-1,-2): estante
                // só onde não há cama.
                if a == 0 {
                    b.put(x, hy + 1, z, BOOKSHELF);
                    b.put(x, hy + 2, z, BOOKSHELF);
                }
            }
            let (x, z) = at(1, -2);
            b.put(x, hy + 1, z, BOOKSHELF);
            b.put(hx, hy + wall_h, hz, LANTERN_HANGING);
        }
        Profession::Cleric => {
            // Caldeirão de água e jardim murado baixo na frente.
            let (x, z) = at(2, 1);
            b.put(x, hy + 1, z, CAULDRON_WATER);
            for a in [-2, -1, 1, 2] {
                let (x, z) = at(a, 3);
                b.put(x, hy + 1, z, COBBLESTONE_WALL);
            }
        }
    }

    HousePlan {
        profession,
        center: IVec3::new(hx, hy, hz),
        facing,
        bed: IVec3::new(bed_x, hy + 1, bed_z),
        workstation: IVec3::new(ws_x, hy + 1, ws_z),
        chest: IVec3::new(chest_x, hy + 1, chest_z),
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

/// O que já foi materializado da vila: quais aldeões/golem já nasceram
/// (chave = região + índice; 4 = golem) e quais baús já tiveram o saque
/// entregue. Persiste no save v11 — é o que impede aldeão duplicado ao
/// sair/voltar e baú de saque reenchendo depois de esvaziado/quebrado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VillageState {
    pub spawned: HashSet<(i32, i32, u8)>,
    pub claimed_chests: HashSet<IVec3>,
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
    activate_villages_with_chest_events(seed, world, state, mobs, chests, player_pos, registry, |_| {})
}

pub fn activate_villages_with_chest_events(
    seed: u64,
    world: &World,
    state: &mut VillageState,
    mobs: &mut Vec<Mob>,
    chests: &mut HashMap<IVec3, ChestState>,
    player_pos: Vec3,
    registry: &ItemRegistry,
    mut chest_changed: impl FnMut(IVec3),
) -> ActivationReport {
    let mut report = ActivationReport::default();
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
            // Saque dos baús (casas + mercado/plantação, v13): uma vez
            // só, e nunca por cima de baú que já tem estado.
            for chest_pos in plan.chests() {
                if !state.claimed_chests.contains(&chest_pos)
                    && world.contains_chunk(ChunkPos::from_world(chest_pos.x, chest_pos.z))
                {
                    state.claimed_chests.insert(chest_pos);
                    if !chests.contains_key(&chest_pos)
                        && crate::block::is_chest(world.get_block(chest_pos))
                    {
                        let mut chest = ChestState::new();
                        for stack in chest_loot(seed, chest_pos, registry) {
                            let _ = chest.add(stack, registry);
                        }
                        chests.insert(chest_pos, chest);
                        chest_changed(chest_pos);
                        report.chests_filled += 1;
                    }
                }
            }
            for (i, house) in plan.houses.iter().enumerate() {
                let key = (region.0, region.1, i as u8);
                if state.spawned.contains(&key) {
                    continue;
                }
                if !world.contains_chunk(ChunkPos::from_world(house.center.x, house.center.z)) {
                    continue;
                }
                state.spawned.insert(key);
                let id = entity_id(seed, region, i as u8);
                if mobs.iter().any(|m| m.id == id) {
                    continue; // já existe (save restaurado): não duplica
                }
                let mut mob = Mob::new(MobKind::Villager, house.spawn, id);
                mob.id = id;
                mob.villager = Some(VillagerData::new(
                    Some(house.profession),
                    house.center,
                    house.bed,
                    house.workstation,
                    plan.center,
                ));
                mob.home_center = Some(plan.center);
                mobs.push(mob);
                report.villagers_spawned += 1;
            }
            // Vila de arenito (deserto) tem um camelo na praça,
            // como no clássico; ele persiste pelo curral (FAR5).
            if plan.style == VillageStyle::Arenito {
                let key = (region.0, region.1, 5u8);
                if !state.spawned.contains(&key)
                    && world.contains_chunk(ChunkPos::from_world(plan.center.x, plan.center.z))
                {
                    state.spawned.insert(key);
                    let id = entity_id(seed, region, 5);
                    if !mobs.iter().any(|m| m.id == id) {
                        let pos = Vec3::new(
                            plan.center.x as f32 - 2.5,
                            plan.center.y as f32 + 1.0,
                            plan.center.z as f32 + 0.5,
                        );
                        let mut mob = Mob::new(MobKind::Camel, pos, id);
                        mob.id = id;
                        mob.home_center = Some(plan.center);
                        mob.farm_kept = true;
                        mobs.push(mob);
                    }
                }
            }
            // Um golem por vila, na praça.
            let key = (region.0, region.1, 4u8);
            if !state.spawned.contains(&key)
                && world.contains_chunk(ChunkPos::from_world(plan.center.x, plan.center.z))
            {
                state.spawned.insert(key);
                let id = entity_id(seed, region, 4);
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
