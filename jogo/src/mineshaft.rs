//! Minas abandonadas (mineshafts) determinísticas por seed.
//!
//! Rede subterrânea de corredores 3×3 com suportes de madeira
//! (cercas + viga de tábuas), trilhos com falhas, teias de aranha,
//! interseções 5×5, trechos de escada entre níveis, baús de saque
//! ao lado de trilho (o carrinho nasce na ativação, ver abaixo) e
//! gerador de aranhas das cavernas cercado de teias — o desenho do
//! modelo clássico (Java 1.21.1), em código próprio e sem assets.
//!
//! Posição por região de 128 blocos com hash de seed (como vila e
//! estruturas de bioma): mesma seed = mesma mina, carimbo em
//! coordenadas de mundo só em chunk novo. Em bioma quente e seco
//! (deserto, o análogo local das badlands/mesa, que não existem
//! como bioma aqui) a mina é rasa e usa tronco de carvalho escuro
//! nos suportes, como a variante mesa do clássico.
//!
//! Custo limitado: no máximo [`MAX_SEGMENTS`] corredores por mina,
//! raio [`RADIUS`] do centro, plano em cache pequeno; chunk longe
//! de qualquer centro só paga o hash das regiões vizinhas.
//!
//! Saque: entra uma única vez via `StructureState` compartilhado
//! (mesma regra do templo/navio). O baú fica no bloco ao lado do
//! trilho e um carrinho comum nasce sobre o trilho vizinho na
//! ativação — não há entidade "carrinho com baú" no jogo, então o
//! par baú+carrinho é a aproximação jogável (limitação assumida).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{biome_at, Biome};
use crate::block::{
    stairs_block, BlockId, AIR, CAVE_SPIDER_SPAWNER, CHEST, COBWEB, DARK_OAK_LOG, DIRT,
    GRAVEL, OAK_FENCE, PLANKS, RAIL, TORCH,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_ACTIVATOR_RAIL, ITEM_BEETROOT_SEEDS, ITEM_BREAD,
    ITEM_COAL, ITEM_DETECTOR_RAIL, ITEM_DIAMOND, ITEM_GLOW_BERRIES, ITEM_GOLDEN_APPLE,
    ITEM_GOLD_INGOT, ITEM_IRON_INGOT, ITEM_LAPIS, ITEM_MELON_SEEDS, ITEM_POWERED_RAIL,
    ITEM_PUMPKIN_SEEDS, ITEM_RAIL, ITEM_REDSTONE, ITEM_TORCH,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

pub const REGION_SIZE: i32 = 128;
/// Raio máximo da mina a partir do centro (pré-checagem de chunk).
pub const RADIUS: i32 = 48;
const MAX_SEGMENTS: usize = 14;
const SALT: u64 = 0x111E_5A00;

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

/// RNG determinístico do plano (SplitMix64).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut h = self.0;
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u64) as i32
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

/// Centro da mina da região, se houver: (posição dos pés no nível
/// base, variante mesa?). ~50% das regiões têm mina — no clássico
/// ela é estrutura comum do subsolo, não raridade.
pub fn mineshaft_center(seed: u64, region: (i32, i32)) -> Option<(IVec3, bool)> {
    if hash_region(seed, region, SALT ^ 0x01) % 100 >= 50 {
        return None;
    }
    let h = hash_region(seed, region, SALT);
    let cx = region.0 * REGION_SIZE + (h % REGION_SIZE as u64) as i32;
    let cz = region.1 * REGION_SIZE + ((h >> 24) % REGION_SIZE as u64) as i32;
    let mesa = biome_at(seed, cx, cz) == Biome::Desert;
    let y = if mesa {
        // Mesa do clássico: rasa, perto da superfície do deserto.
        let surface = crate::generation::terrain_height(seed, cx, cz);
        (72 + ((h >> 40) % 33) as i32).min(surface - 10).max(48)
    } else {
        // Subsolo profundo (Y exibido ≈ -38..-10).
        26 + ((h >> 40) % 29) as i32
    };
    Some((IVec3::new(cx, y, cz), mesa))
}

/// Plano de blocos da mina (coordenadas de mundo) + baús/geradores.
#[derive(Clone, Debug)]
pub struct MineshaftPlan {
    pub center: IVec3,
    pub mesa: bool,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<IVec3>,
    pub spawners: Vec<IVec3>,
}

/// Construtor com prioridade: escavação (ar) nunca apaga suporte,
/// trilho, baú ou gerador já colocados por outro corredor que cruza.
struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    chests: Vec<IVec3>,
    spawners: Vec<IVec3>,
    mesa: bool,
}

impl Builder {
    fn put(&mut self, pos: IVec3, prio: u8, block: BlockId) {
        let entry = self.cells.entry(pos).or_insert((0, AIR));
        if prio >= entry.0 {
            *entry = (prio, block);
        }
    }
    fn beam(&self) -> BlockId {
        if self.mesa { DARK_OAK_LOG } else { PLANKS }
    }
    fn pillar(&self) -> BlockId {
        if self.mesa { DARK_OAK_LOG } else { OAK_FENCE }
    }

    /// Corredor reto 3 de largura × 3 de altura a partir de `start`
    /// (célula central dos pés) na direção `dir` (0=N,1=S,2=E,3=W),
    /// com piso, trilho falhado, suportes e teias. Devolve as
    /// células centrais (para baú/gerador/ramificação).
    fn corridor(&mut self, rng: &mut Rng, start: IVec3, dir: u8, len: i32) -> Vec<IVec3> {
        let (dx, dz) = crate::block::facing_offset(dir);
        let (px, pz) = (dz, dx); // perpendicular
        let mut cells = Vec::new();
        let support_every = rng.range(4, 6);
        let support_phase = rng.range(0, support_every - 1);
        for i in 0..len {
            let c = IVec3::new(start.x + dx * i, start.y, start.z + dz * i);
            cells.push(c);
            for side in -1..=1 {
                let base = IVec3::new(c.x + px * side, c.y, c.z + pz * side);
                // Piso: tábuas no centro, cascalho/terra nas bordas.
                let floor = if side == 0 {
                    PLANKS
                } else if rng.chance(55) {
                    GRAVEL
                } else {
                    DIRT
                };
                self.put(IVec3::new(base.x, c.y - 1, base.z), 1, floor);
                for dy in 0..3 {
                    self.put(IVec3::new(base.x, c.y + dy, base.z), 0, AIR);
                }
                // Teia esparsa nos cantos superiores/laterais.
                if side != 0 && rng.chance(5) {
                    let dy = if rng.chance(60) { 2 } else { rng.range(0, 1) };
                    self.put(IVec3::new(base.x, c.y + dy, base.z), 2, COBWEB);
                }
            }
            // Trilho central com falhas (o clássico tem trechos sem).
            if rng.chance(78) {
                self.put(c, 2, RAIL);
            }
            // Suporte: pilares de cerca + viga de tábuas no topo,
            // às vezes quebrado (falta um pilar ou a viga).
            if i % support_every == support_phase && i > 0 {
                for side in [-1, 1] {
                    if rng.chance(12) {
                        continue; // pilar quebrado
                    }
                    for dy in 0..2 {
                        self.put(
                            IVec3::new(c.x + px * side, c.y + dy, c.z + pz * side),
                            3,
                            self.pillar(),
                        );
                    }
                    // Tocha no piso encostada no pilar, de vez em quando.
                    if rng.chance(30) {
                        self.put(
                            IVec3::new(c.x + px * side, c.y, c.z + pz * side),
                            4,
                            TORCH,
                        );
                    }
                }
                if !rng.chance(10) {
                    for side in -1..=1 {
                        self.put(
                            IVec3::new(c.x + px * side, c.y + 2, c.z + pz * side),
                            3,
                            self.beam(),
                        );
                    }
                }
            }
        }
        cells
    }

    /// Interseção 5×5×4 com pilares nos cantos e viga perimetral.
    fn intersection(&mut self, rng: &mut Rng, center: IVec3) {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let (x, z) = (center.x + dx, center.z + dz);
                let floor = if rng.chance(50) { PLANKS } else { GRAVEL };
                self.put(IVec3::new(x, center.y - 1, z), 1, floor);
                for dy in 0..4 {
                    self.put(IVec3::new(x, center.y + dy, z), 0, AIR);
                }
                if dx.abs() == 2 && dz.abs() == 2 {
                    for dy in 0..3 {
                        self.put(IVec3::new(x, center.y + dy, z), 3, self.pillar());
                    }
                }
                if dx.abs() == 2 || dz.abs() == 2 {
                    self.put(IVec3::new(x, center.y + 3, z), 3, self.beam());
                }
                if rng.chance(4) {
                    self.put(IVec3::new(x, center.y + 3, z), 2, COBWEB);
                }
            }
        }
        // Trilhos cruzando o centro da interseção.
        for d in -2..=2 {
            self.put(IVec3::new(center.x + d, center.y, center.z), 2, RAIL);
            self.put(IVec3::new(center.x, center.y, center.z + d), 2, RAIL);
        }
    }

    /// Trecho de escada: desce/sobe `drop` níveis em 3 blocos por
    /// nível, degraus de madeira na largura toda, sem trilho.
    /// Devolve a célula central do fim (nível novo).
    fn stairs(&mut self, rng: &mut Rng, start: IVec3, dir: u8, drop: i32) -> IVec3 {
        let (dx, dz) = crate::block::facing_offset(dir);
        let (px, pz) = (dz, dx);
        let steps = drop.abs();
        let len = steps * 3;
        // Degrau sobe em direção ao nível mais alto.
        let up_dir = if drop > 0 { dir ^ 1 } else { dir };
        for i in 0..len {
            let level = i / 3; // 0..steps-1
            let y = start.y + drop.signum() * level;
            let c = IVec3::new(start.x + dx * i, y, start.z + dz * i);
            for side in -1..=1 {
                let base = IVec3::new(c.x + px * side, y, c.z + pz * side);
                // Último bloco de cada nível é o degrau que sobe.
                if i % 3 == 2 && level + 1 < steps {
                    self.put(base, 2, stairs_block(false, up_dir));
                    self.put(IVec3::new(base.x, y - 1, base.z), 1, PLANKS);
                } else {
                    self.put(IVec3::new(base.x, y - 1, base.z), 1, PLANKS);
                    self.put(base, 0, AIR);
                }
                for dy in 1..4 {
                    self.put(IVec3::new(base.x, y + dy, base.z), 0, AIR);
                }
                if side != 0 && rng.chance(4) {
                    self.put(IVec3::new(base.x, y + 2, base.z), 2, COBWEB);
                }
            }
        }
        IVec3::new(
            start.x + dx * len,
            start.y + drop,
            start.z + dz * len,
        )
    }

    /// Fim de corredor com gerador de aranhas das cavernas cercado
    /// de teias (o clássico: gerador no chão, teia em volta).
    fn spawner_end(&mut self, rng: &mut Rng, center: IVec3) {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (x, z) = (center.x + dx, center.z + dz);
                self.put(IVec3::new(x, center.y - 1, z), 1, PLANKS);
                for dy in 0..3 {
                    self.put(IVec3::new(x, center.y + dy, z), 0, AIR);
                }
                if (dx, dz) != (0, 0) && rng.chance(75) {
                    self.put(IVec3::new(x, center.y, z), 2, COBWEB);
                    if rng.chance(50) {
                        self.put(IVec3::new(x, center.y + 1, z), 2, COBWEB);
                    }
                }
            }
        }
        self.put(center, 5, CAVE_SPIDER_SPAWNER);
        self.spawners.push(center);
    }

    fn chest(&mut self, pos: IVec3) {
        self.put(pos, 5, CHEST);
        if !self.chests.contains(&pos) {
            self.chests.push(pos);
        }
    }
}

/// Plano completo da mina da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn mineshaft_plan(seed: u64, region: (i32, i32)) -> Option<MineshaftPlan> {
    let (center, mesa) = mineshaft_center(seed, region)?;
    let mut rng = Rng(hash_region(seed, region, SALT ^ 0xBEEF));
    let mut b = Builder {
        cells: HashMap::new(),
        chests: Vec::new(),
        spawners: Vec::new(),
        mesa,
    };
    let y_min = if mesa { 40 } else { 16 };
    let y_max = if mesa { 112 } else { 72 };
    let within = |p: IVec3| {
        (p.x - center.x).abs() <= RADIUS
            && (p.z - center.z).abs() <= RADIUS
            && (y_min..=y_max).contains(&p.y)
    };

    // Rede: fila de corredores a partir da interseção central.
    b.intersection(&mut rng, center);
    let mut queue: Vec<(IVec3, u8)> = Vec::new();
    let first_dir = (rng.next() % 4) as u8;
    for k in 0..4u8 {
        let dir = (first_dir + k) % 4;
        if k == 0 || rng.chance(65) {
            let (dx, dz) = crate::block::facing_offset(dir);
            queue.push((
                IVec3::new(center.x + dx * 3, center.y, center.z + dz * 3),
                dir,
            ));
        }
    }
    let mut corridor_cells: Vec<Vec<IVec3>> = Vec::new();
    let mut segments = 0usize;
    while let Some((start, dir)) = queue.pop() {
        if segments >= MAX_SEGMENTS || !within(start) {
            continue;
        }
        segments += 1;
        let len = rng.range(12, 28);
        let (dx, dz) = crate::block::facing_offset(dir);
        let end = IVec3::new(start.x + dx * len, start.y, start.z + dz * len);
        if !within(end) {
            continue;
        }
        let cells = b.corridor(&mut rng, start, dir, len);
        // Ramificação no meio e/ou no fim: interseção + novos rumos,
        // às vezes com escada para outro nível.
        let branch_points = [cells.len() / 2, cells.len() - 1];
        for (bi, &idx) in branch_points.iter().enumerate() {
            if segments + queue.len() >= MAX_SEGMENTS {
                break;
            }
            if bi == 0 && !rng.chance(45) {
                continue;
            }
            let node = cells[idx];
            if bi == 1 {
                b.intersection(&mut rng, node);
            }
            for turn in [2u8, 3, 0] {
                // 2/3 = perpendiculares (dir^2 não é perpendicular na
                // convenção N/S/E/W; usa tabela), 0 = segue reto.
                let ndir = match turn {
                    2 => [2u8, 3, 1, 0][dir as usize],
                    3 => [3u8, 2, 0, 1][dir as usize],
                    _ => dir,
                };
                if !rng.chance(if turn == 0 { 40 } else { 50 }) {
                    continue;
                }
                let (ndx, ndz) = crate::block::facing_offset(ndir);
                let mut nstart =
                    IVec3::new(node.x + ndx * 3, node.y, node.z + ndz * 3);
                if rng.chance(25) {
                    // Escada para outro nível antes do corredor.
                    let drop = rng.range(2, 4) * if rng.chance(50) { 1 } else { -1 };
                    let stair_start =
                        IVec3::new(node.x + ndx, node.y, node.z + ndz);
                    let after = b.stairs(&mut rng, stair_start, ndir, drop);
                    nstart = IVec3::new(after.x + ndx, after.y, after.z + ndz);
                }
                if within(nstart) {
                    queue.push((nstart, ndir));
                }
            }
        }
        corridor_cells.push(cells);
    }

    // Geradores: 1–2 fins de corredor (garantido ao menos um).
    let mut ends: Vec<IVec3> = corridor_cells
        .iter()
        .filter_map(|cells| cells.last().copied())
        .collect();
    if ends.is_empty() {
        ends.push(center);
    }
    let spawner_count = if ends.len() > 2 && rng.chance(50) { 2 } else { 1 };
    for i in 0..spawner_count {
        let idx = (rng.next() as usize) % ends.len();
        let end = ends.remove(idx.min(ends.len() - 1));
        b.spawner_end(&mut rng, end);
        let _ = i;
    }

    // Baús: 2–4, na lateral de corredor com trilho no centro (o
    // carrinho nasce sobre o trilho vizinho na ativação).
    let flat: Vec<IVec3> = corridor_cells.iter().flatten().copied().collect();
    let chest_count = rng.range(2, 4) as usize;
    let mut placed = 0usize;
    let mut guard = 0usize;
    while placed < chest_count && guard < 64 && !flat.is_empty() {
        guard += 1;
        let cell = flat[(rng.next() as usize) % flat.len()];
        // Lateral: perpendicular ao corredor é desconhecida aqui;
        // qualquer vizinho horizontal serve se não for centro de
        // outro corredor (prioridade do baú vence trilho/teia).
        let side = (rng.next() % 4) as u8;
        let (sx, sz) = crate::block::facing_offset(side);
        let pos = IVec3::new(cell.x + sx, cell.y, cell.z + sz);
        if b.chests.iter().any(|c| (c.x - pos.x).abs() + (c.z - pos.z).abs() < 6) {
            continue;
        }
        // Garante trilho no centro para o carrinho.
        b.put(cell, 2, RAIL);
        b.chest(pos);
        placed += 1;
    }
    if b.chests.is_empty() {
        // Mina mínima (só interseção): baú garantido na borda dela.
        b.chest(IVec3::new(center.x + 2, center.y, center.z));
    }

    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, id))| (pos, id)).collect();
    placements.sort_unstable_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(MineshaftPlan {
        center,
        mesa,
        placements,
        chests: b.chests,
        spawners: b.spawners,
    })
}

type PlanCache = HashMap<(u64, (i32, i32)), Option<Arc<MineshaftPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32)) -> Option<Arc<MineshaftPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region)) {
        return plan.clone();
    }
    let plan = mineshaft_plan(seed, region).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert((seed, region), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<MineshaftPlan>> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - RADIUS, oz - RADIUS);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + RADIUS, oz + CHUNK_SIZE + RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            let Some((center, _)) = mineshaft_center(seed, (rx, rz)) else {
                continue;
            };
            // Centro longe demais do retângulo do chunk: nem monta.
            let dx = (center.x - (ox + CHUNK_SIZE / 2)).abs();
            let dz = (center.z - (oz + CHUNK_SIZE / 2)).abs();
            if dx <= RADIUS + CHUNK_SIZE && dz <= RADIUS + CHUNK_SIZE {
                if let Some(plan) = cached_plan(seed, (rx, rz)) {
                    out.push(plan);
                }
            }
        }
    }
    out
}

/// Geradores de aranha das cavernas perto de um ponto (para o
/// spawner de mobs; plano em cache, regiões 3×3).
pub fn spawners_near(seed: u64, x: i32, z: i32) -> Vec<IVec3> {
    let (rx, rz) = region_of(x, z);
    let mut out = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) {
                out.extend(plan.spawners.iter().copied());
            }
        }
    }
    out
}

/// Saque do baú da mina: tabela vanilla quando o arquivo do jogador
/// converte inteira; senão sorteio próprio nos pesos do clássico
/// (trilhos, tochas, comida, minérios, sementes, maçã dourada rara).
pub fn chest_loot(seed: u64, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    let h = hash_region(seed, (pos.x, pos.z), SALT ^ (pos.y as u64) ^ 0x1007);
    if let Some(data) = crate::vanilla_data::global() {
        if let Some(loot) = data.chest_loot_roll(
            crate::vanilla_loot::ChestLootKind::Mineshaft,
            h,
            registry,
        ) {
            if !loot.is_empty() {
                return loot;
            }
        }
    }
    // (item, peso, min, max) — pesos do abandoned_mineshaft clássico.
    const TABLE: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_RAIL, 20, 4, 8),
        (ITEM_TORCH, 15, 1, 16),
        (ITEM_BREAD, 15, 1, 1),
        (ITEM_COAL, 10, 3, 8),
        (ITEM_IRON_INGOT, 10, 1, 5),
        (ITEM_MELON_SEEDS, 10, 2, 4),
        (ITEM_PUMPKIN_SEEDS, 10, 2, 4),
        (ITEM_BEETROOT_SEEDS, 10, 2, 4),
        (ITEM_ACTIVATOR_RAIL, 5, 1, 3),
        (ITEM_DETECTOR_RAIL, 5, 1, 3),
        (ITEM_POWERED_RAIL, 5, 1, 3),
        (ITEM_LAPIS, 5, 4, 9),
        (ITEM_REDSTONE, 5, 4, 9),
        (ITEM_GOLD_INGOT, 5, 1, 3),
        (ITEM_GLOW_BERRIES, 5, 1, 3),
        (ITEM_DIAMOND, 3, 1, 2),
        (ITEM_GOLDEN_APPLE, 1, 1, 1),
    ];
    let total: u64 = TABLE.iter().map(|e| e.1).sum();
    let mut rng = Rng(h);
    let rolls = rng.range(3, 5);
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
    loot
}

/// Entrega o saque dos baús de mina perto do jogador, uma única vez
/// (mesmo `StructureState` do templo/navio), e nasce um carrinho
/// sobre o trilho vizinho de cada baú entregue. Baú quebrado antes
/// de abrir marca como entregue; chunk não carregado não marca.
#[allow(clippy::too_many_arguments)]
pub fn activate_mineshafts(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    carts: &mut crate::minecart::CartFleet,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    let (rx, rz) = region_of(player_x as i32, player_z as i32);
    let mut delivered_now = 0;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) else {
                continue;
            };
            for &pos in &plan.chests {
                if state.delivered.contains(&pos) {
                    continue;
                }
                let ddx = pos.x as f32 - player_x;
                let ddz = pos.z as f32 - player_z;
                if ddx * ddx + ddz * ddz > 64.0 * 64.0 {
                    continue;
                }
                if world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_none() {
                    continue;
                }
                state.delivered.insert(pos);
                if crate::block::is_chest(world.get_block(pos)) {
                    let entry = chests.entry(pos).or_default();
                    for (slot, stack) in
                        entry.slots.iter_mut().zip(chest_loot(seed, pos, registry))
                    {
                        *slot = Some(stack);
                    }
                    delivered_now += 1;
                    chest_changed(pos);
                    // Carrinho sobre o trilho vizinho (par do baú).
                    for side in 0..4u8 {
                        let (sx, sz) = crate::block::facing_offset(side);
                        let rail = IVec3::new(pos.x + sx, pos.y, pos.z + sz);
                        if world.get_block(rail) == RAIL {
                            carts.place(world, rail, 0.0);
                            break;
                        }
                    }
                }
            }
        }
    }
    delivered_now
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockRegistry, OAK_FENCE};
    use crate::chunk::Chunk;

    /// Primeira região com mina varrendo a partir da origem.
    fn first_mine(seed: u64) -> ((i32, i32), MineshaftPlan) {
        for rz in -4..=4 {
            for rx in -4..=4 {
                if let Some(plan) = mineshaft_plan(seed, (rx, rz)) {
                    return ((rx, rz), plan);
                }
            }
        }
        panic!("seed {seed} sem mina em 9x9 regiões");
    }

    fn count(plan: &MineshaftPlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn plano_tem_corredores_suportes_trilhos_teias_baus_e_gerador() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first_mine(seed);
            assert!(count(&plan, AIR) > 400, "seed {seed}: escavação pequena");
            assert!(count(&plan, RAIL) > 20, "seed {seed}: poucos trilhos");
            assert!(count(&plan, COBWEB) > 5, "seed {seed}: poucas teias");
            let supports = count(&plan, OAK_FENCE) + count(&plan, DARK_OAK_LOG);
            assert!(supports > 10, "seed {seed}: poucos suportes");
            assert!(count(&plan, PLANKS) > 20, "seed {seed}: poucas tábuas");
            assert!(!plan.chests.is_empty(), "seed {seed}: sem baú");
            assert!(!plan.spawners.is_empty(), "seed {seed}: sem gerador");
            assert_eq!(
                count(&plan, CAVE_SPIDER_SPAWNER),
                plan.spawners.len(),
                "seed {seed}: gerador do plano != placements"
            );
            // Gerador cercado de teia: vizinhos horizontais têm teia.
            for &s in &plan.spawners {
                let webs = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .filter(|&&(dx, dz)| {
                        plan.placements.iter().any(|(p, b)| {
                            *b == COBWEB && p.x == s.x + dx && p.z == s.z + dz
                                && (p.y == s.y || p.y == s.y + 1)
                        })
                    })
                    .count();
                assert!(webs >= 2, "seed {seed}: gerador {s:?} sem teias ({webs})");
            }
            // Tudo dentro do raio/custo limitado.
            assert!(plan.placements.len() < 20_000);
            for (p, _) in &plan.placements {
                assert!((p.x - plan.center.x).abs() <= RADIUS + 2);
                assert!((p.z - plan.center.z).abs() <= RADIUS + 2);
            }
        }
    }

    #[test]
    fn relatorio_numeros_seed42() {
        let (region, plan) = first_mine(42);
        eprintln!(
            "MINA seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} mesa={} placements={} ar={} trilhos={} teias={} cercas={} tabuas={} tochas={} baus={:?} geradores={:?}",
            plan.center.x, plan.center.y, plan.center.z, plan.center.y - 64,
            plan.mesa, plan.placements.len(), count(&plan, AIR),
            count(&plan, RAIL), count(&plan, COBWEB), count(&plan, OAK_FENCE),
            count(&plan, PLANKS), count(&plan, TORCH), plan.chests, plan.spawners,
        );
        for seed in [42u64, 1, 20261223] {
            let mut best: Option<MineshaftPlan> = None;
            for rz in -2..=2 {
                for rx in -2..=2 {
                    if let Some(p) = mineshaft_plan(seed, (rx, rz)) {
                        let d = p.center.x * p.center.x + p.center.z * p.center.z;
                        if best.as_ref().map(|b| {
                            d < b.center.x * b.center.x + b.center.z * b.center.z
                        }).unwrap_or(true) {
                            best = Some(p);
                        }
                    }
                }
            }
            let p = best.expect("mina perto da origem");
            eprintln!(
                "MINA-PERTO seed={seed} centro=({},{},{}) exibido_y={} mesa={} placements={} trilhos={} teias={} baus={} geradores={:?}",
                p.center.x, p.center.y, p.center.z, p.center.y - 64, p.mesa,
                p.placements.len(), count(&p, RAIL), count(&p, COBWEB),
                p.chests.len(), p.spawners,
            );
        }
    }

    #[test]
    fn plano_deterministico_por_seed() {
        let (region, a) = first_mine(42);
        let b = mineshaft_plan(42, region).unwrap();
        assert_eq!(a.placements, b.placements);
        assert_eq!(a.chests, b.chests);
        assert_eq!(a.spawners, b.spawners);
        assert_eq!(a.center, b.center);
    }

    #[test]
    fn geracao_normal_carimba_mina_no_chunk() {
        // Antes desta frente: 0 ocorrências. Agora o chunk do centro
        // gerado pelo caminho normal traz trilho/teia/gerador/baú.
        let seed = 42u64;
        let (_, plan) = first_mine(seed);
        let mut found = HashMap::new();
        let cpos = ChunkPos::from_world(plan.center.x, plan.center.z);
        for dz in -3..=3 {
            for dx in -3..=3 {
                let chunk: Chunk = crate::generation::generate_chunk(
                    seed,
                    ChunkPos::new(cpos.x + dx, cpos.z + dz),
                );
                for lz in 0..16 {
                    for lx in 0..16 {
                        for y in 0..256 {
                            *found.entry(chunk.get(lx, y, lz)).or_insert(0usize) += 1;
                        }
                    }
                }
            }
        }
        assert!(found.get(&RAIL).copied().unwrap_or(0) > 20, "sem trilhos no mundo gerado");
        assert!(found.get(&COBWEB).copied().unwrap_or(0) > 5, "sem teias no mundo gerado");
        assert!(
            found.get(&CAVE_SPIDER_SPAWNER).copied().unwrap_or(0) >= 1,
            "sem gerador no mundo gerado"
        );
        assert!(found.get(&CHEST).copied().unwrap_or(0) >= 1, "sem baú no mundo gerado");
        // Determinismo do chunk inteiro (mesma seed+posição).
        let a = crate::generation::generate_chunk(seed, cpos);
        let b = crate::generation::generate_chunk(seed, cpos);
        for lz in 0..16 {
            for lx in 0..16 {
                for y in 0..256 {
                    assert_eq!(a.get(lx, y, lz), b.get(lx, y, lz));
                }
            }
        }
    }

    #[test]
    fn saque_da_mina_nao_vazio_e_deterministico() {
        let registry = ItemRegistry::new();
        let (_, plan) = first_mine(7);
        for &chest in &plan.chests {
            let loot = chest_loot(7, chest, &registry);
            assert!(!loot.is_empty(), "baú {chest:?} vazio");
            assert!(loot.iter().all(|s| s.count > 0));
            let again = chest_loot(7, chest, &registry);
            assert_eq!(
                loot.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>(),
                again.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>()
            );
        }
    }

    fn world_with_mine(seed: u64) -> (World, MineshaftPlan) {
        let (_, plan) = first_mine(seed);
        let mut world = World::new(seed);
        let cpos = ChunkPos::from_world(plan.center.x, plan.center.z);
        let mut chunks = Vec::new();
        for dz in -4..=4 {
            for dx in -4..=4 {
                chunks.push(crate::generation::generate_chunk(
                    seed,
                    ChunkPos::new(cpos.x + dx, cpos.z + dz),
                ));
            }
        }
        world.insert_chunks_batch(chunks);
        (world, plan)
    }

    #[test]
    fn gerador_gera_aranha_das_cavernas_perto_do_jogador() {
        let seed = 42u64;
        let (world, plan) = world_with_mine(seed);
        let spawner = plan.spawners[0];
        assert_eq!(world.get_block(spawner), CAVE_SPIDER_SPAWNER);
        let player = crate::math::Vec3::new(
            spawner.x as f32 + 3.5,
            spawner.y as f32,
            spawner.z as f32 + 0.5,
        );
        let mut spawner_mob = crate::mobs::Spawner::new(seed);
        let mut got = None;
        for _ in 0..40 {
            if let Some(mob) = spawner_mob.tick_difficulty(
                &world,
                &[],
                player,
                1.0,
                0.5,
                10,
            ) {
                if mob.kind == crate::mobs::MobKind::CaveSpider {
                    got = Some(mob);
                    break;
                }
            }
        }
        let mob = got.expect("gerador da mina não gerou aranha das cavernas");
        assert!((mob.pos.x - spawner.x as f32).abs() < 4.0);
        // Longe (>16) não gera aranha da mina.
        // Ponto longe de TODOS os geradores conhecidos (pode haver
        // segundo gerador ou mina vizinha a 40 blocos).
        let known = spawners_near(seed, spawner.x, spawner.z);
        let mut far = None;
        for d in [40, 60, 80, 100, 120] {
            let cand = crate::math::Vec3::new(
                spawner.x as f32 + d as f32 + 0.5,
                spawner.y as f32,
                spawner.z as f32 + 0.5,
            );
            if known.iter().all(|s| {
                let dx = cand.x - s.x as f32;
                let dz = cand.z - s.z as f32;
                dx * dx + dz * dz > 20.0 * 20.0
            }) {
                far = Some(cand);
                break;
            }
        }
        let far = far.expect("sem ponto longe dos geradores");
        let mut s2 = crate::mobs::Spawner::new(seed);
        for _ in 0..20 {
            if let Some(mob) = s2.tick_difficulty(&world, &[], far, 1.0, 0.5, 10) {
                assert_ne!(mob.kind, crate::mobs::MobKind::CaveSpider);
            }
        }
    }

    #[test]
    fn ativacao_entrega_saque_e_carrinho_uma_vez() {
        let seed = 42u64;
        let (world, plan) = world_with_mine(seed);
        let chest = plan.chests[0];
        assert_eq!(world.get_block(chest), CHEST);
        let registry = ItemRegistry::new();
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let mut carts = crate::minecart::CartFleet::default();
        let delivered = activate_mineshafts(
            seed,
            &world,
            &mut chests,
            &mut state,
            &mut carts,
            &registry,
            chest.x as f32,
            chest.z as f32,
            |_| {},
        );
        assert!(delivered >= 1);
        let entry = chests.get(&chest).expect("baú sem estado");
        assert!(
            entry.slots.iter().any(|s| s.is_some()),
            "baú da mina vazio após ativação"
        );
        assert!(!carts.carts().is_empty(), "carrinho não nasceu no trilho");
        // Segunda ativação não reenche nem duplica carrinho.
        let carts_before = carts.carts().len();
        let again = activate_mineshafts(
            seed,
            &world,
            &mut chests,
            &mut state,
            &mut carts,
            &registry,
            chest.x as f32,
            chest.z as f32,
            |_| {},
        );
        assert_eq!(again, 0);
        assert_eq!(carts.carts().len(), carts_before);
    }

    #[test]
    fn teia_freia_jogador() {
        let seed = 42u64;
        let (mut world, plan) = world_with_mine(seed);
        // Arena mínima sobre a mina: chão de pedra e teia no corpo.
        let base = IVec3::new(plan.center.x, 200, plan.center.z);
        for dx in -2..=4 {
            for dz in -2..=2 {
                world.set_block_quiet(
                    IVec3::new(base.x + dx, base.y - 1, base.z + dz),
                    crate::block::STONE,
                );
                for dy in 0..3 {
                    world.set_block_quiet(
                        IVec3::new(base.x + dx, base.y + dy, base.z + dz),
                        AIR,
                    );
                }
            }
        }
        let walk = |world: &World| {
            let mut player = crate::physics::Player::new(crate::math::Vec3::new(
                base.x as f32 + 0.5,
                base.y as f32,
                base.z as f32 + 0.5,
            ));
            player.on_ground = true;
            for _ in 0..20 {
                player.update(
                    world,
                    crate::math::Vec3::new(1.0, 0.0, 0.0),
                    false,
                    false,
                    0.05,
                );
            }
            player.pos.x - (base.x as f32 + 0.5)
        };
        let free = walk(&world);
        for dx in 0..=4 {
            world.set_block_quiet(IVec3::new(base.x + dx, base.y, base.z), COBWEB);
            world.set_block_quiet(IVec3::new(base.x + dx, base.y + 1, base.z), COBWEB);
        }
        let stuck = walk(&world);
        assert!(free > 3.0, "sem teia andou pouco: {free}");
        assert!(stuck < free * 0.45, "teia não freou: livre {free}, teia {stuck}");
    }

    #[test]
    fn variante_mesa_existe_em_deserto() {
        // Varre seeds/regiões até achar mina mesa (deserto): rasa e
        // com tronco de carvalho escuro nos suportes.
        for seed in 0..40u64 {
            for rz in -6..=6 {
                for rx in -6..=6 {
                    if let Some(plan) = mineshaft_plan(seed, (rx, rz)) {
                        if plan.mesa {
                            assert!(plan.center.y >= 48, "mesa profunda demais");
                            assert!(
                                count(&plan, DARK_OAK_LOG) > 5,
                                "mesa sem suporte escuro"
                            );
                            assert!(!plan.spawners.is_empty());
                            return;
                        }
                    }
                }
            }
        }
        panic!("nenhuma mina mesa em 40 seeds x 13x13 regiões");
    }

    #[test]
    fn blocos_novos_registrados() {
        let registry = BlockRegistry::new();
        let web = registry.get(COBWEB);
        assert!(!web.solid && !web.opaque, "teia não colide nem veda luz");
        let spawner = registry.get(CAVE_SPIDER_SPAWNER);
        assert!(spawner.solid && spawner.opaque, "gerador é cubo sólido");
        assert!(crate::block::is_full_cube(CAVE_SPIDER_SPAWNER));
        assert!(!crate::block::is_full_cube(COBWEB));
    }
}
