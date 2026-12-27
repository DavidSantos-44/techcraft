//! Estruturas menores determinísticas por seed (código próprio, sem
//! assets), no desenho clássico do Java 1.21.1:
//!
//! - **Posto avançado de saqueadores**: torre de carvalho escuro com
//!   três andares, telhado com cerca, estandartes, jaulas de grades
//!   de ferro (uma com golem preso), baú no topo e saqueadores de
//!   besta de guarda.
//! - **Templo da selva**: pirâmide de pedra musgosa com corredor de
//!   armadilha (placa de pedra aciona o dispensador de flechas da
//!   parede, cheio na ativação), sala das três alavancas (a certa,
//!   marcada com pedra entalhada, acende a lâmpada sobre o nicho do
//!   baú escondido) e baú principal.
//! - **Cabana da bruxa**: casa de pinheiro sobre estacas, varanda com
//!   cerca, caldeirão com água, mesa de trabalho, cogumelos, bruxa e
//!   gato preto residentes.
//! - **Portal arruinado**: moldura quebrada de obsidiana/obsidiana
//!   chorosa, chão de netherrack/magma, bloco de ouro enterrado e
//!   baú de saque ao lado.
//! - **Tesouro enterrado**: baú sob a areia da praia com coração do
//!   mar garantido (sem mapa, como combinado).
//!
//! Posição por região de 256 blocos com hash de seed (como
//! mina/monumento): candidato só vira estrutura no bioma/terreno
//! certos. IDs de bloco a partir de 1600 (1200s cavernas, 1300s
//! bastião, 1400s monumento, 1500s mansão); itens a
//! partir de 1600 em `item.rs`; tiles no fim do atlas (991 camadas)
//! em `texture.rs`, sem deslocar índice antigo.
//!
//! Custo limitado: plano em cache pequeno, cada estrutura < ~2.500
//! voxels, montada só para chunk que cruza a pegada; chunk longe só
//! paga o hash dos candidatos vizinhos. Baús, mobs residentes e
//! flechas dos dispensadores entram uma única vez via
//! `StructureState` (mesma regra do saque de templo/monumento):
//! quem morreu/esvaziou não renasce/reenche.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{biome_at, Biome};
use crate::block::{
    BlockId, AIR, BOOKSHELF, BROWN_MUSHROOM, CAULDRON_WATER, CHEST, COBBLESTONE,
    CRAFTING_TABLE, DARK_OAK_LOG, DIRT, FLOWER, GOLD_BLOCK, GRAVEL, JUNGLE_LEAVES,
    LANTERN, LAVA, LEAVES, LEVER_OFF, MAGMA, MOSSY_COBBLESTONE, NETHERRACK, OAK_FENCE,
    OBSIDIAN, PLANKS, REDSTONE_LAMP_OFF, RED_MUSHROOM, SAND, SPRUCE_LOG, SPRUCE_PLANKS,
    STONE_BRICKS, STONE_PLATE_OFF, TORCH,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::generation::{terrain_height, SEA_LEVEL};
use crate::item::{ItemRegistry, ItemStack};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

pub const IRON_BARS: BlockId = BlockId(1600);
pub const CRYING_OBSIDIAN: BlockId = BlockId(1601);
pub const MOSSY_STONE_BRICKS: BlockId = BlockId(1602);
pub const CHISELED_STONE_BRICKS: BlockId = BlockId(1603);
pub const DARK_OAK_PLANKS: BlockId = BlockId(1604);
pub const OMINOUS_BANNER: BlockId = BlockId(1605);
pub const LAST: BlockId = OMINOUS_BANNER;

pub fn is_minor_block(id: BlockId) -> bool {
    (IRON_BARS.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        IRON_BARS => "iron_bars",
        CRYING_OBSIDIAN => "crying_obsidian",
        MOSSY_STONE_BRICKS => "mossy_stone_bricks",
        CHISELED_STONE_BRICKS => "chiseled_stone_bricks",
        DARK_OAK_PLANKS => "dark_oak_planks",
        OMINOUS_BANNER => "white_banner",
        _ => return None,
    })
}

pub const REGION_SIZE: i32 = 256;
/// Meia-pegada máxima a partir do centro; pré-checagem de chunk.
pub const RADIUS: i32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MinorKind {
    PillagerOutpost,
    JungleTemple,
    WitchHut,
    RuinedPortal,
    BuriedTreasure,
}

impl MinorKind {
    pub const ALL: [MinorKind; 5] = [
        MinorKind::PillagerOutpost,
        MinorKind::JungleTemple,
        MinorKind::WitchHut,
        MinorKind::RuinedPortal,
        MinorKind::BuriedTreasure,
    ];
    pub fn name(self) -> &'static str {
        match self {
            MinorKind::PillagerOutpost => "POSTO DE SAQUEADORES",
            MinorKind::JungleTemple => "TEMPLO DA SELVA",
            MinorKind::WitchHut => "CABANA DA BRUXA",
            MinorKind::RuinedPortal => "PORTAL ARRUINADO",
            MinorKind::BuriedTreasure => "TESOURO ENTERRADO",
        }
    }
    fn salt(self) -> u64 {
        match self {
            MinorKind::PillagerOutpost => 0x0057_0A00,
            MinorKind::JungleTemple => 0x0E17_1E00,
            MinorKind::WitchHut => 0x0B17_C400,
            MinorKind::RuinedPortal => 0x09A1_7A00,
            MinorKind::BuriedTreasure => 0x07E5_0000,
        }
    }
    /// Chance de a região tentar (bioma/terreno filtram o resto).
    fn try_pct(self) -> u64 {
        match self {
            MinorKind::PillagerOutpost => 55,
            MinorKind::JungleTemple => 75,
            MinorKind::WitchHut => 60,
            MinorKind::RuinedPortal => 25,
            MinorKind::BuriedTreasure => 75,
        }
    }
}

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    crate::structures::hash_region(seed, region, salt)
}

pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

/// RNG determinístico do plano (SplitMix64, mesmo da mina/monumento).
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
fn candidate(seed: u64, region: (i32, i32), kind: MinorKind) -> (i32, i32, u8) {
    let h = hash_region(seed, region, kind.salt());
    let margin = RADIUS + 6;
    let span = REGION_SIZE - 2 * margin;
    let cx = region.0 * REGION_SIZE + margin + (h % span as u64) as i32;
    let cz = region.1 * REGION_SIZE + margin + ((h >> 24) % span as u64) as i32;
    (cx, cz, ((h >> 48) % 4) as u8)
}

/// Raio de busca local do centro a partir do candidato. Selva e
/// praia são biomas raros/estreitos: sem procurar ao redor, o
/// candidato quase nunca cai dentro e a estrutura some do mundo
/// (medido: templo 0/441 regiões numa seed, tesouro 2/441).
fn search_radius(kind: MinorKind) -> i32 {
    match kind {
        MinorKind::JungleTemple | MinorKind::BuriedTreasure => 96,
        #[cfg(feature="qa-swamp-hut-native")]
        MinorKind::WitchHut => 96,
        _ => 0,
    }
}

/// Centro válido da estrutura nesta região, se houver: chance da
/// região + bioma/terreno certos. Para selva/praia procura em grade
/// determinística ao redor do candidato (primeiro ponto válido, do
/// mais perto p/ o mais longe); o plano fica em cache por região,
/// então a busca paga uma vez só.
pub fn minor_center(seed: u64, region: (i32, i32), kind: MinorKind) -> Option<(IVec3, u8)> {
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
        #[cfg(feature="qa-swamp-hut-native")]
        if kind==MinorKind::WitchHut{
            // Each hut belongs to a single region. Search cannot reach
            // into a neighboring region or make two plans share a footprint.
            let margin=RADIUS+6;
            if region_of(cx,cz)!=region|| !(margin..REGION_SIZE-margin).contains(&cx.rem_euclid(REGION_SIZE))
                                       || !(margin..REGION_SIZE-margin).contains(&cz.rem_euclid(REGION_SIZE)){continue;}
        }
        if let Some(center) = center_at(seed, cx, cz, kind) {
            return Some((center, facing));
        }
    }
    None
}

/// O ponto serve de centro p/ esta estrutura? (bioma/terreno)
fn center_at(seed: u64, cx: i32, cz: i32, kind: MinorKind) -> Option<IVec3> {
    let h = terrain_height(seed, cx, cz);
    let biome = biome_at(seed, cx, cz);
    // Inclinação amostrada na pegada: estrutura não nasce em penhasco.
    let slope_ok = |max_diff: i32, r: i32| {
        [(-r, -r), (r, -r), (-r, r), (r, r), (0, -r), (0, r), (-r, 0), (r, 0)]
            .iter()
            .all(|(dx, dz)| (terrain_height(seed, cx + dx, cz + dz) - h).abs() <= max_diff)
    };
    let ok = match kind {
        MinorKind::PillagerOutpost => {
            matches!(biome, Biome::Plains | Biome::Savanna | Biome::Desert)
                && h > SEA_LEVEL + 1
                && slope_ok(5, 9)
                && !crate::village::village_near(seed, cx, cz)
        }
        MinorKind::JungleTemple => biome == Biome::Jungle && h > SEA_LEVEL + 1 && slope_ok(6, 7),
        MinorKind::WitchHut => {
            #[cfg(feature="qa-swamp-hut-native")]
            { biome==Biome::Swamp && h>=SEA_LEVEL && slope_ok(4,6)
              && !crate::village::village_near(seed,cx,cz) }
            #[cfg(not(feature="qa-swamp-hut-native"))]
            { matches!(biome, Biome::Forest | Biome::DarkForest | Biome::Plains)
                && h > SEA_LEVEL && slope_ok(4,6) }
        }
        MinorKind::RuinedPortal => {
            !matches!(biome, Biome::Ocean | Biome::DeepOcean | Biome::River | Biome::Lake)
                && h > SEA_LEVEL
                && slope_ok(8, 6)
        }
        MinorKind::BuriedTreasure => {
            biome == Biome::Beach && (SEA_LEVEL - 2..=SEA_LEVEL + 3).contains(&h)
        }
    };
    ok.then_some(IVec3::new(cx, h, cz))
}

/// Plano de blocos da estrutura (coordenadas de mundo) + conteúdo.
#[derive(Clone, Debug)]
pub struct MinorPlan {
    pub kind: MinorKind,
    pub center: IVec3,
    pub facing: u8,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<IVec3>,
    /// Mobs residentes (nascem uma vez na ativação).
    pub mobs: Vec<(MobKind, IVec3)>,
    /// Dispensadores da armadilha (flechas entram uma vez).
    pub dispensers: Vec<IVec3>,
}

/// Construtor com prioridade: enchimento nunca apaga parede/baú já
/// colocados; abertura (ar) vence parede, mas não o conteúdo.
struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    center: IVec3,
    facing: u8,
    chests: Vec<IVec3>,
    mobs: Vec<(MobKind, IVec3)>,
    dispensers: Vec<IVec3>,
}

impl Builder {
    /// Local (dx, dy, dz), frente = -Z local, girado p/ a orientação.
    /// dy é acima do solo do centro (0 = nível do terreno).
    fn world(&self, dx: i32, dy: i32, dz: i32) -> IVec3 {
        let (rx, rz) = match self.facing {
            0 => (dx, dz),
            1 => (-dx, -dz),
            2 => (-dz, dx),
            _ => (dz, -dx),
        };
        IVec3::new(self.center.x + rx, self.center.y + dy, self.center.z + rz)
    }
    /// Direção local (dx,dz) unitária -> código de facing do
    /// dispensador/observador (0=-Z,1=+Z,2=+X,3=-X).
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
    /// Parede retangular oca (perímetro hx×hz) entre y0..=y1.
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
    /// Fundação sob uma pegada: enche 3 abaixo do piso p/ não flutuar
    /// em encosta (o carimbo vence o terreno só nesses voxels).
    fn foundation(&mut self, hx: i32, hz: i32, block: BlockId) {
        self.fill(-hx, hx, -3, -1, -hz, hz, 1, block);
    }
}

/// Plano completo da estrutura da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn minor_plan(seed: u64, region: (i32, i32), kind: MinorKind) -> Option<MinorPlan> {
    let (center, facing) = minor_center(seed, region, kind)?;
    let mut rng = Rng(hash_region(seed, region, kind.salt() ^ 0xB10C));
    let mut b = Builder {
        cells: HashMap::new(),
        center,
        facing,
        chests: Vec::new(),
        mobs: Vec::new(),
        dispensers: Vec::new(),
    };
    match kind {
        MinorKind::PillagerOutpost => build_outpost(&mut b, &mut rng),
        MinorKind::JungleTemple => build_jungle_temple(&mut b, &mut rng),
        MinorKind::WitchHut => build_witch_hut(&mut b, &mut rng,seed),
        MinorKind::RuinedPortal => build_ruined_portal(&mut b, &mut rng),
        MinorKind::BuriedTreasure => build_buried_treasure(&mut b, &mut rng),
    }
    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, block))| (pos, block)).collect();
    placements.sort_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(MinorPlan {
        kind,
        center,
        facing,
        placements,
        chests: b.chests,
        mobs: b.mobs,
        dispensers: b.dispensers,
    })
}

/// Torre 7×7 de carvalho escuro, 3 andares (piso 0/4/8), telhado
/// plano com cerca em dy=12, estandartes nas faces, escada interna
/// de tábuas, baú no topo, jaulas ao lado e 5 saqueadores.
fn build_outpost(b: &mut Builder, rng: &mut Rng) {
    b.foundation(5, 5, COBBLESTONE);
    // Pátio de pedregulho e base da torre.
    b.fill(-5, 5, 0, 0, -5, 5, 2, COBBLESTONE);
    for (dx, dz) in [(-5, -5), (5, -5), (-5, 5), (5, 5), (0, -5), (0, 5)] {
        b.put(dx, 1, dz, 3, DARK_OAK_LOG);
    }
    // Paredes dos três andares com janelas (vão) no meio de cada face.
    for floor in 0..3 {
        let y0 = 1 + floor * 4;
        b.walls(3, 3, y0, y0 + 2, 4, DARK_OAK_PLANKS);
        // Cantos de tronco, do chão ao telhado.
        for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
            for dy in y0..=y0 + 3 {
                b.put(dx, dy, dz, 5, DARK_OAK_LOG);
            }
        }
        for (dx, dz) in [(0, -3), (0, 3), (-3, 0), (3, 0)] {
            b.put(dx, y0 + 1, dz, 6, AIR); // janela
            b.put(dx, y0 + 2, dz, 6, AIR);
        }
        // Laje do andar seguinte (piso de cima), com vão da escada.
        if floor < 2 {
            b.fill(-3, 3, y0 + 3, y0 + 3, -3, 3, 4, DARK_OAK_PLANKS);
            b.fill(1, 2, y0 + 3, y0 + 3, -2, 2, 6, AIR);
        }
    }
    // Porta da frente (-Z) e interior oco.
    b.fill(0, 0, 1, 2, -3, -3, 7, AIR);
    b.fill(-2, 2, 1, 11, -2, 2, 3, AIR);
    // Escada interna: degraus de tábuas subindo pela parede leste,
    // um lance por andar (sem bloco de escada orientado, degrau cheio).
    for floor in 0..2 {
        let y0 = 1 + floor * 4;
        for step in 0..4 {
            b.put(2, y0 + step, 2 - step, 8, DARK_OAK_PLANKS);
        }
    }
    // Telhado: laje com beiral, cerca no perímetro, lanternas.
    b.fill(-4, 4, 12, 12, -4, 4, 5, DARK_OAK_PLANKS);
    b.fill(-2, 2, 12, 12, -2, 2, 6, AIR); // vão p/ subir ao topo
    for step in 0..4 {
        b.put(2, 9 + step, 2 - step, 8, DARK_OAK_PLANKS);
    }
    b.walls(4, 4, 13, 13, 5, OAK_FENCE);
    for (dx, dz) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
        b.put(dx, 13, dz, 6, DARK_OAK_LOG);
        b.put(dx, 14, dz, 6, LANTERN);
    }
    // Estandartes pendurados nas faces (bloco cheio estampado).
    for (dx, dz) in [(0, -4), (0, 4), (-4, 0), (4, 0)] {
        b.put(dx, 10, dz, 7, OMINOUS_BANNER);
        b.put(dx, 9, dz, 7, OMINOUS_BANNER);
    }
    // Interior: baú no topo, mesa/bancada e tochas nos andares.
    b.chest(-2, 9, -2);
    b.put(-2, 1, 2, 8, CRAFTING_TABLE);
    b.put(2, 1, -2, 8, BOOKSHELF);
    for dy in [2, 6, 10] {
        b.put(-2, dy, 0, 8, TORCH);
    }
    // Jaulas de grades ao lado da torre: uma com golem preso e
    // outra com allay preso (como no clássico); teto de tábuas.
    for (cx, cz, golem) in [(8, -4, true), (-8, 3, false)] {
        b.fill(cx - 2, cx + 2, -2, -1, cz - 2, cz + 2, 1, COBBLESTONE);
        b.fill(cx - 2, cx + 2, 0, 0, cz - 2, cz + 2, 2, COBBLESTONE);
        for dx in -2i32..=2 {
            for dy in 1..=3 {
                b.put(cx + dx, dy, cz - 2, 5, IRON_BARS);
                b.put(cx + dx, dy, cz + 2, 5, IRON_BARS);
                b.put(cx - 2, dy, cz + dx, 5, IRON_BARS);
                b.put(cx + 2, dy, cz + dx, 5, IRON_BARS);
            }
        }
        b.fill(cx - 2, cx + 2, 4, 4, cz - 2, cz + 2, 5, DARK_OAK_PLANKS);
        b.fill(cx - 1, cx + 1, 1, 3, cz - 1, cz + 1, 6, AIR);
        if golem {
            b.mob(MobKind::Golem, cx, 1, cz);
        } else {
            b.mob(MobKind::Allay, cx, 2, cz);
        }
    }
    // Pilha de troncos e alvo de feno improvisado (tábuas) no pátio.
    for dy in 1..=2 {
        b.put(-7, dy, -6, 5, DARK_OAK_LOG);
        b.put(-6, dy, -6, 5, DARK_OAK_LOG);
    }
    b.put(7, 1, 6, 5, PLANKS);
    b.put(7, 2, 6, 5, PLANKS);
    let _ = rng;
    // Guarda: dois no telhado, três no pátio (besta, ver mobs.rs).
    b.mob(MobKind::Pillager, -3, 13, -3);
    b.mob(MobKind::Pillager, 3, 13, 3);
    b.mob(MobKind::Pillager, 0, 1, -7);
    b.mob(MobKind::Pillager, 7, 1, 2);
    b.mob(MobKind::Pillager, -7, 1, -2);
}

/// Pirâmide 11×9 de pedra musgosa, dois andares internos: corredor
/// de armadilha embaixo, sala das alavancas e baús.
fn build_jungle_temple(b: &mut Builder, rng: &mut Rng) {
    b.foundation(6, 5, MOSSY_COBBLESTONE);
    // Piso e paredes (musgo/pedregulho/tijolo sorteados por célula).
    let wall_block = |rng: &mut Rng| match rng.next() % 10 {
        0..=4 => MOSSY_COBBLESTONE,
        5..=7 => MOSSY_STONE_BRICKS,
        _ => COBBLESTONE,
    };
    b.fill(-5, 5, 0, 0, -4, 4, 2, MOSSY_STONE_BRICKS);
    for dy in 1..=5 {
        for dx in -5..=5 {
            let blk = wall_block(rng);
            b.put(dx, dy, -4, 4, blk);
            let blk = wall_block(rng);
            b.put(dx, dy, 4, 4, blk);
        }
        for dz in -4i32..=4 {
            let blk = wall_block(rng);
            b.put(-5, dy, dz, 4, blk);
            let blk = wall_block(rng);
            b.put(5, dy, dz, 4, blk);
        }
    }
    // Tetos escalonados com entalhe no topo e folhas por cima.
    b.fill(-5, 5, 6, 6, -4, 4, 4, MOSSY_STONE_BRICKS);
    b.walls(4, 3, 7, 7, 4, MOSSY_COBBLESTONE);
    b.fill(-4, 4, 8, 8, -3, 3, 4, MOSSY_STONE_BRICKS);
    b.put(0, 9, 0, 5, CHISELED_STONE_BRICKS);
    for (dx, dz) in [(-4, -3), (4, -3), (-4, 3), (4, 3), (0, -3), (0, 3)] {
        b.put(dx, 9, dz, 5, JUNGLE_LEAVES);
    }
    // Interior oco + divisória com vão (corredor sul, sala norte).
    b.fill(-4, 4, 1, 5, -3, 3, 3, AIR);
    for dx in -4i32..=4 {
        for dy in 1..=5 {
            if dx == 0 && dy <= 2 {
                continue; // vão de passagem
            }
            b.put(dx, dy, 0, 5, MOSSY_STONE_BRICKS);
        }
    }
    // Entrada frontal (-Z) com degraus de pedra musgosa.
    b.fill(0, 0, 1, 2, -4, -4, 7, AIR);
    b.put(0, 0, -5, 5, MOSSY_COBBLESTONE);
    b.put(0, -1, -6, 5, MOSSY_COBBLESTONE);
    // Armadilha do corredor: dispensadores nas paredes laterais
    // mirando o corredor, placa de pedra colada em cada um (pisar
    // energiza o dispensador vizinho e dispara a flecha).
    for side in [-1i32, 1] {
        let dz = -2;
        let facing = b.dir_code(-side, 0);
        let disp = crate::dispenser::block(crate::dispenser::State {
            kind: crate::dispenser::Kind::Dispenser,
            facing,
            triggered: false,
        });
        b.put(side * 4, 1, dz, 8, disp);
        b.dispensers.push(b.world(side * 4, 1, dz));
        b.put(side * 3, 1, dz, 8, STONE_PLATE_OFF);
        // Segundo par mais fundo, mirando quem foge.
        let dz2 = -3;
        b.put(side * 4, 2, dz2, 8, disp);
        b.dispensers.push(b.world(side * 4, 2, dz2));
        b.put(side * 3, 1, dz2, 8, STONE_PLATE_OFF);
    }
    // Sala norte: baú principal, tochas e o puzzle das alavancas na
    // parede dos fundos. A alavanca certa (sorteada) tem pedra
    // entalhada acima e lâmpada ao lado: acender revela o nicho do
    // baú escondido atrás dos tijolos musgosos sob a lâmpada.
    b.chest(-4, 1, 3);
    b.put(-4, 3, 3, 8, TORCH);
    b.put(4, 3, 3, 8, TORCH);
    let correct = rng.range(-1, 1);
    for dx in [-2, 0, 2] {
        b.put(dx, 2, 3, 8, LEVER_OFF);
        if dx == correct * 2 {
            b.put(dx, 3, 3, 8, CHISELED_STONE_BRICKS);
            b.put(dx, 4, 3, 8, REDSTONE_LAMP_OFF);
            // Nicho escondido: baú embutido na parede sob a lâmpada,
            // tapado por tijolo musgoso (minerar p/ abrir).
            b.chest(dx, 1, 4);
            b.put(dx, 1, 3, 7, MOSSY_STONE_BRICKS);
        }
    }
    // Entalhes decorativos nas faces externas.
    for dx in [-5, 5] {
        b.put(dx, 4, 0, 6, CHISELED_STONE_BRICKS);
    }
    b.put(0, 4, -4, 6, CHISELED_STONE_BRICKS);
}

/// Casa 7×6 de pinheiro sobre estacas (piso em dy=3), varanda na
/// frente, caldeirão, mesa, cogumelos, bruxa e gato preto.
fn build_witch_hut(b: &mut Builder, rng: &mut Rng,_seed:u64) {
    // Estacas nos cantos e no meio, do solo ao piso.
    for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3), (-3, 0), (3, 0)] {
        #[cfg(feature="qa-swamp-hut-native")]
        let from={
            let p=b.world(dx,0,dz);
            // Include the ground cell itself; logs descend into lower
            // swamp edges instead of floating. Do not raise terrain.
            (terrain_height(_seed,p.x,p.z)-b.center.y).min(-2)
        };
        #[cfg(not(feature="qa-swamp-hut-native"))]
        let from=-2;
        for dy in from..=2{b.put(dx,dy,dz,4,SPRUCE_LOG);}
    }
    // Piso e varanda frontal (-Z) com cerca.
    b.fill(-3, 3, 3, 3, -4, 3, 4, SPRUCE_PLANKS);
    for dx in -3..=3 {
        if dx != 0 {
            b.put(dx, 4, -4, 5, OAK_FENCE);
        }
    }
    // Degraus de tábuas até a varanda.
    b.put(0, 2, -5, 5, SPRUCE_PLANKS);
    b.put(0, 1, -6, 5, SPRUCE_PLANKS);
    b.put(0, 0, -7, 5, SPRUCE_PLANKS);
    // Paredes com janela de cerca e porta aberta na frente.
    b.walls(3, 3, 4, 6, 4, SPRUCE_PLANKS);
    for (dx, dz) in [(-3, -3), (3, -3), (-3, 3), (3, 3)] {
        for dy in 4..=7 {
            b.put(dx, dy, dz, 5, SPRUCE_LOG);
        }
    }
    b.fill(-2, 2, 4, 6, -2, 2, 3, AIR);
    b.fill(0, 0, 4, 5, -3, -3, 7, AIR); // porta
    b.put(-3, 5, 0, 6, OAK_FENCE); // janela lateral
    b.put(3, 5, 0, 6, OAK_FENCE);
    b.put(0, 5, 3, 6, OAK_FENCE);
    // Telhado de pinheiro com beiral e cumeeira de troncos.
    b.fill(-4, 4, 7, 7, -4, 4, 5, SPRUCE_PLANKS);
    b.fill(-3, 3, 8, 8, -3, 3, 5, SPRUCE_PLANKS);
    for dz in -3..=3 {
        b.put(0, 9, dz, 6, SPRUCE_LOG);
    }
    // Interior: caldeirão com água, mesa de trabalho, cogumelos e
    // vaso improvisado (flor sobre tábuas), como na cabana clássica.
    b.put(-2, 4, 2, 8, CAULDRON_WATER);
    b.put(2, 4, 2, 8, CRAFTING_TABLE);
    b.put(-2, 4, -2, 8, BROWN_MUSHROOM);
    b.put(2, 4, -2, 8, RED_MUSHROOM);
    b.put(0, 4, 2, 8, FLOWER);
    b.put(0, 6, 0, 8, LANTERN);
    let _ = rng;
    // Residentes: bruxa dentro, gato preto na varanda.
    b.mob(MobKind::Witch, 0, 4, 1);
    b.mob(MobKind::Cat, 2, 4, -4);
}

/// Moldura 4×5 quebrada: obsidiana com chorosa misturada, cantos
/// faltando, chão de netherrack/magma, ouro enterrado e baú.
fn build_ruined_portal(b: &mut Builder, rng: &mut Rng) {
    // Chão corrompido ao redor (netherrack/magma/pedregulho).
    for dz in -4i32..=4 {
        for dx in -4i32..=4 {
            if dx.abs() + dz.abs() > 6 {
                continue;
            }
            let blk = match rng.next() % 10 {
                0..=4 => NETHERRACK,
                5..=6 => MAGMA,
                7 => MOSSY_COBBLESTONE,
                _ => DIRT,
            };
            b.put(dx, 0, dz, 2, blk);
            b.put(dx, -1, dz, 1, NETHERRACK);
        }
    }
    // Moldura no plano local X (frente -Z): pilares em x=±2,
    // travessa em dy=5; quebra sorteada tira blocos do topo/canto.
    let frame = |rng: &mut Rng| if rng.chance(30) { CRYING_OBSIDIAN } else { OBSIDIAN };
    for side in [-2i32, 2] {
        for dy in 1..=4 {
            if dy == 4 && rng.chance(35) {
                continue; // topo quebrado
            }
            let blk = frame(rng);
            b.put(side, dy, 0, 6, blk);
        }
    }
    for dx in -2i32..=2 {
        if dx.abs() == 2 && rng.chance(50) {
            continue; // canto faltando
        }
        let blk = frame(rng);
        b.put(dx, 5, 0, 6, blk);
    }
    // Soleira e obsidiana caída no chão.
    for dx in -2i32..=2 {
        let blk = frame(rng);
        b.put(dx, 0, 0, 6, blk);
    }
    b.put(3, 1, 1, 6, OBSIDIAN);
    b.put(-3, 1, -1, 6, CRYING_OBSIDIAN);
    // Bloco de ouro parcialmente enterrado atrás da moldura.
    b.put(1, 0, 2, 7, GOLD_BLOCK);
    b.put(1, 1, 2, 5, NETHERRACK);
    // Poça de lava pequena e pedras musgosas quebradas.
    b.put(-3, 0, 2, 5, LAVA);
    b.put(3, 1, -2, 5, MOSSY_STONE_BRICKS);
    b.put(-3, 1, 3, 5, STONE_BRICKS);
    b.put(2, 1, 3, 5, LEAVES);
    // Baú de saque ao lado da moldura.
    b.chest(3, 1, 0);
}

/// Baú enterrado 3 abaixo da areia da praia, cercado de areia/
/// cascalho; sem marcador na superfície (como no clássico).
fn build_buried_treasure(b: &mut Builder, rng: &mut Rng) {
    for dz in -2..=2 {
        for dx in -2i32..=2 {
            for dy in -4..=0 {
                let blk = if rng.chance(25) { GRAVEL } else { SAND };
                b.put(dx, dy, dz, 2, blk);
            }
        }
    }
    b.chest(0, -3, 0);
}

type PlanCache = HashMap<(u64, (i32, i32), MinorKind), Option<Arc<MinorPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32), kind: MinorKind) -> Option<Arc<MinorPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region, kind)) {
        return plan.clone();
    }
    let plan = minor_plan(seed, region, kind).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert((seed, region, kind), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<MinorPlan>> {
    let (ox, oz) = pos.origin();
    // Margem inclui a busca local de selva/praia: o centro pode
    // estar até 96 blocos longe do candidato da região vizinha.
    let margin = RADIUS + 96;
    let (rx0, rz0) = region_of(ox - margin, oz - margin);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + margin, oz + CHUNK_SIZE + margin);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            for kind in MinorKind::ALL {
                // Candidato longe do chunk: nem paga bioma/terreno.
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

/// Saque determinístico do baú de cada estrutura menor.
pub fn chest_loot(seed: u64, kind: MinorKind, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    use crate::item::*;
    let h = hash_region(seed, (pos.x, pos.z), kind.salt() ^ (pos.y as u64) ^ 0x1007);
    let mut rng = Rng(h);
    let stack = |item: ItemId, count: u8| ItemStack::new(registry, item, count);
    let mut loot = match kind {
        MinorKind::PillagerOutpost => vec![
            stack(ITEM_ARROW, 4 + (rng.next() % 5) as u8),
            stack(ITEM_WHEAT, 3 + (rng.next() % 4) as u8),
            stack(ITEM_LOG, 2 + (rng.next() % 3) as u8),
            stack(ITEM_IRON_INGOT, 1 + (rng.next() % 3) as u8),
        ],
        MinorKind::JungleTemple => vec![
            stack(ITEM_GOLD_INGOT, 2 + (rng.next() % 4) as u8),
            stack(ITEM_IRON_INGOT, 2 + (rng.next() % 4) as u8),
            stack(ITEM_BONE, 3 + (rng.next() % 5) as u8),
            stack(ITEM_ARROW, 4 + (rng.next() % 6) as u8),
        ],
        // Cabana não tem baú no clássico; loot vazio por segurança.
        MinorKind::WitchHut => Vec::new(),
        MinorKind::RuinedPortal => vec![
            stack(ITEM_GOLD_NUGGET, 4 + (rng.next() % 8) as u8),
            stack(ITEM_GOLD_INGOT, 1 + (rng.next() % 3) as u8),
            stack(ITEM_FLINT, 2 + (rng.next() % 4) as u8),
            stack(ITEM_OBSIDIAN, 1 + (rng.next() % 2) as u8),
        ],
        MinorKind::BuriedTreasure => vec![
            // Coração do mar garantido: é o prêmio do tesouro.
            stack(ITEM_HEART_OF_THE_SEA, 1),
            stack(ITEM_IRON_INGOT, 3 + (rng.next() % 5) as u8),
            stack(ITEM_GOLD_INGOT, 2 + (rng.next() % 4) as u8),
            stack(ITEM_TNT, 1 + (rng.next() % 2) as u8),
            stack(ITEM_COOKED_COD, 2 + (rng.next() % 3) as u8),
        ],
    };
    match kind {
        MinorKind::PillagerOutpost if rng.chance(40) => loot.push(stack(ITEM_CROSSBOW, 1)),
        MinorKind::JungleTemple if rng.chance(50) => {
            loot.push(stack(ITEM_EMERALD, 1 + (rng.next() % 2) as u8))
        }
        MinorKind::RuinedPortal if rng.chance(30) => loot.push(stack(ITEM_GOLDEN_APPLE, 1)),
        MinorKind::BuriedTreasure if rng.chance(60) => {
            loot.push(stack(ITEM_PRISMARINE_CRYSTALS, 2 + (rng.next() % 4) as u8))
        }
        _ => {}
    }
    // Moldes clássicos: sentinela no posto (~25%), selvagem no
    // templo da selva (~33%).
    match kind {
        MinorKind::PillagerOutpost if crate::ferraria::template_roll(h, 25) => {
            loot.push(stack(crate::item::ITEM_TRIM_SENTRY, 1))
        }
        MinorKind::JungleTemple if crate::ferraria::template_roll(h, 33) => {
            loot.push(stack(crate::item::ITEM_TRIM_WILD, 1))
        }
        _ => {}
    }
    loot
}

/// Contadores de uma ativação (para teste/log).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activation {
    pub chests: usize,
    pub mobs: usize,
    pub dispensers: usize,
}

/// Entrega saque/mobs/flechas das estruturas menores perto do
/// jogador, uma única vez cada (marcadores no `StructureState`).
/// Baú quebrado antes de abrir marca como entregue; chunk não
/// carregado não marca. Dispensador recebe flechas no inventário.
pub fn activate_minor(
    seed: u64,
    world: &mut World,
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
            for kind in MinorKind::ALL {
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
                // Capitao do posto (cerco, PR #156): o primeiro
                // saqueador do plano carrega o estandarte.
                let capitao_pos = if kind == MinorKind::PillagerOutpost {
                    plan.mobs.iter().find(|(k, _)| *k == MobKind::Pillager).map(|(_, p)| *p)
                } else { None };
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
                    mob.cerco.capitao = capitao_pos == Some(pos);
                    mobs.push(mob);
                    done.mobs += 1;
                }
                for &pos in &plan.dispensers {
                    if state.delivered.contains(&pos) || !near(world, pos) {
                        continue;
                    }
                    state.delivered.insert(pos);
                    if crate::dispenser::state(world.get_block(pos)).is_some() {
                        let inv = world.dispensers.inventories.entry(pos).or_default();
                        if inv.slots.iter().all(|s| s.is_none()) {
                            inv.slots[0] = Some(ItemStack::new(
                                registry,
                                crate::item::ITEM_ARROW,
                                16,
                            ));
                            done.dispensers += 1;
                            // Conteúdo real não pode ficar em chunk frio que
                            // o escritor omite; antes da ativação o gerador
                            // continua determinístico e sem saque.
                            world.ensure_chunk(ChunkPos::from_world(pos.x,pos.z)).edited=true;
                        }
                    }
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
    fn first(seed: u64, kind: MinorKind) -> ((i32, i32), MinorPlan) {
        // The wetland-only opt-in no longer gives huts to common
        // forests. Locate a real habitat in concentric rings, keeping
        // the exact same composition and activation assertions.
        #[cfg(feature="qa-swamp-hut-native")]
        if kind==MinorKind::WitchHut{
            for r in 0..=48i32{for rz in -r..=r{for rx in -r..=r{
                if rx.abs().max(rz.abs())!=r{continue;}
                if let Some(plan)=cached_plan(seed,(rx,rz),kind){return ((rx,rz),(*plan).clone());}
            }}}
            panic!("seed {seed} sem pantano com cabana em 97x97 regiões");
        }
        for rz in -10..=10 {
            for rx in -10..=10 {
                if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                    return ((rx, rz), (*plan).clone());
                }
            }
        }
        panic!("seed {seed} sem {kind:?} em 21x21 regiões");
    }

    fn count(plan: &MinorPlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn posto_tem_torre_jaulas_bau_e_saqueadores() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, MinorKind::PillagerOutpost);
            assert!(count(&plan, DARK_OAK_PLANKS) > 150, "seed {seed}: tábuas");
            assert!(count(&plan, DARK_OAK_LOG) > 30, "seed {seed}: troncos");
            assert!(count(&plan, IRON_BARS) >= 40, "seed {seed}: grades das jaulas");
            assert_eq!(count(&plan, OMINOUS_BANNER), 8, "seed {seed}: estandartes");
            assert_eq!(plan.chests.len(), 1);
            let pillagers = plan.mobs.iter().filter(|(k, _)| *k == MobKind::Pillager).count();
            let golems = plan.mobs.iter().filter(|(k, _)| *k == MobKind::Golem).count();
            assert_eq!(pillagers, 5, "seed {seed}: saqueadores");
            assert_eq!(golems, 1, "seed {seed}: golem na jaula");
            assert!(plan.placements.len() < 4000, "custo: {}", plan.placements.len());
        }
    }

    #[test]
    fn templo_selva_tem_armadilha_alavancas_e_baus() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, MinorKind::JungleTemple);
            assert!(count(&plan, MOSSY_COBBLESTONE) > 100, "seed {seed}: musgo");
            assert!(count(&plan, MOSSY_STONE_BRICKS) > 50, "seed {seed}: tijolo musgoso");
            assert!(count(&plan, CHISELED_STONE_BRICKS) >= 4, "seed {seed}: entalhe");
            assert_eq!(plan.dispensers.len(), 4, "seed {seed}: dispensadores");
            assert_eq!(count(&plan, STONE_PLATE_OFF), 4, "seed {seed}: placas");
            assert_eq!(count(&plan, LEVER_OFF), 3, "seed {seed}: alavancas");
            assert_eq!(count(&plan, REDSTONE_LAMP_OFF), 1, "seed {seed}: lâmpada do puzzle");
            assert_eq!(plan.chests.len(), 2, "seed {seed}: baú + escondido");
            // Dispensadores miram o corredor (não a parede).
            for &pos in &plan.dispensers {
                let id = plan
                    .placements
                    .iter()
                    .find(|(p, _)| *p == pos)
                    .map(|(_, b)| *b)
                    .unwrap();
                let st = crate::dispenser::state(id).expect("dispensador");
                assert_eq!(st.kind, crate::dispenser::Kind::Dispenser);
                assert!(st.facing < 4, "mirando na horizontal");
            }
        }
    }

    #[test]
    fn cabana_tem_bruxa_gato_preto_e_caldeirao() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, MinorKind::WitchHut);
            #[cfg(feature="qa-swamp-hut-native")]
            assert_eq!(biome_at(seed,plan.center.x,plan.center.z),Biome::Swamp);
            assert!(count(&plan, SPRUCE_PLANKS) > 80, "seed {seed}: pinheiro");
            assert!(count(&plan, SPRUCE_LOG) > 20, "seed {seed}: estacas/cantos");
            assert_eq!(count(&plan, CAULDRON_WATER), 1, "seed {seed}: caldeirão");
            assert!(plan.chests.is_empty(), "cabana sem baú, como no clássico");
            assert!(plan.mobs.iter().any(|(k, _)| *k == MobKind::Witch), "seed {seed}: bruxa");
            assert!(plan.mobs.iter().any(|(k, _)| *k == MobKind::Cat), "seed {seed}: gato");
        }
    }

    #[test]
    fn portal_arruinado_tem_obsidiana_chorosa_ouro_e_bau() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, MinorKind::RuinedPortal);
            let frame = count(&plan, OBSIDIAN) + count(&plan, CRYING_OBSIDIAN);
            assert!(frame >= 10, "seed {seed}: moldura {frame}");
            assert!(count(&plan, NETHERRACK) > 20, "seed {seed}: netherrack");
            assert_eq!(count(&plan, GOLD_BLOCK), 1, "seed {seed}: ouro enterrado");
            assert_eq!(plan.chests.len(), 1);
            // Moldura + soleira + caídas: teto 8+5+5+2=20.
            assert!(frame <= 20, "seed {seed}: moldura grande demais {frame}");
        }
    }

    #[test]
    fn tesouro_enterrado_tem_bau_sob_areia_e_coracao_do_mar() {
        let registry = ItemRegistry::new();
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first(seed, MinorKind::BuriedTreasure);
            assert_eq!(plan.chests.len(), 1);
            let chest = plan.chests[0];
            assert_eq!(chest.y, plan.center.y - 3, "seed {seed}: baú enterrado");
            assert!(count(&plan, SAND) > 50, "seed {seed}: areia");
            let loot = chest_loot(seed, MinorKind::BuriedTreasure, chest, &registry);
            assert!(
                loot.iter().any(|s| s.item == crate::item::ITEM_HEART_OF_THE_SEA),
                "seed {seed}: sem coração do mar"
            );
        }
    }

    #[test]
    fn planos_deterministicos_por_seed() {
        for kind in MinorKind::ALL {
            let (region, a) = first(7, kind);
            let b = minor_plan(7, region, kind).unwrap();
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
        for kind in MinorKind::ALL {
            let (_, plan) = first(42, kind);
            let pos = ChunkPos::from_world(plan.center.x, plan.center.z);
            let chunk = crate::generation::generate_chunk(42, pos);
            let (ox, oz) = pos.origin();
            let mut stamped = 0;
            for (p, id) in &plan.placements {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if crate::chunk::Chunk::in_bounds(lx, p.y, lz) {
                    // Tesouro/portal podem perder p/ outra estrutura
                    // sobreposta no mesmo voxel; o resto é exato.
                    if chunk.get(lx, p.y, lz) == *id {
                        stamped += 1;
                    }
                }
            }
            assert!(stamped > 20, "{kind:?}: carimbo pequeno {stamped}");
        }
    }

    #[test]
    fn blocos_novos_registrados_e_atlas_no_fim() {
        let registry = BlockRegistry::new();
        for id in [IRON_BARS, CRYING_OBSIDIAN, MOSSY_STONE_BRICKS, CHISELED_STONE_BRICKS, DARK_OAK_PLANKS, OMINOUS_BANNER] {
            let def = registry.get(id);
            assert!(def.solid && def.breakable, "{} não sólido", def.name);
            assert!(def.drop.is_some(), "{} sem drop", def.name);
        }
        assert_eq!(registry.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // cerco ate 3600 (fauna 3500) // até 3003 (betula; cobre até 2982)
        // Tiles só no fim: 991 anteriores + 12 destas (991..=1002)
        // + 6 da mansão (1003..=1008) = 1009.
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258) // +46 arqueologia (1044..=1089) +9 mobs restantes (1090..=1098) +45 ferraria (1099..=1143) +28 vela/corda (1144..=1171) +16 jardim palido (1172..=1187) +5 fortalezas (1188..=1192) +11 tartaruga (1193..=1203)
        assert_eq!(crate::texture::TILE_MINOR_LAST, (1002+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
    }

    #[test]
    fn saque_deterministico_e_com_itens_da_estrutura() {
        let registry = ItemRegistry::new();
        for kind in MinorKind::ALL {
            let (_, plan) = first(42, kind);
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
    fn ativacao_entrega_uma_vez_baus_mobs_e_flechas() {
        // Templo da selva: baús + dispensadores cheios, sem repetir.
        let (_, plan) = first(42, MinorKind::JungleTemple);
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
        let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 2.0, plan.center.z as f32);
        let done = activate_minor(42, &mut world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {});
        assert_eq!(done.chests, 2, "baús do templo");
        assert_eq!(done.dispensers, 4, "dispensadores com flechas");
        for &pos in &plan.dispensers {
            let inv = &world.dispensers.inventories[&pos];
            assert!(inv.slots.iter().flatten().any(|s| s.item == crate::item::ITEM_ARROW && s.count == 16));
        }
        let again = activate_minor(42, &mut world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {});
        assert_eq!(again, Activation::default(), "segunda ativação duplicou");
    }

    #[test]
    fn ativacao_nasce_saqueadores_bruxa_e_gato_uma_vez() {
        for (kind, expect) in [
            (MinorKind::PillagerOutpost, 7), // 5 saqueadores + golem + allay
            (MinorKind::WitchHut, 2),        // bruxa + gato
        ] {
            let (_, plan) = first(42, kind);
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
            let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 2.0, plan.center.z as f32);
            let done = activate_minor(42, &mut world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {});
            assert_eq!(done.mobs, expect, "{kind:?}: residentes");
            assert_eq!(mobs.len(), expect);
            let again = activate_minor(42, &mut world, &mut chests, &mut mobs, &mut state, &registry, player, |_| {});
            assert_eq!(again.mobs, 0, "{kind:?}: renasceu");
        }
    }

    #[test]
    fn saqueador_atira_de_besta_e_gato_e_passivo() {
        // Arena plana: saqueador persegue e dispara flecha; gato
        // não agride nem causa dano.
        let mut world = World::new(1);
        world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        for z in 0..16 {
            for x in 0..16 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::GRASS);
            }
        }
        let player = Vec3::new(8.5, 101.0, 13.5);
        let mut mobs = vec![
            Mob::new(MobKind::Pillager, Vec3::new(8.5, 101.0, 4.5), 11),
            Mob::new(MobKind::Cat, Vec3::new(5.5, 101.0, 12.5), 22),
        ];
        let mut arrows = 0usize;
        let mut damage = 0.0f32;
        for _ in 0..200 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
            arrows += out.projectiles.len();
            damage += out.player_damage;
        }
        assert!(arrows >= 1, "saqueador nunca atirou");
        assert_eq!(damage, 0.0, "dano corpo a corpo inesperado");
        // Drops: gato larga linha; saqueador, flechas (besta é rara).
        let registry = ItemRegistry::new();
        let mut cat = Mob::new(MobKind::Cat, player, 33);
        let (loot, _) = cat.death_loot_all(&registry);
        assert!(loot.iter().all(|s| s.item == crate::item::ITEM_STRING));
    }

    #[test]
    fn relatorio_numeros_e_tela() {
        for kind in MinorKind::ALL {
            for seed in [1u64, 42, 20261223] {
                let mut found = Vec::new();
                for rz in -10..=10 {
                    for rx in -10..=10 {
                        if let Some(plan) = cached_plan(seed, (rx, rz), kind) {
                            found.push(plan.center);
                        }
                    }
                }
                let nearest = found.iter().min_by_key(|c| c.x * c.x + c.z * c.z);
                eprintln!(
                    "MENOR {kind:?} seed={seed} regioes_com={}/441 mais_perto_origem={nearest:?}",
                    found.len()
                );
            }
            let (region, plan) = first(42, kind);
            eprintln!(
                "MENOR_TELA {kind:?} seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} facing={} placements={} baus={:?} mobs={:?} dispensadores={}",
                plan.center.x, plan.center.y, plan.center.z, plan.center.y - 64,
                plan.facing, plan.placements.len(), plan.chests, plan.mobs,
                plan.dispensers.len(),
            );
        }
    }
}

#[cfg(all(test,feature="qa-swamp-hut-native"))]
#[test]
fn swamp_hut_native_region_centers_and_post_support(){
    let mut sites=0;
    let mut worst=0;
    for seed in [1u64,42,191]{
        let mut valid=Vec::new();
        for rz in -5..=5{for rx in -5..=5{
            let region=(rx,rz);
            if let Some((center,facing))=minor_center(seed,region,MinorKind::WitchHut){
                assert_eq!(biome_at(seed,center.x,center.z),Biome::Swamp);
                assert_eq!(region_of(center.x,center.z),region);
                let plan=minor_plan(seed,region,MinorKind::WitchHut).unwrap();
                let other=minor_plan(seed,region,MinorKind::WitchHut).unwrap();
                assert_eq!(plan.center,center);assert_eq!(plan.facing,facing);
                assert_eq!(plan.placements,other.placements);
                assert_eq!(plan.mobs,other.mobs);
                assert_eq!(plan.mobs.len(),2);
                assert!(plan.chests.is_empty());
                assert!(plan.mobs.iter().any(|x|x.0==MobKind::Witch));
                assert!(plan.mobs.iter().any(|x|x.0==MobKind::Cat));
                let b=Builder{cells:HashMap::new(),center,facing,chests:Vec::new(),mobs:Vec::new(),dispensers:Vec::new()};
                for (dx,dz) in [(-3,-3),(3,-3),(-3,3),(3,3),(-3,0),(3,0)]{
                    let at=b.world(dx,0,dz);
                    let h=terrain_height(seed,at.x,at.z);
                    let low=(h-center.y).min(-2);
                    worst=worst.max(-low);
                    for y in low..=2{assert!(plan.placements.contains(&(b.world(dx,y,dz),SPRUCE_LOG)));}
                }
                for p in &valid{
                    let p:&IVec3=p;
                    assert!((p.x-center.x).abs()>2*RADIUS||(p.z-center.z).abs()>2*RADIUS);
                }
                valid.push(center);
                sites+=1;
            }
        }}
        println!("SWAMP_HUT_NATIVE_SEED seed={seed} count={}",valid.len());
    }
    assert!(sites>=3,"only {sites} natural huts sampled");
    println!("SWAMP_HUT_NATIVE_REGION_OK sites={sites} supports=6 worst_depth={worst} duplicate_regions=0");
}
