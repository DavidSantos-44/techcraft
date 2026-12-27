//! Monumento oceânico (ocean monument) determinístico por seed.
//!
//! Estrutura de prismarina em oceano profundo, no desenho do modelo
//! clássico (Java 1.21.1), em código próprio e sem assets: base
//! retangular com alas, salas internas inundadas, sala do núcleo com
//! 2×2×2 blocos de ouro cercados de prismarina escura, duas salas de
//! esponjas molhadas, lanternas do mar, três anciões guardiões (um no
//! salão central alto, um em cada ala) e guardiões patrulhando.
//! Sem baú, como no clássico: o saque é o núcleo de ouro, as esponjas
//! e os drops dos anciões/guardiões.
//!
//! Posição por região de 256 blocos com hash de seed (como mina/vila):
//! o candidato só vira monumento se o fundo do oceano sob a pegada
//! inteira for profundo (amostras de `terrain_height`), então ele
//! nunca nasce enterrado na praia nem flutuando sobre terra. A base
//! fica em `SEA_LEVEL - 24` (topo logo abaixo da superfície, como no
//! clássico) e pilares de fundação descem até o fundo amostrado.
//!
//! IDs de bloco a partir de 1400 (1200..=1276 cavernas, 1300 é de
//! outra frente); itens a partir de 1400 em `item.rs`; tiles no fim
//! do atlas em `texture.rs`, sem deslocar índice antigo.
//!
//! Custo limitado: plano em cache pequeno, ~45×37×22 voxels, montado
//! só para chunk que cruza a pegada; chunk longe só paga o hash das
//! regiões vizinhas. Anciões nascem uma única vez via
//! `StructureState` (mesma regra do saque de templo/mina); guardiões
//! repovoam pelo spawner comum perto do monumento.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::block::{BlockId, GOLD_BLOCK, WATER};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::geography::SEA_LEVEL;
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::structures::StructureState;
use crate::world::World;

pub const PRISMARINE: BlockId = BlockId(1400);
pub const PRISMARINE_BRICKS: BlockId = BlockId(1401);
pub const DARK_PRISMARINE: BlockId = BlockId(1402);
pub const SEA_LANTERN: BlockId = BlockId(1403);
pub const SPONGE: BlockId = BlockId(1404);
pub const WET_SPONGE: BlockId = BlockId(1405);
pub const LAST: BlockId = WET_SPONGE;

pub fn is_monument_block(id: BlockId) -> bool {
    (PRISMARINE.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        PRISMARINE => "prismarine",
        PRISMARINE_BRICKS => "prismarine_bricks",
        DARK_PRISMARINE => "dark_prismarine",
        SEA_LANTERN => "sea_lantern",
        SPONGE => "sponge",
        WET_SPONGE => "wet_sponge",
        _ => return None,
    })
}

pub const REGION_SIZE: i32 = 256;
/// Meia-pegada máxima (x) a partir do centro; pré-checagem de chunk.
pub const RADIUS: i32 = 26;
const HALF_X: i32 = 22;
const HALF_Z: i32 = 18;
/// Piso do monumento: 24 abaixo do nível do mar (clássico: base ~39
/// com mar em 63; aqui mar em 127, base em 103, exibido -25).
pub const BASE_Y: i32 = SEA_LEVEL - 24;
const SALT: u64 = 0x0CEA_1100;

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
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

/// Centro candidato da região (sem checar oceano): posição do piso e
/// orientação da entrada (0=N,1=S,2=E,3=W, convenção de facing).
fn candidate(seed: u64, region: (i32, i32)) -> (IVec3, u8) {
    let h = hash_region(seed, region, SALT);
    // Margem para a pegada caber folgada na região.
    let span = REGION_SIZE - 2 * (RADIUS + 6);
    let cx = region.0 * REGION_SIZE + RADIUS + 6 + (h % span as u64) as i32;
    let cz = region.1 * REGION_SIZE + RADIUS + 6 + ((h >> 24) % span as u64) as i32;
    (IVec3::new(cx, BASE_Y, cz), ((h >> 48) % 4) as u8)
}

/// O fundo sob a pegada é oceano profundo de verdade? Amostras em
/// grade 5×5: todas bem abaixo da base (nada de praia enterrando o
/// monumento) e nenhuma rasa demais para a fundação alcançar.
fn deep_enough(seed: u64, center: IVec3) -> bool {
    for iz in -2..=2 {
        for ix in -2..=2 {
            let h = crate::generation::terrain_height(
                seed,
                center.x + ix * (HALF_X / 2),
                center.z + iz * (HALF_Z / 2),
            );
            if h > BASE_Y - 2 || h < BASE_Y - 40 {
                return false;
            }
        }
    }
    true
}

/// Centro do monumento da região, se o candidato cair em oceano
/// profundo: (piso, orientação da entrada).
pub fn monument_center(seed: u64, region: (i32, i32)) -> Option<(IVec3, u8)> {
    let (center, facing) = candidate(seed, region);
    deep_enough(seed, center).then_some((center, facing))
}

/// Plano de blocos do monumento (coordenadas de mundo) + nascimentos.
#[derive(Clone, Debug)]
pub struct MonumentPlan {
    pub center: IVec3,
    pub facing: u8,
    pub placements: Vec<(IVec3, BlockId)>,
    /// Os três anciões (salão central alto + uma ala de cada lado).
    pub elders: Vec<IVec3>,
    /// Pontos de patrulha dos guardiões comuns.
    pub guardian_posts: Vec<IVec3>,
    /// Núcleo de ouro 2×2×2 (saque principal).
    pub gold_core: Vec<IVec3>,
    pub sponges: Vec<IVec3>,
}

/// Construtor com prioridade: água de enchimento nunca apaga parede,
/// pilar, esponja ou núcleo já colocados.
struct Builder {
    cells: HashMap<IVec3, (u8, BlockId)>,
    center: IVec3,
    facing: u8,
}

impl Builder {
    /// Local (dx, dy, dz) com a entrada voltada para -Z local, girado
    /// para a orientação do plano. dy é acima do piso (0 = piso).
    fn world(&self, dx: i32, dy: i32, dz: i32) -> IVec3 {
        let (rx, rz) = match self.facing {
            0 => (dx, dz),   // entrada ao norte (-Z)
            1 => (-dx, -dz), // sul
            2 => (-dz, dx),  // leste (+X)
            _ => (dz, -dx),  // oeste
        };
        IVec3::new(self.center.x + rx, self.center.y + dy, self.center.z + rz)
    }
    fn put(&mut self, dx: i32, dy: i32, dz: i32, prio: u8, block: BlockId) {
        let pos = self.world(dx, dy, dz);
        let entry = self.cells.entry(pos).or_insert((0, WATER));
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
    /// Parede retangular oca (perímetro) entre y0..=y1.
    fn walls(&mut self, hx: i32, hz: i32, y0: i32, y1: i32, block: BlockId) {
        for dx in -hx..=hx {
            for dy in y0..=y1 {
                self.put(dx, dy, -hz, 3, block);
                self.put(dx, dy, hz, 3, block);
            }
        }
        for dz in -hz..=hz {
            for dy in y0..=y1 {
                self.put(-hx, dy, dz, 3, block);
                self.put(hx, dy, dz, 3, block);
            }
        }
    }
}

pub fn monument_plan(seed: u64, region: (i32, i32)) -> Option<MonumentPlan> {
    let (center, facing) = monument_center(seed, region)?;
    let mut rng = Rng(hash_region(seed, region, SALT ^ 0xB10C));
    let mut b = Builder { cells: HashMap::new(), center, facing };

    // Fundação: pilares sob o piso descendo ao fundo amostrado (grade
    // esparsa: custo de terrain_height limitado a 8×7 amostras).
    for gz in -3..=3 {
        for gx in -4..=4 {
            let (dx, dz) = (gx * 5, gz * 5);
            let w = b.world(dx, 0, dz);
            let floor = crate::generation::terrain_height(seed, w.x, w.z);
            let depth = (BASE_Y - floor).clamp(1, 40);
            for dy in -depth..0 {
                b.put(dx, dy, dz, 2, PRISMARINE_BRICKS);
            }
        }
    }

    // Piso: tijolos na borda, prismarina no campo, escura na grade e
    // lanternas do mar em cruz (luz do salão, como no clássico).
    for dz in -HALF_Z..=HALF_Z {
        for dx in -HALF_X..=HALF_X {
            let border = dx.abs() == HALF_X || dz.abs() == HALF_Z;
            let block = if border {
                PRISMARINE_BRICKS
            } else if dx % 6 == 0 && dz % 6 == 0 {
                SEA_LANTERN
            } else if dx % 6 == 0 || dz % 6 == 0 {
                DARK_PRISMARINE
            } else {
                PRISMARINE
            };
            b.put(dx, 0, dz, 3, block);
        }
    }

    // Interior inundado (água de enchimento, prioridade mínima).
    b.box_fill(-HALF_X + 1, HALF_X - 1, 1, 12, -HALF_Z + 1, HALF_Z - 1, 0, WATER);

    // Paredes externas com faixa escura e lanternas embutidas.
    b.walls(HALF_X, HALF_Z, 1, 12, PRISMARINE_BRICKS);
    for dx in -HALF_X..=HALF_X {
        for dz in [-HALF_Z, HALF_Z] {
            b.put(dx, 6, dz, 4, DARK_PRISMARINE);
            if dx % 8 == 0 {
                b.put(dx, 9, dz, 4, SEA_LANTERN);
            }
        }
    }
    for dz in -HALF_Z..=HALF_Z {
        for dx in [-HALF_X, HALF_X] {
            b.put(dx, 6, dz, 4, DARK_PRISMARINE);
            if dz % 8 == 0 {
                b.put(dx, 9, dz, 4, SEA_LANTERN);
            }
        }
    }
    // Cantos em prismarina escura, do piso ao teto.
    for sx in [-1, 1] {
        for sz in [-1, 1] {
            for dy in 1..=13 {
                b.put(sx * HALF_X, dy, sz * HALF_Z, 5, DARK_PRISMARINE);
            }
        }
    }

    // Entrada frontal (-Z local): vão de 5×6, pórtico com pilares e
    // degraus de tijolos descendo para o oceano.
    b.box_fill(-2, 2, 1, 6, -HALF_Z, -HALF_Z, 6, WATER);
    for sx in [-4, 4] {
        for dy in 1..=8 {
            b.put(sx, dy, -HALF_Z - 2, 5, PRISMARINE_BRICKS);
        }
        b.put(sx, 9, -HALF_Z - 2, 5, SEA_LANTERN);
    }
    b.box_fill(-4, 4, 9, 9, -HALF_Z - 2, -HALF_Z - 2, 5, DARK_PRISMARINE);
    for step in 0..3 {
        b.box_fill(
            -3, 3, -step, -step,
            -HALF_Z - 1 - step, -HALF_Z - 1 - step,
            4, PRISMARINE_BRICKS,
        );
    }

    // Telhado escalonado: três degraus de tijolos com friso escuro e
    // lanternas, fechando o salão (topo 5 abaixo da superfície).
    for (level, shrink) in [(13, 0), (14, 3), (15, 6), (16, 9)] {
        let (hx, hz) = (HALF_X - shrink, HALF_Z - shrink);
        for dz in -hz..=hz {
            for dx in -hx..=hx {
                let rim = dx.abs() == hx || dz.abs() == hz;
                let block = if rim {
                    DARK_PRISMARINE
                } else if dx % 8 == 0 && dz % 8 == 0 {
                    SEA_LANTERN
                } else {
                    PRISMARINE_BRICKS
                };
                b.put(dx, level, dz, 3, block);
            }
        }
    }
    // Lanterna central do topo (farol do monumento).
    b.put(0, 17, 0, 5, SEA_LANTERN);
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        b.put(dx, 17, dz, 5, DARK_PRISMARINE);
    }

    // Pilares internos do salão (grade 8×8, fora da sala do núcleo).
    for dx in [-16, -8, 8, 16] {
        for dz in [-12, -4, 4, 12] {
            for dy in 1..=12 {
                b.put(dx, dy, dz, 4, if dy == 6 { DARK_PRISMARINE } else { PRISMARINE_BRICKS });
            }
            b.put(dx, 11, dz, 5, SEA_LANTERN);
        }
    }

    // Sala do núcleo: paredes próprias com vão de entrada, teto e o
    // 2×2×2 de ouro cercado de prismarina escura (saque do clássico).
    b.walls(6, 6, 1, 8, PRISMARINE_BRICKS);
    b.box_fill(-6, 6, 9, 9, -6, 6, 3, PRISMARINE_BRICKS);
    b.box_fill(-1, 1, 1, 4, -6, -6, 6, WATER); // porta da sala
    for dx in -6..=6 {
        b.put(dx, 5, -6, 4, DARK_PRISMARINE);
        b.put(dx, 5, 6, 4, DARK_PRISMARINE);
    }
    let mut gold_core = Vec::new();
    for dz in -1..=0 {
        for dx in -1..=0 {
            for dy in 2..=3 {
                b.put(dx, dy, dz, 8, GOLD_BLOCK);
                gold_core.push(b.world(dx, dy, dz));
            }
        }
    }
    // Casca escura ao redor do ouro (o jogador minera para abrir).
    for dz in -2..=1 {
        for dx in -2..=1 {
            for dy in 1..=4 {
                let inner = (-1..=0).contains(&dx) && (-1..=0).contains(&dz) && (2..=3).contains(&dy);
                if !inner {
                    b.put(dx, dy, dz, 7, DARK_PRISMARINE);
                }
            }
        }
    }
    b.put(0, 10, 0, 5, SEA_LANTERN);

    // Alas laterais: divisórias com vão, salas de esponja molhada no
    // fundo de cada ala (pilhas no teto/piso, como no clássico).
    let mut sponges = Vec::new();
    for side in [-1i32, 1] {
        let wall_x = side * 10;
        for dz in -HALF_Z + 1..HALF_Z {
            for dy in 1..=10 {
                if dz.abs() <= 2 && dy <= 5 {
                    continue; // vão de passagem para a ala
                }
                b.put(wall_x, dy, dz, 3, PRISMARINE_BRICKS);
            }
        }
        // Sala de esponjas: caixa no fundo da ala com porta.
        let (x0, x1) = if side < 0 { (-HALF_X + 1, -15) } else { (15, HALF_X - 1) };
        for dz in -6i32..=6 {
            for dy in 1..=7 {
                if dz.abs() <= 1 && dy <= 4 {
                    continue;
                }
                b.put(if side < 0 { -14 } else { 14 }, dy, dz, 3, PRISMARINE);
            }
        }
        for dz in [-6, 6] {
            for dx in x0..=x1 {
                for dy in 1..=7 {
                    b.put(dx, dy, dz, 3, PRISMARINE);
                }
            }
        }
        b.box_fill(x0, x1, 8, 8, -6, 6, 3, PRISMARINE_BRICKS);
        // Pilhas de esponja molhada (sorteio determinístico da sala).
        for dz in -5..=5 {
            for dx in x0 + 1..x1 {
                if rng.chance(38) {
                    b.put(dx, 7, dz, 6, WET_SPONGE);
                    sponges.push(b.world(dx, 7, dz));
                }
                if rng.chance(16) {
                    b.put(dx, 1, dz, 6, WET_SPONGE);
                    sponges.push(b.world(dx, 1, dz));
                }
            }
        }
        b.put(side * 18, 9, 0, 5, SEA_LANTERN);
    }

    // Salas dos fundos: divisória norte/sul com vãos e lanternas.
    for dz_wall in [-10, 10] {
        for dx in -9i32..=9 {
            for dy in 1..=10 {
                if dx.abs() <= 2 && dy <= 5 {
                    continue;
                }
                b.put(dx, dy, dz_wall, 3, PRISMARINE);
            }
        }
    }

    let elders = vec![
        b.world(0, 11, 0),     // salão central alto (sobre o núcleo)
        b.world(-16, 5, 0),    // ala oeste
        b.world(16, 5, 0),     // ala leste
    ];
    let guardian_posts = vec![
        b.world(0, 4, -14),
        b.world(0, 4, 14),
        b.world(-16, 4, -12),
        b.world(16, 4, -12),
        b.world(-16, 4, 12),
        b.world(16, 4, 12),
        b.world(-12, 6, 0),
        b.world(12, 6, 0),
    ];

    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, block))| (pos, block)).collect();
    placements.sort_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(MonumentPlan {
        center,
        facing,
        placements,
        elders,
        guardian_posts,
        gold_core,
        sponges,
    })
}

type PlanCache = HashMap<(u64, (i32, i32)), Option<Arc<MonumentPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32)) -> Option<Arc<MonumentPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region)) {
        return plan.clone();
    }
    let plan = monument_plan(seed, region).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert((seed, region), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<MonumentPlan>> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - RADIUS, oz - RADIUS);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + RADIUS, oz + CHUNK_SIZE + RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            // Candidato longe do chunk: nem paga a checagem de fundo.
            let (center, _) = candidate(seed, (rx, rz));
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

/// Plano perto de um ponto (spawner/ativação), se houver.
pub fn plan_near(seed: u64, x: i32, z: i32) -> Option<Arc<MonumentPlan>> {
    let (rx, rz) = region_of(x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (center, _) = candidate(seed, (rx + dx, rz + dz));
            if (center.x - x).abs() <= RADIUS + 32 && (center.z - z).abs() <= RADIUS + 32 {
                if let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) {
                    return Some(plan);
                }
            }
        }
    }
    None
}

/// Nasce os três anciões uma única vez quando o jogador chega perto
/// (marcadores no mesmo `StructureState` do saque único). Ancião que
/// morreu não renasce, como no clássico. Devolve quantos nasceram.
pub fn activate_monument(
    seed: u64,
    world: &World,
    mobs: &mut Vec<Mob>,
    state: &mut StructureState,
    player_pos: Vec3,
) -> usize {
    let Some(plan) = plan_near(seed, player_pos.x as i32, player_pos.z as i32) else {
        return 0;
    };
    let mut spawned = 0;
    for &pos in &plan.elders {
        if state.delivered.contains(&pos) {
            continue;
        }
        let d = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5) - player_pos;
        if d.length() > 64.0 {
            continue;
        }
        if world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_none() {
            continue;
        }
        state.delivered.insert(pos);
        let mob_seed = hash_region(seed, (pos.x, pos.z), SALT ^ 0xE1DE);
        let mut elder = Mob::new(
            MobKind::ElderGuardian,
            Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5),
            mob_seed,
        );
        elder.home_center = Some(plan.center);
        mobs.push(elder);
        spawned += 1;
    }
    spawned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockRegistry;

    /// Primeira região com monumento varrendo a partir da origem.
    fn first_monument(seed: u64) -> ((i32, i32), MonumentPlan) {
        for rz in -8..=8 {
            for rx in -8..=8 {
                if let Some(plan) = monument_plan(seed, (rx, rz)) {
                    return ((rx, rz), plan);
                }
            }
        }
        panic!("seed {seed} sem monumento em 17x17 regiões");
    }

    fn count(plan: &MonumentPlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn plano_tem_prismarina_salas_nucleo_esponjas_e_tres_ancioes() {
        for seed in [1u64, 42, 20261223] {
            let (_, plan) = first_monument(seed);
            assert!(count(&plan, PRISMARINE) > 500, "seed {seed}: prismarina");
            assert!(count(&plan, PRISMARINE_BRICKS) > 1500, "seed {seed}: tijolos");
            assert!(count(&plan, DARK_PRISMARINE) > 200, "seed {seed}: escura");
            assert!(count(&plan, SEA_LANTERN) > 20, "seed {seed}: lanternas");
            assert_eq!(count(&plan, GOLD_BLOCK), 8, "seed {seed}: núcleo 2x2x2");
            assert_eq!(plan.gold_core.len(), 8);
            assert!(plan.sponges.len() >= 20, "seed {seed}: esponjas {}", plan.sponges.len());
            assert_eq!(count(&plan, WET_SPONGE), plan.sponges.len());
            assert_eq!(plan.elders.len(), 3, "seed {seed}: três anciões");
            assert_eq!(plan.guardian_posts.len(), 8);
            // Interior inundado e custo limitado.
            assert!(count(&plan, WATER) > 3000, "seed {seed}: interior seco");
            assert!(plan.placements.len() < 40_000);
            for (p, _) in &plan.placements {
                assert!((p.x - plan.center.x).abs() <= RADIUS);
                assert!((p.z - plan.center.z).abs() <= RADIUS);
                assert!(p.y <= BASE_Y + 17, "topo acima do previsto");
            }
            // Fundo profundo sob o centro (oceano de verdade).
            let h = crate::generation::terrain_height(seed, plan.center.x, plan.center.z);
            assert!(h <= BASE_Y - 2, "seed {seed}: fundo raso {h}");
        }
    }

    #[test]
    fn relatorio_numeros_seed42() {
        let (region, plan) = first_monument(42);
        eprintln!(
            "MONUMENTO seed=42 regiao={region:?} centro=({},{},{}) exibido_y={} facing={} placements={} prismarina={} tijolos={} escura={} lanternas={} ouro={} esponjas={} agua={} ancioes={:?}",
            plan.center.x, plan.center.y, plan.center.z, plan.center.y - 64,
            plan.facing, plan.placements.len(), count(&plan, PRISMARINE),
            count(&plan, PRISMARINE_BRICKS), count(&plan, DARK_PRISMARINE),
            count(&plan, SEA_LANTERN), count(&plan, GOLD_BLOCK),
            plan.sponges.len(), count(&plan, WATER), plan.elders,
        );
        // Tela de teste: monumento colado na origem na seed 1.
        if let Some(plan) = monument_plan(1, (-1, -1)) {
            eprintln!(
                "MONUMENTO_TELA seed=1 centro=({},{},{}) exibido_y={} facing={} ancioes={:?} ouro={:?}",
                plan.center.x, plan.center.y, plan.center.z, plan.center.y - 64,
                plan.facing, plan.elders, plan.gold_core[0],
            );
        }
        // Frequência: quantas regiões em 21x21 têm monumento.
        for seed in [1u64, 42, 20261223] {
            let mut found = Vec::new();
            for rz in -10..=10 {
                for rx in -10..=10 {
                    if let Some((c, _)) = monument_center(seed, (rx, rz)) {
                        found.push((c.x, c.z));
                    }
                }
            }
            let nearest = found.iter().min_by_key(|(x, z)| x * x + z * z);
            eprintln!("MONUMENTO seed={seed} regioes_com={}/441 mais_perto_origem={nearest:?}", found.len());
        }
    }

    #[test]
    fn plano_deterministico_por_seed() {
        let (region, a) = first_monument(7);
        let b = monument_plan(7, region).unwrap();
        assert_eq!(a.center, b.center);
        assert_eq!(a.placements, b.placements);
        assert_eq!(a.elders, b.elders);
    }

    #[test]
    fn geracao_normal_carimba_monumento_no_chunk() {
        let (_, plan) = first_monument(42);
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
        for id in [PRISMARINE, PRISMARINE_BRICKS, DARK_PRISMARINE, SEA_LANTERN, SPONGE, WET_SPONGE] {
            let def = registry.get(id);
            assert!(def.solid && def.breakable, "{} não sólido", def.name);
            assert!(def.drop.is_some(), "{} sem drop", def.name);
        }
        assert_eq!(registry.get(SEA_LANTERN).emission, 15);
        assert_eq!(registry.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // condutor 3620 (cerco 3600, masmorra QA 3610..=3616)
        // Tiles só no fim: 991 camadas até o monumento + 12 das
        // estruturas menores (991..=1002) + 6 da mansão
        // (1003..=1008) = 1009 camadas.
        assert_eq!(crate::texture::atlas_layers(), (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::qa_atlas_extra()+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258) // +46 arqueologia (1044..=1089) +9 mobs restantes (1090..=1098) +45 ferraria (1099..=1143) +28 vela/corda (1144..=1171) +16 jardim palido (1172..=1187) +5 fortalezas (1188..=1192) +11 tartaruga (1193..=1203)
    }

    #[test]
    fn anciao_aplica_fadiga_e_guardiao_dispara_raio() {
        // Piscina de teste: mundo com um chunk de água.
        let mut world = World::new(1);
        world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 1)));
        for z in 0..32 {
            for x in 0..16 {
                for y in 100..120 {
                    world.set_block_quiet(IVec3::new(x, y, z), WATER);
                }
            }
        }
        let player = Vec3::new(8.5, 110.0, 20.5);
        let mut mobs = vec![
            Mob::new(MobKind::ElderGuardian, Vec3::new(8.5, 110.0, 8.5), 11),
            Mob::new(MobKind::Guardian, Vec3::new(4.5, 110.0, 12.5), 22),
        ];
        let mut fatigue = 0.0f32;
        let mut beam_damage = 0.0f32;
        let mut beams_seen = 0usize;
        for _ in 0..240 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 1.0, 0.05);
            fatigue = fatigue.max(out.player_mining_fatigue_secs);
            beam_damage += out.player_damage;
            beams_seen += out.guardian_beams.len();
        }
        assert_eq!(fatigue, 300.0, "ancião não irradiou fadiga");
        assert!(beams_seen > 0, "raio nunca carregou");
        assert!(beam_damage >= 6.0, "raio não disparou: {beam_damage}");
        // Fadiga III derruba a velocidade de quebra (×0,3³).
        let mut effects = crate::alchemy::EffectSet::new();
        assert_eq!(effects.mining_multiplier(), 1.0);
        effects.apply(crate::alchemy::EffectKind::MiningFatigue, 2, 300.0);
        assert!(effects.mining_multiplier() < 0.03, "{}", effects.mining_multiplier());
        // Drops: ancião sempre esponja molhada; guardião, fragmento/cristais.
        let registry = crate::item::ItemRegistry::new();
        let mut elder = Mob::new(MobKind::ElderGuardian, player, 33);
        let (loot, xp) = elder.death_loot_all(&registry);
        assert!(loot.iter().any(|s| s.item == crate::item::ITEM_WET_SPONGE));
        assert_eq!(xp, 10);
        // Raio: anciao 3s, guardiao 4s; perder vista zera a carga.
        let mut elder2 = Mob::new(MobKind::ElderGuardian, Vec3::new(8.5,110.0,8.5), 44);
        elder2.beam_charge = 1.5;
        assert!((elder2.beam_progress()-0.5).abs()<1e-6);
        let mut guard = Mob::new(MobKind::Guardian, Vec3::new(8.5,110.0,8.5), 55);
        guard.beam_charge = 1.5;
        assert!((guard.beam_progress()-0.375).abs()<1e-6);
        let mut solo = vec![guard];
        // Jogador longe/sem vista: um passo limpa a carga parcial.
        crate::mobs::update_mobs(&mut solo, &world, Vec3::new(8.5,110.0,60.5), true, 1.0, 0.05);
        assert_eq!(solo[0].beam_charge, 0.0);
        println!("GUARDIAN_BEAM_OK elder3s=1 normal4s=1 los_reset=1");
    }

    #[test]
    fn ativacao_nasce_tres_ancioes_uma_vez() {
        let (_, plan) = first_monument(42);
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
        let mut mobs = Vec::new();
        let mut state = StructureState::default();
        let player = Vec3::new(
            plan.center.x as f32,
            plan.center.y as f32 + 4.0,
            plan.center.z as f32,
        );
        let spawned = activate_monument(42, &world, &mut mobs, &mut state, player);
        assert_eq!(spawned, 3);
        assert!(mobs.iter().all(|m| m.kind == MobKind::ElderGuardian));
        // Segunda ativação não duplica (anciões não renascem).
        let again = activate_monument(42, &world, &mut mobs, &mut state, player);
        assert_eq!(again, 0);
        assert_eq!(mobs.len(), 3);
    }
}
