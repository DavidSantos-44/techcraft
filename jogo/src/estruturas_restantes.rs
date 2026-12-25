//! Estruturas vanilla restantes determinísticas por seed (código
//! próprio, sem assets), no desenho clássico do Java 1.21.1:
//!
//! - **Iglu**: cúpula de neve com túnel de entrada, cama, fornalha,
//!   mesa de trabalho e tapete vermelho; metade dos iglus tem o
//!   **porão secreto** (escada de mão descendo a uma sala de tijolos
//!   de pedra com duas celas de grades — aldeão e zumbi aldeão —,
//!   suporte de poções, caldeirão e baú com maçã dourada e poção
//!   arremessável de fraqueza, o kit de cura do clássico).
//! - **Ruínas oceânicas**: ruína quente de arenito ou fria de
//!   tijolos de pedra (musgosos/lascados) no fundo do mar, colunas
//!   quebradas, cascalho, baú de saque e afogados de guarda.
//! - **Fóssil**: esqueleto subterrâneo de blocos de osso com minério
//!   de carvão (variante profunda com diamante), sob deserto/mata.
//!
//! Templo do deserto e naufrágio já existiam em `structures.rs` e
//! foram elevados lá à fidelidade do clássico (4 baús na câmara do
//! tesouro; baús de mapa/tesouro/suprimentos no navio) — este módulo
//! guarda os blocos novos das cinco estruturas e as três que faltavam.
//!
//! Posição por região de 256 blocos com hash de seed (como as
//! estruturas menores): candidato só vira estrutura no bioma/terreno
//! certos, com busca local determinística para biomas estreitos
//! (taiga nevada/oceano). IDs de bloco a partir de 1800 (1200s
//! cavernas, 1300s bastião, 1400s monumento, 1500s mansão, 1600s
//! estruturas menores; 1700s mobs novos/jardim palido); itens a
//! partir de 1800 em `item.rs`; tiles no fim do atlas (1009
//! camadas) em `texture.rs`, sem deslocar índice antigo.
//!
//! Custo limitado: plano em cache pequeno, cada estrutura < ~2.500
//! voxels, montada só para chunk que cruza a pegada. Baús e mobs
//! residentes entram uma única vez via `StructureState` (mesma regra
//! das estruturas menores): quem morreu/esvaziou não renasce/reenche.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{biome_at, Biome};
use crate::block::{
    bed_block, ladder_block, BlockId, AIR, BREWING_STAND, CAULDRON_WATER, CHEST, COAL_ORE,
    CRAFTING_TABLE, DIAMOND_ORE, FURNACE, GRAVEL, MOSSY_COBBLESTONE, SAND, SANDSTONE,
    SNOW_BLOCK, STONE_BRICKS, TORCH, WATER,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::estruturas_menores::IRON_BARS;
use crate::generation::{terrain_height, SEA_LEVEL};
use crate::item::{ItemRegistry, ItemStack};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

pub const CHISELED_SANDSTONE: BlockId = BlockId(1800);
pub const CUT_SANDSTONE: BlockId = BlockId(1801);
pub const SMOOTH_SANDSTONE: BlockId = BlockId(1802);
pub const PACKED_ICE: BlockId = BlockId(1803);
pub const RED_CARPET: BlockId = BlockId(1804);
pub const BONE_BLOCK: BlockId = BlockId(1805);
pub const CRACKED_STONE_BRICKS: BlockId = BlockId(1806);
pub const ORANGE_TERRACOTTA: BlockId = BlockId(1807);
pub const BLUE_TERRACOTTA: BlockId = BlockId(1808);
pub const LAST: BlockId = BLUE_TERRACOTTA;

pub fn is_restante_block(id: BlockId) -> bool {
    (CHISELED_SANDSTONE.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        CHISELED_SANDSTONE => "chiseled_sandstone",
        CUT_SANDSTONE => "cut_sandstone",
        SMOOTH_SANDSTONE => "smooth_sandstone",
        PACKED_ICE => "packed_ice",
        RED_CARPET => "red_carpet",
        BONE_BLOCK => "bone_block",
        CRACKED_STONE_BRICKS => "cracked_stone_bricks",
        ORANGE_TERRACOTTA => "orange_terracotta",
        BLUE_TERRACOTTA => "blue_terracotta",
        _ => return None,
    })
}

pub const REGION_SIZE: i32 = 256;
/// Meia-pegada máxima a partir do centro; pré-checagem de chunk.
pub const RADIUS: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RestanteKind {
    Igloo,
    OceanRuin,
    Fossil,
}

impl RestanteKind {
    pub const ALL: [RestanteKind; 3] = [
        RestanteKind::Igloo,
        RestanteKind::OceanRuin,
        RestanteKind::Fossil,
    ];
    pub fn name(self) -> &'static str {
        match self {
            RestanteKind::Igloo => "IGLU",
            RestanteKind::OceanRuin => "RUINAS OCEANICAS",
            RestanteKind::Fossil => "FOSSIL",
        }
    }
    fn salt(self) -> u64 {
        match self {
            RestanteKind::Igloo => 0x1610_0000,
            RestanteKind::OceanRuin => 0x0CEA_0000,
            RestanteKind::Fossil => 0xF055_1100,
        }
    }
    /// Chance de a região tentar (bioma/terreno filtram o resto).
    fn try_pct(self) -> u64 {
        match self {
            RestanteKind::Igloo => 70,
            RestanteKind::OceanRuin => 30,
            RestanteKind::Fossil => 60,
        }
    }
}

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    crate::structures::hash_region(seed, region, salt)
}

pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

/// RNG determinístico do plano (SplitMix64, mesmo das menores).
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
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u64) as i32
    }
}

/// Centro candidato da região (sem checar bioma) + orientação
/// (0=N,1=S,2=E,3=W, convenção de facing; frente local = -Z).
fn candidate(seed: u64, region: (i32, i32), kind: RestanteKind) -> (i32, i32, u8) {
    let h = hash_region(seed, region, kind.salt());
    let margin = RADIUS + 6;
    let span = REGION_SIZE - 2 * margin;
    let cx = region.0 * REGION_SIZE + margin + (h % span as u64) as i32;
    let cz = region.1 * REGION_SIZE + margin + ((h >> 24) % span as u64) as i32;
    (cx, cz, ((h >> 48) % 4) as u8)
}

/// Raio de busca local do centro a partir do candidato. Taiga nevada
/// e oceano são biomas de faixa: sem procurar ao redor, o candidato
/// quase nunca cai dentro e a estrutura some do mundo (mesma lição
/// da selva/praia nas estruturas menores).
fn search_radius(kind: RestanteKind) -> i32 {
    match kind {
        RestanteKind::Igloo | RestanteKind::OceanRuin => 64,
        RestanteKind::Fossil => 48,
    }
}

/// Centro válido da estrutura nesta região, se houver: chance da
/// região + bioma/terreno certos. Procura em grade determinística ao
/// redor do candidato (primeiro ponto válido, do mais perto p/ o
/// mais longe); o plano fica em cache por região, então a busca paga
/// uma vez só. Para o fóssil, o Y do centro é a profundidade do
/// esqueleto, não a superfície.
pub fn restante_center(seed: u64, region: (i32, i32), kind: RestanteKind) -> Option<(IVec3, u8)> {
    if hash_region(seed, region, kind.salt() ^ 0x01) % 100 >= kind.try_pct() {
        return None;
    }
    let (cx0, cz0, facing) = candidate(seed, region, kind);
    let r = search_radius(kind);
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
        if let Some(center) = center_at(seed, region, cx, cz, kind) {
            return Some((center, facing));
        }
    }
    None
}

/// O ponto serve de centro p/ esta estrutura? (bioma/terreno)
fn center_at(seed: u64, region: (i32, i32), cx: i32, cz: i32, kind: RestanteKind) -> Option<IVec3> {
    let h = terrain_height(seed, cx, cz);
    let biome = biome_at(seed, cx, cz);
    let slope_ok = |max_diff: i32, r: i32| {
        [(-r, -r), (r, -r), (-r, r), (r, r), (0, -r), (0, r), (-r, 0), (r, 0)]
            .iter()
            .all(|(dx, dz)| (terrain_height(seed, cx + dx, cz + dz) - h).abs() <= max_diff)
    };
    match kind {
        // Iglu clássico: planície/taiga nevada (aqui, taiga nevada).
        RestanteKind::Igloo => {
            (biome == Biome::SnowyTaiga && h > SEA_LEVEL + 1 && slope_ok(4, 5))
                .then_some(IVec3::new(cx, h, cz))
        }
        // Ruína no fundo do oceano: fundo submerso sem ser abismo,
        // vizinhança também submersa (a ruína não nasce na praia).
        RestanteKind::OceanRuin => {
            let ok = matches!(biome, Biome::Ocean | Biome::DeepOcean)
                && (SEA_LEVEL - 26..=SEA_LEVEL - 5).contains(&h)
                && slope_ok(7, 6)
                && [(-6, 0), (6, 0), (0, -6), (0, 6)]
                    .iter()
                    .all(|(dx, dz)| terrain_height(seed, cx + dx, cz + dz) < SEA_LEVEL - 2);
            ok.then_some(IVec3::new(cx, h, cz))
        }
        // Fóssil subterrâneo sob deserto (clássico) ou mata/floresta
        // (papel do pântano, que não existe como bioma aqui).
        RestanteKind::Fossil => {
            if !matches!(biome, Biome::Desert | Biome::Forest | Biome::DarkForest)
                || h <= SEA_LEVEL + 1
            {
                return None;
            }
            // Profundidade sorteada por região: exibido -36..-12
            // (interno 28..52), faixa profunda do clássico.
            let depth = 28 + (hash_region(seed, region, kind.salt() ^ 0xDE9) % 25) as i32;
            Some(IVec3::new(cx, depth, cz))
        }
    }
}

/// Plano de blocos da estrutura (coordenadas de mundo) + conteúdo.
#[derive(Clone, Debug)]
pub struct RestantePlan {
    pub kind: RestanteKind,
    pub center: IVec3,
    pub facing: u8,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<IVec3>,
    /// Mobs residentes (nascem uma vez na ativação).
    pub mobs: Vec<(MobKind, IVec3)>,
    /// Iglu com porão secreto (metade deles, como no clássico).
    pub basement: bool,
    /// Ruína quente (arenito) x fria (tijolos de pedra).
    pub warm: bool,
}

/// Construtor com prioridade: enchimento nunca apaga parede/baú já
/// colocados; abertura (ar/água) vence parede, mas não o conteúdo.
struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    center: IVec3,
    facing: u8,
    chests: Vec<IVec3>,
    mobs: Vec<(MobKind, IVec3)>,
}

impl Builder {
    /// Local (dx, dy, dz), frente = -Z local, girado p/ a orientação.
    /// dy é acima do centro (0 = nível do centro).
    fn world(&self, dx: i32, dy: i32, dz: i32) -> IVec3 {
        let (rx, rz) = match self.facing {
            0 => (dx, dz),
            1 => (-dx, -dz),
            2 => (-dz, dx),
            _ => (dz, -dx),
        };
        IVec3::new(self.center.x + rx, self.center.y + dy, self.center.z + rz)
    }
    /// Direção local (dx,dz) unitária -> código de facing
    /// (0=N/-Z,1=S/+Z,2=E/+X,3=W/-X; cama/escada de mão).
    fn dir_code(&self, dx: i32, dz: i32) -> u8 {
        let a = self.world(0, 0, 0);
        let b = self.world(dx, 0, dz);
        match (b.x - a.x, b.z - a.z) {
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
    fn fill(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, prio: u8, block: BlockId) {
        for dz in z0..=z1 {
            for dx in x0..=x1 {
                for dy in y0..=y1 {
                    self.put(dx, dy, dz, prio, block);
                }
            }
        }
    }
    fn walls(&mut self, hx: i32, hz: i32, y0: i32, y1: i32, prio: u8, block: BlockId) {
        for dx in -hx..=hx {
            for dy in y0..=y1 {
                self.put(dx, dy, -hz, prio, block);
                self.put(dx, dy, hz, prio, block);
            }
        }
        for dz in -hz..=hz {
            for dy in y0..=y1 {
                self.put(-hx, dy, dz, prio, block);
                self.put(hx, dy, dz, prio, block);
            }
        }
    }
    fn chest(&mut self, dx: i32, dy: i32, dz: i32) {
        self.put(dx, dy, dz, 9, CHEST);
        self.chests.push(self.world(dx, dy, dz));
    }
    fn mob(&mut self, kind: MobKind, dx: i32, dy: i32, dz: i32) {
        self.mobs.push((kind, self.world(dx, dy, dz)));
    }
}

/// Plano completo da estrutura da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn restante_plan(seed: u64, region: (i32, i32), kind: RestanteKind) -> Option<RestantePlan> {
    let (center, facing) = restante_center(seed, region, kind)?;
    let mut rng = Rng(hash_region(seed, region, kind.salt() ^ 0xB10C));
    let mut b = Builder {
        cells: HashMap::new(),
        center,
        facing,
        chests: Vec::new(),
        mobs: Vec::new(),
    };
    let (basement, warm) = match kind {
        RestanteKind::Igloo => (build_igloo(&mut b, &mut rng), false),
        RestanteKind::OceanRuin => (false, build_ocean_ruin(&mut b, &mut rng)),
        RestanteKind::Fossil => {
            build_fossil(&mut b, &mut rng);
            (false, false)
        }
    };
    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, block))| (pos, block)).collect();
    placements.sort_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(RestantePlan {
        kind,
        center,
        facing,
        placements,
        chests: b.chests,
        mobs: b.mobs,
        basement,
        warm,
    })
}

/// Cúpula de neve 7×7 (paredes dy=1..2, teto escalonado dy=3..4),
/// túnel de entrada na frente (-Z), interior com cama/fornalha/
/// mesa/tapete vermelho/tocha. Com porão: tapete cobre a boca do
/// poço; escada de mão desce 11 até a sala de tijolos de pedra com
/// celas de grades (aldeão | zumbi aldeão), suporte de poções,
/// caldeirão e baú do kit de cura. Devolve se tem porão.
fn build_igloo(b: &mut Builder, rng: &mut Rng) -> bool {
    // Fundação de neve/gelo compactado sob a cúpula e o túnel.
    b.fill(-4, 4, -3, 0, -8, 4, 1, SNOW_BLOCK);
    b.fill(-1, 1, 0, 0, -8, -4, 2, PACKED_ICE);
    // Paredes da cúpula com cantos cortados (pegada redonda).
    for dy in 1..=2 {
        for dx in -3i32..=3 {
            for dz in -3i32..=3 {
                if dx.abs() == 3 && dz.abs() == 3 {
                    continue;
                }
                if dx.abs() == 3 || dz.abs() == 3 {
                    b.put(dx, dy, dz, 4, SNOW_BLOCK);
                }
            }
        }
    }
    // Tetos escalonados fechando a cúpula.
    b.fill(-3, 3, 3, 3, -3, 3, 4, SNOW_BLOCK);
    b.fill(-2, 2, 4, 4, -2, 2, 4, SNOW_BLOCK);
    b.put(0, 5, 0, 4, SNOW_BLOCK);
    // Interior oco.
    b.fill(-2, 2, 1, 2, -2, 2, 3, AIR);
    // Túnel de entrada: corredor de neve 3 de largura, teto dy=3,
    // boca aberta na ponta (-Z) e passagem p/ a cúpula.
    for dz in -8i32..=-3 {
        for dy in 1..=2 {
            b.put(-1, dy, dz, 5, SNOW_BLOCK);
            b.put(1, dy, dz, 5, SNOW_BLOCK);
        }
        b.put(0, 3, dz, 5, SNOW_BLOCK);
        b.put(-1, 3, dz, 5, SNOW_BLOCK);
        b.put(1, 3, dz, 5, SNOW_BLOCK);
        b.put(0, 1, dz, 6, AIR);
        b.put(0, 2, dz, 6, AIR);
    }
    b.fill(0, 0, 1, 2, -3, -3, 7, AIR); // porta da cúpula
    // Interior: cama encostada no fundo, fornalha, mesa de trabalho,
    // tapete vermelho no centro e tocha de redstone improvisada.
    let bed_dir = b.dir_code(0, 1);
    b.put(-2, 1, 1, 8, bed_block(false, bed_dir));
    b.put(-2, 1, 2, 8, bed_block(true, bed_dir));
    b.put(2, 1, 2, 8, FURNACE);
    b.put(2, 1, -2, 8, CRAFTING_TABLE);
    b.put(0, 1, 0, 8, RED_CARPET);
    b.put(0, 1, 1, 8, RED_CARPET);
    b.put(-2, 2, -2, 8, TORCH);
    // Gelo compactado decorativo nos cantos do piso.
    for (dx, dz) in [(-2, -2), (2, 0), (-2, 0)] {
        b.put(dx, 0, dz, 5, PACKED_ICE);
    }
    let basement = rng.chance(50);
    if !basement {
        return false;
    }
    // Poço sob o tapete (0,0): coluna escavada com escada de mão na
    // parede sul do poço, do piso do iglu até o porão (dy=-11).
    let ladder = ladder_block(b.dir_code(0, 1)).unwrap_or(crate::block::LADDER_SOUTH);
    for dy in -11..=0 {
        b.put(0, dy, 0, 6, AIR);
        b.put(0, dy, 1, 5, STONE_BRICKS);
        if dy < 0 {
            b.put(0, dy, 0, 7, ladder);
        }
    }
    // Sala do porão: 9×7 de tijolos de pedra, piso dy=-12, teto
    // dy=-8, interior dy=-11..-9.
    b.fill(-4, 4, -12, -12, -3, 3, 4, STONE_BRICKS);
    b.fill(-4, 4, -8, -8, -3, 3, 4, STONE_BRICKS);
    b.walls(4, 3, -11, -9, 4, STONE_BRICKS);
    b.fill(-3, 3, -11, -9, -2, 2, 3, AIR);
    // Reabre o poço (o teto da sala o taparia) e a escada.
    for dy in -11..=0 {
        b.put(0, dy, 0, 6, AIR);
        if dy < 0 {
            b.put(0, dy, 0, 7, ladder);
        }
    }
    // Celas de grades nos fundos: aldeão à esquerda, zumbi aldeão à
    // direita, separados por parede de tijolos (como no clássico).
    for dx in -4i32..=4 {
        if dx == 0 {
            for dy in -11..=-9 {
                b.put(dx, dy, 1, 6, STONE_BRICKS);
            }
        } else {
            for dy in -11..=-9 {
                b.put(dx, dy, 1, 6, IRON_BARS);
            }
        }
    }
    b.mob(MobKind::Villager, -2, -11, 2);
    b.mob(MobKind::ZombieVillager, 2, -11, 2);
    // Bancada do porão: suporte de poções, caldeirão com água, baú
    // do kit de cura e tochas.
    b.put(-3, -11, -2, 8, BREWING_STAND);
    b.put(-2, -11, -2, 8, CAULDRON_WATER);
    b.chest(3, -11, -2);
    b.put(-4, -10, 0, 8, TORCH);
    b.put(4, -10, 0, 8, TORCH);
    true
}

/// Ruína 9×9 no fundo do mar: paredes quebradas (sorteio por
/// célula), colunas nos cantos, arco de entrada, cascalho/areia
/// assentando, baú no centro e 2-4 afogados. Quente = arenito
/// (entalhado/cortado/liso); fria = tijolos de pedra
/// (musgosos/lascados) com gelo compactado raro. Devolve `warm`.
fn build_ocean_ruin(b: &mut Builder, rng: &mut Rng) -> bool {
    let warm = rng.chance(50);
    let wall = |rng: &mut Rng| -> BlockId {
        if warm {
            match rng.next() % 10 {
                0..=4 => SANDSTONE,
                5..=6 => CUT_SANDSTONE,
                7 => SMOOTH_SANDSTONE,
                8 => CHISELED_SANDSTONE,
                _ => SAND,
            }
        } else {
            match rng.next() % 10 {
                0..=3 => STONE_BRICKS,
                4..=6 => crate::estruturas_menores::MOSSY_STONE_BRICKS,
                7..=8 => CRACKED_STONE_BRICKS,
                _ => MOSSY_COBBLESTONE,
            }
        }
    };
    // Piso da ruína assentado no leito, com cascalho misturado.
    for dz in -4i32..=4 {
        for dx in -4i32..=4 {
            let blk = if rng.chance(25) { GRAVEL } else { wall(rng) };
            b.put(dx, 0, dz, 2, blk);
            b.put(dx, -1, dz, 1, if warm { SAND } else { GRAVEL });
        }
    }
    // Paredes quebradas: altura sorteada por célula, mais alta nos
    // cantos (colunas) e com vão de entrada na frente (-Z).
    for dx in -4i32..=4 {
        for dz in [-4i32, 4] {
            let corner = dx.abs() == 4;
            let height = if corner { rng.range(3, 5) } else { rng.range(1, 4) };
            for dy in 1..=height {
                if dz == -4 && dx == 0 && dy <= 2 {
                    continue; // entrada
                }
                if !corner && rng.chance(15) {
                    continue; // buraco na parede
                }
                let blk = wall(rng);
                b.put(dx, dy, dz, 4, blk);
            }
        }
    }
    for dz in -3i32..=3 {
        for dx in [-4i32, 4] {
            let height = rng.range(1, 4);
            for dy in 1..=height {
                if rng.chance(15) {
                    continue;
                }
                let blk = wall(rng);
                b.put(dx, dy, dz, 4, blk);
            }
        }
    }
    // Colunas internas quebradas e arco parcial sobre a entrada.
    for (dx, dz) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
        let height = rng.range(2, 4);
        for dy in 1..=height {
            let blk = wall(rng);
            b.put(dx, dy, dz, 5, blk);
        }
    }
    for dx in -1i32..=1 {
        let blk = wall(rng);
        b.put(dx, 4, -4, 5, blk);
    }
    // Areia/cascalho suspeito de arqueologia no piso da ruina
    // (quente = areia com ovo de farejador; fria = cascalho),
    // espalhado como no classico, meio enterrado no leito.
    let sus = crate::arqueologia::suspicious(
        if warm {
            crate::arqueologia::LootContext::OceanWarm
        } else {
            crate::arqueologia::LootContext::OceanCold
        },
        0,
    );
    for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3), (-1, 3), (2, -3)] {
        b.put(dx, 0, dz, 6, sus);
    }
    for (dx, dz) in [(-4, 1), (4, -1), (1, 4)] {
        b.put(dx, 0, dz, 6, sus);
    }
    // Interior inundado (água, não bolha de ar) e baú no centro,
    // sobre pedestal do material da ruína.
    b.fill(-3, 3, 1, 5, -3, 3, 3, WATER);
    let pedestal = wall(rng);
    b.put(0, 1, 0, 6, pedestal);
    b.chest(0, 2, 0);
    // Segundo baú raro num canto (cluster do clássico).
    if rng.chance(35) {
        b.chest(-3, 1, 3);
    }
    // Escombros ao redor: blocos caídos e cascalho.
    for _ in 0..10 {
        let dx = rng.range(-6, 6);
        let dz = rng.range(-6, 6);
        if dx.abs() <= 4 && dz.abs() <= 4 {
            continue;
        }
        let blk = if rng.chance(40) { GRAVEL } else { wall(rng) };
        b.put(dx, 0, dz, 3, blk);
    }
    // Afogados de guarda dentro da ruína.
    let drowned = rng.range(2, 4);
    for i in 0..drowned {
        let (dx, dz) = [(-2, 0), (2, 0), (0, -2), (0, 2)][i as usize];
        b.mob(MobKind::Drowned, dx, 2, dz);
    }
    warm
}

/// Esqueleto subterrâneo: coluna de ossos ao longo do eixo local X,
/// costelas em arco dos dois lados, crânio numa ponta e cauda
/// afinando na outra; minério de carvão misturado e, na variante
/// profunda (centro baixo), diamante raro — como no clássico.
fn build_fossil(b: &mut Builder, rng: &mut Rng) {
    let bone = |rng: &mut Rng, deep: bool| -> BlockId {
        match rng.next() % 100 {
            0..=69 => BONE_BLOCK,
            70..=94 => COAL_ORE,
            _ if deep => DIAMOND_ORE,
            _ => COAL_ORE,
        }
    };
    let deep = b.center.y <= 36;
    // Coluna vertebral: 11 blocos com leve arco vertical.
    for dx in -5i32..=5 {
        let dy = if dx.abs() <= 2 { 1 } else { 0 };
        let blk = bone(rng, deep);
        b.put(dx, dy, 0, 5, blk);
        if dx.abs() <= 3 && rng.chance(50) {
            let blk = bone(rng, deep);
            b.put(dx, dy + 1, 0, 5, blk);
        }
    }
    // Costelas: pares em arco a cada 2 blocos da coluna.
    for dx in [-4i32, -2, 0, 2, 4] {
        for side in [-1i32, 1] {
            for step in 1..=3 {
                let dy = match step {
                    1 => 1,
                    2 => 1,
                    _ => 0,
                };
                if rng.chance(15) {
                    continue; // costela quebrada
                }
                let blk = bone(rng, deep);
                b.put(dx, dy, side * step, 5, blk);
            }
        }
    }
    // Crânio na ponta +X: bloco maior 2×2 com mandíbula.
    for dy in 0..=1 {
        for dz in -1i32..=1 {
            let blk = bone(rng, deep);
            b.put(6, dy, dz, 6, blk);
        }
    }
    let blk = bone(rng, deep);
    b.put(7, 0, 0, 6, blk);
    // Cauda afinando na ponta -X.
    for (dx, dy) in [(-6, 0), (-7, 0), (-8, -1)] {
        let blk = bone(rng, deep);
        b.put(dx, dy, 0, 5, blk);
    }
    // Ossos soltos ao redor, enterrados na pedra.
    for _ in 0..6 {
        let dx = rng.range(-7, 7);
        let dz = rng.range(-4, 4);
        let dy = rng.range(-1, 1);
        let blk = bone(rng, deep);
        b.put(dx, dy, dz, 4, blk);
    }
}

type PlanCache = HashMap<(u64, (i32, i32), RestanteKind), Option<Arc<RestantePlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32), kind: RestanteKind) -> Option<Arc<RestantePlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region, kind)) {
        return plan.clone();
    }
    let plan = restante_plan(seed, region, kind).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert((seed, region, kind), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<RestantePlan>> {
    let (ox, oz) = pos.origin();
    // Margem inclui a busca local: o centro pode estar até 64
    // blocos longe do candidato da região vizinha.
    let margin = RADIUS + 64;
    let (rx0, rz0) = region_of(ox - margin, oz - margin);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + margin, oz + CHUNK_SIZE + margin);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            for kind in RestanteKind::ALL {
                let (cx, cz, _) = candidate(seed, (rx, rz), kind);
                let dx = (cx - (ox + CHUNK_SIZE / 2)).abs();
                let dz = (cz - (oz + CHUNK_SIZE / 2)).abs();
                let reach = RADIUS + CHUNK_SIZE + search_radius(kind);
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

/// Saque determinístico do baú de cada estrutura restante.
pub fn chest_loot(seed: u64, kind: RestanteKind, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    use crate::item::*;
    let h = hash_region(seed, (pos.x, pos.z), kind.salt() ^ (pos.y as u64) ^ 0x1007);
    let mut rng = Rng(h);
    let stack = |item: ItemId, count: u8| ItemStack::new(registry, item, count);
    match kind {
        // Kit de cura do porão: maçã dourada + poção arremessável de
        // fraqueza garantidas (o suporte de poções é decorativo; a
        // poção vem no baú para ser pegável sem inventário próprio).
        RestanteKind::Igloo => vec![
            stack(ITEM_GOLDEN_APPLE, 1),
            stack(
                crate::alchemy::PotionSpec {
                    kind: crate::alchemy::PotionKind::Effect(crate::alchemy::EffectKind::Weakness),
                    variant: crate::alchemy::PotionVariant::Base,
                    splash: true,
                }
                .item_id(),
                1,
            ),
            stack(ITEM_BREAD, 1 + (rng.next() % 3) as u8),
            stack(ITEM_COAL, 2 + (rng.next() % 4) as u8),
        ],
        // Baú das ruínas: comida do mar, carvão, ouro/ferro e
        // tesouros raros do clássico (coração do mar, concha).
        RestanteKind::OceanRuin => {
            let mut loot = vec![
                stack(ITEM_COAL, 2 + (rng.next() % 5) as u8),
                stack(ITEM_WHEAT, 2 + (rng.next() % 4) as u8),
                stack(ITEM_GOLD_NUGGET, 2 + (rng.next() % 5) as u8),
                stack(ITEM_EMERALD, 1 + (rng.next() % 2) as u8),
            ];
            if rng.chance(45) {
                loot.push(stack(ITEM_FISHING_ROD, 1));
            }
            if rng.chance(35) {
                loot.push(stack(ITEM_NAUTILUS_SHELL, 1));
            }
            if rng.chance(25) {
                loot.push(stack(ITEM_HEART_OF_THE_SEA, 1));
            }
            if rng.chance(20) {
                loot.push(stack(ITEM_GOLDEN_APPLE, 1));
            }
            loot
        }
        // Fóssil não tem baú; loot vazio por segurança.
        RestanteKind::Fossil => Vec::new(),
    }
}

/// Contadores de uma ativação (para teste/log).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activation {
    pub chests: usize,
    pub mobs: usize,
}

/// Entrega saque/mobs das estruturas restantes perto do jogador,
/// uma única vez cada (marcadores no `StructureState`). Baú
/// quebrado antes de abrir marca como entregue; chunk não carregado
/// não marca. O aldeão do porão nasce com dados de aldeão (sem
/// profissão) ancorados no iglu, para persistir no save como os da
/// vila; afogado/zumbi aldeão seguem a regra dos residentes das
/// estruturas menores (não persistem; o marcador evita renascer).
pub fn activate_restantes(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    mobs: &mut Vec<Mob>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_pos: Vec3,
    mut chest_changed: impl FnMut(IVec3),
) -> Activation {
    let (rx, rz) = region_of(player_pos.x as i32, player_pos.z as i32);
    let mut done = Activation::default();
    for dz in -1..=1 {
        for dx in -1..=1 {
            for kind in RestanteKind::ALL {
                let (cx, cz, _) = candidate(seed, (rx + dx, rz + dz), kind);
                let reach = RADIUS + 64 + search_radius(kind);
                if (cx - player_pos.x as i32).abs() > reach
                    || (cz - player_pos.z as i32).abs() > reach
                {
                    continue;
                }
                let Some(plan) = cached_plan(seed, (rx + dx, rz + dz), kind) else {
                    continue;
                };
                let near = |world: &World, pos: IVec3| {
                    let d = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5)
                        - player_pos;
                    d.length() <= 64.0
                        && world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_some()
                };
                for &pos in &plan.chests {
                    if state.delivered.contains(&pos) || !near(world, pos) {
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
                        done.chests += 1;
                        chest_changed(pos);
                    }
                }
                for &(mob_kind, pos) in &plan.mobs {
                    if state.delivered.contains(&pos) || !near(world, pos) {
                        continue;
                    }
                    state.delivered.insert(pos);
                    let mob_seed = hash_region(seed, (pos.x, pos.z), kind.salt() ^ 0x40B5);
                    let mut mob = Mob::new(
                        mob_kind,
                        Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5),
                        mob_seed,
                    );
                    mob.home_center = Some(plan.center);
                    if mob_kind == MobKind::Villager {
                        mob.villager = Some(crate::village::VillagerData::new(
                            None,
                            pos,
                            plan.center,
                            pos,
                            plan.center,
                        ));
                    }
                    mobs.push(mob);
                    done.mobs += 1;
                }
            }
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockRegistry;

    /// Primeira região com a estrutura varrendo a partir da origem.
    fn first(seed: u64, kind: RestanteKind) -> ((i32, i32), RestantePlan) {
        for rz in -10..=10 {
            for rx in -10..=10 {
                if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                    return ((rx, rz), (*plan).clone());
                }
            }
        }
        panic!("seed {seed} sem {kind:?} em 21x21 regiões");
    }

    fn first_basement(seed: u64) -> ((i32, i32), RestantePlan) {
        for rz in -10..=10 {
            for rx in -10..=10 {
                if let Some(plan) = cached_plan(seed, (rx, rz), RestanteKind::Igloo) {
                    if plan.basement {
                        return ((rx, rz), (*plan).clone());
                    }
                }
            }
        }
        panic!("seed {seed} sem iglu com porão em 21x21 regiões");
    }

    fn count(plan: &RestantePlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn iglu_tem_cupula_tunel_cama_e_tapete() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, RestanteKind::Igloo);
            assert!(count(&plan, SNOW_BLOCK) > 80, "seed {seed}: neve {}", count(&plan, SNOW_BLOCK));
            assert!(count(&plan, PACKED_ICE) >= 3, "seed {seed}: gelo compactado");
            assert_eq!(count(&plan, FURNACE), 1, "seed {seed}: fornalha");
            assert_eq!(count(&plan, CRAFTING_TABLE), 1, "seed {seed}: mesa");
            assert!(count(&plan, RED_CARPET) >= 2, "seed {seed}: tapete");
            let beds = plan
                .placements
                .iter()
                .filter(|(_, b)| crate::block::is_bed(*b))
                .count();
            assert_eq!(beds, 2, "seed {seed}: cama (pé+cabeceira)");
            assert!(plan.placements.len() < 2500, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn iglu_porao_tem_celas_aldeao_zumbi_e_kit_de_cura() {
        let registry = ItemRegistry::new();
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first_basement(seed);
            assert!(count(&plan, STONE_BRICKS) > 80, "seed {seed}: tijolos do porão");
            assert!(count(&plan, IRON_BARS) >= 20, "seed {seed}: grades das celas");
            assert_eq!(count(&plan, BREWING_STAND), 1, "seed {seed}: suporte de poções");
            assert_eq!(count(&plan, CAULDRON_WATER), 1, "seed {seed}: caldeirão");
            assert_eq!(plan.chests.len(), 1, "seed {seed}: baú do porão");
            let villagers = plan.mobs.iter().filter(|(k, _)| *k == MobKind::Villager).count();
            let zombies = plan
                .mobs
                .iter()
                .filter(|(k, _)| *k == MobKind::ZombieVillager)
                .count();
            assert_eq!(villagers, 1, "seed {seed}: aldeão na cela");
            assert_eq!(zombies, 1, "seed {seed}: zumbi aldeão na cela");
            // Celas separadas: aldeão e zumbi em lados opostos.
            let v = plan.mobs.iter().find(|(k, _)| *k == MobKind::Villager).unwrap().1;
            let z = plan
                .mobs
                .iter()
                .find(|(k, _)| *k == MobKind::ZombieVillager)
                .unwrap()
                .1;
            assert_ne!(v, z);
            assert_eq!(v.y, plan.center.y - 11, "seed {seed}: aldeão no porão");
            // Kit de cura garantido no baú.
            let loot = chest_loot(seed, RestanteKind::Igloo, plan.chests[0], &registry);
            assert!(
                loot.iter().any(|s| s.item == crate::item::ITEM_GOLDEN_APPLE),
                "seed {seed}: sem maçã dourada"
            );
            let weakness = crate::alchemy::PotionSpec {
                kind: crate::alchemy::PotionKind::Effect(crate::alchemy::EffectKind::Weakness),
                variant: crate::alchemy::PotionVariant::Base,
                splash: true,
            }
            .item_id();
            assert!(
                loot.iter().any(|s| s.item == weakness),
                "seed {seed}: sem poção de fraqueza"
            );
        }
    }

    #[test]
    fn ruinas_tem_bau_afogados_e_material_da_variante() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, RestanteKind::OceanRuin);
            assert!(!plan.chests.is_empty() && plan.chests.len() <= 2, "seed {seed}: baús");
            let drowned = plan.mobs.iter().filter(|(k, _)| *k == MobKind::Drowned).count();
            assert!((2..=4).contains(&drowned), "seed {seed}: afogados {drowned}");
            assert!(count(&plan, WATER) > 50, "seed {seed}: interior inundado");
            assert!(count(&plan, GRAVEL) >= 5, "seed {seed}: cascalho");
            if plan.warm {
                let sandstone = count(&plan, SANDSTONE)
                    + count(&plan, CUT_SANDSTONE)
                    + count(&plan, SMOOTH_SANDSTONE)
                    + count(&plan, CHISELED_SANDSTONE);
                assert!(sandstone > 60, "seed {seed}: arenito da ruína quente {sandstone}");
            } else {
                let bricks = count(&plan, STONE_BRICKS)
                    + count(&plan, crate::estruturas_menores::MOSSY_STONE_BRICKS)
                    + count(&plan, CRACKED_STONE_BRICKS);
                assert!(bricks > 60, "seed {seed}: tijolos da ruína fria {bricks}");
            }
            assert!(plan.center.y < SEA_LEVEL - 4, "seed {seed}: ruína submersa");
            assert!(plan.placements.len() < 2500, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn fossil_tem_ossos_carvao_e_fica_subterraneo() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, RestanteKind::Fossil);
            assert!(count(&plan, BONE_BLOCK) >= 15, "seed {seed}: ossos {}", count(&plan, BONE_BLOCK));
            assert!(count(&plan, COAL_ORE) >= 3, "seed {seed}: carvão no fóssil");
            assert!(plan.chests.is_empty() && plan.mobs.is_empty(), "seed {seed}: fóssil sem baú/mob");
            assert!(
                (28..=52).contains(&plan.center.y),
                "seed {seed}: profundidade {}",
                plan.center.y
            );
            assert!(plan.placements.len() < 500, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn planos_deterministicos_por_seed() {
        for kind in RestanteKind::ALL {
            let (region, a) = first(7, kind);
            let b = restante_plan(7, region, kind).unwrap();
            assert_eq!(a.center, b.center, "{kind:?}");
            assert_eq!(a.placements, b.placements, "{kind:?}");
            assert_eq!(a.chests, b.chests, "{kind:?}");
            assert_eq!(a.mobs, b.mobs, "{kind:?}");
            for (p, _) in &a.placements {
                assert!((p.x - a.center.x).abs() <= RADIUS, "{kind:?} fora da pegada");
                assert!((p.z - a.center.z).abs() <= RADIUS, "{kind:?} fora da pegada");
            }
        }
    }

    #[test]
    fn geracao_normal_carimba_cada_estrutura_no_chunk() {
        for kind in RestanteKind::ALL {
            let (_, plan) = first(42, kind);
            let pos = ChunkPos::from_world(plan.center.x, plan.center.z);
            let chunk = crate::generation::generate_chunk(42, pos);
            let (ox, oz) = pos.origin();
            let mut stamped = 0;
            for (p, id) in &plan.placements {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if crate::chunk::Chunk::in_bounds(lx, p.y, lz) && chunk.get(lx, p.y, lz) == *id {
                    stamped += 1;
                }
            }
            assert!(stamped > 20, "{kind:?}: carimbo pequeno {stamped}");
        }
    }

    #[test]
    fn blocos_novos_registrados_e_atlas_no_fim() {
        let registry = BlockRegistry::new();
        for id in [
            CHISELED_SANDSTONE,
            CUT_SANDSTONE,
            SMOOTH_SANDSTONE,
            PACKED_ICE,
            RED_CARPET,
            BONE_BLOCK,
            CRACKED_STONE_BRICKS,
            ORANGE_TERRACOTTA,
            BLUE_TERRACOTTA,
        ] {
            let def = registry.get(id);
            assert!(def.breakable, "{} não quebrável", def.name);
            assert!(def.drop.is_some(), "{} sem drop", def.name);
            assert!(vanilla_name(id).is_some(), "{} sem nome vanilla", def.name);
        }
        assert_eq!(registry.len(), crate::endgame::fortaleza::porta(true,true).0 as usize + 1); // cerco ate 3600 (fauna 3500) // até 3003 (betula; cobre até 2982)
        // Tiles só no fim: 1009 anteriores + 15 destas
        // (1009..=1023) + 20 dos mobs novos (1024..=1043) = 1044.
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()); // +8 faixa Cidade Ancestral QA (1251..=1258) // +46 arqueologia (1044..=1089) +9 mobs restantes (1090..=1098) +45 ferraria (1099..=1143) +28 vela/corda (1144..=1171) +16 jardim palido (1172..=1187) +5 fortalezas (1188..=1192) +11 tartaruga (1193..=1203)
        assert_eq!(crate::texture::TILE_RESTANTES_LAST, (1023+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(
            crate::texture::TILE_CHISELED_SANDSTONE,
            crate::texture::TILE_MANSION_LAST + 1
        );
    }

    #[test]
    fn saque_deterministico_e_com_itens_da_estrutura() {
        let registry = ItemRegistry::new();
        for kind in [RestanteKind::Igloo, RestanteKind::OceanRuin] {
            let (_, plan) = if kind == RestanteKind::Igloo {
                first_basement(42)
            } else {
                first(42, kind)
            };
            for &chest in &plan.chests {
                let a = chest_loot(42, kind, chest, &registry);
                let b = chest_loot(42, kind, chest, &registry);
                assert_eq!(a, b, "{kind:?}: saque não determinístico");
                assert!(!a.is_empty(), "{kind:?}: baú vazio");
                assert!(a.len() <= 27, "{kind:?}: saque maior que o baú");
            }
        }
    }

    #[test]
    fn ativacao_entrega_uma_vez_baus_e_mobs() {
        // Iglu com porão: baú do kit + aldeão + zumbi aldeão.
        let (_, plan) = first_basement(42);
        let mut world = World::new(42);
        for dz in -2..=2 {
            for dx in -2i32..=2 {
                let pos = ChunkPos::from_world(
                    plan.center.x + dx * CHUNK_SIZE,
                    plan.center.z + dz * CHUNK_SIZE,
                );
                world.insert_chunk(crate::generation::generate_chunk(42, pos));
            }
        }
        let registry = ItemRegistry::new();
        let mut chests = HashMap::new();
        let mut mobs = Vec::new();
        let mut state = StructureState::default();
        // Jogador no porão (perto do baú/celas).
        let player = Vec3::new(
            plan.center.x as f32,
            (plan.center.y - 10) as f32,
            plan.center.z as f32,
        );
        let done = activate_restantes(
            42,
            &mut world,
            &mut chests,
            &mut mobs,
            &mut state,
            &registry,
            player,
            |_| {},
        );
        assert_eq!(done.chests, 1, "baú do porão");
        assert_eq!(done.mobs, 2, "aldeão + zumbi aldeão");
        assert!(mobs.iter().any(|m| m.kind == MobKind::Villager && m.villager.is_some()));
        assert!(mobs.iter().any(|m| m.kind == MobKind::ZombieVillager));
        let again = activate_restantes(
            42,
            &mut world,
            &mut chests,
            &mut mobs,
            &mut state,
            &registry,
            player,
            |_| {},
        );
        assert_eq!(again, Activation::default(), "segunda ativação duplicou");
    }

    #[cfg(feature="qa-generic-cure-native")]
    #[test]
    fn generic_cure_native_generated_igloo_activation_save_and_no_duplicate(){
        use crate::{alchemy::EffectKind,item::{Inventory,ITEM_GOLDEN_APPLE},save::{SaveExtras,VillageSave}};
        let (_,plan)=first_basement(42);
        let reg=ItemRegistry::new();let mut world=World::new(42);
        let generate=|w:&mut World|{for dz in -2..=2{for dx in -2..=2{
            let cp=ChunkPos::from_world(plan.center.x+dx*CHUNK_SIZE,plan.center.z+dz*CHUNK_SIZE);
            if w.chunk(cp).is_none(){w.insert_chunk(crate::generation::generate_chunk(42,cp));}
        }}};
        generate(&mut world);
        let mut chests=HashMap::new();let mut mobs=Vec::new();let mut state=StructureState::default();
        let player=Vec3::new(plan.center.x as f32,(plan.center.y-10)as f32,plan.center.z as f32);
        assert_eq!(activate_restantes(42,&mut world,&mut chests,&mut mobs,&mut state,&reg,player,|_|{}).mobs,2);
        let i=mobs.iter().position(|m|m.kind==MobKind::ZombieVillager).unwrap();
        let id=mobs[i].id;assert_eq!(mobs[i].home_center,Some(plan.center));assert!(mobs[i].villager.is_none());
        let slot=chests.get_mut(&plan.chests[0]).unwrap().slots.iter_mut().find(|s|s.is_some_and(|v|v.item==ITEM_GOLDEN_APPLE)).unwrap();
        let original=slot.take().unwrap();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack{count:1,..original});
        if original.count>1{*slot=Some(ItemStack{count:original.count-1,..original});}
        mobs[i].effects.apply(EffectKind::Weakness,0,30.);
        let mut rng=0x12345u64;
        assert!(crate::resident_cure::begin_generic(&mut mobs[i],&mut inv,false,true,||{rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);rng}));
        assert!(inv.held().is_none());
        let (fu,bu,en,an)=(Default::default(),Default::default(),Default::default(),Default::default());
        let village=crate::village::VillageState::default();
        let save=|w:&World,ch:&HashMap<_,_>,m:&[Mob],st:&StructureState|crate::save::game_to_bytes_extras(w,None,&SaveExtras{furnaces:&fu,chests:ch,button_timers:&bu,enchanting:&en,anvils:&an,tech:None,village:Some(VillageSave{state:&village,mobs:m}),endgame:None,structures:Some(st),brewing:None,wither:None,beacons:None});
        let bytes=save(&world,&chests,&mobs,&state);let mut g=crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(g.village_mobs.len(),2);assert_eq!(g.structures.delivered,state.delivered);
        generate(&mut g.world);
        assert_eq!(activate_restantes(42,&mut g.world,&mut g.chests,&mut g.village_mobs,&mut g.structures,&reg,player,|_|{}),Activation::default());
        let m=g.village_mobs.iter_mut().find(|m|m.id==id).unwrap();let until=m.resident_cure.unwrap().ticks();
        for _ in 0..until{crate::resident_cure::tick(m,&g.world);}
        assert_eq!(m.kind,MobKind::Villager);assert_eq!(m.home_center,Some(plan.center));assert!(m.resident_cure.is_none());
        let bytes=save(&g.world,&g.chests,&g.village_mobs,&g.structures);let mut g=crate::save::game_from_bytes(&bytes).unwrap();
        generate(&mut g.world);
        assert_eq!(activate_restantes(42,&mut g.world,&mut g.chests,&mut g.village_mobs,&mut g.structures,&reg,player,|_|{}),Activation::default());
        assert_eq!(g.village_mobs.iter().filter(|m|m.id==id&&m.kind==MobKind::Villager).count(),1);
        println!("GENERIC_CURE_NATIVE_GENERATED_IGLOO_OK actual_plan=1 kit_apple=1 two_reopens=2 no_duplicate=1");
    }

    #[test]
    fn ativacao_ruinas_nasce_afogados_uma_vez() {
        let (_, plan) = first(42, RestanteKind::OceanRuin);
        let mut world = World::new(42);
        for dz in -2..=2 {
            for dx in -2i32..=2 {
                let pos = ChunkPos::from_world(
                    plan.center.x + dx * CHUNK_SIZE,
                    plan.center.z + dz * CHUNK_SIZE,
                );
                world.insert_chunk(crate::generation::generate_chunk(42, pos));
            }
        }
        let registry = ItemRegistry::new();
        let mut chests = HashMap::new();
        let mut mobs = Vec::new();
        let mut state = StructureState::default();
        let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 3.0, plan.center.z as f32);
        let done = activate_restantes(
            42,
            &mut world,
            &mut chests,
            &mut mobs,
            &mut state,
            &registry,
            player,
            |_| {},
        );
        assert_eq!(done.chests, plan.chests.len(), "baús da ruína");
        assert_eq!(done.mobs, plan.mobs.len(), "afogados da ruína");
        assert!(mobs.iter().all(|m| m.kind == MobKind::Drowned));
        let again = activate_restantes(
            42,
            &mut world,
            &mut chests,
            &mut mobs,
            &mut state,
            &registry,
            player,
            |_| {},
        );
        assert_eq!(again, Activation::default(), "segunda ativação duplicou");
    }

    #[test]
    fn afogado_nada_e_ataca_e_zumbi_aldeao_cura() {
        // Piscina: afogado submerso persegue nadando e golpeia.
        let mut world = World::new(1);
        world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        for z in 0..16 {
            for x in 0..16 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::STONE);
                for y in 101..=106 {
                    world.set_block_quiet(IVec3::new(x, y, z), WATER);
                }
            }
        }
        let player = Vec3::new(8.5, 103.0, 13.5);
        let mut mobs = vec![Mob::new(MobKind::Drowned, Vec3::new(8.5, 103.0, 4.5), 11)];
        let start_z = mobs[0].pos.z;
        let mut damage = 0.0f32;
        for _ in 0..300 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
            damage += out.player_damage;
        }
        assert!(mobs[0].pos.z > start_z + 3.0, "afogado não nadou rumo ao jogador: {:?}", mobs[0].pos);
        assert!(damage > 0.0, "afogado nunca golpeou");

        // Cura: sem fraqueza não começa; com fraqueza + maçã
        // dourada começa e, ao fim do tempo, vira aldeão.
        let mut zombie = Mob::new(MobKind::ZombieVillager, Vec3::new(8.5, 107.0, 8.5), 22);
        assert!(!zombie.try_start_cure(crate::item::ITEM_GOLDEN_APPLE), "curou sem fraqueza");
        zombie.effects.apply(crate::alchemy::EffectKind::Weakness, 0, 90.0);
        assert!(!zombie.try_start_cure(crate::item::ITEM_APPLE), "curou sem maçã dourada");
        assert!(zombie.try_start_cure(crate::item::ITEM_GOLDEN_APPLE), "cura não começou");
        assert!(zombie.cure_timer > 0.0);
        zombie.cure_timer = 0.01;
        let mut mobs = vec![zombie];
        let _ = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
        assert_eq!(mobs[0].kind, MobKind::Villager, "zumbi aldeão não curou");
        assert!(mobs[0].villager.is_some(), "curado sem dados de aldeão");
    }

    #[test]
    fn relatorio_numeros_e_tela() {
        for kind in RestanteKind::ALL {
            for seed in [1u64, 42, 20261223] {
                let mut found = Vec::new();
                let mut basements = 0;
                for rz in -10..=10 {
                    for rx in -10..=10 {
                        if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                            found.push(plan.center);
                            if plan.basement {
                                basements += 1;
                            }
                        }
                    }
                }
                let nearest = found.iter().min_by_key(|c| c.x * c.x + c.z * c.z);
                eprintln!(
                    "RESTANTE {kind:?} seed={seed} regioes_com={}/441 poroes={basements} mais_perto_origem={nearest:?}",
                    found.len()
                );
            }
            let (region, plan) = first(42, kind);
            eprintln!(
                "RESTANTE_TELA {kind:?} seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} facing={} placements={} baus={:?} mobs={:?} porao={} quente={}",
                plan.center.x,
                plan.center.y,
                plan.center.z,
                plan.center.y - 64,
                plan.facing,
                plan.placements.len(),
                plan.chests,
                plan.mobs,
                plan.basement,
                plan.warm,
            );
        }
    }
}
