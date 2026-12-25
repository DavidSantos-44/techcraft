//! Estruturas leves determinísticas de bioma (lógica pura).
//!
//! Duas estruturas bem feitas em vez de muitas mal feitas:
//! - **Templo do deserto**: pirâmide escalonada de arenito com câmara,
//!   dois baús de saque modesto e armadilha contida (placa de pressão
//!   sobre TNT — pisar detona, explosão de raio pequeno que não apaga
//!   baú nem bedrock).
//! - **Navio naufragado**: casco de pinheiro parcialmente submerso no
//!   fundo do oceano, proa quebrada, mastro, cabine e dois baús.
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

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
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

/// Plano de blocos da estrutura (coordenadas de mundo) + baús.
#[derive(Clone, Debug)]
pub struct StructurePlan {
    pub kind: StructureKind,
    pub center: IVec3,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<IVec3>,
}

struct Builder {
    placements: Vec<(IVec3, BlockId)>,
    chests: Vec<IVec3>,
}

impl Builder {
    fn put(&mut self, x: i32, y: i32, z: i32, block: BlockId) {
        self.placements.push((IVec3::new(x, y, z), block));
    }
    fn chest(&mut self, x: i32, y: i32, z: i32) {
        self.put(x, y, z, CHEST);
        self.chests.push(IVec3::new(x, y, z));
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
    let mut b = Builder { placements: Vec::new(), chests: Vec::new() };
    match kind {
        StructureKind::DesertTemple => build_temple(&mut b, center),
        StructureKind::Shipwreck => build_shipwreck(seed, region, &mut b, center),
    }
    Some(StructurePlan { kind, center, placements: b.placements, chests: b.chests })
}

/// Pirâmide escalonada 13×13 de arenito, câmara interna com dois baús
/// e placa de pressão sobre 3×3 de TNT enterrada (armadilha contida:
/// a explosão abre o piso da câmara, não apaga o templo inteiro).
fn build_temple(b: &mut Builder, c: IVec3) {
    let base = c.y; // piso da câmara = altura do terreno no centro
    // Fundação e piso.
    b.fill(c.x - 6, base - 2, c.z - 6, c.x + 6, base, c.z + 6, SANDSTONE);
    // Degraus da pirâmide (anéis ocos): raio encolhe a cada nível.
    for level in 0..5 {
        let r = 6 - level;
        let y = base + 1 + level;
        for d in -r..=r {
            b.put(c.x + d, y, c.z - r, SANDSTONE);
            b.put(c.x + d, y, c.z + r, SANDSTONE);
            b.put(c.x - r, y, c.z + d, SANDSTONE);
            b.put(c.x + r, y, c.z + d, SANDSTONE);
        }
    }
    // Topo fechado.
    b.fill(c.x - 1, base + 6, c.z - 1, c.x + 1, base + 6, c.z + 1, SANDSTONE);
    b.put(c.x, base + 7, c.z, SANDSTONE);
    // Câmara interna limpa (ar) e entrada pelo sul com degraus.
    b.fill(c.x - 4, base + 1, c.z - 4, c.x + 4, base + 4, c.z + 4, AIR);
    for level in 0..3 {
        let r = 6 - level;
        let y = base + 1 + level;
        b.put(c.x, y, c.z + r, AIR);
        b.put(c.x, y + 1, c.z + r, AIR);
    }
    // Pilares internos nos cantos da câmara + tochas.
    for (dx, dz) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
        b.fill(c.x + dx, base + 1, c.z + dz, c.x + dx, base + 4, c.z + dz, SANDSTONE);
        b.put(c.x + dx, base + 5, c.z + dz, TORCH);
    }
    // Armadilha: placa no centro sobre TNT enterrada sob o piso.
    b.fill(c.x - 1, base - 2, c.z - 1, c.x + 1, base - 2, c.z + 1, TNT);
    b.put(c.x, base, c.z, SANDSTONE);
    b.put(c.x, base + 1, c.z, PRESSURE_PLATE);
    // Baús nas paredes norte/leste da câmara.
    b.chest(c.x - 3, base + 1, c.z - 4);
    b.chest(c.x + 4, base + 1, c.z + 3);
}

/// Casco de pinheiro ~17 blocos, proa quebrada (falta o bico), mastro
/// com vela de tábuas, cabine na popa e dois baús. Orientação 0°/90°
/// sorteada pela região. Fundo assentado no leito do oceano.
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
    // Baús: cabine e porão da proa.
    let chest = |b: &mut Builder, u: i32, y: i32, v: i32| {
        if rotated {
            b.chest(c.x + v, y, c.z + u);
        } else {
            b.chest(c.x + u, y, c.z + v);
        }
    };
    chest(b, -6, floor + 3, 0);
    chest(b, 5, floor, 0);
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

/// Saque modesto e determinístico do baú da estrutura.
pub fn chest_loot(
    seed: u64,
    kind: StructureKind,
    pos: IVec3,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let h = hash_region(seed, (pos.x, pos.z), kind.salt() ^ (pos.y as u64) ^ 0x1007);
    // Tabela vanilla do baú quando converteu inteira; senão o
    // saque próprio abaixo. Navio alterna suprimentos/tesouro
    // pela posição (temos um tipo de baú, vanilla tem dois).
    if let Some(data) = crate::vanilla_data::global() {
        use crate::vanilla_loot::ChestLootKind;
        let chest_kind = match kind {
            StructureKind::DesertTemple => ChestLootKind::DesertTemple,
            StructureKind::Shipwreck => {
                if h % 2 == 0 {
                    ChestLootKind::ShipwreckSupply
                } else {
                    ChestLootKind::ShipwreckTreasure
                }
            }
        };
        if let Some(loot) = data.chest_loot_roll(chest_kind, h, registry) {
            return loot;
        }
    }
    let stack = |item: ItemId, count: u8| ItemStack::new(registry, item, count);
    let mut loot = match kind {
        StructureKind::DesertTemple => vec![
            stack(ITEM_GOLD_INGOT, 1 + (h % 3) as u8),
            stack(ITEM_IRON_INGOT, 2 + ((h >> 4) % 4) as u8),
            stack(ITEM_BREAD, 2 + ((h >> 8) % 3) as u8),
            stack(ITEM_REDSTONE, 3 + ((h >> 12) % 5) as u8),
        ],
        StructureKind::Shipwreck => vec![
            stack(ITEM_IRON_INGOT, 2 + (h % 4) as u8),
            stack(ITEM_GOLD_NUGGET, 3 + ((h >> 4) % 6) as u8),
            stack(ITEM_PAPER, 2 + ((h >> 8) % 4) as u8),
            stack(ITEM_COAL, 3 + ((h >> 12) % 5) as u8),
            // Baiacu do navio: fonte da respiração aquática (o
            // clérigo nível 5 também vende, renovável).
            stack(ITEM_PUFFERFISH, 1 + ((h >> 20) % 2) as u8),
        ],
    };
    if h % 3 == 0 {
        loot.push(stack(ITEM_EMERALD, 1));
    }
    if h % 4 == 0 {
        loot.push(stack(ITEM_LAPIS, 2 + ((h >> 16) % 4) as u8));
    }
    // Templos do deserto são uma fonte clássica da sela (sem receita em Java 1.21.1).
    if kind == StructureKind::DesertTemple && (h >> 28) % 5 == 0 {
        loot.push(stack(crate::item::ITEM_SADDLE, 1));
    }
    // Diamante é o prêmio raro do templo (1 em 8 baús).
    if kind == StructureKind::DesertTemple && h % 8 == 0 {
        loot.push(stack(ITEM_DIAMOND, 1));
    }
    loot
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
    if world.dimension==crate::dimension::Dimension::Overworld {
        use crate::endgame::fortaleza;
        for c in fortaleza::proximos(seed,player_x as i32,player_z as i32){
            if (player_x-c.x as f32).abs()>96. || (player_z-c.z as f32).abs()>96.{continue;}
            for (p,t) in fortaleza::baus(c){
                if (p.x as f32-player_x).hypot(p.z as f32-player_z)>64. || !world.is_resident(p) || !state.delivered.insert(p){continue;}
                if crate::block::is_chest(world.get_block(p))&&!chests.contains_key(&p){
                    let mut chest=ChestState::new();
                    for stack in fortaleza::saque(seed,p,t,registry){let _=chest.add(stack,registry);}
                    chests.insert(p,chest);chest_changed(p);delivered_now+=1;
                }
            }
        }
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            for kind in [StructureKind::DesertTemple, StructureKind::Shipwreck] {
                let Some(plan) = structure_plan(seed, (rx + dx, rz + dz), kind) else {
                    continue;
                };
                for pos in plan.chests {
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
                            entry.slots.iter_mut().zip(chest_loot(seed, kind, pos, registry))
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
