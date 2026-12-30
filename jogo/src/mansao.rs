//! Mansão da floresta (woodland mansion) determinística por seed.
//!
//! Estrutura grande de carvalho escuro em floresta escura, no desenho
//! do modelo clássico (Java 1.21.1), em código próprio e sem assets:
//! três andares de salas variadas (biblioteca, sala de jantar, quarto,
//! despensa e altar no topo) ao redor de corredores em cruz, escada
//! central ligando os andares, baús com saque, evocadores (presas do
//! chão + vexes invocados, drop garantido do totem da imortalidade) e
//! vindicadores de machado guardando salas e corredores.
//!
//! Posição por região de 512 blocos com hash de seed: floresta
//! escura é rara neste mundo (~1% das colunas), então cada região
//! varre uma grade determinística de candidatos e a mansão nasce no
//! primeiro ponto de floresta escura com a maioria das amostras da
//! pegada no bioma e terreno plano o bastante — nunca enterrada num
//! morro nem sobre o mar. O piso assenta na mediana das alturas
//! amostradas e a fundação de pedregulho desce até o terreno em
//! cada coluna do perímetro.
//!
//! IDs de bloco a partir de 1500 (1200 cavernas, 1300 bastião, 1400
//! monumento, 1600 estruturas menores); itens a partir de 1500 em
//! `item.rs`; tiles 1003..=1008 no fim do atlas em `texture.rs`
//! (depois das estruturas menores, 991..=1002), sem deslocar índice.
//!
//! Custo limitado: plano em cache pequeno, ~37×29×19 voxels; a
//! varredura de candidatos roda uma vez por região (cache, inclusive
//! do "sem mansão") e chunk longe só paga a consulta ao cache. Baús
//! e moradores nascem/entregam uma única vez via
//! `StructureState` (mesma regra do templo/mina/bastião/monumento):
//! evocador/vindicador mortos não renascem, como no clássico.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{biome_at, biome_from, climate_at_height, Biome};
use crate::block::{
    bed_block, door_block, BlockId, AIR, BOOKSHELF, CHEST, COBBLESTONE, CRAFTING_TABLE,
    DARK_OAK_LOG, FURNACE, GLASS, LANTERN, LANTERN_HANGING, LECTERN, MOSSY_COBBLESTONE,
    OAK_FENCE, WOOL,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::geography::SEA_LEVEL;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BOOK, ITEM_BREAD, ITEM_COOKED_BEEF, ITEM_DIAMOND,
    ITEM_EMERALD, ITEM_ENCHANTED_GOLDEN_APPLE, ITEM_GOLDEN_APPLE, ITEM_GOLD_INGOT,
    ITEM_IRON_AXE, ITEM_IRON_INGOT, ITEM_PAPER, ITEM_SADDLE,
};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

/// Tábuas de carvalho escuro (parede/piso da mansão).
pub const DARK_OAK_PLANKS: BlockId = BlockId(1500);
/// Escadas de carvalho escuro, direção 0..3 (para onde sobe).
pub const DARK_OAK_STAIRS_FIRST: BlockId = BlockId(1501);
/// Lajes de carvalho escuro: 0 baixo / 1 cima / 2 dupla.
pub const DARK_OAK_SLAB_FIRST: BlockId = BlockId(1505);
pub const LAST: BlockId = BlockId(1507);

pub fn dark_oak_stairs(facing: u8) -> BlockId {
    BlockId(DARK_OAK_STAIRS_FIRST.0 + (facing % 4) as u16)
}
pub fn dark_oak_slab(position: u8) -> BlockId {
    BlockId(DARK_OAK_SLAB_FIRST.0 + position.min(2) as u16)
}
pub fn is_mansion_block(id: BlockId) -> bool {
    (DARK_OAK_PLANKS.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        DARK_OAK_PLANKS => "dark_oak_planks",
        x if (DARK_OAK_STAIRS_FIRST.0..DARK_OAK_STAIRS_FIRST.0 + 4).contains(&x.0) => {
            "dark_oak_stairs"
        }
        x if (DARK_OAK_SLAB_FIRST.0..=LAST.0).contains(&x.0) => "dark_oak_slab",
        _ => return None,
    })
}

pub const REGION_SIZE: i32 = 512;
/// Meia-pegada máxima a partir do centro; pré-checagem de chunk.
pub const RADIUS: i32 = 24;
const HALF_X: i32 = 18;
const HALF_Z: i32 = 14;
/// Pisos dos três andares (dy acima do piso térreo).
const FLOORS: [i32; 3] = [0, 5, 10];
const SALT: u64 = 0x4D41_4E53; // "MANS"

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

/// RNG determinístico do plano (SplitMix64, mesmo da mina).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut h = self.0;
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }
}

/// Candidatos da região em ordem determinística (grade 8×8 com
/// jitter de hash, embaralhada pelo hash): a varredura para no
/// primeiro que validar, então região com floresta escura paga só
/// até achar; região sem o bioma paga a grade inteira uma vez
/// (resultado em cache, inclusive o vazio).
fn candidates(seed: u64, region: (i32, i32)) -> Vec<(i32, i32)> {
    let margin = RADIUS + 8;
    let step = (REGION_SIZE - 2 * margin) / 7;
    let mut points: Vec<(u64, i32, i32)> = Vec::with_capacity(64);
    for gz in 0..8 {
        for gx in 0..8 {
            let h = hash_region(seed, region, SALT ^ ((gx * 8 + gz) as u64) << 8);
            let jitter = step / 2;
            let cx = region.0 * REGION_SIZE + margin + gx * step
                + (h % jitter as u64) as i32;
            let cz = region.1 * REGION_SIZE + margin + gz * step
                + ((h >> 24) % jitter as u64) as i32;
            points.push((h, cx, cz));
        }
    }
    points.sort_unstable();
    points.into_iter().map(|(_, x, z)| (x, z)).collect()
}

/// Valida um candidato: floresta escura sob a pegada e terreno
/// assentável. Devolve o piso (um bloco acima da superfície mediana).
fn validate(seed: u64, cx: i32, cz: i32) -> Option<IVec3> {
    if biome_at(seed, cx, cz) != Biome::DarkForest {
        return None;
    }
    let mut dark = 0;
    let mut heights = Vec::with_capacity(25);
    for iz in -2..=2 {
        for ix in -2..=2 {
            let (x, z) = (cx + ix * (HALF_X / 2), cz + iz * (HALF_Z / 2));
            if biome_at(seed, x, z) == Biome::DarkForest {
                dark += 1;
            }
            heights.push(crate::generation::terrain_height(seed, x, z));
        }
    }
    if dark < 15 {
        return None;
    }
    heights.sort_unstable();
    let (min, median, max) = (heights[0], heights[12], heights[24]);
    if median <= SEA_LEVEL + 2 || max - min > 12 || max > median + 6 {
        return None;
    }
    Some(IVec3::new(cx, median + 1, cz))
}

/// Centro válido da mansão da região, se houver floresta escura
/// assentável nela: (piso, orientação da entrada).
pub fn mansion_center(seed: u64, region: (i32, i32)) -> Option<(IVec3, u8)> {
    let facing = (hash_region(seed, region, SALT ^ 0xFACE) % 4) as u8;
    for (cx, cz) in candidates(seed, region) {
        // Triagem barata pelo clima (sem terreno/rio): só candidato
        // com clima de floresta escura paga a validação completa.
        let climate = climate_at_height(seed, cx, cz, SEA_LEVEL + 10);
        if biome_from(climate, SEA_LEVEL + 10) != Biome::DarkForest {
            continue;
        }
        if let Some(center) = validate(seed, cx, cz) {
            return Some((center, facing));
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Library,
    Dining,
    Bedroom,
    Storage,
    Altar,
}

impl RoomKind {
    pub fn name(self) -> &'static str {
        match self {
            RoomKind::Library => "biblioteca",
            RoomKind::Dining => "sala de jantar",
            RoomKind::Bedroom => "quarto",
            RoomKind::Storage => "despensa",
            RoomKind::Altar => "altar",
        }
    }
}

/// Plano de blocos da mansão (coordenadas de mundo) + nascimentos.
#[derive(Clone, Debug)]
pub struct MansionPlan {
    pub center: IVec3,
    pub facing: u8,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<(IVec3, bool)>, // (posição, tesouro?)
    pub evokers: Vec<IVec3>,
    pub vindicators: Vec<IVec3>,
    pub rooms: Vec<(RoomKind, IVec3)>, // (tipo, centro do piso da sala)
}

/// Construtor com prioridade: o ar de limpeza nunca apaga parede,
/// mobília ou baú já colocados.
struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    center: IVec3,
    facing: u8,
    chests: Vec<(IVec3, bool)>,
}

impl Builder {
    /// Local (dx, dy, dz) com a entrada voltada para -Z local, girado
    /// para a orientação do plano. dy é acima do piso térreo.
    fn world(&self, dx: i32, dy: i32, dz: i32) -> IVec3 {
        let (rx, rz) = match self.facing {
            0 => (dx, dz),
            1 => (-dx, -dz),
            2 => (-dz, dx),
            _ => (dz, -dx),
        };
        IVec3::new(self.center.x + rx, self.center.y + dy, self.center.z + rz)
    }
    /// Direção local (facing) girada para o mundo.
    fn dir(&self, facing: u8) -> u8 {
        let (dx, dz) = crate::block::facing_offset(facing);
        let (rx, rz) = match self.facing {
            0 => (dx, dz),
            1 => (-dx, -dz),
            2 => (-dz, dx),
            _ => (dz, -dx),
        };
        match (rx, rz) {
            (0, -1) => 0,
            (0, 1) => 1,
            (1, 0) => 2,
            _ => 3,
        }
    }
    fn put(&mut self, dx: i32, dy: i32, dz: i32, prio: u8, block: BlockId) {
        let pos = self.world(dx, dy, dz);
        let entry = self.cells.entry(pos).or_insert((0, AIR));
        if prio >= entry.0 {
            *entry = (prio, block);
        }
    }
    fn box_fill(
        &mut self,
        x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32,
        prio: u8, block: BlockId,
    ) {
        for dz in z0..=z1 {
            for dx in x0..=x1 {
                for dy in y0..=y1 {
                    self.put(dx, dy, dz, prio, block);
                }
            }
        }
    }
    fn chest(&mut self, dx: i32, dy: i32, dz: i32, treasure: bool) {
        self.put(dx, dy, dz, 8, CHEST);
        let pos = self.world(dx, dy, dz);
        if !self.chests.iter().any(|(p, _)| *p == pos) {
            self.chests.push((pos, treasure));
        }
    }
}

pub fn mansion_plan(seed: u64, region: (i32, i32)) -> Option<MansionPlan> {
    let (center, facing) = mansion_center(seed, region)?;
    let mut rng = Rng(hash_region(seed, region, SALT ^ 0xB10C));
    let mut b = Builder { cells: HashMap::new(), center, facing, chests: Vec::new() };

    // Limpeza: ar sobre a pegada (árvore/morro não atravessa a casa).
    b.box_fill(-HALF_X - 1, HALF_X + 1, 1, 20, -HALF_Z - 1, HALF_Z + 1, 0, AIR);

    // Fundação: perímetro de pedregulho (musgoso salpicado) descendo
    // até o terreno de cada coluna; interior sob o piso é pedregulho.
    for dz in -HALF_Z..=HALF_Z {
        for dx in -HALF_X..=HALF_X {
            let border = dx.abs() == HALF_X || dz.abs() == HALF_Z;
            if border {
                let w = b.world(dx, 0, dz);
                let ground = crate::generation::terrain_height(seed, w.x, w.z);
                let depth = (center.y - ground).clamp(1, 14);
                for dy in -depth..0 {
                    let block = if rng.next() % 5 == 0 { MOSSY_COBBLESTONE } else { COBBLESTONE };
                    b.put(dx, dy, dz, 2, block);
                }
            }
            b.put(dx, -1, dz, 2, COBBLESTONE);
        }
    }

    // Pisos: tábuas escuras, faixa de tronco no corredor em cruz e
    // borda de tronco; vão da escada nos pisos superiores.
    for (floor, &fy) in FLOORS.iter().enumerate() {
        for dz in -HALF_Z..=HALF_Z {
            for dx in -HALF_X..=HALF_X {
                if floor > 0 && dx.abs() <= 2 && (8..=12).contains(&dz) {
                    continue; // vão da escada que sobe do andar de baixo
                }
                let border = dx.abs() == HALF_X || dz.abs() == HALF_Z;
                let corridor = dx.abs() <= 2 || dz.abs() <= 2;
                let block = if border || (corridor && (dx.abs() == 2 || dz.abs() == 2)) {
                    DARK_OAK_LOG
                } else if corridor && dx == 0 && dz % 4 == 0 {
                    WOOL // tapete do corredor (bloco de lã no piso)
                } else {
                    DARK_OAK_PLANKS
                };
                b.put(dx, fy, dz, 3, block);
            }
        }
    }
    // Teto do terceiro andar (base do telhado).
    b.box_fill(-HALF_X, HALF_X, 15, 15, -HALF_Z, HALF_Z, 3, DARK_OAK_PLANKS);

    // Paredes externas: tábuas com pilares de tronco nos cantos e a
    // cada 6 blocos, janelas de vidro 1×2 por andar, faixa de tronco
    // entre andares. Entrada em arco aberto no centro da frente.
    for dy in 1..=14 {
        let floor_band = dy % 5 == 0;
        for dx in -HALF_X..=HALF_X {
            for dz in [-HALF_Z, HALF_Z] {
                if dz == -HALF_Z && dy <= 3 && dx.abs() <= 1 {
                    continue; // arco da entrada
                }
                let pillar = dx.abs() == HALF_X || dx % 6 == 0;
                let window = !pillar && !floor_band && (dy % 5 == 2 || dy % 5 == 3)
                    && dx % 3 == 0 && dx.abs() > 2;
                let block = if pillar || floor_band {
                    DARK_OAK_LOG
                } else if window {
                    GLASS
                } else {
                    DARK_OAK_PLANKS
                };
                b.put(dx, dy, dz, 4, block);
            }
        }
        for dz in -HALF_Z..=HALF_Z {
            for dx in [-HALF_X, HALF_X] {
                let pillar = dz.abs() == HALF_Z || dz % 6 == 0;
                let window = !pillar && !floor_band && (dy % 5 == 2 || dy % 5 == 3)
                    && dz % 3 == 0 && dz.abs() > 2;
                let block = if pillar || floor_band {
                    DARK_OAK_LOG
                } else if window {
                    GLASS
                } else {
                    DARK_OAK_PLANKS
                };
                b.put(dx, dy, dz, 4, block);
            }
        }
    }
    // Arco da entrada: lintel de tronco e lanternas dos lados.
    b.box_fill(-2, 2, 4, 4, -HALF_Z, -HALF_Z, 5, DARK_OAK_LOG);
    for sx in [-2, 2] {
        b.put(sx, 3, -HALF_Z - 1, 6, LANTERN);
        b.put(sx, 2, -HALF_Z - 1, 5, DARK_OAK_LOG);
        b.put(sx, 1, -HALF_Z - 1, 5, DARK_OAK_LOG);
        b.put(sx, 0, -HALF_Z - 1, 5, COBBLESTONE);
    }
    // Degraus de entrada descendo para a floresta.
    for dx in -2..=2 {
        b.put(dx, 0, -HALF_Z - 1, 5, dark_oak_stairs(b.dir(1)));
        b.put(dx, -1, -HALF_Z - 2, 4, dark_oak_slab(1));
        b.put(dx, -2, -HALF_Z - 2, 3, COBBLESTONE);
    }

    // Telhado escalonado de tábuas/lajes com beiral e cumeeira de
    // tronco, chaminé de pedregulho num canto.
    for dx in -HALF_X - 1..=HALF_X + 1 {
        b.put(dx, 15, -HALF_Z - 1, 4, dark_oak_slab(0));
        b.put(dx, 15, HALF_Z + 1, 4, dark_oak_slab(0));
    }
    for dz in -HALF_Z..=HALF_Z {
        b.put(-HALF_X - 1, 15, dz, 4, dark_oak_slab(0));
        b.put(HALF_X + 1, 15, dz, 4, dark_oak_slab(0));
    }
    for (level, shrink) in [(16, 2), (17, 5), (18, 8)] {
        let (hx, hz) = (HALF_X - shrink, HALF_Z - shrink);
        for dz in -hz..=hz {
            for dx in -hx..=hx {
                let rim = dx.abs() == hx || dz.abs() == hz;
                b.put(dx, level, dz, 4, if rim { DARK_OAK_LOG } else { DARK_OAK_PLANKS });
            }
        }
    }
    for dx in -10..=10 {
        b.put(dx, 19, 0, 5, DARK_OAK_LOG);
    }
    for dy in 15..=20 {
        b.put(HALF_X - 3, dy, HALF_Z - 3, 6, COBBLESTONE);
    }
    b.put(HALF_X - 3, 21, HALF_Z - 3, 6, MOSSY_COBBLESTONE);

    // Divisórias dos quartos: paredes em x=±3 e z=±3 deixando o
    // corredor em cruz (|x|<=2 ou |z|<=2); porta de cada quarto para
    // o corredor horizontal, em x=±10.
    for &fy in &FLOORS {
        for dy in fy + 1..=fy + 4 {
            for sx in [-3, 3] {
                for dz in -HALF_Z + 1..HALF_Z {
                    if dz.abs() <= 2 {
                        continue;
                    }
                    b.put(sx, dy, dz, 4, DARK_OAK_PLANKS);
                }
            }
            for sz in [-3, 3] {
                for dx in -HALF_X + 1..HALF_X {
                    if dx.abs() <= 2 {
                        continue;
                    }
                    if dx.abs() == 10 && dy <= fy + 2 {
                        continue; // vão da porta do quarto
                    }
                    b.put(dx, dy, sz, 4, DARK_OAK_PLANKS);
                }
            }
        }
        for sx in [-10, 10] {
            for sz in [-3, 3] {
                let facing = b.dir(if sz < 0 { 1 } else { 0 });
                b.put(sx, fy + 1, sz, 6, door_block(false, false, facing));
                b.put(sx, fy + 2, sz, 6, door_block(true, false, facing));
            }
        }
        // Lanternas penduradas do corredor em cruz.
        for (dx, dz) in [(0, -8), (0, 0), (-10, 0), (10, 0)] {
            if !(dx == 0 && dz == 8) {
                b.put(dx, fy + 4, dz, 6, LANTERN_HANGING);
            }
        }
    }

    // Escada central: lances de tábuas escuras subindo para os fundos
    // (+Z local), corrimão de cerca dos lados, patamar no piso de cima.
    for &fy in &FLOORS[..2] {
        for step in 0..5 {
            let dz = 8 + step;
            for dx in -1..=1 {
                b.put(dx, fy + step, dz, 6, dark_oak_stairs(b.dir(1)));
                if step > 0 {
                    b.put(dx, fy + step - 1, dz, 5, DARK_OAK_PLANKS);
                }
            }
            for sx in [-2, 2] {
                b.put(sx, fy + step + 1, dz, 6, OAK_FENCE);
            }
        }
    }

    // Salas: quatro quadrantes por andar, tipos rodando por seed; o
    // altar do evocador é sempre um quadrante do último andar.
    let rotate = (rng.next() % 4) as usize;
    // Tipos por andar (a rotação só troca o quadrante): o altar é
    // sempre do último andar e há biblioteca no andar do meio.
    let floor_kinds = [
        [RoomKind::Dining, RoomKind::Storage, RoomKind::Bedroom, RoomKind::Library],
        [RoomKind::Library, RoomKind::Bedroom, RoomKind::Dining, RoomKind::Storage],
        [RoomKind::Altar, RoomKind::Library, RoomKind::Bedroom, RoomKind::Dining],
    ];
    let mut rooms: Vec<(RoomKind, IVec3)> = Vec::new();
    let mut evokers: Vec<IVec3> = Vec::new();
    let mut vindicators: Vec<IVec3> = Vec::new();
    // Guardas dos corredores (entrada, meio e topo da escada).
    vindicators.push(b.world(0, 1, -8));
    vindicators.push(b.world(-10, 6, 0));
    vindicators.push(b.world(0, 11, 5));

    for floor in 0..3 {
        let fy = FLOORS[floor];
        for quad in 0..4 {
            let sx = if quad % 2 == 0 { -1 } else { 1 };
            let sz = if quad < 2 { -1 } else { 1 };
            let kind = floor_kinds[floor][(quad + rotate) % 4];
            let (cx, cz) = (sx * 10, sz * 8);
            rooms.push((kind, b.world(cx, fy, cz)));
            furnish(&mut b, kind, cx, cz, sx, sz, fy, &mut rng);
            match kind {
                RoomKind::Altar => {
                    evokers.push(b.world(cx, fy + 1, cz));
                    vindicators.push(b.world(cx - sx * 4, fy + 1, cz - sz * 3));
                    vindicators.push(b.world(cx + sx * 4, fy + 1, cz - sz * 3));
                }
                RoomKind::Library if floor == 1 => {
                    evokers.push(b.world(cx, fy + 1, cz));
                }
                RoomKind::Dining if floor == 0 => {
                    vindicators.push(b.world(cx, fy + 1, cz - sz * 3));
                }
                RoomKind::Storage if floor == 1 => {
                    vindicators.push(b.world(cx, fy + 1, cz));
                }
                RoomKind::Bedroom if floor == 2 => {
                    vindicators.push(b.world(cx, fy + 1, cz - sz * 3));
                }
                _ => {}
            }
        }
    }
    // Garante os dois evocadores do clássico mesmo com a rotação:
    // altar (sempre presente) + biblioteca do andar do meio; se a
    // rotação tirou a biblioteca do meio, o segundo evocador guarda
    // o patamar da escada do segundo andar.
    if evokers.len() < 2 {
        evokers.push(b.world(0, 6, 5));
    }

    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, block))| (pos, block)).collect();
    placements.sort_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(MansionPlan {
        center,
        facing,
        placements,
        chests: b.chests,
        evokers,
        vindicators,
        rooms,
    })
}

/// Mobília de um quarto (centro local cx,cz; sx,sz = sinais do
/// quadrante para espelhar). Baú em quase toda sala, como no clássico.
fn furnish(
    b: &mut Builder,
    kind: RoomKind,
    cx: i32,
    cz: i32,
    sx: i32,
    sz: i32,
    fy: i32,
    rng: &mut Rng,
) {
    // Lanterna central pendurada do teto da sala.
    b.put(cx, fy + 4, cz, 6, LANTERN_HANGING);
    match kind {
        RoomKind::Library => {
            // Estantes em U nas paredes, mesa de leitura e baú.
            for dx in -6..=6 {
                if dx % 2 == 0 {
                    continue;
                }
                for dy in fy + 1..=fy + 3 {
                    b.put(cx + dx, dy, cz + sz * 4, 6, BOOKSHELF);
                }
            }
            for dz in -3..=3 {
                for dy in fy + 1..=fy + 3 {
                    b.put(cx + sx * 6, dy, cz + dz, 6, BOOKSHELF);
                    b.put(cx - sx * 6, dy, cz + dz, 6, BOOKSHELF);
                }
            }
            b.put(cx, fy + 1, cz, 6, LECTERN);
            b.put(cx - sx * 2, fy + 1, cz - sz * 2, 6, CRAFTING_TABLE);
            b.chest(cx + sx * 4, fy + 1, cz - sz * 3, false);
        }
        RoomKind::Dining => {
            // Mesa longa de lajes sobre troncos, cadeiras de escada
            // dos lados, forno de cozinha e baú de suprimentos.
            for dx in -4..=4 {
                b.put(cx + dx, fy + 2, cz, 6, dark_oak_slab(0));
                if dx % 4 == 0 {
                    b.put(cx + dx, fy + 1, cz, 6, DARK_OAK_LOG);
                }
                if dx % 2 == 0 && dx != 0 {
                    b.put(cx + dx, fy + 1, cz - 2, 6, dark_oak_stairs(b.dir(1)));
                    b.put(cx + dx, fy + 1, cz + 2, 6, dark_oak_stairs(b.dir(0)));
                }
            }
            b.put(cx - sx * 6, fy + 1, cz + sz * 3, 6, FURNACE);
            b.put(cx - sx * 6, fy + 1, cz + sz * 2, 6, CRAFTING_TABLE);
            if rng.next() % 2 == 0 {
                b.chest(cx + sx * 6, fy + 1, cz + sz * 3, false);
            }
        }
        RoomKind::Bedroom => {
            // Duas camas encostadas na parede dos fundos, tapete de lã,
            // baú e mesinha com lanterna.
            for side in [-3, 3] {
                let facing = b.dir(if sz < 0 { 0 } else { 1 });
                b.put(cx + side, fy + 1, cz + sz * 3, 6, bed_block(true, facing));
                b.put(cx + side, fy + 1, cz + sz * 2, 6, bed_block(false, facing));
            }
            for dx in -2..=2 {
                for dz in -1..=1 {
                    b.put(cx + dx, fy, cz + dz, 5, WOOL);
                }
            }
            b.put(cx, fy + 1, cz + sz * 3, 6, DARK_OAK_LOG);
            b.put(cx, fy + 2, cz + sz * 3, 6, LANTERN);
            b.chest(cx + sx * 6, fy + 1, cz - sz * 3, false);
        }
        RoomKind::Storage => {
            // Pilhas de troncos/tábuas, bancada, forno e dois baús.
            for (dx, dz, h) in [(-5, 3, 3), (-3, 3, 2), (5, 3, 3), (5, 1, 2), (-5, -3, 2)] {
                for dy in 1..=h {
                    let block = if (dx + dy) % 2 == 0 { DARK_OAK_LOG } else { DARK_OAK_PLANKS };
                    b.put(cx + sx * dx, fy + dy, cz + sz * dz, 6, block);
                }
            }
            b.put(cx, fy + 1, cz + sz * 3, 6, CRAFTING_TABLE);
            b.put(cx + sx * 2, fy + 1, cz + sz * 3, 6, FURNACE);
            b.chest(cx - sx * 2, fy + 1, cz - sz * 3, false);
            b.chest(cx + sx * 2, fy + 1, cz - sz * 3, false);
        }
        RoomKind::Altar => {
            // Altar do evocador: estrado de lã, estantes, tochas de
            // lanterna nos cantos e o baú do tesouro atrás.
            for dx in -3..=3 {
                for dz in -2..=2 {
                    b.put(cx + dx, fy, cz + dz, 5, WOOL);
                }
            }
            for dx in -4..=4 {
                if dx % 2 == 0 {
                    for dy in fy + 1..=fy + 2 {
                        b.put(cx + dx, dy, cz + sz * 4, 6, BOOKSHELF);
                    }
                }
            }
            for (dx, dz) in [(-4, -3), (4, -3), (-4, 3), (4, 3)] {
                b.put(cx + dx, fy + 1, cz + dz, 6, DARK_OAK_LOG);
                b.put(cx + dx, fy + 2, cz + dz, 6, LANTERN);
            }
            b.put(cx, fy + 1, cz + sz * 2, 6, LECTERN);
            b.chest(cx, fy + 1, cz + sz * 3, true);
        }
    }
}

type PlanCache = HashMap<(u64, (i32, i32)), Option<Arc<MansionPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32)) -> Option<Arc<MansionPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region)) {
        return plan.clone();
    }
    let plan = mansion_plan(seed, region).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert((seed, region), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<MansionPlan>> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - RADIUS, oz - RADIUS);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + RADIUS, oz + CHUNK_SIZE + RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            // Varredura da região em cache (uma vez por região);
            // plano longe do chunk não entra no carimbo.
            if let Some(plan) = cached_plan(seed, (rx, rz)) {
                let dx = (plan.center.x - (ox + CHUNK_SIZE / 2)).abs();
                let dz = (plan.center.z - (oz + CHUNK_SIZE / 2)).abs();
                if dx <= RADIUS + CHUNK_SIZE && dz <= RADIUS + CHUNK_SIZE {
                    out.push(plan);
                }
            }
        }
    }
    out
}

/// Plano perto de um ponto (ativação), se houver.
pub fn plan_near(seed: u64, x: i32, z: i32) -> Option<Arc<MansionPlan>> {
    let (rx, rz) = region_of(x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) {
                if (plan.center.x - x).abs() <= RADIUS + 48
                    && (plan.center.z - z).abs() <= RADIUS + 48
                {
                    return Some(plan);
                }
            }
        }
    }
    None
}

/// Saque do baú da mansão: tabela vanilla (`chests/woodland_mansion`)
/// quando o arquivo do jogador converte inteira; senão sorteio
/// próprio nos pesos do clássico com os itens que o jogo tem (sem
/// livro encantado/etiqueta, que não existem aqui). O baú do altar
/// rola mais vezes e tem o prêmio raro.
pub fn chest_loot(
    seed: u64,
    pos: IVec3,
    treasure: bool,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let h = hash_region(seed, (pos.x, pos.z), SALT ^ (pos.y as u64) ^ 0x1007);
    if let Some(data) = crate::vanilla_data::global() {
        if let Some(mut loot) = data.chest_loot_roll(
            crate::vanilla_loot::ChestLootKind::WoodlandMansion,
            h,
            registry,
        ) {
            if !loot.is_empty() {
                // Molde vex (~50% clássico), sem duplicar o da tabela.
                if crate::ferraria::template_roll(h, 50)
                    && !loot.iter().any(|st| st.item == crate::item::ITEM_TRIM_VEX)
                {
                    loot.push(ItemStack::new(registry, crate::item::ITEM_TRIM_VEX, 1));
                }
                return loot;
            }
        }
    }
    const TABLE: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_IRON_INGOT, 12, 1, 4),
        (ITEM_GOLD_INGOT, 10, 1, 4),
        (ITEM_BREAD, 10, 1, 3),
        (ITEM_PAPER, 8, 1, 4),
        (ITEM_BOOK, 8, 1, 3),
        (ITEM_EMERALD, 6, 1, 3),
        (ITEM_COOKED_BEEF, 6, 1, 3),
        (ITEM_IRON_AXE, 4, 1, 1),
        (ITEM_GOLDEN_APPLE, 3, 1, 1),
        (ITEM_DIAMOND, 3, 1, 2),
        (ITEM_SADDLE, 2, 1, 1),
    ];
    let total: u64 = TABLE.iter().map(|e| e.1).sum();
    let mut rng = Rng(h);
    let rolls = if treasure { 5 + rng.next() % 3 } else { 3 + rng.next() % 3 };
    let mut loot = Vec::new();
    for _ in 0..rolls {
        let mut pick = rng.next() % total;
        for &(item, weight, lo, hi) in TABLE {
            if pick < weight {
                let count = lo + (rng.next() % (hi - lo + 1) as u64) as u8;
                loot.push(ItemStack::new(registry, item, count));
                break;
            }
            pick -= weight;
        }
    }
    if treasure && rng.next() % 8 == 0 {
        loot.push(ItemStack::new(registry, ITEM_ENCHANTED_GOLDEN_APPLE, 1));
    }
    if crate::ferraria::template_roll(h, 50) {
        loot.push(ItemStack::new(registry, crate::item::ITEM_TRIM_VEX, 1));
    }
    loot
}

/// Morador vivo de um posto realmente materializado pela mansão.
/// Não se cria origem a partir de coordenada/tombstone antigo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoradorSalvo {
    pub kind:MobKind,pub id:u64,pub post:IVec3,pub pos:Vec3,pub yaw:f32,pub health:f32,
}
fn morador_seed(seed:u64,post:IVec3)->u64 {
    // Há postes em pisos distintos com o mesmo XZ (escada/patamar).
    // Identidade local inclui Y; nenhum registry ID é alterado.
    hash_region(seed,(post.x,post.z),SALT^0x111A^(post.y as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB))
}
pub(crate) fn snapshot_morador(m:&Mob)->Option<MoradorSalvo>{
    if !(m.health>0.) || !matches!(m.kind,MobKind::Evoker|MobKind::Vindicator){return None;}
    Some(MoradorSalvo{kind:m.kind,id:m.id,post:m.mansion_post?,pos:m.pos,yaw:m.yaw,health:m.health})
}
/// Use the same canonical plans that can generate the resident's chunk,
/// then require exactly one plan to own its post and mob kind. The broad
/// activation search may return a nearby mansion that does not own it.
fn plan_for_morador(seed:u64,post:IVec3,kind:MobKind)->Option<Arc<MansionPlan>>{
    if !(-30_000_000..=30_000_000).contains(&post.x)||!(-30_000_000..=30_000_000).contains(&post.z)
        ||!(0..crate::chunk::WORLD_HEIGHT).contains(&post.y){return None;}
    let mut matches=plans_intersecting_chunk(seed,ChunkPos::from_world(post.x,post.z)).into_iter()
        .filter(|plan|match kind{MobKind::Evoker=>plan.evokers.contains(&post),MobKind::Vindicator=>plan.vindicators.contains(&post),_=>false});
    let owner=matches.next()?;
    if matches.next().is_some(){return None;}
    Some(owner)
}
/// Valida contra a planta original e a mesma marca de entrega. Apenas
/// registros positivos são restaurados; os mortos/legado não reaparecem.
pub(crate) fn restaurar_morador(seed:u64,r:MoradorSalvo,state:&StructureState)->Option<Mob>{
    if !state.delivered.contains(&r.post) || r.id!=((morador_seed(seed,r.post)&!(1<<63))|1) {return None;}
    let plan=plan_for_morador(seed,r.post,r.kind)?;
    if !r.pos.x.is_finite()||!r.pos.y.is_finite()||!r.pos.z.is_finite()||r.pos.x.abs()>30_000_000.||r.pos.z.abs()>30_000_000.||!(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.pos.y)||!r.yaw.is_finite(){return None;}
    let mut m=Mob::new(r.kind,r.pos,morador_seed(seed,r.post));
    if !r.health.is_finite()||r.health<=0.||r.health>m.health{return None;}
    m.health=r.health;m.yaw=r.yaw;m.home_center=Some(plan.center);m.mansion_post=Some(r.post);Some(m)
}

/// Broad phase for every plan that can own a post within the existing
/// 64-block activation radius. Each post is still checked against its exact
/// position and resident chunk; the broad phase does not activate it.
fn activation_regions(player: Vec3) -> Option<((i32,i32),(i32,i32))> {
    if !player.x.is_finite() || !player.y.is_finite() || !player.z.is_finite()
        || player.x.abs()>30_000_000. || player.z.abs()>30_000_000. {return None;}
    // +1 covers block center and fractional position without truncating
    // negative coordinates. The maximum radius is less than one region.
    let reach=(64+RADIUS+1) as f32;
    Some((region_of((player.x-reach).floor() as i32,(player.z-reach).floor() as i32),
          region_of((player.x+reach).floor() as i32,(player.z+reach).floor() as i32)))
}

/// Entrega o saque dos baús e nasce os moradores da mansão perto do
/// jogador, uma única vez (mesmo `StructureState` do templo/mina).
/// Baú quebrado antes de abrir marca como entregue; chunk não
/// carregado não marca; morador morto não renasce. Devolve
/// (baús entregues, moradores nascidos).
#[allow(clippy::too_many_arguments)]
pub fn activate_mansion(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    mobs: &mut Vec<Mob>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_pos: Vec3,
    mut chest_changed: impl FnMut(IVec3),
) -> (usize, usize) {
    let Some(((rx0,rz0),(rx1,rz1)))=activation_regions(player_pos) else{return (0,0);};
    let near = |pos: IVec3| {
        let d = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5) - player_pos;
        d.length() <= 64.0 && world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_some()
    };
    let mut delivered = 0;
    let mut spawned = 0;
    // At most four region cache lookups, instead of nine before the old
    // first-match broad search. Never let an adjacent plan hide another.
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            let Some(plan)=cached_plan(seed,(rx,rz)) else{continue;};
            if (plan.center.x as f32-player_pos.x).abs()>(64+RADIUS+1) as f32
                || (plan.center.z as f32-player_pos.z).abs()>(64+RADIUS+1) as f32 {continue;}
            for &(pos, treasure) in &plan.chests {
                if state.delivered.contains(&pos) || !near(pos) {
                    continue;
                }
                state.delivered.insert(pos);
                if crate::block::is_chest(world.get_block(pos)) {
                    let entry = chests.entry(pos).or_default();
                    for (slot, stack) in
                        entry.slots.iter_mut().zip(chest_loot(seed, pos, treasure, registry))
                    {
                        *slot = Some(stack);
                    }
                    delivered += 1;
                    chest_changed(pos);
                }
            }
            let posts = plan
                .evokers
                .iter()
                .map(|p| (MobKind::Evoker, *p))
                .chain(plan.vindicators.iter().map(|p| (MobKind::Vindicator, *p)));
            for (kind, pos) in posts {
                if state.delivered.contains(&pos) || !near(pos) {
                    continue;
                }
                state.delivered.insert(pos);
                let mob_seed = morador_seed(seed,pos);
                let mut mob = Mob::new(
                    kind,
                    Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5),
                    mob_seed,
                );
                mob.home_center = Some(plan.center);
                mob.mansion_post=Some(pos);
                mobs.push(mob);
                spawned += 1;
            }
        }
    }
    (delivered, spawned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockRegistry;

    /// Primeira região com mansão varrendo a partir da origem.
    fn first_mansion(seed: u64) -> ((i32, i32), MansionPlan) {
        for rz in -10..=10 {
            for rx in -10..=10 {
                if let Some(plan) = mansion_plan(seed, (rx, rz)) {
                    return ((rx, rz), plan);
                }
            }
        }
        panic!("seed {seed} sem mansão em 21x21 regiões");
    }

    fn count(plan: &MansionPlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn mns1_owner_exact_post_not_first_nearby_mansion(){
        let seed=1000;let post=IVec3::new(98,144,54);let kind=MobKind::Vindicator;
        let broad=plan_near(seed,post.x,post.z).unwrap();
        assert_eq!(broad.center,IVec3::new(51,137,-15));assert!(!broad.vindicators.contains(&post));
        let owner=plan_for_morador(seed,post,kind).expect("canonical natural owner");
        assert_ne!(owner.center,broad.center);assert!(owner.vindicators.contains(&post));
        let pos=Vec3::new(post.x as f32+0.5,post.y as f32,post.z as f32+0.5);
        let mut m=Mob::new(kind,pos,morador_seed(seed,post));m.mansion_post=Some(post);
        let r=snapshot_morador(&m).unwrap();let mut state=StructureState::default();state.delivered.insert(post);
        let restored=restaurar_morador(seed,r,&state).unwrap();assert_eq!(restored.home_center,Some(owner.center));
        assert_eq!(snapshot_morador(&restored),Some(r));
        assert!(restaurar_morador(seed,MoradorSalvo{kind:MobKind::Evoker,..r},&state).is_none());
        assert!(restaurar_morador(seed,MoradorSalvo{id:r.id^2,..r},&state).is_none());
        state.delivered.remove(&post);assert!(restaurar_morador(seed,r,&state).is_none());
        let bad=IVec3::new(i32::MIN,post.y,post.z);state.delivered.insert(bad);
        assert!(restaurar_morador(seed,MoradorSalvo{post:bad,id:(morador_seed(seed,bad)&!(1<<63))|1,..r},&state).is_none());
        println!("MNS1_OWNER_EXACT_OK wrong_nearby=1 unique_owner=1 kind_refused=1 id_refused=1 undelivered_refused=1 outside_refused=1");
    }

    #[test]
    fn ativacao_varre_duas_mansoes_naturais_sem_ocultar_postos() {
        use std::collections::HashSet;
        let seed=1000;
        let post=IVec3::new(98,144,54);
        let second=plan_for_morador(seed,post,MobKind::Vindicator).unwrap();
        let first=plan_near(seed,post.x,post.z).unwrap();
        assert_ne!(first.center,second.center);
        assert!(!first.vindicators.contains(&post)&&second.vindicators.contains(&post));
        // Choose the midpoint; both natural sites have posts within the
        // unchanged 64-block sphere. The old search returns just one plan.
        let player=Vec3::new((first.center.x+second.center.x) as f32*0.5,
            (first.center.y+second.center.y) as f32*0.5+6.,
            (first.center.z+second.center.z) as f32*0.5);
        let near=|p:IVec3| (Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)-player).length()<=64.;
        let mut expected_posts=HashMap::new();let mut expected_chests=HashSet::new();
        let mut chunks=HashSet::new();
        for plan in [&first,&second]{
            let posts=plan.evokers.iter().map(|p|(MobKind::Evoker,*p))
                .chain(plan.vindicators.iter().map(|p|(MobKind::Vindicator,*p)));
            let mut count=0;
            for (kind,p) in posts {
                chunks.insert(ChunkPos::from_world(p.x,p.z));
                if near(p){assert!(expected_posts.insert(p,(kind,plan.center)).is_none());count+=1;}
            }
            assert!(count>0,"both real plans must have reachable posts");
            for &(p,_) in &plan.chests {chunks.insert(ChunkPos::from_world(p.x,p.z));if near(p){assert!(expected_chests.insert(p));}}
        }
        let legacy=plan_near(seed,player.x as i32,player.z as i32).unwrap();
        let legacy_posts=legacy.evokers.iter().chain(&legacy.vindicators).filter(|&&p|near(p)).count();
        assert_eq!((legacy_posts,expected_posts.len(),expected_chests.len()),(10,20,24),
            "old first-plan path would activate only 10 of the 20 actual posts");
        let omitted=*expected_posts.keys().min_by_key(|p|(p.x,p.y,p.z)).unwrap();
        let cold=ChunkPos::from_world(omitted.x,omitted.z);
        let mut world=World::new(seed);
        for &p in &chunks{if p!=cold{world.insert_chunk(crate::generation::generate_chunk(seed,p));}}
        let registry=ItemRegistry::new();let mut chest_map=HashMap::new();let mut mobs=Vec::new();let mut state=StructureState::default();
        let mut notifications=Vec::new();
        let counts=activate_mansion(seed,&world,&mut chest_map,&mut mobs,&mut state,&registry,player,|p|notifications.push(p));
        let ready_posts=expected_posts.keys().filter(|p|ChunkPos::from_world(p.x,p.z)!=cold).count();
        let ready_chests=expected_chests.iter().filter(|p|ChunkPos::from_world(p.x,p.z)!=cold).count();
        assert_eq!(counts,(ready_chests,ready_posts));
        assert!(!state.delivered.contains(&omitted));assert_eq!(notifications.len(),ready_chests);
        for mob in &mobs {
            let p=mob.mansion_post.unwrap();let (kind,center)=expected_posts[&p];
            assert_eq!(mob.kind,kind);assert_eq!(mob.home_center,Some(center));assert!(state.delivered.contains(&p));
            let record=snapshot_morador(mob).unwrap();assert_eq!(snapshot_morador(&restaurar_morador(seed,record,&state).unwrap()),Some(record));
        }
        world.insert_chunk(crate::generation::generate_chunk(seed,cold));
        let rest=activate_mansion(seed,&world,&mut chest_map,&mut mobs,&mut state,&registry,player,|p|notifications.push(p));
        assert_eq!(rest,(expected_chests.len()-ready_chests,expected_posts.len()-ready_posts));
        assert!(state.delivered.contains(&omitted));assert_eq!(mobs.len(),expected_posts.len());
        assert_eq!(mobs.iter().map(|m|m.id).collect::<HashSet<_>>().len(),mobs.len());
        assert_eq!(notifications.iter().copied().collect::<HashSet<_>>(),expected_chests);
        let dead=mobs.remove(0).id;
        assert_eq!(activate_mansion(seed,&world,&mut chest_map,&mut mobs,&mut state,&registry,player,|_|panic!("duplicate chest")),(0,0));
        assert!(!mobs.iter().any(|m|m.id==dead));
        // Broad phase remains small at negative coordinates, corners and
        // near the world border. Non-finite positions never touch a cache.
        for x in [-29_999_999.,-513.5,-512.,-0.1,0.,511.99,512.,29_999_999.] {
            for z in [-513.5,-0.01,0.,511.99,512.]{
                let ((x0,z0),(x1,z1))=activation_regions(Vec3::new(x,100.,z)).unwrap();
                assert!((1..=4).contains(&((x1-x0+1)*(z1-z0+1))));
            }
        }
        assert!(activation_regions(Vec3::new(f32::NAN,100.,0.)).is_none());
        println!("MANSION_ACTIVATION_TWO_NATIVE_OK plans=2 legacy_posts={legacy_posts} posts={} chests={} cold_pending=1 restored=1 no_duplicate=1 max_regions=4",expected_posts.len(),expected_chests.len());
    }

    #[test]
    fn plano_tem_tres_andares_salas_baus_e_moradores() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first_mansion(seed);
            assert!(count(&plan, DARK_OAK_PLANKS) > 3000, "seed {seed}: tábuas");
            assert!(count(&plan, DARK_OAK_LOG) > 500, "seed {seed}: troncos");
            assert!(count(&plan, COBBLESTONE) > 300, "seed {seed}: fundação");
            assert!(count(&plan, BOOKSHELF) > 60, "seed {seed}: estantes");
            assert!(count(&plan, GLASS) > 40, "seed {seed}: janelas");
            let stairs: usize = (0..4).map(|f| count(&plan, dark_oak_stairs(f))).sum();
            assert!(stairs >= 30, "seed {seed}: escadas {stairs}");
            assert_eq!(plan.rooms.len(), 12, "seed {seed}: 12 salas");
            for kind in [
                RoomKind::Library,
                RoomKind::Dining,
                RoomKind::Bedroom,
                RoomKind::Storage,
                RoomKind::Altar,
            ] {
                assert!(
                    plan.rooms.iter().any(|(k, _)| *k == kind),
                    "seed {seed}: falta {}",
                    kind.name()
                );
            }
            // Altar no último andar (centro da sala 10 acima do piso).
            let altar = plan.rooms.iter().find(|(k, _)| *k == RoomKind::Altar).unwrap();
            assert_eq!(altar.1.y, plan.center.y + 10);
            assert!(plan.chests.len() >= 8, "seed {seed}: baús {}", plan.chests.len());
            assert_eq!(count(&plan, CHEST), plan.chests.len());
            assert_eq!(plan.chests.iter().filter(|(_, t)| *t).count(), 1);
            assert_eq!(plan.evokers.len(), 2, "seed {seed}: evocadores");
            assert!(plan.vindicators.len() >= 6, "seed {seed}: vindicadores {}", plan.vindicators.len());
            // Custo limitado e pegada contida.
            assert!(plan.placements.len() < 45_000, "seed {seed}: {}", plan.placements.len());
            for (p, _) in &plan.placements {
                assert!((p.x - plan.center.x).abs() <= RADIUS);
                assert!((p.z - plan.center.z).abs() <= RADIUS);
                assert!(p.y <= plan.center.y + 21);
            }
            // Floresta escura de verdade sob o centro.
            assert_eq!(
                biome_at(seed, plan.center.x, plan.center.z),
                Biome::DarkForest,
                "seed {seed}: centro fora da floresta escura"
            );
        }
    }

    #[test]
    fn relatorio_numeros_seed42() {
        let (region, plan) = first_mansion(42);
        eprintln!(
            "MANSAO seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} facing={} placements={} tabuas={} troncos={} pedregulho={} estantes={} vidro={} baus={} evocadores={:?} vindicadores={} salas={:?}",
            plan.center.x, plan.center.y, plan.center.z, plan.center.y - 64,
            plan.facing, plan.placements.len(), count(&plan, DARK_OAK_PLANKS),
            count(&plan, DARK_OAK_LOG), count(&plan, COBBLESTONE),
            count(&plan, BOOKSHELF), count(&plan, GLASS), plan.chests.len(),
            plan.evokers, plan.vindicators.len(),
            plan.rooms.iter().map(|(k, _)| k.name()).collect::<Vec<_>>(),
        );
        for seed in [1u64, 42, 20261223] {
            let mut found = Vec::new();
            for rz in -10..=10 {
                for rx in -10..=10 {
                    if let Some((c, _)) = mansion_center(seed, (rx, rz)) {
                        found.push((c.x, c.z));
                    }
                }
            }
            let nearest = found.iter().min_by_key(|(x, z)| x * x + z * z);
            eprintln!("MANSAO seed={seed} regioes_com={}/441 mais_perto_origem={nearest:?}", found.len());
            // Tela de teste: mansão mais perto da origem na seed 1.
            if seed == 1 {
                if let Some(&(nx, nz)) = nearest {
                    if let Some(plan) = mansion_plan(seed, region_of(nx, nz)) {
                        eprintln!(
                            "MANSAO_TELA seed=1 centro=({},{},{}) exibido_y={} facing={} evocadores={:?} baus={}",
                            plan.center.x, plan.center.y, plan.center.z,
                            plan.center.y - 64, plan.facing, plan.evokers, plan.chests.len(),
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn plano_deterministico_por_seed() {
        let (region, a) = first_mansion(7);
        let b = mansion_plan(7, region).unwrap();
        assert_eq!(a.center, b.center);
        assert_eq!(a.placements, b.placements);
        assert_eq!(a.chests, b.chests);
        assert_eq!(a.evokers, b.evokers);
        assert_eq!(a.vindicators, b.vindicators);
    }

    #[test]
    fn geracao_normal_carimba_mansao_no_chunk() {
        let (_, plan) = first_mansion(42);
        let pos = ChunkPos::from_world(plan.center.x, plan.center.z);
        let chunk = crate::generation::generate_chunk(42, pos);
        let (ox, oz) = pos.origin();
        let mut stamped = 0;
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if crate::chunk::Chunk::in_bounds(lx, p.y, lz) {
                assert_eq!(chunk.get(lx, p.y, lz), *id, "diverge em {p:?}");
                stamped += 1;
            }
        }
        assert!(stamped > 1000, "carimbo pequeno: {stamped}");
    }

    #[test]
    fn blocos_novos_registrados() {
        let registry = BlockRegistry::new();
        for id in [DARK_OAK_PLANKS, dark_oak_stairs(0), dark_oak_slab(0), dark_oak_slab(2)] {
            let def = registry.get(id);
            assert!(def.solid && def.breakable, "{} não sólido", def.name);
            assert!(def.drop.is_some(), "{} sem drop", def.name);
        }
        // Registro vai até as estruturas menores (1600s), depois da mansão.
        assert_eq!(registry.len(), if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // cerco ate 3600 (fauna 3500) // até 3003 (betula; cobre até 2982)
        // Tiles só no fim: 991 até o monumento + 12 das estruturas
        // menores (991..=1002) + 6 da mansão (1003..=1008: tábuas,
        // totem, 3 folhas de entidade, presas) = 1009.
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258) // +46 arqueologia (1044..=1089) +9 mobs restantes (1090..=1098) +45 ferraria (1099..=1143) +28 vela/corda (1144..=1171) +16 jardim palido (1172..=1187) +5 fortalezas (1188..=1192) +11 tartaruga (1193..=1203)
        assert_eq!(crate::texture::TILE_DARK_OAK_PLANKS_MANSION, crate::texture::TILE_MINOR_LAST + 1);
        assert_eq!(crate::texture::TILE_MANSION_LAST, (1008+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    }

    #[test]
    fn ativacao_entrega_baus_e_moradores_uma_vez() {
        let (_, plan) = first_mansion(42);
        let mut world = World::new(42);
        for dz in -3..=3 {
            for dx in -3..=3 {
                let pos = ChunkPos::from_world(
                    plan.center.x + dx * CHUNK_SIZE,
                    plan.center.z + dz * CHUNK_SIZE,
                );
                world.insert_chunk(crate::generation::generate_chunk(42, pos));
            }
        }
        let registry = ItemRegistry::new();
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut mobs = Vec::new();
        let mut state = StructureState::default();
        let player = Vec3::new(
            plan.center.x as f32,
            plan.center.y as f32 + 6.0,
            plan.center.z as f32,
        );
        let (delivered, spawned) = activate_mansion(
            42, &world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {},
        );
        assert_eq!(delivered, plan.chests.len());
        assert_eq!(spawned, plan.evokers.len() + plan.vindicators.len());
        assert_eq!(mobs.iter().filter(|m| m.kind == MobKind::Evoker).count(), 2);
        assert!(mobs.iter().filter(|m| m.kind == MobKind::Vindicator).count() >= 6);
        for (pos, _) in &plan.chests {
            let entry = chests.get(pos).expect("baú sem saque");
            assert!(entry.slots.iter().flatten().count() >= 3, "baú {pos:?} pobre");
        }
        // Segunda ativação não duplica saque nem moradores.
        let (again_chests, again_mobs) = activate_mansion(
            42, &world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {},
        );
        assert_eq!((again_chests, again_mobs), (0, 0));
    }

    fn arena() -> World {
        let mut world = World::new(1);
        for cz in 0..2 {
            for cx in 0..2 {
                world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(cx, cz)));
            }
        }
        for z in 0..32 {
            for x in 0..32 {
                world.set_block_quiet(IVec3::new(x, 100, z), COBBLESTONE);
            }
        }
        world
    }

    #[cfg(feature="visual-evoker-vex-astra")]
    #[test]
    fn evocador_restaurado_nao_repete_magia(){
        let seed=42;
        let (_,plan)=first_mansion(seed);
        let post=plan.evokers[0];
        let mut state=StructureState::default();
        state.delivered.insert(post);
        let pos=Vec3::new(post.x as f32+0.5,post.y as f32,post.z as f32+0.5);
        let mut m=Mob::new(MobKind::Evoker,pos,morador_seed(seed,post));
        m.mansion_post=Some(post);
        m.spell_fx=Some((0.0,true));
        let saved=snapshot_morador(&m).unwrap();
        let loaded=restaurar_morador(seed,saved,&state).unwrap();
        assert_eq!(snapshot_morador(&loaded),Some(saved));
        assert!(loaded.spell_fx.is_none());
    }

    #[test]
    fn evocador_invoca_vexes_presas_e_dropa_totem() {
        let world = arena();
        let player = Vec3::new(16.5, 101.0, 26.5);
        let mut mobs = vec![Mob::new(MobKind::Evoker, Vec3::new(16.5, 101.0, 14.5), 77)];
        let mut summoned = 0usize;
        let mut fangs_seen = 0usize;
        let mut damage = 0.0f32;
        for _ in 0..400 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
            summoned += out.summoned_mobs.len();
            fangs_seen += out.evoker_fangs.len();
            damage += out.player_damage;
            mobs.extend(out.summoned_mobs.iter().copied());
        }
        assert!(summoned >= 3, "vexes invocados: {summoned}");
        assert!(fangs_seen > 0, "presas nunca conjuradas");
        assert!(damage > 0.0, "nem presa nem vex mordeu");
        // Drop garantido do totem + XP do clássico.
        let registry = ItemRegistry::new();
        let mut evoker = Mob::new(MobKind::Evoker, player, 78);
        let (loot, xp) = evoker.death_loot_all(&registry);
        assert_eq!(
            loot.iter().filter(|s| s.item == crate::item::ITEM_TOTEM).map(|s| s.count).sum::<u8>(),
            1,
            "totem não dropou: {loot:?}"
        );
        assert_eq!(xp, 10);
    }

    #[test]
    fn vindicador_bate_de_machado_e_vex_atravessa_parede() {
        let mut world = arena();
        // Parede entre o vex e o jogador: ele atravessa voando.
        for y in 101..106 {
            for x in 0..32 {
                world.set_block_quiet(IVec3::new(x, y, 20), COBBLESTONE);
            }
        }
        let player = Vec3::new(16.5, 101.0, 26.5);
        let mut mobs = vec![
            Mob::new(MobKind::Vindicator, Vec3::new(16.5, 101.0, 25.0), 88),
            Mob::new(MobKind::Vex, Vec3::new(16.5, 102.0, 14.5), 89),
        ];
        let mut damage = 0.0f32;
        for _ in 0..200 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
            damage += out.player_damage;
        }
        assert!(damage >= 13.0, "machado não bateu: {damage}");
        let vex = mobs.iter().find(|m| m.kind == MobKind::Vex).expect("vex sumiu");
        assert!(vex.pos.z > 20.0, "vex não atravessou a parede: {:?}", vex.pos);
    }

    #[test]
    fn totem_salva_da_morte_na_mao_secundaria_e_principal() {
        let registry = ItemRegistry::new();
        let totem = ItemStack::new(&registry, crate::item::ITEM_TOTEM, 1);
        // Mão secundária.
        let mut state = crate::survival::SurvivalState::new();
        state.set_offhand(Some(totem), &registry).unwrap();
        state.health = 5.0;
        assert!(!state.damage(50.0), "totem não salvou");
        assert_eq!(state.health, 1.0);
        assert!(state.offhand().is_none(), "totem não foi consumido");
        assert!(state.effects.has(crate::alchemy::EffectKind::Regeneration));
        // Sem totem, o próximo golpe mata.
        assert!(state.damage(50.0));
        // Mão principal (slot selecionado).
        let mut state = crate::survival::SurvivalState::new();
        let slot = state.inventory.selected;
        state.inventory.slots[slot] = Some(totem);
        state.health = 2.0;
        assert!(!state.damage(50.0));
        assert!(state.inventory.slots[slot].is_none());
    }

    #[test]
    fn saque_deterministico_e_nao_vazio() {
        let registry = ItemRegistry::new();
        let pos = IVec3::new(100, 80, -50);
        for treasure in [false, true] {
            let loot = chest_loot(42, pos, treasure, &registry);
            assert!(loot.len() >= 3);
            assert!(loot.iter().all(|s| s.count > 0));
            let again = chest_loot(42, pos, treasure, &registry);
            assert_eq!(
                loot.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>(),
                again.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>()
            );
        }
    }
}
