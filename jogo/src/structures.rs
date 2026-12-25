//! Estruturas leves determinísticas de bioma (lógica pura).
//!
//! Duas estruturas bem feitas em vez de muitas mal feitas:
//! - **Templo do deserto**: pirâmide de arenito 21×21 com torres
//!   frontais, câmara principal com padrão de terracota no piso e
//!   câmara do tesouro embaixo: 4 baús nos cantos e placa de pressão
//!   no centro sobre 3×3 de TNT (pisar detona, explosão contida que
//!   não apaga baú nem bedrock).
//! - **Navio naufragado**: casco de pinheiro parcialmente submerso no
//!   fundo do oceano, proa quebrada, mastro, cabine e os três baús
//!   do clássico — mapa (cabine), tesouro (porão da proa) e
//!   suprimentos (convés) — cada um com sua tabela de saque.
//!
//! Posição por região de 320 blocos com hash de seed (como a vila):
//! mesma seed = mesma estrutura, carimbo em coordenadas de mundo só
//! em chunk novo — chunk editado nunca é sobrescrito. Saque entra uma
//! única vez (estado persistido no save): esvaziar, sair/voltar ou
//! quebrar o baú antes de abrir não reenche.

use std::collections::{HashMap, HashSet};

use crate::biome::{biome_at, Biome};
use crate::block::{
    BlockId, AIR, BEDROCK, CHEST, MOSSY_COBBLESTONE, PRESSURE_PLATE, SAND, SANDSTONE,
    SPRUCE_LOG, SPRUCE_PLANKS, TNT, TORCH, WATER,
};
use crate::estruturas_restantes::{
    BLUE_TERRACOTTA, CHISELED_SANDSTONE, CUT_SANDSTONE, ORANGE_TERRACOTTA, SMOOTH_SANDSTONE,
};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE};
use crate::generation::{terrain_height, SEA_LEVEL};
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BREAD, ITEM_COAL, ITEM_DIAMOND, ITEM_EMERALD,
    ITEM_GOLD_INGOT, ITEM_GOLD_NUGGET, ITEM_IRON_INGOT, ITEM_LAPIS, ITEM_PAPER, ITEM_PUFFERFISH,
    ITEM_REDSTONE,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::world::World;

pub const REGION_SIZE: i32 = 320;
/// Raio máximo da estrutura a partir do centro (pré-checagem de chunk).
pub const STRUCTURE_RADIUS: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureKind {
    DesertTemple,
    Shipwreck,
}

impl StructureKind {
    pub fn name(self) -> &'static str {
        match self {
            StructureKind::DesertTemple => "TEMPLO DO DESERTO",
            StructureKind::Shipwreck => "NAVIO NAUFRAGADO",
        }
    }
    fn salt(self) -> u64 {
        match self {
            StructureKind::DesertTemple => 0x7E11_9A00,
            StructureKind::Shipwreck => 0x5A17_9A00,
        }
    }
}

pub(crate) fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    let mut h = seed
        ^ salt
        ^ (region.0 as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (region.1 as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

/// Centro candidato da região para este tipo (margem = estrutura
/// inteira dentro da região, sem invadir a vizinha).
fn candidate(seed: u64, region: (i32, i32), kind: StructureKind) -> (i32, i32) {
    let margin = STRUCTURE_RADIUS + 10;
    let span = (REGION_SIZE - margin * 2).max(1) as u64;
    let h = hash_region(seed, region, kind.salt());
    (
        region.0 * REGION_SIZE + margin + (h % span) as i32,
        region.1 * REGION_SIZE + margin + ((h >> 24) % span) as i32,
    )
}

/// Centro válido da estrutura nesta região, se houver: chance da
/// região + bioma/terreno certos + longe de vila. Versão barata (sem
/// montar o plano) para F3, supressão de árvore e pré-checagem.
pub fn structure_center(
    seed: u64,
    region: (i32, i32),
    kind: StructureKind,
) -> Option<IVec3> {
    // Raridade: ~70% das regiões tentam; bioma/terreno filtram o resto
    // (deserto e oceano são minoria do mapa, então fica raro de verdade).
    if hash_region(seed, region, kind.salt() ^ 0x01) % 100 >= 70 {
        return None;
    }
    let (cx, cz) = candidate(seed, region, kind);
    let h = terrain_height(seed, cx, cz);
    match kind {
        StructureKind::DesertTemple => {
            if biome_at(seed, cx, cz) != Biome::Desert || h <= SEA_LEVEL + 1 {
                return None;
            }
            // Área do templo quase toda deserto e sem penhasco.
            let mut desert = 0;
            let mut total = 0;
            for dz in (-10..=10).step_by(5) {
                for dx in (-10..=10).step_by(5) {
                    total += 1;
                    if biome_at(seed, cx + dx, cz + dz) == Biome::Desert {
                        desert += 1;
                    }
                    if (terrain_height(seed, cx + dx, cz + dz) - h).abs() > 6 {
                        return None;
                    }
                }
            }
            if desert * 4 < total * 3 {
                return None;
            }
        }
        StructureKind::Shipwreck => {
            let biome = biome_at(seed, cx, cz);
            if biome != Biome::Ocean && biome != Biome::DeepOcean {
                return None;
            }
            // Fundo baixo o bastante para o casco ficar submerso, sem
            // ser abismo (mastro ainda perto da superfície).
            if !(SEA_LEVEL - 24..=SEA_LEVEL - 6).contains(&h) {
                return None;
            }
            for dz in (-10..=10).step_by(5) {
                for dx in (-10..=10).step_by(5) {
                    let sample = terrain_height(seed, cx + dx, cz + dz);
                    if sample >= SEA_LEVEL - 2 || (sample - h).abs() > 7 {
                        return None;
                    }
                }
            }
        }
    }
    // Longe de vila por último: é a checagem mais cara e o bioma já
    // filtrou a maioria das regiões.
    if crate::village::village_near(seed, cx, cz) {
        return None;
    }
    Some(IVec3::new(cx, h, cz))
}

/// Papel do baú na estrutura (tabela de saque própria por papel,
/// como no clássico: mapa/tesouro/suprimentos do naufrágio).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestRole {
    Temple,
    ShipMap,
    ShipTreasure,
    ShipSupply,
}

/// Plano de blocos da estrutura (coordenadas de mundo) + baús.
#[derive(Clone, Debug)]
pub struct StructurePlan {
    pub kind: StructureKind,
    pub center: IVec3,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<IVec3>,
    /// Papel de cada baú, paralelo a `chests`.
    pub chest_roles: Vec<ChestRole>,
}

struct Builder {
    placements: Vec<(IVec3, BlockId)>,
    chests: Vec<IVec3>,
    chest_roles: Vec<ChestRole>,
}

impl Builder {
    fn put(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        self.placements.push((IVec3::new(x, y, z), block));
    }
    fn chest(&mut self, x: i32, y: i32, z: i32) {
        self.chest_role(x, y, z, ChestRole::Temple);
    }
    fn chest_role(&mut self, x: i32, y: i32, z: i32, role: ChestRole) {
        self.put(x, y, z, CHEST);
        self.chests.push(IVec3::new(x, y, z));
        self.chest_roles.push(role);
    }
    /// Caixa oca/sólida entre cantos (inclusive).
    fn fill(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32, block: BlockId) {
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    self.put(x, y, z, block);
                }
            }
        }
    }
}

/// Plano completo da estrutura da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn structure_plan(
    seed: u64,
    region: (i32, i32),
    kind: StructureKind,
) -> Option<StructurePlan> {
    let center = structure_center(seed, region, kind)?;
    let mut b = Builder { placements: Vec::new(), chests: Vec::new(), chest_roles: Vec::new() };
    match kind {
        StructureKind::DesertTemple => build_temple(&mut b, center),
        StructureKind::Shipwreck => build_shipwreck(seed, region, &mut b, center),
    }
    // Dedup: a última colocação em cada voxel vence (o construtor
    // enche e depois escava); plano final sem repetição, ordenado.
    let mut cells: HashMap<IVec3, BlockId> = HashMap::new();
    for (pos, id) in b.placements {
        cells.insert(pos, id);
    }
    let mut placements: Vec<(IVec3, BlockId)> = cells.into_iter().collect();
    placements.sort_by_key(|(pos, _)| (pos.y, pos.z, pos.x));
    Some(StructurePlan {
        kind,
        center,
        placements,
        chests: b.chests,
        chest_roles: b.chest_roles,
    })
}

/// Pirâmide 21×21 de arenito (entalhado/cortado/liso nas faixas),
/// torres frontais, câmara principal com padrão de terracota
/// laranja/azul no piso e câmara do tesouro embaixo do padrão:
/// 4 baús nos cantos, placa de pressão no centro e 3×3 de TNT sob
/// o piso da câmara (armadilha contida: a explosão abre o piso,
/// não apaga o templo inteiro nem os baús).
fn build_temple(b: &mut Builder, c: IVec3) {
    let base = c.y; // piso da câmara principal = altura do terreno
    // Fundação em casca (anel externo maciço; o miolo sob a câmara
    // principal fica oco e invisível, a câmara do tesouro tem as
    // próprias paredes) — custo de carimbo bem menor que maciço.
    for dz in -10i32..=10 {
        for dx in -10i32..=10 {
            if dx.abs().max(dz.abs()) >= 6 {
                for dy in -6..=-1 {
                    b.put(c.x + dx, base + dy, c.z + dz, SANDSTONE);
                }
            }
        }
    }
    // Degraus da pirâmide (anéis ocos): raio encolhe a cada nível,
    // com faixa entalhada/cortada alternando p/ ler como o clássico.
    for level in 0..8 {
        let r = 10 - level;
        let y = base + 1 + level;
        for d in -r..=r {
            let blk = match (level, d.rem_euclid(3)) {
                (2, 0) => CHISELED_SANDSTONE,
                (4, 0) => CUT_SANDSTONE,
                _ => SANDSTONE,
            };
            b.put(c.x + d, y, c.z - r, blk);
            b.put(c.x + d, y, c.z + r, blk);
            b.put(c.x - r, y, c.z + d, blk);
            b.put(c.x + r, y, c.z + d, blk);
        }
    }
    // Topo fechado com entalhe central.
    b.fill(c.x - 2, base + 9, c.z - 2, c.x + 2, base + 9, c.z + 2, SMOOTH_SANDSTONE);
    b.put(c.x, base + 10, c.z, CHISELED_SANDSTONE);
    // Torres frontais nos cantos sul (+Z): pilares 3×3 com faixa
    // entalhada, terracota laranja na face e capitel liso.
    for sx in [-1i32, 1] {
        for dx in 8..=10 {
            for dz in 8..=10 {
                for dy in 1..=7 {
                    let blk = if dy == 4 { CHISELED_SANDSTONE } else { SANDSTONE };
                    b.put(c.x + sx * dx, base + dy, c.z + dz, blk);
                }
                b.put(c.x + sx * dx, base + 8, c.z + dz, SMOOTH_SANDSTONE);
            }
        }
        b.put(c.x + sx * 9, base + 5, c.z + 10, ORANGE_TERRACOTTA);
        b.put(c.x + sx * 9, base + 6, c.z + 10, ORANGE_TERRACOTTA);
    }
    // Câmara principal oca + pilares internos com tochas.
    b.fill(c.x - 7, base + 1, c.z - 7, c.x + 7, base + 5, c.z + 7, AIR);
    for (dx, dz) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
        b.fill(c.x + dx, base + 1, c.z + dz, c.x + dx, base + 5, c.z + dz, CUT_SANDSTONE);
        b.put(c.x + dx, base + 6, c.z + dz, TORCH);
    }
    // Entrada pelo sul com degraus de arenito liso.
    for dz in 8..=10 {
        b.put(c.x, base + 1, c.z + dz, AIR);
        b.put(c.x, base + 2, c.z + dz, AIR);
    }
    b.put(c.x, base, c.z + 11, SMOOTH_SANDSTONE);
    b.put(c.x, base - 1, c.z + 12, SMOOTH_SANDSTONE);
    // Piso da câmara principal com o padrão clássico: losango de
    // terracota laranja e cruz azul no centro — minerar o centro
    // azul cai na câmara do tesouro.
    for dz in -7i32..=7 {
        for dx in -7i32..=7 {
            let manhattan = dx.abs() + dz.abs();
            let blk = if manhattan == 0 || (manhattan == 1) {
                BLUE_TERRACOTTA
            } else if manhattan == 3 || manhattan == 5 {
                ORANGE_TERRACOTTA
            } else if dx.abs() == 7 || dz.abs() == 7 {
                CUT_SANDSTONE
            } else {
                SANDSTONE
            };
            b.put(c.x + dx, base, c.z + dz, blk);
        }
    }
    // Câmara do tesouro: sala 11×11 sob o padrão (interior 9×9,
    // piso base-6), paredes de arenito cortado e teto maciço.
    b.fill(c.x - 4, base - 5, c.z - 4, c.x + 4, base - 2, c.z + 4, AIR);
    for d in -5i32..=5 {
        for dy in -6..=-1 {
            let blk = if dy == -3 { CHISELED_SANDSTONE } else { CUT_SANDSTONE };
            b.put(c.x + d, base + dy, c.z - 5, blk);
            b.put(c.x + d, base + dy, c.z + 5, blk);
            b.put(c.x - 5, base + dy, c.z + d, blk);
            b.put(c.x + 5, base + dy, c.z + d, blk);
        }
    }
    b.fill(c.x - 5, base - 6, c.z - 5, c.x + 5, base - 6, c.z + 5, SMOOTH_SANDSTONE);
    b.fill(c.x - 5, base - 1, c.z - 5, c.x + 5, base - 1, c.z + 5, SANDSTONE);
    // Armadilha: 3×3 de TNT sob o piso, placa de pressão no centro
    // da câmara (pisar detona — ver render: TNT até 2 abaixo).
    b.fill(c.x - 1, base - 7, c.z - 1, c.x + 1, base - 7, c.z + 1, TNT);
    b.put(c.x, base - 5, c.z, PRESSURE_PLATE);
    // Quatro baús nos cantos da câmara, ao redor da placa.
    for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
        b.chest(c.x + dx, base - 5, c.z + dz);
    }
    // Tochas nas paredes da câmara do tesouro.
    for (dx, dz) in [(0, -4), (0, 4), (-4, 0), (4, 0)] {
        b.put(c.x + dx, base - 3, c.z + dz, TORCH);
    }
    // Sala de arqueologia anexa (leste, enterrada na fundacao):
    // camara 5x5 com areia suspeita no piso, ligada a camara do
    // tesouro por um tunel desmoronado — no classico a sala fica
    // escondida atras de escada colapsada, com 6-8 suspeitos.
    let sus = crate::arqueologia::suspicious(crate::arqueologia::LootContext::DesertPyramid, 0);
    // Tunel da camara do tesouro (parede leste) ate a sala.
    for dx in 5..=8 {
        b.put(c.x + dx, base - 5, c.z, AIR);
        b.put(c.x + dx, base - 4, c.z, AIR);
        b.put(c.x + dx, base - 3, c.z, CUT_SANDSTONE);
    }
    // Paredes/teto/piso da sala (interior dx 9..13, dz -2..2).
    for dz in -3i32..=3 {
        for dy in -6..=-1 {
            b.put(c.x + 14, base + dy, c.z + dz, CUT_SANDSTONE);
            if dz.abs() == 3 {
                for dx in 8..=14 {
                    b.put(c.x + dx, base + dy, c.z + dz, CUT_SANDSTONE);
                }
            }
        }
    }
    b.fill(c.x + 8, base - 1, c.z - 3, c.x + 14, base - 1, c.z + 3, SANDSTONE);
    b.fill(c.x + 8, base - 6, c.z - 3, c.x + 14, base - 6, c.z + 3, SMOOTH_SANDSTONE);
    b.fill(c.x + 9, base - 4, c.z - 2, c.x + 13, base - 2, c.z + 2, AIR);
    // Piso da sala: areia comum com 7 areias suspeitas espalhadas.
    for dz in -2i32..=2 {
        for dx in 9..=13 {
            b.put(c.x + dx, base - 5, c.z + dz, SAND);
        }
    }
    for (dx, dz) in [(9, -2), (11, -2), (13, -1), (10, 0), (12, 1), (9, 2), (13, 2)] {
        b.put(c.x + dx, base - 5, c.z + dz, sus);
    }
    b.put(c.x + 13, base - 3, c.z - 2, TORCH);
    b.put(c.x + 13, base - 3, c.z + 2, TORCH);
}

/// Casco de pinheiro ~17 blocos, proa quebrada (falta o bico), mastro
/// com verga, cabine na popa e os três baús do clássico: mapa na
/// cabine, tesouro no porão da proa e suprimentos sob o convés.
/// Orientação 0°/90° sorteada pela região. Fundo no leito do oceano.
fn build_shipwreck(seed: u64, region: (i32, i32), b: &mut Builder, c: IVec3) {
    let rotated = hash_region(seed, region, StructureKind::Shipwreck.salt() ^ 0x02) % 2 == 1;
    // Coordenadas locais: u = ao longo do casco (-8..8), v = largura.
    let put = |b: &mut Builder, u: i32, y: i32, v: i32, block: BlockId| {
        if rotated {
            b.put(c.x + v, y, c.z + u, block);
        } else {
            b.put(c.x + u, y, c.z + v, block);
        }
    };
    let floor = c.y + 1; // convés interno um acima do leito
    // Casco: fundo, bordas subindo e estreitando na proa (u positivo).
    for u in -8..=8 {
        let half = if u >= 7 {
            1
        } else if u >= 5 {
            2
        } else {
            3
        };
        for v in -half..=half {
            put(b, u, floor - 1, v, SPRUCE_PLANKS);
            if v.abs() == half {
                put(b, u, floor, v, SPRUCE_PLANKS);
                put(b, u, floor + 1, v, SPRUCE_LOG);
            }
        }
        // Interior oco (água entra: navio afundado, não bolha de ar).
        for v in -(half - 1)..=(half - 1) {
            put(b, u, floor, v, WATER);
            put(b, u, floor + 1, v, WATER);
        }
    }
    // Proa quebrada: some o bico e sobra musgo/cascalho do naufrágio.
    for v in -1..=1 {
        put(b, 8, floor, v, MOSSY_COBBLESTONE);
        put(b, 8, floor + 1, v, WATER);
    }
    put(b, 7, floor + 1, 0, MOSSY_COBBLESTONE);
    // Convés parcial no meio e cabine na popa.
    for u in -2..=2 {
        for v in -3..=3 {
            put(b, u, floor + 2, v, SPRUCE_PLANKS);
        }
    }
    for u in -8..=-5 {
        for v in -2..=2 {
            put(b, u, floor + 2, v, SPRUCE_PLANKS);
            if u == -8 || v.abs() == 2 {
                put(b, u, floor + 3, v, SPRUCE_PLANKS);
                put(b, u, floor + 4, v, SPRUCE_PLANKS);
            }
        }
    }
    for u in -8..=-5 {
        for v in -2..=2 {
            put(b, u, floor + 5, v, SPRUCE_LOG);
        }
    }
    // Mastro com verga (vela rasgada virou só a verga de troncos).
    for y in floor..=(floor + 8) {
        put(b, 0, y, 0, SPRUCE_LOG);
    }
    for v in -3..=3 {
        put(b, 0, floor + 7, v, SPRUCE_LOG);
    }
    // Areia/musgo assentando o casco no leito.
    for (u, v) in [(-6, 3), (-1, -3), (4, 3), (6, -2)] {
        put(b, u, floor - 1, v, SAND);
        put(b, u, floor, v, MOSSY_COBBLESTONE);
    }
    // Os três baús do clássico, cada um com seu papel/tabela:
    // mapa na cabine da popa, tesouro no porão da proa e
    // suprimentos sob o convés do meio (vão aberto no convés).
    let chest = |b: &mut Builder, u: i32, y: i32, v: i32, role: ChestRole| {
        if rotated {
            b.chest_role(c.x + v, y, c.z + u, role);
        } else {
            b.chest_role(c.x + u, y, c.z + v, role);
        }
    };
    chest(b, -6, floor + 3, 0, ChestRole::ShipMap);
    chest(b, 5, floor, 0, ChestRole::ShipTreasure);
    put(b, 0, floor + 2, 2, WATER); // escotilha p/ o baú de suprimentos
    chest(b, 0, floor, 2, ChestRole::ShipSupply);
}

/// Planos que intersectam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<StructurePlan> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - STRUCTURE_RADIUS, oz - STRUCTURE_RADIUS);
    let (rx1, rz1) =
        region_of(ox + CHUNK_SIZE + STRUCTURE_RADIUS, oz + CHUNK_SIZE + STRUCTURE_RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
                if let Some(center) = structure_center(seed, (rx, rz), kind) {
                    let dx = (center.x - (ox + CHUNK_SIZE / 2)).abs();
                    let dz = (center.z - (oz + CHUNK_SIZE / 2)).abs();
                    if dx <= STRUCTURE_RADIUS + CHUNK_SIZE
                        && dz <= STRUCTURE_RADIUS + CHUNK_SIZE
                    {
                        if let Some(plan) = structure_plan(seed, (rx, rz), kind) {
                            out.push(plan);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Carimba a parte das estruturas que cai neste chunk. Só é chamado
/// na geração de chunk novo: chunk editado nunca passa por aqui.
pub fn apply_structures_to_chunk(seed: u64, chunk: &mut Chunk) {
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

/// Há estrutura perto deste ponto? (Suprimir árvore/planta dentro.)
pub fn structure_near(seed: u64, x: i32, z: i32) -> bool {
    let (rx, rz) = region_of(x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
                if let Some(center) = structure_center(seed, (rx + dx, rz + dz), kind) {
                    let ddx = center.x - x;
                    let ddz = center.z - z;
                    if ddx * ddx + ddz * ddz
                        <= (STRUCTURE_RADIUS + 3) * (STRUCTURE_RADIUS + 3)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Estrutura mais perto de um ponto (F3, mesmo padrão da vila):
/// procura nas regiões ao redor com a checagem barata de centro.
pub fn nearest_structure(
    seed: u64,
    x: i32,
    z: i32,
) -> Option<(StructureKind, IVec3, f32)> {
    let (rx, rz) = region_of(x, z);
    let mut best: Option<(StructureKind, IVec3, f32)> = None;
    for dz in -3..=3 {
        for dx in -3..=3 {
            for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
                if let Some(center) = structure_center(seed, (rx + dx, rz + dz), kind) {
                    let ddx = (center.x - x) as f32;
                    let ddz = (center.z - z) as f32;
                    let dist = (ddx * ddx + ddz * ddz).sqrt();
                    if best.map(|(_, _, bd)| dist < bd).unwrap_or(true) {
                        best = Some((kind, center, dist));
                    }
                }
            }
        }
    }
    best
}

/// Saque determinístico do baú pelo papel dele na estrutura.
/// Tabela vanilla do baú quando converteu inteira; senão o saque
/// próprio abaixo, por papel (mapa/tesouro/suprimentos/templo).
pub fn chest_loot_role(
    seed: u64,
    role: ChestRole,
    pos: IVec3,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let salt = match role {
        ChestRole::Temple => StructureKind::DesertTemple.salt(),
        ChestRole::ShipMap => StructureKind::Shipwreck.salt() ^ 0xAA9,
        ChestRole::ShipTreasure => StructureKind::Shipwreck.salt() ^ 0x7E50,
        ChestRole::ShipSupply => StructureKind::Shipwreck.salt() ^ 0x5099,
    };
    let h = hash_region(seed, (pos.x, pos.z), salt ^ (pos.y as u64) ^ 0x1007);
    if let Some(data) = crate::vanilla_data::global() {
        use crate::vanilla_loot::ChestLootKind;
        let chest_kind = match role {
            ChestRole::Temple => ChestLootKind::DesertTemple,
            ChestRole::ShipMap => ChestLootKind::ShipwreckMap,
            ChestRole::ShipTreasure => ChestLootKind::ShipwreckTreasure,
            ChestRole::ShipSupply => ChestLootKind::ShipwreckSupply,
        };
        if let Some(loot) = data.chest_loot_roll(chest_kind, h, registry) {
            // O mapa do tesouro é garantido no baú de mapa mesmo
            // quando a tabela vanilla entra (ela o traz como mapa
            // preenchido; sem sistema de mapa, garantimos o item).
            let mut loot = loot;
            if role == ChestRole::ShipMap
                && !loot.iter().any(|st| st.item == crate::item::ITEM_TREASURE_MAP)
            {
                loot.insert(0, ItemStack::new(registry, crate::item::ITEM_TREASURE_MAP, 1));
            }
            // A tabela vanilla do templo nao traz ovo de farejador
            // (la ele vem da areia suspeita); mantem a fonte rara
            // tambem com a tabela local carregada (1 em 6).
            if role == ChestRole::Temple
                && (h >> 20) % 6 == 0
                && !loot.iter().any(|st| st.item == crate::item::ITEM_SNIFFER_EGG)
            {
                loot.push(ItemStack::new(registry, crate::item::ITEM_SNIFFER_EGG, 1));
            }
            // Moldes clássicos sem duplicar o da tabela: dunas no
            // templo (~14%), costa no tesouro do naufrágio (~17%).
            let template = match role {
                ChestRole::Temple => Some((crate::item::ITEM_TRIM_DUNE, 14)),
                ChestRole::ShipTreasure => Some((crate::item::ITEM_TRIM_COAST, 17)),
                _ => None,
            };
            if let Some((item, percent)) = template {
                if crate::ferraria::template_roll(h, percent)
                    && !loot.iter().any(|st| st.item == item)
                {
                    loot.push(ItemStack::new(registry, item, 1));
                }
            }
            return loot;
        }
    }
    let stack = |item: ItemId, count: u8| ItemStack::new(registry, item, count);
    let mut loot = match role {
        ChestRole::Temple => vec![
            stack(ITEM_GOLD_INGOT, 1 + (h % 3) as u8),
            stack(ITEM_IRON_INGOT, 2 + ((h >> 4) % 4) as u8),
            stack(ITEM_BREAD, 2 + ((h >> 8) % 3) as u8),
            stack(ITEM_REDSTONE, 3 + ((h >> 12) % 5) as u8),
        ],
        // Baú de mapa: mapa do tesouro garantido + papel/bússola/
        // pena/livro (clássico; relógio não existe como item aqui).
        ChestRole::ShipMap => vec![
            stack(crate::item::ITEM_TREASURE_MAP, 1),
            stack(ITEM_PAPER, 3 + ((h >> 4) % 6) as u8),
            stack(crate::item::ITEM_COMPASS, 1),
            stack(crate::item::ITEM_FEATHER, 1 + ((h >> 8) % 3) as u8),
            stack(crate::item::ITEM_BOOK, 1),
        ],
        // Baú de tesouro: metais e esmeralda/lápis do clássico.
        ChestRole::ShipTreasure => vec![
            stack(ITEM_IRON_INGOT, 3 + (h % 5) as u8),
            stack(ITEM_GOLD_INGOT, 1 + ((h >> 4) % 3) as u8),
            stack(ITEM_GOLD_NUGGET, 3 + ((h >> 8) % 6) as u8),
            stack(ITEM_EMERALD, 1 + ((h >> 12) % 3) as u8),
            stack(ITEM_LAPIS, 2 + ((h >> 16) % 4) as u8),
        ],
        // Baú de suprimentos: comida e material de viagem.
        ChestRole::ShipSupply => vec![
            stack(crate::item::ITEM_WHEAT, 4 + (h % 6) as u8),
            stack(crate::item::ITEM_CARROT, 2 + ((h >> 4) % 4) as u8),
            stack(crate::item::ITEM_POTATO, 2 + ((h >> 8) % 4) as u8),
            stack(ITEM_COAL, 3 + ((h >> 12) % 5) as u8),
            stack(crate::item::ITEM_GUNPOWDER, 1 + ((h >> 16) % 3) as u8),
            // Baiacu do navio: fonte da respiração aquática (o
            // clérigo nível 5 também vende, renovável).
            stack(ITEM_PUFFERFISH, 1 + ((h >> 20) % 2) as u8),
        ],
    };
    if role == ChestRole::Temple {
        if h % 3 == 0 {
            loot.push(stack(ITEM_EMERALD, 1));
        }
        if h % 4 == 0 {
            loot.push(stack(ITEM_LAPIS, 2 + ((h >> 16) % 4) as u8));
        }
        // Templo do deserto é fonte clássica da sela (sem receita em Java 1.21.1).
        if (h >> 28) % 5 == 0 {
            loot.push(stack(crate::item::ITEM_SADDLE, 1));
        }
        // Diamante é o prêmio raro do templo (1 em 8 baús).
        if h % 8 == 0 {
            loot.push(stack(ITEM_DIAMOND, 1));
        }
        if (h >> 24) % 6 == 0 {
            loot.push(stack(crate::item::ITEM_GOLDEN_APPLE, 1));
        }
        // Ovo de farejador: no classico sai da areia suspeita do
        // templo/oceano com pincel; aqui e saque raro do bau (1 em 6,
        // bits proprios para nao vir sempre junto da maca dourada).
        if (h >> 20) % 6 == 0 {
            loot.push(stack(crate::item::ITEM_SNIFFER_EGG, 1));
        }
    }
    if role == ChestRole::ShipTreasure && h % 6 == 0 {
        loot.push(stack(ITEM_DIAMOND, 1));
    }
    // Moldes clássicos: dunas no templo (~14%), costa no naufrágio (~17%).
    match role {
        ChestRole::Temple if crate::ferraria::template_roll(h, 14) => {
            loot.push(stack(crate::item::ITEM_TRIM_DUNE, 1));
        }
        ChestRole::ShipTreasure if crate::ferraria::template_roll(h, 17) => {
            loot.push(stack(crate::item::ITEM_TRIM_COAST, 1));
        }
        _ => {}
    }
    loot
}

/// Saque do baú sem papel explícito (compatibilidade): templo usa
/// a tabela do templo; navio, a de tesouro.
pub fn chest_loot(
    seed: u64,
    kind: StructureKind,
    pos: IVec3,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let role = match kind {
        StructureKind::DesertTemple => ChestRole::Temple,
        StructureKind::Shipwreck => ChestRole::ShipTreasure,
    };
    chest_loot_role(seed, role, pos, registry)
}

/// Baús de estrutura cujo saque já foi entregue (persiste no save).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructureState {
    pub delivered: HashSet<IVec3>,
}

/// Entrega o saque dos baús de estrutura perto do jogador, uma única
/// vez. Baú quebrado antes de abrir marca como entregue (colocar baú
/// novo no mesmo lugar não reenche); chunk não carregado não marca.
pub fn activate_structures(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
) -> usize {
    activate_structures_with_chest_events(seed, world, chests, state, registry, player_x, player_z, |_| {})
}

pub fn activate_structures_with_chest_events(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    let (rx, rz) = region_of(player_x as i32, player_z as i32);
    let mut delivered_now = 0;
    #[cfg(feature="qa-cidade-ancestral")]
    if world.dimension == crate::dimension::Dimension::Overworld {
        use crate::cidade_ancestral::ruinas;
        let centro = ruinas::distrito(seed,player_x as i32,player_z as i32);
        for pos in ruinas::baus(centro) {
            if (pos.x as f32-player_x).abs()>64. || (pos.z as f32-player_z).abs()>64.
                || !world.cidade_qa_em(pos) || !world.is_resident(pos) || !state.delivered.insert(pos) { continue; }
            if crate::block::is_chest(world.get_block(pos)) {
                let chest = chests.entry(pos).or_default();
                for pilha in ruinas::saque(seed,pos,registry) { chest.add(pilha,registry); }
                chest_changed(pos);
                delivered_now += 1;
            }
        }
    }
    // Baús da fortaleza completa: entrega única pela via existente
    // de fortalezas.rs (tabelas de saque), não duplicada aqui.
    for dz in -1..=1 {
        for dx in -1..=1 {
            for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
                let Some(plan) = structure_plan(seed, (rx + dx, rz + dz), kind) else {
                    continue;
                };
                for (pos, role) in plan.chests.iter().copied().zip(plan.chest_roles.iter().copied()) {
                    if state.delivered.contains(&pos) {
                        continue;
                    }
                    let ddx = pos.x as f32 - player_x;
                    let ddz = pos.z as f32 - player_z;
                    if ddx * ddx + ddz * ddz > 64.0 * 64.0 {
                        continue;
                    }
                    if !world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_some() {
                        continue;
                    }
                    state.delivered.insert(pos);
                    if crate::block::is_chest(world.get_block(pos)) {
                        let entry = chests.entry(pos).or_default();
                        for (slot, stack) in
                            entry.slots.iter_mut().zip(chest_loot_role(seed, role, pos, registry))
                        {
                            *slot = Some(stack);
                        }
                        delivered_now += 1;
                        chest_changed(pos);
                    }
                }
            }
        }
    }
    delivered_now
}

/// Explosão contida (armadilha do templo e TNT acesa): remove blocos
/// quebráveis num raio pequeno, preserva bedrock e baús, e TNT dentro
/// do raio detona em cadeia sem laço infinito (cada posição uma vez).
/// Devolve as posições alteradas para remesh/redstone/fluido.
pub fn explode(world: &mut World, center: IVec3, radius: i32) -> Vec<IVec3> {
    explode_destroyed(world, center, radius).0
}

/// Como `explode`, devolvendo também (posição, bloco) destruídos
/// para a casca rolar o loot de explosão (tabela vanilla com
/// `survives_explosion`/`explosion_decay`; sem arquivo, sem drop,
/// como antes).
pub fn explode_destroyed(
    world: &mut World,
    center: IVec3,
    radius: i32,
) -> (Vec<IVec3>, Vec<(IVec3, crate::block::BlockId)>) {
    let mut changed = Vec::new();
    let mut destroyed = Vec::new();
    let mut queue = vec![center];
    let mut detonated: HashSet<IVec3> = HashSet::new();
    while let Some(c) = queue.pop() {
        if !detonated.insert(c) {
            continue;
        }
        for dy in -radius..=radius {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dy * dy + dz * dz > radius * radius + radius {
                        continue;
                    }
                    let pos = IVec3::new(c.x + dx, c.y + dy, c.z + dz);
                    let id = world.get_block(pos);
                    if id.is_air() || id == BEDROCK || id==crate::block::SHULKER_BOX_QA || crate::barrel::is_barrel(id) || crate::block::is_chest(id) {
                        continue;
                    }
                    if id == TNT && pos != c {
                        queue.push(pos);
                    }
                    world.set_block_quiet(pos, AIR);
                    changed.push(pos);
                    destroyed.push((pos, id));
                }
            }
        }
    }
    (changed, destroyed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(seed: u64, kind: StructureKind) -> ((i32, i32), StructurePlan) {
        for rz in -10..=10 {
            for rx in -10..=10 {
                if let Some(plan) = structure_plan(seed, (rx, rz), kind) {
                    return ((rx, rz), plan);
                }
            }
        }
        panic!("seed {seed} sem {kind:?} em 21x21 regiões");
    }

    fn count(plan: &StructurePlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn templo_tem_piramide_camara_do_tesouro_4_baus_placa_e_tnt() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, StructureKind::DesertTemple);
            assert!(count(&plan, SANDSTONE) > 400, "seed {seed}: arenito {}", count(&plan, SANDSTONE));
            assert!(count(&plan, CHISELED_SANDSTONE) >= 10, "seed {seed}: entalhado");
            assert!(count(&plan, CUT_SANDSTONE) >= 20, "seed {seed}: cortado");
            assert!(count(&plan, ORANGE_TERRACOTTA) >= 20, "seed {seed}: padrão laranja");
            assert!(count(&plan, BLUE_TERRACOTTA) >= 5, "seed {seed}: centro azul");
            assert_eq!(plan.chests.len(), 4, "seed {seed}: 4 baús do tesouro");
            assert!(plan.chest_roles.iter().all(|r| *r == ChestRole::Temple));
            assert_eq!(count(&plan, PRESSURE_PLATE), 1, "seed {seed}: placa");
            assert_eq!(count(&plan, TNT), 9, "seed {seed}: 3x3 de TNT");
            // Placa no centro da câmara, TNT 2 abaixo (regra do render).
            let plate = plan
                .placements
                .iter()
                .find(|(_, b)| *b == PRESSURE_PLATE)
                .map(|(p, _)| *p)
                .unwrap();
            assert_eq!(plate, IVec3::new(plan.center.x, plan.center.y - 5, plan.center.z));
            let under = plan
                .placements
                .iter()
                .find(|(p, _)| *p == IVec3::new(plate.x, plate.y - 2, plate.z))
                .map(|(_, b)| *b);
            assert_eq!(under, Some(TNT), "seed {seed}: TNT sob a placa");
            // Baús ao redor da placa, no piso da câmara.
            for chest in &plan.chests {
                assert_eq!(chest.y, plate.y, "seed {seed}: baú fora do piso da câmara");
                assert!((chest.x - plate.x).abs() == 3 && (chest.z - plate.z).abs() == 3);
            }
            assert!(plan.placements.len() < 5000, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn naufrágio_tem_tres_baus_com_papeis_e_saque_proprio() {
        let registry = ItemRegistry::new();
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, StructureKind::Shipwreck);
            assert_eq!(plan.chests.len(), 3, "seed {seed}: mapa+tesouro+suprimentos");
            for role in [ChestRole::ShipMap, ChestRole::ShipTreasure, ChestRole::ShipSupply] {
                assert_eq!(
                    plan.chest_roles.iter().filter(|r| **r == role).count(),
                    1,
                    "seed {seed}: papel {role:?}"
                );
                let pos = plan.chests[plan.chest_roles.iter().position(|r| *r == role).unwrap()];
                let a = chest_loot_role(seed, role, pos, &registry);
                let b = chest_loot_role(seed, role, pos, &registry);
                assert_eq!(a, b, "seed {seed}: saque {role:?} não determinístico");
                assert!(!a.is_empty() && a.len() <= 27, "seed {seed}: saque {role:?}");
                if role == ChestRole::ShipMap {
                    assert!(
                        a.iter().any(|st| st.item == crate::item::ITEM_TREASURE_MAP),
                        "seed {seed}: baú de mapa sem mapa do tesouro"
                    );
                }
                if role == ChestRole::ShipSupply {
                    assert!(
                        a.iter().any(|st| st.item == crate::item::ITEM_WHEAT
                            || st.item == crate::item::ITEM_CARROT
                            || st.item == crate::item::ITEM_POTATO),
                        "seed {seed}: suprimentos sem comida"
                    );
                }
            }
            assert!(count(&plan, SPRUCE_PLANKS) > 80, "seed {seed}: casco de pinheiro");
            assert!(plan.placements.len() < 2500, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn planos_deterministicos_e_carimbo_na_geracao() {
        for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
            let (region, a) = first(42, kind);
            let b = structure_plan(42, region, kind).unwrap();
            assert_eq!(a.center, b.center, "{kind:?}");
            assert_eq!(a.placements, b.placements, "{kind:?}");
            assert_eq!(a.chests, b.chests, "{kind:?}");
            assert_eq!(a.chest_roles, b.chest_roles, "{kind:?}");
            // Sem voxel repetido no plano (dedup).
            let mut seen = std::collections::HashSet::new();
            for (pos, _) in &a.placements {
                assert!(seen.insert(*pos), "{kind:?}: voxel repetido {pos:?}");
                assert!((pos.x - a.center.x).abs() <= STRUCTURE_RADIUS, "{kind:?} fora da pegada");
                assert!((pos.z - a.center.z).abs() <= STRUCTURE_RADIUS, "{kind:?} fora da pegada");
            }
            // Geração normal carimba a estrutura no chunk do centro.
            let pos = ChunkPos::from_world(a.center.x, a.center.z);
            let chunk = crate::generation::generate_chunk(42, pos);
            let (ox, oz) = pos.origin();
            let mut stamped = 0;
            for (p, id) in &a.placements {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if Chunk::in_bounds(lx, p.y, lz) && chunk.get(lx, p.y, lz) == *id {
                    stamped += 1;
                }
            }
            assert!(stamped > 20, "{kind:?}: carimbo pequeno {stamped}");
        }
    }

    #[test]
    fn relatorio_numeros_e_tela() {
        for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
            for seed in [1u64, 42, 20261223] {
                let mut found = Vec::new();
                for rz in -10..=10 {
                    for rx in -10..=10 {
                        if let Some(plan) = structure_plan(seed, (rx, rz), kind) {
                            found.push(plan.center);
                        }
                    }
                }
                let nearest = found.iter().min_by_key(|c| c.x * c.x + c.z * c.z);
                eprintln!(
                    "ESTRUTURA {kind:?} seed={seed} regioes_com={}/441 mais_perto_origem={nearest:?}",
                    found.len()
                );
            }
            let (region, plan) = first(42, kind);
            eprintln!(
                "ESTRUTURA_TELA {kind:?} seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} placements={} baus={:?} papeis={:?}",
                plan.center.x,
                plan.center.y,
                plan.center.z,
                plan.center.y - 64,
                plan.placements.len(),
                plan.chests,
                plan.chest_roles,
            );
        }
    }
}
