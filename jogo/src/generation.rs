//! Geração de terreno determinística por seed (geografia real, v8).
//!
//! Relevo, clima e hidrografia moram em `geography.rs`/`biome.rs`:
//! continentalidade/erosão/cordilheira, rios traçados da nascente à foz
//! com afluentes, meandros, cachoeiras, lagos e delta. Aqui o chunk é
//! preenchido a partir dessa geografia: superfície por bioma e
//! inclinação, sedimento nas margens, subsolo profundo (bedrock no
//! Y exibido -64, ardósia abaixo do 0, mar no 63), cavernas com
//! entradas, túneis noodle/spaghetti, cavernas amplas com pilares,
//! ravinas, aquífero e lava profunda, minérios por faixa de
//! profundidade com variantes de ardósia e esmeralda em montanha.
//! Mesma seed + mesma posição = mesmo terreno, sem depender da ordem
//! dos chunks; árvore/copa cruza a borda igual dos dois lados.

use crate::block::{
    is_leaves, BlockId, BlockRegistry, AIR, BEDROCK, COAL_ORE, COPPER_ORE, CRIMSON_LEAVES, CRIMSON_STEM,
    DEEPSLATE, DIAMOND_ORE, DIRT, GLOWSTONE, GOLD_ORE, GRASS, GRAVEL, INFERNAL_FUNGUS,
    IRON_ORE, LAPIS_ORE, LAVA, LEAVES, LOG, MAGMA, NETHERRACK, QUARTZ_ORE, REDSTONE_ORE,
    SAND, SOUL_SAND, STONE, SUGAR_CANE, WATER, CHORUS_FLOWER, CHORUS_STEM, END_CRYSTAL,
    CHEST, OBSIDIAN, VOID_STONE,
    ACACIA_LEAVES, ACACIA_LOG, CACTUS, DEAD_BUSH, FLOWER, ICE, JUNGLE_LEAVES,
    JUNGLE_LOG, MOSSY_COBBLESTONE, SANDSTONE, SNOW_BLOCK, SNOW_LAYER, SPRUCE_LEAVES,
    SPRUCE_LOG, TALL_GRASS, WATER_FALLING, NETHER_WART_3, BROWN_MUSHROOM, RED_MUSHROOM,
    DEEPSLATE_COAL_ORE, DEEPSLATE_COPPER_ORE, DEEPSLATE_DIAMOND_ORE,
    DEEPSLATE_EMERALD_ORE, DEEPSLATE_GOLD_ORE, DEEPSLATE_IRON_ORE,
    DEEPSLATE_LAPIS_ORE, DEEPSLATE_REDSTONE_ORE, EMERALD_ORE,
};
use crate::biome::{biome_from, climate_at_height, Biome};
use crate::geography::{base_slope, river_at, RiverInfo, DEEPSLATE_Y};
use crate::dimension::Dimension;
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::light;
use crate::math::IVec3;

pub use crate::geography::{find_spawn, terrain_height, water_body_at, SEA_LEVEL};

/// Posição inicial para mundo novo no Overworld. O último recurso de
/// find_spawn é uma coordenada de referência, não garantia de terra.
/// Confere piso e folga no chunk real; nunca altera o terreno.
pub fn find_dry_spawn(seed: u64) -> Option<(i32, i32, i32)> {
    let registry = BlockRegistry::default();
    let verify = |x, z, h| {
        let pos = ChunkPos::from_world(x, z);
        let chunk = generate_chunk_for(Dimension::Overworld, seed, pos);
        let (lx, lz) = (x.rem_euclid(CHUNK_SIZE), z.rem_euclid(CHUNK_SIZE));
        let safe = |id| !crate::block::is_fluid(id);
        let floor = chunk.get(lx, h, lz);
        if !safe(floor) || !registry.get(floor).solid || !crate::block::is_full_cube(floor) {
            return None;
        }
        (h + 1..=h + 2)
            .map(|y| chunk.get(lx, y, lz))
            .all(|id| safe(id) && !registry.get(id).solid)
            .then_some((x, h + 1, z))
    };
    let height = |x, z| {
        let h = terrain_height(seed, x, z);
        ((SEA_LEVEL + 2..WORLD_HEIGHT - 2).contains(&h)
            && water_body_at(seed, x, z).is_none())
            .then_some(h)
    };
    let (x, z) = find_spawn(seed);
    if let Some(p) = height(x, z).and_then(|h| verify(x, z, h)) {
        return Some(p);
    }

    // Busca esparsa limitada a 4.096 blocos por eixo. Reaproveita a
    // área da busca preferencial sem exigir clima ameno nem teto baixo.
    // Só gera chunks de candidatos secos; limita a 32 verificações.
    let mut budget = 32;
    for r in 1i32..=64 {
        let mut candidates = Vec::new();
        for i in -r..r {
            for (gx, gz) in [(i, -r), (r, i), (-i, r), (-r, -i)] {
                let (x, z) = (8 + gx * 64, 8 + gz * 64);
                if crate::geography::base_height(seed, x, z) < (SEA_LEVEL + 1) as f32 {
                    continue;
                }
                if let Some(h) = height(x, z) {
                    let score = (gx * gx + gz * gz) as f32 + 8.0 * base_slope(seed, x, z);
                    candidates.push((score, x, z, h));
                }
            }
        }
        candidates.sort_unstable_by(|a, b| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
        });
        for (_, x, z, h) in candidates {
            if budget == 0 {
                return None;
            }
            budget -= 1;
            if let Some(p) = verify(x, z, h) {
                return Some(p);
            }
        }
    }
    None
}

fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    // SplitMix64 sobre (seed, x, z): rápido e bem distribuído.
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Hash de posição como fração 0..1.
fn rand3(seed: u64, x: i32, y: i32, z: i32) -> f32 {
    (hash3(seed, x, y, z) >> 40) as f32 / (1u64 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(seed: u64, x: f32, z: f32) -> f32 {
    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
    let (xf, zf) = (x - xi as f32, z - zi as f32);
    let (u, v) = (smooth(xf), smooth(zf));
    let corner = |dx: i32, dz: i32| (hash2(seed, xi + dx, zi + dz) >> 40) as f32 / (1u64 << 24) as f32;
    let (a, b, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(seed: u64, x: f32, z: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    for octave in 0..4 {
        sum += amp * value_noise(seed + octave * 101, x * freq, z * freq);
        amp *= 0.5;
        freq *= 2.03;
    }
    sum // ~0..1
}

/// Ruído 3D trilinear sobre hash de grade inteira. Amostrado direto é
/// caro (8 hashes por chamada); a geração usa via grade grossa abaixo.
fn noise3(seed: u64, x: f32, y: f32, z: f32) -> f32 {
    let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let (u, v, w) = (
        smooth(x - xi as f32),
        smooth(y - yi as f32),
        smooth(z - zi as f32),
    );
    let c = |dx: i32, dy: i32, dz: i32| rand3(seed, xi + dx, yi + dy, zi + dz);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), u);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), u);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), u);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
}

/// Campo de ruído 3D pré-amostrado a cada `STEP` blocos e interpolado por
/// voxel. Os pontos da grade são coordenadas de mundo múltiplas de STEP,
/// então chunks vizinhos amostram os mesmos pontos: sem costura, e o
/// custo cai ~64× em relação a ruído por voxel.
struct CoarseField {
    seed: u64,
    scale: f32,
    origin: (i32, i32), // origem do chunk em blocos
    // Grade: (16/STEP+1) × (256/STEP+1) × (16/STEP+1)
    values: Vec<f32>,
}

const STEP: i32 = 4;
const GRID_XZ: usize = (CHUNK_SIZE / STEP + 1) as usize; // 5
const GRID_Y: usize = (WORLD_HEIGHT / STEP + 1) as usize; // 65

impl CoarseField {
    fn new(seed: u64, scale: f32, origin: (i32, i32)) -> Self {
        let mut values = Vec::with_capacity(GRID_XZ * GRID_Y * GRID_XZ);
        for gy in 0..GRID_Y {
            for gz in 0..GRID_XZ {
                for gx in 0..GRID_XZ {
                    let wx = origin.0 + gx as i32 * STEP;
                    let wy = gy as i32 * STEP;
                    let wz = origin.1 + gz as i32 * STEP;
                    values.push(noise3(
                        seed,
                        wx as f32 * scale,
                        wy as f32 * scale,
                        wz as f32 * scale,
                    ));
                }
            }
        }
        Self { seed, scale, origin, values }
    }

    fn at(&self, lx: i32, y: i32, lz: i32) -> f32 {
        let _ = (self.seed, self.scale, self.origin);
        let (gx, gy, gz) = (
            (lx / STEP) as usize,
            (y / STEP) as usize,
            (lz / STEP) as usize,
        );
        let (fx, fy, fz) = (
            smooth((lx % STEP) as f32 / STEP as f32),
            smooth((y % STEP) as f32 / STEP as f32),
            smooth((lz % STEP) as f32 / STEP as f32),
        );
        let idx = |x: usize, y: usize, z: usize| {
            self.values[(y * GRID_XZ + z) * GRID_XZ + x]
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let x00 = lerp(idx(gx, gy, gz), idx(gx + 1, gy, gz), fx);
        let x10 = lerp(idx(gx, gy + 1, gz), idx(gx + 1, gy + 1, gz), fx);
        let x01 = lerp(idx(gx, gy, gz + 1), idx(gx + 1, gy, gz + 1), fx);
        let x11 = lerp(idx(gx, gy + 1, gz + 1), idx(gx + 1, gy + 1, gz + 1), fx);
        lerp(lerp(x00, x10, fy), lerp(x01, x11, fy), fz)
    }
}

/// Campos do subsolo amostrados por chunk (grade grossa).
struct CaveFields {
    tunnel_a: CoarseField,
    tunnel_b: CoarseField,
    noodle_a: CoarseField,
    noodle_b: CoarseField,
    cheese: CoarseField,
    pillar: CoarseField,
    pockets: CoarseField,
}

impl CaveFields {
    fn new(seed: u64, origin: (i32, i32)) -> Self {
        Self {
            tunnel_a: CoarseField::new(seed ^ 0xCA7E_A, 1.0 / 30.0, origin),
            tunnel_b: CoarseField::new(seed ^ 0xCA7E_B, 1.0 / 30.0, origin),
            noodle_a: CoarseField::new(seed ^ 0xCA7E_0A, 1.0 / 17.0, origin),
            noodle_b: CoarseField::new(seed ^ 0xCA7E_0B, 1.0 / 17.0, origin),
            cheese: CoarseField::new(seed ^ 0xCA7E_C, 1.0 / 46.0, origin),
            pillar: CoarseField::new(seed ^ 0xCA7E_911, 1.0 / 13.0, origin),
            pockets: CoarseField::new(seed ^ 0x90C4_E7, 1.0 / 11.0, origin),
        }
    }
}

/// É caverna nesta posição? Sistemas sobrepostos, como no subsolo
/// real: túneis spaghetti (interseção de duas folhas), túneis noodle
/// finos e longos, cavernas amplas cheese com pilares de pedra que
/// sobram no meio do salão, e entradas onde o túnel encontra a
/// encosta (o campo de entrada decide onde a boca abre — nem toda
/// caverna fura a superfície, mas as que furam são encontráveis).
fn is_cave(fields: &CaveFields, lx: i32, y: i32, lz: i32, surface: i32) -> bool {
    if y < 2 || y > surface - 1 {
        return false;
    }
    let tunnel = (fields.tunnel_a.at(lx, y, lz) - 0.5).abs() < 0.058
        && (fields.tunnel_b.at(lx, y, lz) - 0.5).abs() < 0.058;
    let noodle = (fields.noodle_a.at(lx, y, lz) - 0.5).abs() < 0.034
        && (fields.noodle_b.at(lx, y, lz) - 0.5).abs() < 0.034;
    // Caverna ampla: mais comum e maior em profundidade; pilar de
    // pedra sobra onde o campo de pilares é alto (estalagmite/coluna).
    let cheese_limit = if y < DEEPSLATE_Y {
        0.72
    } else if y < SEA_LEVEL - 24 {
        0.77
    } else {
        0.83
    };
    let cheese = y < surface - 8
        && fields.cheese.at(lx, y, lz) > cheese_limit
        && fields.pillar.at(lx, y, lz) < 0.82;
    if y > surface - 4 {
        // Boca de caverna: só túnel/noodle forte abre na superfície, e
        // só onde o campo de pilares (reusado como ruído de entrada)
        // permite — entrada é evento, não cratera em toda colina.
        return (tunnel || noodle) && fields.pillar.at(lx, y, lz) > 0.55;
    }
    tunnel || noodle || cheese
}

/// Ravina: fenda vertical estreita seguindo uma linha de ruído em
/// crista. Largura varia com a profundidade (boca mais larga), fundo
/// irregular. Determinística por posição de mundo, cruza chunk sem
/// costura.
fn is_ravine(seed: u64, wx: i32, y: i32, wz: i32, surface: i32) -> bool {
    if y > surface - 2 || y < surface - 34 || surface < SEA_LEVEL + 4 {
        return false;
    }
    let ridge = 1.0
        - (2.0 * fbm(seed ^ 0x2A71, wx as f32 / 210.0, wz as f32 / 210.0) - 1.0).abs();
    let depth_t = (surface - y) as f32 / 34.0;
    let threshold = 0.972 - depth_t * 0.012;
    ridge > threshold
}

/// Minério nesta posição, se houver. Faixas por Y exibido no modelo
/// clássico (pico triangular onde indicado), veio por célula 2×2×2.
/// Abaixo do Y 0 (interno 64) a variante é a de ardósia profunda, com
/// transição irregular entre 56 e 72. Esmeralda só em montanha.
fn ore_at(
    seed: u64,
    wx: i32,
    y: i32,
    wz: i32,
    surface: i32,
    weirdness: f32,
) -> Option<BlockId> {
    // (pedra, ardósia, y_min interno, y_max interno, pico interno,
    //  chance da célula ter veio)
    // Chances calibradas por fracao final da rocha, nao por celula:
    // com celula 2x2x2 e preenchimento 0.65, a chance antiga
    // (0.05/0.034/0.042...) fazia ~7,7% de TODA a pedra+ardosia ser
    // minerio (carvao/ferro/cobre >1% cada) -- parede de caverna
    // salpicada de cobre/carvao/lapis como na foto do David. Os
    // valores abaixo miram ~1,5% no total, na ordem do classico.
    const ORES: &[(BlockId, BlockId, i32, i32, i32, f32)] = &[
        (COAL_ORE, DEEPSLATE_COAL_ORE, 20, 228, 200, 0.011),
        (COPPER_ORE, DEEPSLATE_COPPER_ORE, 48, 160, 112, 0.0075),
        (IRON_ORE, DEEPSLATE_IRON_ORE, 0, 240, 80, 0.010),
        (GOLD_ORE, DEEPSLATE_GOLD_ORE, 0, 96, 48, 0.0035),
        (LAPIS_ORE, DEEPSLATE_LAPIS_ORE, 0, 96, 64, 0.0022),
        (REDSTONE_ORE, DEEPSLATE_REDSTONE_ORE, 0, 79, 8, 0.006),
        (DIAMOND_ORE, DEEPSLATE_DIAMOND_ORE, 0, 80, 4, 0.0025),
    ];
    let deepslate = y < DEEPSLATE_Y - 8
        || (y < DEEPSLATE_Y + 8
            && rand3(seed ^ 0xDEE9, wx, y, wz)
                < (DEEPSLATE_Y + 8 - y) as f32 / 16.0);
    let (cx, cy, cz) = (wx.div_euclid(2), y.div_euclid(2), wz.div_euclid(2));
    // Esmeralda: veio de 1 bloco, só onde a montanha sobe de verdade.
    // Chance por BLOCO (não por célula): 0,0016 fazia ~100 esmeraldas
    // por chunk de montanha — o minério mais raro virando comum em
    // parede exposta. 0,00008 mira poucos blocos por chunk.
    if weirdness > 0.45
        && surface >= SEA_LEVEL + 34
        && (48..=240).contains(&y)
        && rand3(seed ^ 0xE9E2, wx, y, wz) < 0.00008
    {
        return Some(if deepslate {
            DEEPSLATE_EMERALD_ORE
        } else {
            EMERALD_ORE
        });
    }
    for (i, &(stone_ore, deep_ore, y_min, y_max, peak, chance)) in ORES.iter().enumerate() {
        if !(y_min..=y_max).contains(&y) {
            continue;
        }
        // Distribuição triangular ao redor do pico da faixa.
        let span = (y_max - y_min).max(1) as f32;
        let triangle = 1.0 - ((y - peak).abs() as f32 / span).min(1.0) * 0.75;
        let cell_seed = seed ^ 0x0E0E_0000 ^ (i as u64) * 0x9E37;
        if rand3(cell_seed, cx, cy, cz) < chance * triangle
            && rand3(cell_seed ^ 0xB10C, wx, y, wz) < 0.65
        {
            return Some(if deepslate { deep_ore } else { stone_ore });
        }
    }
    None
}

/// Espécie de árvore do bioma e densidade (1 a cada N colunas).
/// Deserto/oceano/praia não têm árvore — deserto tem cacto/arbusto.
fn tree_species(biome: Biome) -> Option<(BlockId, BlockId, u64)> {
    match biome {
        Biome::Plains => Some((LOG, LEAVES, 110)),
        Biome::Forest => Some((LOG, LEAVES, 42)),
        Biome::DarkForest => Some((crate::block::DARK_OAK_LOG, crate::block::DARK_OAK_LEAVES, 42)),
        Biome::SnowyTaiga => Some((SPRUCE_LOG, SPRUCE_LEAVES, 52)),
        // Selva é a mata mais fechada do jogo (floresta: 42): com a
        // classificação restrita ao núcleo quente+úmido, densidade
        // alta é o que dá cara de selva em vez de floresta comum.
        Biome::Jungle => Some((JUNGLE_LOG, JUNGLE_LEAVES, 26)),
        Biome::Savanna => Some((ACACIA_LOG, ACACIA_LEAVES, 85)),
        // Montanha: pinheiro ralo, só onde o solo segura (encosta
        // suave); pico pelado fica rocha/neve.
        Biome::Mountains => Some((SPRUCE_LOG, SPRUCE_LEAVES, 150)),
        _ => None,
    }
}

/// Candidata a árvore nesta coluna (bioma, densidade, rio, inclinação
/// e solo), **sem** o espaçamento entre troncos — quem aplica o
/// espaçamento é `is_tree_at`, comparando candidatas vizinhas.
fn tree_candidate(seed: u64, x: i32, z: i32) -> Option<(Biome, BlockId, BlockId)> {
    let h = terrain_height(seed, x, z);
    if h <= SEA_LEVEL + 1 {
        return None;
    }
    let climate = climate_at_height(seed, x, z, h);
    let biome = biome_from(climate, h);
    let (log, leaves, density) = tree_species(biome)?;
    // Sorteio primeiro: rio/inclinação só são consultados para a
    // fração candidata (mata ciliar dobra a chance perto da água).
    let roll = hash2(seed ^ 0x7EEE, x, z);
    if roll % (density / 2).max(18) != 0 {
        return None;
    }
    let river = river_at(seed, x, z);
    if let Some(info) = river {
        if info.in_channel() {
            return None;
        }
    }
    if roll % density != 0 && river.is_none() {
        return None;
    }
    // Árvore não nasce em encosta íngreme (solo fino escorrega).
    let slope = base_slope(seed, x, z);
    if slope > 0.85 {
        return None;
    }
    // Solo: nos biomas com árvore a superfície gerada é grama (terra
    // logo abaixo), exceto dois casos do preenchimento do chunk —
    // bloco de neve em pico frio (temperatura < 0,16 e bem acima do
    // mar) e pedra em montanha com inclinação > 0,55. Neve não segura
    // árvore nenhuma; pedra de montanha é a exceção consciente do
    // pinheiro alpino (sem ela, montanha quase não teria pinheiro,
    // porque a faixa de inclinação aceita acima de 0,55 já é pedra).
    if climate.temperature < 0.16 && h > SEA_LEVEL + 18 {
        return None;
    }
    Some((biome, log, leaves))
}

/// Portões de densidade de `tree_species` ((densidade/2).max(18) de
/// cada bioma com árvore): pré-filtro barato do espaçamento — vizinha
/// cujo sorteio não passa em nenhum portão não pode ser candidata em
/// bioma nenhum, então nem vale consultar terreno/clima dela. Se as
/// densidades mudarem, esta lista muda junto.
const TREE_ROLL_GATES: [u64; 6] = [18, 21, 26, 42, 55, 75];

/// Há árvore nesta coluna? Candidata que também vence o espaçamento
/// mínimo: nenhum outro tronco a distância de Chebyshev < 2 (troncos
/// colados/diagonais fundiam as copas numa massa só). O desempate é
/// por prioridade de hash da coluna — determinístico e independente
/// da ordem dos chunks, então os dois lados de uma borda concordam
/// sobre qual tronco fica.
pub fn is_tree_at(seed: u64, x: i32, z: i32) -> Option<(Biome, BlockId, BlockId)> {
    let candidate = tree_candidate(seed, x, z)?;
    let priority = hash2(seed ^ 0x59AC, x, z);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let (nx, nz) = (x + dx, z + dz);
            // Só vizinha de prioridade maior (hash menor; empate pelo
            // par de coordenadas) pode derrubar esta candidata.
            let n_priority = hash2(seed ^ 0x59AC, nx, nz);
            if n_priority > priority || (n_priority == priority && (nx, nz) > (x, z)) {
                continue;
            }
            let n_roll = hash2(seed ^ 0x7EEE, nx, nz);
            if !TREE_ROLL_GATES.iter().any(|gate| n_roll % gate == 0) {
                continue;
            }
            if tree_candidate(seed, nx, nz).is_some() {
                return None;
            }
        }
    }
    Some(candidate)
}

/// A coluna vizinha é do mesmo bioma? Galho (tronco lateral de
/// acácia) só nasce dentro do bioma da árvore: copa pode cruzar a
/// fronteira, tronco não — senão tronco de uma espécie aparece
/// plantado no bioma vizinho (feedback 2026-12-12).
fn same_biome(seed: u64, x: i32, z: i32, biome: Biome) -> bool {
    // Bioma de clima igual E fora do canal: a coluna do galho pode
    // ser rotulada RIO/LAGO (água) mesmo com clima de savana — tronco
    // não nasce sobre o rio.
    if water_body_at(seed, x, z).is_some() {
        return false;
    }
    let h = terrain_height(seed, x, z);
    biome_from(climate_at_height(seed, x, z, h), h) == biome
}

/// Espécie com forma própria em `tree_shape`. A acácia fica fora
/// dele (galho inclinado legado), mas a copa dela já é quadrada
/// como as demais — assumido e testado em `arvores_vanilla`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeSpecies {
    Oak,
    Spruce,
    Jungle,
    GiantJungle,
    DarkOak,
}

/// Camada de copa no modelo clássico: quadrado cheio de raio `r`
/// (cantos falhados ~50% por hash) ou cruz ("plus", raio 1 sem
/// cantos — o topo do carvalho).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanopyLayer {
    Square(i32),
    Plus,
}

impl CanopyLayer {
    pub fn radius(self) -> i32 {
        match self {
            CanopyLayer::Square(r) => r,
            CanopyLayer::Plus => 1,
        }
    }
}

/// Forma pura de uma árvore: deslocamentos (dx, dy, dz) a partir da
/// base do tronco (primeiro bloco de tronco, dy = 0). Mesma
/// (seed, espécie, x, z) = mesma forma, sem depender de chunk — é o
/// que garante a copa igual dos dois lados da borda e a muda da
/// agricultura crescendo igual à árvore gerada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeShape {
    /// Altura do tronco em blocos (topo do tronco em dy = altura - 1).
    pub trunk_height: i32,
    /// Lado do tronco: 1 nos comuns, 2 nos gigantes/escuros.
    pub trunk_width: i32,
    /// Camadas de copa (dy, camada), de baixo para cima. A ponta do
    /// pinheiro entra como `Square(0)` um bloco acima do tronco.
    pub layers: Vec<(i32, CanopyLayer)>,
    /// Blocos de tronco da pegada. Não inclui galhos laterais.
    pub logs: Vec<(i32, i32, i32)>,
    /// Blocos de folha (centro ocupado pelo tronco não entra).
    pub leaves: Vec<(i32, i32, i32)>,
}

/// Células de folha de uma pilha de camadas ancorada em `base_dy`
/// (camada i em base_dy + i), com canto de quadrado falhado ~50% por
/// hash da célula absoluta — a mesma célula decide igual em qualquer
/// chunk. Sem folha pendente sob a camada inferior.
fn canopy_cells(
    seed: u64,
    x: i32,
    z: i32,
    base_dy: i32,
    layers: &[CanopyLayer],
) -> Vec<(i32, i32, i32)> {
    let mut cells = Vec::new();
    for (i, &layer) in layers.iter().enumerate() {
        let dy = base_dy + i as i32;
        let r = layer.radius();
        for dx in -r..=r {
            for dz in -r..=r {
                let corner = dx.abs() == r && dz.abs() == r && r > 0;
                match layer {
                    // Cruz: só centro e braços, nunca canto.
                    CanopyLayer::Plus if corner => continue,
                    // Quadrado clássico: cheio, canto com ~50% de
                    // chance de faltar (hash da célula absoluta).
                    CanopyLayer::Square(_)
                        if corner
                            && hash2(seed ^ 0xF01A ^ (dy as u64) << 8, x + dx, z + dz) % 2
                                == 0 =>
                    {
                        continue;
                    }
                    _ => {}
                }
                cells.push((dx, dy, dz));
            }
        }
    }
    cells
}

/// Forma da árvore da espécie na coluna (x, z), nas proporções do
/// modelo clássico auditadas na issue #12:
/// - carvalho: tronco 4–6, copa [2, 2, 1, plus] com o plus um bloco
///   acima do tronco, sem galho lateral;
/// - pinheiro: tronco 11–15, fuste exposto 5–7 e copa cônica;
/// - selva pequena: tronco 5–8; gigante: 2×2 com 16–28;
/// - carvalho escuro: forma baixa 2×2 com 6–9 de tronco.
pub fn tree_shape(seed: u64, species: TreeSpecies, x: i32, z: i32) -> TreeShape {
    let roll = hash2(seed ^ 0xBEEF, x, z);
    let width = if matches!(species, TreeSpecies::GiantJungle | TreeSpecies::DarkOak) {2} else {1};
    let (trunk_height, layers): (i32, Vec<(i32, CanopyLayer)>) = match species {
        TreeSpecies::Oak => {
            let height = 4 + (roll % 3) as i32;
            // dy a partir da base: topo do tronco em height - 1,
            // plus em height.
            let layers = [
                CanopyLayer::Square(2),
                CanopyLayer::Square(2),
                CanopyLayer::Square(1),
                CanopyLayer::Plus,
            ]
            .iter()
            .enumerate()
            .map(|(i, &layer)| (height - 3 + i as i32, layer))
            .collect();
            (height, layers)
        }
        TreeSpecies::Jungle => {
            let height = 5 + (roll % 4) as i32;
            let layers = [
                CanopyLayer::Square(2),
                CanopyLayer::Square(2),
                CanopyLayer::Square(2),
                CanopyLayer::Square(1),
            ]
            .iter()
            .enumerate()
            .map(|(i, &layer)| (height - 3 + i as i32, layer))
            .collect();
            (height, layers)
        }
        TreeSpecies::Spruce => {
            let height = 11 + (roll % 5) as i32;
            // Deixa 5–7 blocos de tronco exposto sob a copa.
            let base_dy = 5 + ((roll >> 4) % 3) as i32;
            let count = height - base_dy;
            // Andares de cima para baixo: plus no topo do tronco,
            // quadrado 1 abaixo, depois andares de raio 2 com
            // entalhe de raio 1 a cada três — taper escalonado, não
            // cilindro. A camada de baixo é sempre raio 2 (base
            // larga do cone).
            let mut from_top = Vec::with_capacity(count as usize);
            for d in 0..count {
                from_top.push(match d {
                    0 => CanopyLayer::Plus,
                    1 => CanopyLayer::Square(1),
                    _ if d % 3 == 1 => CanopyLayer::Square(1),
                    _ => CanopyLayer::Square(2),
                });
            }
            let mut layers: Vec<(i32, CanopyLayer)> = from_top
                .into_iter()
                .rev()
                .enumerate()
                .map(|(i, layer)| (base_dy + i as i32, layer))
                .collect();
            if let Some(first) = layers.first_mut() {
                first.1 = CanopyLayer::Square(2);
            }
            // Ponta de folha um bloco acima do tronco.
            layers.push((height, CanopyLayer::Square(0)));
            (height, layers)
        }
        TreeSpecies::GiantJungle | TreeSpecies::DarkOak => {
            let (height, radii, base) = if species == TreeSpecies::GiantJungle {
                (16 + (roll % 13) as i32, [3,3,2,1], -3)
            } else {
                (6 + (roll % 3) as i32 + ((roll >> 10) % 2) as i32, [2,3,2,1], -2)
            };
            let layers = radii.into_iter().enumerate()
                .map(|(i,r)| (height+base+i as i32,CanopyLayer::Square(r)))
                .collect();
            (height,layers)
        }
    };
    let logs = (0..trunk_height).flat_map(|dy| (0..width).flat_map(move |dx|
        (0..width).map(move |dz| (dx,dy,dz)))).collect();
    let mut leaves = Vec::new();
    for &(dy, layer) in &layers {
        if width == 1 {
            for cell in canopy_cells(seed, x, z, dy, &[layer]) {
                if cell.0 == 0 && cell.2 == 0 && dy < trunk_height {
                    continue;
                }
                leaves.push(cell);
            }
        } else {
            let r = layer.radius();
            for dx in -r..=1+r {
                for dz in -r..=1+r {
                    if dy < trunk_height && (0..2).contains(&dx) && (0..2).contains(&dz) {
                        continue;
                    }
                    let corner = (dx == -r || dx == 1+r) && (dz == -r || dz == 1+r);
                    if corner && hash2(seed ^ 0xF01A ^ (dy as u64) << 8, x+dx,z+dz) % 2 == 0 {
                        continue;
                    }
                    leaves.push((dx,dy,dz));
                }
            }
        }
    }
    TreeShape {
        trunk_height,
        trunk_width: width,
        layers,
        logs,
        leaves,
    }
}

/// Carimba a forma no chunk (só a parte que cai nele). Folha só
/// escreve em ar; tronco escreve em ar ou sobre folha gerada
/// (`put_log`) — as árvores são carimbadas uma a uma com margem, e
/// sem essa prioridade a copa da vizinha carimbada antes ocupava
/// célula do tronco (tronco com folha no meio, inclusive na
/// costura entre chunks). Terreno nunca é apagado.
fn stamp_tree(
    chunk: &mut Chunk,
    ox: i32,
    oz: i32,
    wx: i32,
    base_y: i32,
    wz: i32,
    shape: &TreeShape,
    log: BlockId,
    leaves: BlockId,
) {
    for &(dx, dy, dz) in &shape.logs {
        put_log(chunk, ox, oz, wx + dx, base_y + dy, wz + dz, log, dy == 0);
    }
    for &(dx, dy, dz) in &shape.leaves {
        put(chunk, ox, oz, wx + dx, base_y + dy, wz + dz, leaves);
    }
}

/// Copa da acácia (camadas a partir de `base_y`): modelo quadrado
/// Square(2)+Square(1) sem folha pendente, como as outras espécies
/// (não é mais o disco legado; assumido e testado).
fn canopy(
    chunk: &mut Chunk,
    ox: i32,
    oz: i32,
    seed: u64,
    wx: i32,
    wz: i32,
    base_y: i32,
    layers: &[CanopyLayer],
    leaves: BlockId,
) {
    for (dx, dy, dz) in canopy_cells(seed, wx, wz, 0, layers) {
        put(chunk, ox, oz, wx + dx, base_y + dy, wz + dz, leaves);
    }
}

// Mesma janela de contenção legada, inclusive para determinar a cota
// do outro lado de uma emenda sem exigir o chunk vizinho materializado.
const RIVER_GRID: usize = 24;
const RIVER_HALO: i32 = 4;
const RIVER_CORE_WIDTH: f32 = 1.0;
const RIVER_MAX_INCISION: i32 = 8;
const RIVER_MAX_SEAM_INCISION: i32 = 12;
const RIVER_DEPTH: i32 = 3;
type RiverGrade = [[i32; RIVER_GRID]; RIVER_GRID];
type RiverSides = [[u8; RIVER_GRID]; RIVER_GRID];
// Ordem: -X, +X, -Z, +Z.
type RiverGradeEdges = [[u8; 16]; 4];

fn river_core(info: Option<RiverInfo>) -> bool {
    info.is_some_and(|r| r.in_channel() && !r.lake && !r.delta
        && r.distance <= RIVER_CORE_WIDTH && r.level >= (SEA_LEVEL + 4) as f32)
}

fn grade_river(seed: u64, ox: i32, oz: i32, mut core: Option<&mut [[bool; RIVER_GRID]; RIVER_GRID]>, old_grade: Option<&mut RiverGrade>, channels: Option<&mut RiverSides>) -> RiverGrade {
    let mut grade = [[0; RIVER_GRID]; RIVER_GRID];
    let mut sides = [[0_u8; RIVER_GRID]; RIVER_GRID]; // 0: margem; 1: lago/foz; 2: rio
    for (gz, line) in grade.iter_mut().enumerate() {
        for (gx, surface) in line.iter_mut().enumerate() {
            let (x, z) = (ox + gx as i32 - RIVER_HALO, oz + gz as i32 - RIVER_HALO);
            let river = river_at(seed, x, z);
            if let Some(flags) = core.as_deref_mut() { flags[gz][gx] = river_core(river); }
            sides[gz][gx] = match river {
                Some(r) if r.in_channel() && (r.lake || r.delta) => 1,
                Some(r) if r.in_channel() => 2,
                _ => 0,
            };
            *surface = match river {
                Some(r) if r.in_channel() => r.level.floor() as i32,
                _ => terrain_height(seed, x, z),
            };
        }
    }
    for _ in 0..RIVER_GRID {
        let mut changed = false;
        for gz in 0..RIVER_GRID {
            for gx in 0..RIVER_GRID {
                let mut value = grade[gz][gx];
                if gx > 0 { value = value.min(grade[gz][gx - 1] + 1); }
                if gx + 1 < RIVER_GRID { value = value.min(grade[gz][gx + 1] + 1); }
                if gz > 0 { value = value.min(grade[gz - 1][gx] + 1); }
                if gz + 1 < RIVER_GRID { value = value.min(grade[gz + 1][gx] + 1); }
                if value < grade[gz][gx] {
                    grade[gz][gx] = value;
                    changed = true;
                }
            }
        }
        if !changed { break; }
    }
    if let Some(old) = old_grade { *old = grade; }
    if let Some(out) = channels { *out = sides; }
    // Um degrau de uma célula serve para juntar duas colunas molhadas.
    // Numa margem seca o mesmo +1 cria uma parede de água acima do chão.
    // Limite só a interface lateral rio/margem; lago e foz continuam na
    // cota original. A margem já foi amostrada no halo, inclusive na emenda.
    let river_grade = grade;
    // Cada célula pode baixar uma única vez. A fila fixa evita
    // varrer a grade inteira outra vez a cada degrau de propagação.
    let mut queue = [0_u16; RIVER_GRID * RIVER_GRID];
    let mut head = 0;
    let mut tail = 0;
    for gz in 1..RIVER_GRID - 1 {
        for gx in 1..RIVER_GRID - 1 {
            if sides[gz][gx] != 2 { continue; }
            for (nx, nz) in [(gx-1,gz),(gx+1,gz),(gx,gz-1),(gx,gz+1)] {
                if sides[nz][nx] == 0 && river_grade[nz][nx] < river_grade[gz][gx] {
                    grade[gz][gx] = river_grade[gz][gx] - 1;
                    queue[tail] = (gz * RIVER_GRID + gx) as u16;
                    tail += 1;
                    break;
                }
            }
        }
    }
    // Propaga até o eixo sem transformar um degrau de um bloco em dois.
    while head < tail {
        let i = usize::from(queue[head]);
        head += 1;
        let (gx, gz) = (i % RIVER_GRID, i / RIVER_GRID);
        for (nx, nz) in [(gx-1,gz),(gx+1,gz),(gx,gz-1),(gx,gz+1)] {
            if nx > 0 && nx < RIVER_GRID-1 && nz > 0 && nz < RIVER_GRID-1
                && sides[nz][nx] == 2 && grade[nz][nx] == river_grade[nz][nx]
                && grade[gz][gx] + 1 < grade[nz][nx]
            {
                grade[nz][nx] -= 1;
                queue[tail] = (nz * RIVER_GRID + nx) as u16;
                tail += 1;
            }
        }
    }
    grade
}

fn river_grade_edges(grade: &RiverGrade) -> RiverGradeEdges {
    std::array::from_fn(|edge| std::array::from_fn(|i| {
        let i = i + 4;
        let h = match edge {
            0 => grade[i][4],
            1 => grade[i][19],
            2 => grade[4][i],
            _ => grade[19][i],
        };
        h.clamp(SEA_LEVEL, WORLD_HEIGHT - 1) as u8
    }))
}

#[cfg(test)]
thread_local! {
    static RIVER_GRADE_READS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

type RiverGradeCache = std::collections::HashMap<(u64, ChunkPos), RiverGradeEdges>;
static RIVER_GRADE_CACHE: std::sync::OnceLock<std::sync::Mutex<RiverGradeCache>> = std::sync::OnceLock::new();

fn cache_river_grade(seed: u64, pos: ChunkPos, grade: RiverGradeEdges) {
    let mut cache = RIVER_GRADE_CACHE.get_or_init(Default::default).lock().unwrap();
    if cache.len() >= 256 && !cache.contains_key(&(seed, pos)) { cache.clear(); }
    cache.insert((seed, pos), grade);
}

fn adjacent_grade(seed: u64, pos: ChunkPos) -> RiverGradeEdges {
    #[cfg(test)]
    RIVER_GRADE_READS.with(|n| { let (reads, misses) = n.get(); n.set((reads + 1, misses)); });
    let cache = RIVER_GRADE_CACHE.get_or_init(Default::default);
    if let Some(edges) = cache.lock().unwrap().get(&(seed, pos)).copied() { return edges; }
    #[cfg(test)]
    RIVER_GRADE_READS.with(|n| { let (reads, misses) = n.get(); n.set((reads, misses + 1)); });
    let (ox, oz) = pos.origin();
    let edges = river_grade_edges(&grade_river(seed, ox, oz, None, None, None));
    cache_river_grade(seed, pos, edges);
    edges
}

/// limita só o eixo alto ao continuar a grade do vizinho. Piso de
/// lago/mar e margem continuam lendo exclusivamente a grade original.
fn river_seams(
    seed: u64, pos: ChunkPos, grade: &RiverGrade,
    core: &[[bool; RIVER_GRID]; RIVER_GRID],
) -> [[i16; 16]; 16] {
    let mut out = [[i16::MAX; 16]; 16];
    let edges = river_grade_edges(grade);
    cache_river_grade(seed, pos, edges);
    for (side, (dx, dz)) in [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().enumerate() {
        let point = |i: usize| match side {
            0 => (0, i), 1 => (15, i), 2 => (i, 0), _ => (i, 15),
        };
        let eligible = |i: usize| {
            let (x, z) = point(i);
            core[z + 4][x + 4]
                && core[(z as i32 + 4 + dz) as usize][(x as i32 + 4 + dx) as usize]
                && edges[side][i] as i32 > SEA_LEVEL + RIVER_DEPTH
        };
        if !(0..16).any(eligible) { continue; }
        let adjacent = adjacent_grade(seed, pos.offset(dx, dz));
        for i in (0..16).filter(|&i| eligible(i)) {
            let ceiling = adjacent[side ^ 1][i] as i16 + 1;
            if ceiling as i32 <= SEA_LEVEL + RIVER_DEPTH || ceiling >= edges[side][i] as i16 { continue; }
            let (x, z) = point(i);
            // Propaga como a grade legada (1 de desnível/voxel) mas
            // deixa intactas as colunas cujo teto já é mais baixo.
            for (j, line) in out.iter_mut().enumerate() {
                for (k, cell) in line.iter_mut().enumerate() {
                    if core[j + 4][k + 4] {
                        *cell = (*cell).min(ceiling + (j.abs_diff(z) + k.abs_diff(x)) as i16);
                    }
                }
            }
        }
    }
    out
}

pub fn generate_chunk(seed: u64, pos: ChunkPos) -> Chunk {
    generate_chunk_river::<true, true, true, false>(seed, pos)
}

// Prova experimental: mesmas regras locais de proporção e idade da
// referência, com hash determinístico próprio (não a sequência Java).
fn cocoa_tree_candidates(seed:u64,x:i32,y:i32,z:i32,shape:&TreeShape)->Vec<(IVec3,crate::cocoa::State)>{
    if shape.trunk_width!=1 || rand3(seed^0xC0C0_A01,x,y,z)>=0.2{return Vec::new();}
    let mut out=Vec::with_capacity(12);
    for &(dx,dy,dz) in &shape.logs{
        if dy>2{continue;}
        let log=IVec3::new(x+dx,y+dy,z+dz);
        for (facing,d) in crate::cocoa::OFFSETS.into_iter().enumerate(){
            let p=log+IVec3::new(-d.x,0,-d.z);
            let face_seed=seed^0xC0C0_A02^(facing as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            if rand3(face_seed,x,y+dy,z)<=0.25{
                let age=(hash3(face_seed^0xC0C0_A03,p.x,p.y,p.z)%3)as u8;
                out.push((p,crate::cocoa::State{age,facing:facing as u8}));
            }
        }
    }
    out
}
/// Não usado pelo streaming comum; permite provar o delta de uma
/// geração integral sem mudar as chamadas, saves ou mundos antigos.
#[cfg(feature="qa-natural-cocoa")]
pub fn generate_chunk_cocoa_probe(seed:u64,pos:ChunkPos)->Chunk{
    generate_chunk_river::<true,true,true,true>(seed,pos)
}
/// Resultado de worker para o perfil QA explícito, com intenções
/// somente da célula-alvo neste chunk. Não há perfil em chunks comuns.
#[cfg(feature="qa-natural-cocoa")]
pub(crate) fn generate_chunk_cocoa_qa(seed:u64,pos:ChunkPos)->Chunk{
    let mut plan=Vec::new();
    let mut chunk=generate_chunk_river_plan::<true,true,true,true>(seed,pos,Some(&mut plan));
    plan.sort_unstable_by_key(|(p,s)|{let q=s.support(*p);(p.x,p.y,p.z,q.z,q.x,s.age)});
    plan.dedup();
    chunk.cocoa_qa_seed=Some(seed);chunk.cocoa_qa_fresh=true;
    if !plan.is_empty(){chunk.cocoa_qa_pending=Some(plan.into_boxed_slice());}
    chunk
}

/// Coorte finita de chunks novos completamente gerados: vagens que
/// cruzam uma costura só são admitidas depois de comprovar os dois
/// voxels, ambos em chunks não editados. Sem materializar um terceiro
/// chunk nem inventar ar. O resultado independe da ordem das chegadas.
#[cfg(feature="qa-natural-cocoa")]
pub fn generate_cocoa_region_probe(seed:u64,positions:&[ChunkPos])->Option<(std::collections::HashMap<ChunkPos,Chunk>,usize)>{
    // Bancada de até 49 chunks, nunca é chamada pelo streaming comum.
    if positions.is_empty()||positions.len()>49{return None;}
    let mut coords=positions.to_vec();coords.sort_unstable_by_key(|p|(p.x,p.z));coords.dedup();
    let mut chunks=std::collections::HashMap::with_capacity(coords.len());let mut candidates=Vec::new();
    for p in coords{
        let c=generate_chunk_river_plan::<true,true,true,true>(seed,p,Some(&mut candidates));
        chunks.insert(p,c);
    }
    let added=apply_cocoa_seam_plan(&mut chunks,&mut candidates);
    Some((chunks,added))
}
#[cfg(feature="qa-natural-cocoa")]
fn apply_cocoa_seam_plan(chunks:&mut std::collections::HashMap<ChunkPos,Chunk>,plan:&mut Vec<(IVec3,crate::cocoa::State)>)->usize{
    // Ordena por célula e apoio: a mesma hipótese ganha se duas árvores
    // oferecem o mesmo espaço, não importa a ordem de threads/chunks.
    plan.sort_unstable_by_key(|(p,s)|{let q=s.support(*p);(p.x,p.y,p.z,q.z,q.x,s.age)});
    plan.dedup();
    let mut count=0;
    for &(p,s) in plan.iter(){
        let q=s.support(p);let a=ChunkPos::from_world(p.x,p.z);let b=ChunkPos::from_world(q.x,q.z);
        if a==b{continue;}
        let Some(log)=chunks.get(&b)else{continue;};
        let (bx,bz)=b.origin();
        if log.edited||log.get(q.x-bx,q.y,q.z-bz)!=JUNGLE_LOG{continue;}
        let Some(target)=chunks.get_mut(&a)else{continue;};
        let (ax,az)=a.origin();
        if target.edited||target.get(p.x-ax,p.y,p.z-az)!=AIR{continue;}
        target.set(p.x-ax,p.y,p.z-az,s.id());count+=1;
    }
    count
}


const DEEP_LAVA_CEILING: i32 = 9;

// No Overworld, água de aquífero só começa acima deste teto. Uma fonte
// de lava já tocada pela água por cima nasceria obsidiana ao primeiro
// tick de fluido. Resolva apenas o contato vertical estático na geração;
// não é espalhamento, não altera água ou lava sem contato, nem toca saves.
fn cool_generated_vertical_contact(chunk: &mut Chunk) {
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            if chunk.get(x, DEEP_LAVA_CEILING, z) == LAVA
                && crate::block::is_water(chunk.get(x, DEEP_LAVA_CEILING + 1, z))
            {
                chunk.set(x, DEEP_LAVA_CEILING, z, OBSIDIAN);
            }
        }
    }
}

// CONTINUITY=false só é instanciado pela comparação automatizada.
fn generate_chunk_river<const CONTINUITY: bool, const NATURAL_COOL: bool, const CLEAN_FALL_MARGIN: bool, const COCOA:bool>(
    seed: u64, pos: ChunkPos,
) -> Chunk {
    generate_chunk_river_plan::<CONTINUITY,NATURAL_COOL,CLEAN_FALL_MARGIN,COCOA>(seed,pos,None)
}
fn generate_chunk_river_plan<const CONTINUITY: bool, const NATURAL_COOL: bool, const CLEAN_FALL_MARGIN: bool, const COCOA:bool>(
    seed:u64,pos:ChunkPos,cocoa_plan:Option<&mut Vec<(IVec3,crate::cocoa::State)>>,
)->Chunk{
    let mut chunk = Chunk::new(pos);
    let (ox, oz) = pos.origin();
    // Estruturas que alcançam este chunk, calculadas uma vez: servem
    // para suprimir árvore/planta dentro delas e para o carimbo no
    // fim (checar centro por coluna seria caro demais na geração).
    let structure_plans = crate::structures::plans_intersecting_chunk(seed, pos);
    // Idem para vilas: plano uma vez por chunk, não centro por coluna.
    let village_plans = crate::village::plans_intersecting_chunk(seed, pos);
    let near_village = |x: i32, z: i32| {
        village_plans.iter().any(|plan| {
            let dx = plan.center.x - x;
            let dz = plan.center.z - z;
            dx * dx + dz * dz
                <= (crate::village::VILLAGE_RADIUS + 4)
                    * (crate::village::VILLAGE_RADIUS + 4)
        })
    };
    let near_structure = |x: i32, z: i32| {
        structure_plans.iter().any(|plan| {
            let dx = plan.center.x - x;
            let dz = plan.center.z - z;
            dx * dx + dz * dz
                <= (crate::structures::STRUCTURE_RADIUS + 3)
                    * (crate::structures::STRUCTURE_RADIUS + 3)
        })
    };

    // Campos do subsolo (grade grossa, ver CoarseField).
    let caves = CaveFields::new(seed, (ox, oz));

    // Altura/bioma/rio/clima por coluna guardados para cana/plantas
    // não recalcularem, e para a inclinação sair da grade de alturas
    // (base_slope custava 5x base_height por coluna).
    let mut heights = [[0i32; 16]; 16];
    let mut biomes = [[Biome::Plains; 16]; 16];
    let mut rivers: [[Option<RiverInfo>; 16]; 16] = [[None; 16]; 16];
    let mut climates = [[crate::biome::Climate {
        temperature: 0.5,
        humidity: 0.5,
        continentalness: 0.5,
        erosion: 0.5,
        weirdness: 0.0,
    }; 16]; 16];
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = terrain_height(seed, wx, wz);
            let climate = climate_at_height(seed, wx, wz, h);
            let river = river_at(seed, wx, wz);
            let biome = match river {
                Some(info) if info.in_channel() && info.lake => Biome::Lake,
                Some(info) if info.in_channel() && h >= SEA_LEVEL - 12 => Biome::River,
                _ => biome_from(climate, h),
            };
            heights[lz as usize][lx as usize] = h;
            biomes[lz as usize][lx as usize] = biome;
            rivers[lz as usize][lx as usize] = river;
            climates[lz as usize][lx as usize] = climate;
        }
    }
    // Superficie (terreno ou nivel do canal) numa grade com margem
    // de 4 colunas: e dela que sai o teto de contencao da agua do
    // rio/lago, propagado da margem atraves do canal. So calcula se
    // o chunk tem canal; chunk seco nao paga a grade.
    let has_channel = rivers
        .iter()
        .flatten()
        .any(|r| r.map(|info| info.in_channel()).unwrap_or(false));
    let mut core = [[false; RIVER_GRID]; RIVER_GRID];
    let mut old_grade = [[0; RIVER_GRID]; RIVER_GRID];
    let mut river_sides = [[0; RIVER_GRID]; RIVER_GRID];
    let surface_ext = has_channel.then(|| grade_river(seed, ox, oz, CONTINUITY.then_some(&mut core), Some(&mut old_grade), Some(&mut river_sides)));
    let river_seam = surface_ext.as_ref().filter(|_| CONTINUITY).map(|grade| river_seams(seed, pos, grade, &core));
    let mut solo_fall = Vec::new();
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            let climate = climates[lz as usize][lx as usize];
            let river = rivers[lz as usize][lx as usize];
            let biome = biomes[lz as usize][lx as usize];
            // Inclinação da grade de alturas (diferença em 2 blocos).
            let slope = {
                let xm = heights[lz as usize][(lx - 1).max(0) as usize];
                let xp = heights[lz as usize][(lx + 1).min(15) as usize];
                let zm = heights[(lz - 1).max(0) as usize][lx as usize];
                let zp = heights[(lz + 1).min(15) as usize][lx as usize];
                ((xp - xm).abs().max((zp - zm).abs())) as f32 / 2.0
            };
            let in_channel = river.map(|r| r.in_channel()).unwrap_or(false);
            // Superfície por geografia: leito de rio/lago é sedimento
            // (areia/cascalho/terra fértil), várzea é solo rico,
            // encosta íngreme expõe rocha, pico frio é neve, deserto e
            // praia são areia, fundo do oceano é sedimento marinho.
            let (surface, subsurface) = if in_channel {
                let patch = rand3(seed ^ 0x21BE, wx / 4, 0, wz / 4);
                if patch < 0.42 {
                    (GRAVEL, GRAVEL)
                } else if patch < 0.78 {
                    (SAND, SAND)
                } else {
                    (DIRT, DIRT)
                }
            } else if slope > 0.95 && h > SEA_LEVEL + 6 {
                (STONE, STONE)
            } else if climate.temperature < 0.16 && h > SEA_LEVEL + 18 {
                (SNOW_BLOCK, DIRT)
            } else {
                match biome {
                    Biome::Desert | Biome::Beach => (SAND, SAND),
                    Biome::Ocean | Biome::DeepOcean => {
                        let patch = rand3(seed ^ 0x0CEA, wx / 6, 0, wz / 6);
                        if patch < 0.38 {
                            (GRAVEL, GRAVEL)
                        } else if patch < 0.58 {
                            (DIRT, DIRT)
                        } else {
                            (SAND, SAND)
                        }
                    }
                    Biome::Mountains if slope > 0.55 => (STONE, STONE),
                    _ => (GRASS, DIRT),
                }
            };
            // Oceano e canal conservam o lençol antigo. Em terra firme,
            // distância horizontal da margem e altura acima do mar
            // interpolam para aquíferos profundos, sem mudar o carste.
            let nivel_regional = || {
                (fbm(seed ^ 0xA901, wx as f32 / 160.0, wz as f32 / 160.0) * 18.0)
                    as i32
            };
            let water_table = match river {
                Some(info) => {
                    let original = (info.level as i32 - 5).min(SEA_LEVEL - 6);
                    if h <= SEA_LEVEL || in_channel {
                        original
                    } else {
                        let outro = 11 + nivel_regional();
                        let t_mar = (h - SEA_LEVEL) as f32 / 24.0;
                        let t_rio = (info.distance - info.width * 0.5) / 32.0;
                        let transicao = t_mar.min(t_rio).clamp(0.0, 1.0);
                        original + ((outro - original) as f32 * transicao).round() as i32
                    }
                }
                None => {
                    let a = nivel_regional();
                    let original = SEA_LEVEL - 36 + a;
                    let t_mar = ((h - SEA_LEVEL) as f32 / 24.0).clamp(0.0, 1.0);
                    original + ((11 + a - original) as f32 * t_mar).round() as i32
                }
            };
            for y in 0..=h {
                // Bedrock irregular nas 5 camadas do fundo (Y -64..-60).
                if y == 0
                    || (y < 5
                        && rand3(seed ^ 0xBED, wx, y, wz) < (5 - y) as f32 / 5.0)
                {
                    chunk.set(lx, y, lz, BEDROCK);
                    continue;
                }
                let cave = y <= h - 1
                    && (is_cave(&caves, lx, y, lz, h)
                        || is_ravine(seed, wx, y, wz, h));
                if cave && y < h {
                    if y <= DEEP_LAVA_CEILING {
                        // Lago de lava no fundo do mundo.
                        chunk.set(lx, y, lz, LAVA);
                    } else if y <= water_table {
                        // Aquífero: caverna alagada abaixo do lençol.
                        chunk.set(lx, y, lz, WATER);
                        chunk.mark_generated_aquifer(lx, y, lz);
                    }
                    continue;
                }
                let deep = y < DEEPSLATE_Y - 8
                    || (y < DEEPSLATE_Y + 8
                        && rand3(seed ^ 0xDEE9, wx, y, wz)
                            < (DEEPSLATE_Y + 8 - y) as f32 / 16.0);
                let id = if y == h {
                    surface
                } else if y >= h - 3 {
                    subsurface
                } else if y == h - 4 && biome == Biome::Desert {
                    SANDSTONE
                } else if caves.pockets.at(lx, y, lz) > 0.80 {
                    // Bolsão sedimentar dentro da rocha.
                    if rand3(seed ^ 0x6A7E, wx, y, wz) < 0.6 {
                        GRAVEL
                    } else {
                        DIRT
                    }
                } else if let Some(ore) =
                    ore_at(seed, wx, y, wz, h, climate.weirdness)
                {
                    ore
                } else if deep {
                    DEEPSLATE
                } else if caves.cheese.at(lx, y, lz) > 0.86
                    && y < SEA_LEVEL - 20
                    && rand3(seed ^ 0x9055, wx, y, wz) < 0.25
                {
                    // Parede úmida de caverna ampla: musgo no pedregulho.
                    MOSSY_COBBLESTONE
                } else {
                    STONE
                };
                chunk.set(lx, y, lz, id);
            }
            // Água do mar/lago/rio sobre o leito.
            let mut water_top = match river {
                Some(info) if info.in_channel() => {
                    (info.level.floor() as i32).max(SEA_LEVEL.min(h))
                }
                _ => SEA_LEVEL,
            };
            // Contenção: teto já propagado na grade estendida (ver
            // relaxamento acima). Nunca abaixo do nível do mar:
            // foz/delta em mar raso continua no nível do mar, senão
            // abriria degrau contra as colunas de mar vizinhas.
            let mut bank_cut = false;
            if let Some(grade) = surface_ext.as_ref().filter(|_| in_channel && (CONTINUITY || water_top > h)) {
                let (gx,gz)=((lx + RIVER_HALO) as usize,(lz + RIVER_HALO) as usize);
                let old_top = water_top.min(old_grade[gz][gx].max(SEA_LEVEL));
                water_top = water_top.min(grade[gz][gx].max(SEA_LEVEL));
                // Se só havia uma lâmina rasa, rebaixe também o leito:
                // preserve a largura sem deixar a água sobre a margem.
                // Uma curva junto à margem pode ter duas pontas baixas
                // (lado e frente) separadas pelo ombro um bloco mais
                // alto. Alinhe só esse ombro, se não criar um degrau 2.
                if let Some([dx,dz])=river.and_then(|r|r.current_direction()).filter(|_|river_sides[gz][gx]==2
                    && water_top > SEA_LEVEL+2 && h < water_top) {
                    let (dx,dz)=if dx.abs() >= dz.abs() {(dx.signum() as i32,0)}else{(0,dz.signum() as i32)};
                    let get = |x:i32,z:i32| (((gx as i32)+x) as usize,((gz as i32)+z) as usize);
                    let (fx,fz)=get(dx,dz);
                    let low = |x:usize,z:usize| river_sides[z][x]==2 && grade[z][x]==water_top-1;
                    let other_high = [(-1,0),(1,0),(0,-1),(0,1)].into_iter().any(|(x,z)| {
                        let (nx,nz)=get(x,z);
                        river_sides[nz][nx]==2 && grade[nz][nx]>water_top
                    });
                    if !other_high && low(fx,fz) && [(-dz,-dx),(dz,dx)].into_iter().any(|(x,z)|{
                        let (nx,nz)=get(x,z);
                        let (cx,cz)=get(x+dx,z+dz);
                        low(nx,nz) && river_sides[cz][cx]==0
                    }) {
                        water_top -= 1;
                    }
                }
                bank_cut = water_top == h && water_top > SEA_LEVEL && old_top >= h + 1
                    && matches!(chunk.get(lx,h-1,lz), STONE | GRAVEL | SAND | SANDSTONE | DIRT | GRASS);
            }
            // Incisão estreita: dá à água real profundidade suficiente
            // para tocar lateralmente a próxima coluna sem elevar o
            // teto, engrossar a margem nem cortar geologia submersa.
            let can_incise = CONTINUITY && river_core(river) && water_top - RIVER_DEPTH > SEA_LEVEL;
            let old_cut = h - (water_top - RIVER_DEPTH);
            let mut bed = h - i32::from(bank_cut);
            if can_incise && old_cut <= RIVER_MAX_INCISION {
                let seam_top = river_seam.as_ref().map_or(water_top, |seam| {
                    water_top.min(seam[lz as usize][lx as usize] as i32)
                });
                // Não perder a água já presente se a correção exigiria
                // abrir uma garganta exagerada. Manter a cota original.
                if seam_top - RIVER_DEPTH > SEA_LEVEL && h - (seam_top - RIVER_DEPTH) <= RIVER_MAX_SEAM_INCISION {
                    water_top = seam_top;
                }
                bed = bed.min(water_top - RIVER_DEPTH);
            }
            if let Some(grade) = surface_ext.as_ref().filter(|_| in_channel && water_top == bed + 1
                && water_top > SEA_LEVEL + 1 && bed == h
                && matches!(chunk.get(lx,bed-1,lz), STONE | GRAVEL | SAND | SANDSTONE | DIRT | GRASS)) {
                let (gx,gz)=((lx + RIVER_HALO) as usize,(lz + RIVER_HALO) as usize);
                // Duas lâminas rasas a um bloco de distância vertical
                // não se tocam. A coluna alta pode descer mais uma
                // célula dentro do próprio leito, sem subir seu topo.
                if river_sides[gz][gx] == 2
                    && [(-1,0),(1,0),(0,-1),(0,1)].into_iter().any(|(dx,dz)| {
                        let (nx,nz)=((gx as i32+dx) as usize,(gz as i32+dz) as usize);
                        let lower=grade[nz][nx];
                        if river_sides[nz][nx] != 2 || lower != water_top - 1 { return false; }
                        let (ax,az)=(lx+dx,lz+dz);
                        let ground=if Chunk::in_bounds(ax,0,az) {
                            heights[az as usize][ax as usize]
                        } else { terrain_height(seed, wx+dx, wz+dz) };
                        ground < lower || (ground == lower && old_grade[nz][nx] > lower)
                    })
                {
                    bed -= 1;
                }
            }
            let h = if bed < h {
                for y in (water_top + 1)..=h {
                    chunk.set(lx, y, lz, crate::block::AIR);
                }
                chunk.set(lx, bed, lz, surface);
                bed
            } else {
                h
            };
            for y in (h + 1)..=water_top {
                if y <= SEA_LEVEL || in_channel {
                    chunk.set(lx, y, lz, WATER);
                }
            }
            // Cachoeira: o degrau do curso ganha textura de água
            // caindo SEM elevar a superfície. Antes o topo era
            // nível+4 (cubos translúcidos flutuando acima do rio,
            // PR #9 do dot: seed 0, X=-436, Z=-272, água 143-147
            // para nível 143) e, mesmo sem o +4, preencher até o
            // nível ignorava o teto de contenção: parede de 2-3
            // blocos ao lado da coluna vizinha já contida. Agora só
            // converte a água já colocada até `water_top`.
            if let Some(info) = river {
                if info.fall && info.distance <= info.width * 0.5 && water_top > h {
                    for y in (water_top - 2).max(h + 1)..=water_top {
                        if Chunk::in_bounds(lx, y, lz)
                            && chunk.get(lx, y, lz) == WATER
                        {
                            chunk.set(lx, y, lz, WATER_FALLING);
                            if CLEAN_FALL_MARGIN && y == water_top && y == h + 1 && !river_core(river) {
                                solo_fall.push((lx, y, lz));
                            }
                        }
                    }
                }
            }
            // Só a superfície realmente gerada recebe corrente;
            // água de balde nunca nasce com este marcador.
            if water_top > h.max(SEA_LEVEL) {
                if let Some(dir) = river.and_then(|info|info.current_direction()) {
                    chunk.mark_river_surface(lx,water_top,lz,crate::geography::current_octant(dir));
                }
            }
            // Neve por temperatura (inclui pico alto em zona quente,
            // pelo lapso térmico) e gelo em água fria parada.
            if climate.temperature < 0.28 {
                if h > SEA_LEVEL
                    && !in_channel
                    && chunk.get(lx, h, lz) == GRASS
                    && hash2(seed ^ 0x54A0, wx, wz) % 5 != 0
                {
                    chunk.set(lx, h + 1, lz, SNOW_LAYER);
                } else if h < SEA_LEVEL
                    && chunk.get(lx, SEA_LEVEL, lz) == WATER
                    && chunk.get(lx, SEA_LEVEL + 1, lz).is_air()
                {
                    // O campo climático já é contínuo. Sortear gelo por
                    // voxel furava a placa fria; só congela a superfície
                    // existente, nunca coloca gelo no ar ou sob a água.
                    chunk.set(lx, SEA_LEVEL, lz, ICE);
                }
            }
        }
    }

    // O topo de uma coluna marginal de uma célula não vira um bloco
    // «caindo» se não toca outra água em nenhuma face. Descartar só
    // água solta da margem, sem tocar no eixo, no piso ou no mar.
    for (x, y, z) in solo_fall {
        if [y-1,y+1].into_iter().any(|ny| crate::block::is_water(chunk.get(x,ny,z))) {
            continue;
        }
        let connected = [(-1,0),(1,0),(0,-1),(0,1)].into_iter().enumerate().any(|(side,(dx,dz))| {
            let (nx,nz) = (x+dx,z+dz);
            if Chunk::in_bounds(nx,y,nz) {
                return crate::block::is_water(chunk.get(nx,y,nz));
            }
            // A borda deve decidir igual independentemente da carga.
            // Teto do vizinho é o mesmo do gerador; inciso no eixo
            // pode haver água abaixo da superfície original.
            let Some(r) = river_at(seed,ox+nx,oz+nz).filter(|r|r.in_channel()) else { return false; };
            let grade = adjacent_grade(seed,pos.offset(dx,dz));
            let along = if dx != 0 {z} else {x} as usize;
            let top = (r.level.floor() as i32).min(i32::from(grade[side^1][along]));
            top >= y && (river_core(Some(r)) || terrain_height(seed,ox+nx,oz+nz) < y)
        });
        if !connected {
            chunk.set(x,y,z,crate::block::AIR);
        }
    }

    // Cana-de-açúcar na beira da água: margem de mar, rio ou lago,
    // com água ao lado do apoio (mata ciliar baixa).
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            let river = rivers[lz as usize][lx as usize];
            let on_bank = match river {
                Some(info) => {
                    !info.in_channel()
                        && info.distance <= info.width * 0.5 + 3.0
                        && (h as f32 - info.level).abs() <= 2.0
                }
                None => (SEA_LEVEL..=SEA_LEVEL + 1).contains(&h),
            };
            if !on_bank {
                continue;
            }
            if hash2(seed ^ 0xCA4E, wx, wz) % 22 != 0 {
                continue;
            }
            // Cana não nasce no deserto nem na neve.
            let cane_biome = biomes[lz as usize][lx as usize];
            if cane_biome == Biome::Desert || cane_biome == Biome::SnowyTaiga {
                continue;
            }
            if river.is_none() {
                let water_side = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dz)| terrain_height(seed, wx + dx, wz + dz) < SEA_LEVEL);
                if !water_side {
                    continue;
                }
            }
            let height = 1 + (hash2(seed ^ 0xCA4F, wx, wz) % 3) as i32;
            for y in (h + 1)..=(h + height) {
                if Chunk::in_bounds(lx, y, lz) && chunk.get(lx, y, lz).is_air() {
                    chunk.set(lx, y, lz, SUGAR_CANE);
                }
            }
        }
    }

    let mut cocoa_candidates=Vec::<(IVec3,crate::cocoa::State)>::new();
    // Halo assimétrico: em tronco 2×2 a copa de raio 3 vai de
    // -3 a +4 a partir da âncora (canto mínimo do tronco). Dentro de vila/estrutura não nasce árvore (copa
    // sobre telhado/caminho ficaria flutuando).
    for wz in (oz - 4)..(oz + CHUNK_SIZE + 3) {
        for wx in (ox - 4)..(ox + CHUNK_SIZE + 3) {
            // Fora do halo legado só copas 2×2 podem alcançar o
            // chunk. Não consulta clima/terreno para sorteios que
            // não seriam candidatos em nenhum bioma.
            let remote = wx < ox-2 || wz < oz-2 || wx >= ox+CHUNK_SIZE+2 || wz >= oz+CHUNK_SIZE+2;
            let giant_roll = hash2(seed ^ 0x61A37, wx, wz) % 4 == 0;
            if remote {
                let gate = hash2(seed ^ 0x7EEE, wx, wz);
                if !TREE_ROLL_GATES.iter().any(|&n| gate % n == 0) { continue; }
            }
            let Some((biome, log, leaves)) = is_tree_at(seed, wx, wz) else {
                continue;
            };
            if (remote && !matches!(biome,Biome::DarkForest|Biome::Jungle)) || near_village(wx, wz) || near_structure(wx, wz) {
                continue;
            }
            let ground = terrain_height(seed, wx, wz);
            let roll = hash2(seed ^ 0xBEEF, wx, wz);
            match biome {
                // Pinheiro/carvalho/selva: forma pura de `tree_shape`
                // (a mesma da muda na agricultura), base do tronco
                // um bloco acima do chão.
                Biome::SnowyTaiga | Biome::Mountains => {
                    let shape = tree_shape(seed, TreeSpecies::Spruce, wx, wz);
                    if ground + 1 + shape.trunk_height >= WORLD_HEIGHT { continue; }
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                }
                Biome::Jungle => {
                    let giant = giant_roll && ground + 29 < WORLD_HEIGHT &&
                       [(1,0),(0,1),(1,1)].into_iter().all(|(dx,dz)| {
                           let (x,z)=(wx+dx,wz+dz);
                           terrain_height(seed,x,z)==ground &&
                           same_biome(seed,x,z,Biome::Jungle) &&
                           !near_village(x,z) && !near_structure(x,z)
                       });
                    if remote && !giant { continue; }
                    let species=if giant {TreeSpecies::GiantJungle}else{TreeSpecies::Jungle};
                    let shape = tree_shape(seed, species, wx, wz);
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                    if COCOA&&!giant{
                        // A configuração jungle_tree Java 1.21.1 tem
                        // decorator 0.2; mega_jungle_tree não o tem.
                        cocoa_candidates.extend(cocoa_tree_candidates(seed,wx,ground+1,wz,&shape));
                    }
                }
                Biome::DarkForest => {
                    if ground+11 >= WORLD_HEIGHT || ![(1,0),(0,1),(1,1)].into_iter().all(|(dx,dz)| {
                        let (x,z)=(wx+dx,wz+dz);
                        terrain_height(seed,x,z)==ground &&
                        same_biome(seed,x,z,Biome::DarkForest) &&
                        !near_village(x,z) && !near_structure(x,z)
                    }) { continue; }
                    let shape = tree_shape(seed,TreeSpecies::DarkOak,wx,wz);
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                }
                // Acácia: tronco curto com galho inclinado e copa
                // chata quadrada Square(2)+Square(1) sem pendente
                // (assumido; só o galho segue o caminho legado).
                Biome::Savanna => {
                    let trunk_top = ground + 4 + (roll % 2) as i32;
                    for y in (ground + 1)..=trunk_top {
                        put_log(&mut chunk, ox, oz, wx, y, wz, log, y == ground + 1);
                    }
                    let dir = [(1, 0), (-1, 0), (0, 1), (0, -1)][(roll % 4) as usize];
                    // Galho inclinado sem sair da savana (tronco de
                    // acácia em coluna de outro bioma, não).
                    if same_biome(seed, wx + dir.0, wz + dir.1, biome) {
                        put_log(&mut chunk, ox, oz, wx + dir.0, trunk_top + 1, wz + dir.1, log, false);
                        if same_biome(seed, wx + dir.0 * 2, wz + dir.1 * 2, biome) {
                            put_log(&mut chunk, ox, oz, wx + dir.0 * 2, trunk_top + 2, wz + dir.1 * 2, log, false);
                        }
                    }
                    canopy(
                        &mut chunk,
                        ox,
                        oz,
                        seed,
                        wx,
                        wz,
                        trunk_top + 1,
                        &[CanopyLayer::Square(2), CanopyLayer::Square(1)],
                        leaves,
                    );
                }
                // Carvalho (planície/floresta): sem galho lateral.
                _ => {
                    let shape = tree_shape(seed, TreeSpecies::Oak, wx, wz);
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                }
            }
        }
    }

    // Plantas de superfície por bioma (coluna do próprio chunk, sem
    // margem: planta não cruza borda). Só sobre o bloco de superfície
    // gerado e com ar acima — neve/cana/água já ocuparam o lugar.
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            if h <= SEA_LEVEL {
                continue;
            }
            if near_village(wx, wz) || near_structure(wx, wz) {
                continue;
            }
            if !chunk.get(lx, h + 1, lz).is_air() {
                continue;
            }
            let biome = biomes[lz as usize][lx as usize];
            let roll = hash2(seed ^ 0x91A7, wx, wz);
            match biome {
                Biome::Desert => {
                    if chunk.get(lx, h, lz) != SAND {
                        continue;
                    }
                    if roll % 55 == 0 {
                        // Cacto de 1 a 3 blocos.
                        let height = 1 + (roll / 55 % 3) as i32;
                        for y in (h + 1)..=(h + height) {
                            if Chunk::in_bounds(lx, y, lz) && chunk.get(lx, y, lz).is_air() {
                                chunk.set(lx, y, lz, CACTUS);
                            }
                        }
                    } else if roll % 35 == 0 {
                        chunk.set(lx, h + 1, lz, DEAD_BUSH);
                    }
                }
                Biome::Plains | Biome::Forest | Biome::DarkForest | Biome::Jungle | Biome::Savanna | Biome::Mountains => {
                    if chunk.get(lx, h, lz) != GRASS {
                        continue;
                    }
                    let grass_density = match biome {
                        Biome::Forest | Biome::DarkForest => 9,
                        Biome::Jungle => 7,
                        Biome::Savanna => 16,
                        Biome::Mountains => 30,
                        _ => 13,
                    };
                    if roll % 70 == 0 && biome != Biome::Savanna {
                        chunk.set(lx, h + 1, lz, FLOWER);
                    } else if roll % grass_density == 0 {
                        chunk.set(lx, h + 1, lz, TALL_GRASS);
                    } else if matches!(biome,Biome::Plains|Biome::Savanna) && roll % 5039 == 0 {
                        // Raro em terreno aberto, sem sobrepor flora nem água.
                        chunk.set(lx,h+1,lz,crate::block::PUMPKIN);
                    } else if matches!(biome, Biome::Forest | Biome::DarkForest | Biome::Jungle)
                        && (roll / 73) % 21 == 0
                        && (2..=7).any(|dy| is_leaves(chunk.get(lx, h + dy, lz)))
                    {
                        // Amostra de sombra por copa na geração: o
                        // carimbo não remove grama, flor, árvore ou rio.
                        let id = if (roll / (73 * 21)) % 2 == 0 { BROWN_MUSHROOM } else { RED_MUSHROOM };
                        chunk.set(lx, h + 1, lz, id);
                    }
                }
                _ => {}
            }
        }
    }

    // Vila determinística (se a região tiver uma): carimba só a parte
    // que cai neste chunk, em coordenadas de mundo — sem costura na
    // borda e sem tocar chunk editado (geração é só de chunk novo).
    for plan in &village_plans {
        for (pos, block) in &plan.placements {
            let (lx, lz) = (pos.x - ox, pos.z - oz);
            if Chunk::in_bounds(lx, pos.y, lz) {
                chunk.set(lx, pos.y, lz, *block);
            }
        }
    }

    // Estruturas de bioma (templo do deserto, navio naufragado):
    // carimbo em coordenadas de mundo só em chunk novo, como a vila.
    for plan in &structure_plans {
        for (pos, block) in &plan.placements {
            let (lx, lz) = (pos.x - ox, pos.z - oz);
            if Chunk::in_bounds(lx, pos.y, lz) {
                chunk.set(lx, pos.y, lz, *block);
            }
        }
    }

    // Fortaleza subterrânea determinística (sala do portal final):
    // carimbo em coordenadas de mundo, só nos chunks que ela cruza.
    // Chunk já editado nunca regenera, então fortaleza não aparece em
    // área já explorada/editada de save antigo (documentado).
    for center in crate::endgame::stronghold_centers(seed) {
        if crate::endgame::stronghold_intersects_chunk(center, (ox, oz)) {
            for (pos, id) in crate::endgame::stronghold_placements(seed, center) {
                let (lx, lz) = (pos.x - ox, pos.z - oz);
                if Chunk::in_bounds(lx, pos.y, lz) {
                    chunk.set(lx, pos.y, lz, id);
                }
            }
        }
    }

    if COCOA {
        if let Some(plan)=cocoa_plan{
            // Só a célula-alvo desta coordenada de chunk entra no
            // plano de costura. O halo pode referenciar a mesma
            // árvore, mas não há dois donos da célula-alvo.
            plan.extend(cocoa_candidates.iter().copied().filter(|(p,s)|{
                let q=s.support(*p);Chunk::in_bounds(p.x-ox,p.y,p.z-oz)
                    && ChunkPos::from_world(q.x,q.z)!=pos
            }));
        }
        // Depois de todas as estruturas/plantas: nunca apagamos outro
        // voxel, nem supomos tronco além de uma fronteira não materializada.
        // A versão de produção requer resolução de borda antes de ligar.
        for (p,state) in cocoa_candidates{
            let q=state.support(p);
            if Chunk::in_bounds(p.x-ox,p.y,p.z-oz)&&Chunk::in_bounds(q.x-ox,q.y,q.z-oz)
                && chunk.get(p.x-ox,p.y,p.z-oz)==AIR
                && chunk.get(q.x-ox,q.y,q.z-oz)==JUNGLE_LOG{
                chunk.set(p.x-ox,p.y,p.z-oz,state.id());
            }
        }
    }
    if NATURAL_COOL {
        cool_generated_vertical_contact(&mut chunk);
    }

    // Luz inicial do chunk isolado; ao entrar no mundo, os vizinhos
    // recalculam junto (World::insert_chunk) para fechar as bordas.
    let registry = BlockRegistry::new();
    light::compute_chunk_light(&mut chunk, &registry, |_| (crate::block::AIR, 0, 0));

    chunk.dirty = true;
    chunk.edited = false; // geração não é edição do jogador
    chunk
}

fn put(chunk: &mut Chunk, ox: i32, oz: i32, wx: i32, y: i32, wz: i32, id: BlockId) {
    let (lx, lz) = (wx - ox, wz - oz);
    if Chunk::in_bounds(lx, y, lz) && chunk.get(lx, y, lz).is_air() {
        chunk.set(lx, y, lz, id);
    }
}

/// Tronco gerado tem prioridade sobre folha gerada: escreve em ar
/// ou sobre folha (de qualquer espécie). Na base, substitui também
/// a neve fina depositada antes da vegetação, para não perder o
/// primeiro bloco do tronco. Solo, neve maciça e água ficam intactos.
/// É o que impede a copa de uma árvore de ocupar a
/// célula do tronco da vizinha, independente da ordem de carimbo
/// e do lado da costura do chunk.
fn put_log(chunk: &mut Chunk, ox: i32, oz: i32, wx: i32, y: i32, wz: i32, id: BlockId, at_base: bool) {
    let (lx, lz) = (wx - ox, wz - oz);
    if Chunk::in_bounds(lx, y, lz) {
        let current = chunk.get(lx, y, lz);
        if current.is_air() || is_leaves(current) || (at_base && current == SNOW_LAYER) {
            chunk.set(lx, y, lz, id);
        }
    }
}

/// Gera um chunk da dimensão pedida. A seed já vem derivada da seed
/// base (ver `Dimension::seed_for`); a função é pura em (dimensão,
/// seed, posição), então as threads de geração usam sem sincronização.
pub fn generate_chunk_for(dimension: Dimension, seed: u64, pos: ChunkPos) -> Chunk {
    match dimension {
        Dimension::Overworld => generate_chunk(seed, pos),
        Dimension::Infernal => generate_infernal_chunk(seed, pos),
        Dimension::Final => generate_final_chunk(seed, pos),
    }
}

/// Nível do mar de lava da dimensão infernal.
pub const INFERNAL_LAVA_LEVEL: i32 = 124;

/// Altura do chão infernal numa coluna (topo da rocha, antes das
/// cavernas). Terreno mais acidentado que o principal, com bacias
/// abaixo do nível da lava virando mar/rio de lava.
pub fn infernal_floor_height(seed: u64, x: i32, z: i32) -> i32 {
    let hills = fbm(seed ^ 0x1AFE, x as f32 / 40.0, z as f32 / 40.0);
    let detail = fbm(seed ^ 0x1AFF, x as f32 / 11.0, z as f32 / 11.0);
    let h = 134.0 + (hills - 0.5) * 44.0 + (detail - 0.5) * 7.0;
    (h.round() as i32).clamp(106, 172)
}

/// Altura da parte de baixo do teto infernal numa coluna (acima disso
/// é rocha até a bedrock do topo). Sempre bem acima do chão.
pub fn infernal_ceiling_height(seed: u64, x: i32, z: i32) -> i32 {
    let hills = fbm(seed ^ 0xCE11, x as f32 / 44.0, z as f32 / 44.0);
    let detail = fbm(seed ^ 0xCE12, x as f32 / 13.0, z as f32 / 13.0);
    let h = 198.0 + (hills - 0.5) * 26.0 + (detail - 0.5) * 5.0;
    (h.round() as i32).clamp(182, WORLD_HEIGHT - 8)
}

/// Chunk da dimensão infernal: teto e chão de rocha infernal com
/// bedrock nas duas pontas, mares de lava nas bacias, cavernas por
/// ruído 3D em grade grossa (sem costura), quartzo em veios, pedra
/// luminosa pendurada no teto, areia de almas/cascalho/magma em
/// manchas, árvores e fungos carmesim. Tudo determinístico por seed
/// e posição de mundo, leve o bastante para as threads de geração.
pub fn generate_infernal_chunk(seed: u64, pos: ChunkPos) -> Chunk {
    let mut chunk = Chunk::new(pos);
    let (ox, oz) = pos.origin();

    let tunnel_a = CoarseField::new(seed ^ 0x1AFE_A, 1.0 / 24.0, (ox, oz));
    let tunnel_b = CoarseField::new(seed ^ 0x1AFE_B, 1.0 / 24.0, (ox, oz));
    let cheese = CoarseField::new(seed ^ 0x1AFE_C, 1.0 / 30.0, (ox, oz));
    let patches = CoarseField::new(seed ^ 0x1AFE_D, 1.0 / 9.0, (ox, oz));

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let floor = infernal_floor_height(seed, wx, wz);
            let ceiling = infernal_ceiling_height(seed, wx, wz);
            // Mancha de superfície: areia de almas e cascalho em áreas
            // próprias, magma perto da lava.
            let patch = patches.at(lx, floor.clamp(0, WORLD_HEIGHT - 1), lz);
            for y in 0..WORLD_HEIGHT {
                // Bedrock irregular no chão e no teto do mundo.
                if y == 0
                    || (y == 1 && rand3(seed ^ 0xBED1, wx, y, wz) < 0.5)
                    || y == WORLD_HEIGHT - 1
                    || (y == WORLD_HEIGHT - 2 && rand3(seed ^ 0xBED2, wx, y, wz) < 0.5)
                {
                    chunk.set(lx, y, lz, BEDROCK);
                    continue;
                }
                if y > ceiling {
                    // Massa do teto: rocha, com quartzo raro e pedra
                    // luminosa pendurada na face de baixo.
                    let id = if y == ceiling + 1
                        && rand3(seed ^ 0x6107, wx, y, wz) < 0.06
                    {
                        GLOWSTONE
                    } else if rand3(seed ^ 0x9A27, wx, y, wz) < 0.012 {
                        QUARTZ_ORE
                    } else {
                        NETHERRACK
                    };
                    chunk.set(lx, y, lz, id);
                    continue;
                }
                if y <= floor {
                    // Caverna escava a rocha (não a superfície nem o
                    // fundo de lava): túneis + cavernas amplas.
                    let cave = y >= 100
                        && y <= floor - 4
                        && ((tunnel_a.at(lx, y, lz) - 0.5).abs() < 0.06
                            && (tunnel_b.at(lx, y, lz) - 0.5).abs() < 0.06
                            || cheese.at(lx, y, lz) > 0.78);
                    if cave {
                        if y <= 102 {
                            chunk.set(lx, y, lz, LAVA);
                        }
                        continue;
                    }
                    let id = if y == floor && floor > INFERNAL_LAVA_LEVEL {
                        if patch > 0.72 {
                            SOUL_SAND
                        } else if patch < 0.24 {
                            GRAVEL
                        } else if floor <= INFERNAL_LAVA_LEVEL + 2
                            && rand3(seed ^ 0xAA6A, wx, y, wz) < 0.35
                        {
                            MAGMA
                        } else {
                            NETHERRACK
                        }
                    } else if rand3(seed ^ 0x9A27, wx, y, wz) < 0.016 {
                        // Quartzo: o recurso que justifica a viagem
                        // (comparador/redstone e bloco decorativo).
                        QUARTZ_ORE
                    } else if patch > 0.80 && y >= floor - 2 {
                        SOUL_SAND
                    } else if patch < 0.18 && y >= floor - 2 {
                        GRAVEL
                    } else {
                        NETHERRACK
                    };
                    chunk.set(lx, y, lz, id);
                    continue;
                }
                // Vão entre chão e teto: lava nas bacias, ar no resto.
                if y <= INFERNAL_LAVA_LEVEL {
                    chunk.set(lx, y, lz, LAVA);
                }
            }
            // Pedra luminosa pendurada: aglomerado curto sob o teto.
            if rand3(seed ^ 0x6108, wx, ceiling, wz) < 0.035 {
                let drop = 1 + (hash2(seed ^ 0x6109, wx, wz) % 3) as i32;
                for y in (ceiling - drop + 1)..=ceiling {
                    if Chunk::in_bounds(lx, y, lz) && chunk.get(lx, y, lz).is_air() {
                        chunk.set(lx, y, lz, GLOWSTONE);
                    }
                }
            }
            // Fungo infernal sobre rocha/areia de almas, fora da lava.
            if floor > INFERNAL_LAVA_LEVEL
                && hash2(seed ^ 0xF06A, wx, wz) % 70 == 0
                && chunk.get(lx, floor + 1, lz).is_air()
            {
                chunk.set(lx, floor + 1, lz, INFERNAL_FUNGUS);
            }
            // Verruga infernal madura nas manchas de areia de almas:
            // colher e replantar na areia vira a fazenda de alquimia.
            if floor > INFERNAL_LAVA_LEVEL
                && chunk.get(lx, floor, lz) == SOUL_SAND
                && hash2(seed ^ 0x9A27_AA, wx, wz) % 5 == 0
                && chunk.get(lx, floor + 1, lz).is_air()
            {
                chunk.set(lx, floor + 1, lz, NETHER_WART_3);
            }
        }
    }

    // Árvores carmesim: tronco fino com copa achatada, com margem para
    // a copa cruzar a borda do chunk sem costura.
    for wz in (oz - 2)..(oz + CHUNK_SIZE + 2) {
        for wx in (ox - 2)..(ox + CHUNK_SIZE + 2) {
            let ground = infernal_floor_height(seed, wx, wz);
            if ground <= INFERNAL_LAVA_LEVEL + 1
                || hash2(seed ^ 0xC21A, wx, wz) % 110 != 0
            {
                continue;
            }
            let trunk_top = ground + 4 + (hash2(seed ^ 0xC21B, wx, wz) % 3) as i32;
            for y in (ground + 1)..=trunk_top {
                put(&mut chunk, ox, oz, wx, y, wz, CRIMSON_STEM);
            }
            for dy in -1..=1 {
                let r: i32 = if dy == 1 { 1 } else { 2 };
                for dx in -r..=r {
                    for dz in -r..=r {
                        if dx == 0 && dz == 0 && dy < 1 {
                            continue;
                        }
                        if dx.abs() == r && dz.abs() == r
                            && hash2(seed ^ 0xC21C, wx + dx, wz + dz) % 2 == 0
                        {
                            continue;
                        }
                        put(
                            &mut chunk,
                            ox,
                            oz,
                            wx + dx,
                            trunk_top + dy,
                            wz + dz,
                            CRIMSON_LEAVES,
                        );
                    }
                }
            }
        }
    }

    // Fortaleza infernal determinística (blaze): carimbo em
    // coordenadas de mundo antes da luz, igual à vila/fortaleza.
    {
        let center = crate::endgame::infernal_fortress_center(seed);
        if crate::endgame::fortress_intersects_chunk(center, (ox, oz)) {
            for (pos, id) in crate::endgame::infernal_fortress_placements(center) {
                let (lx, lz) = (pos.x - ox, pos.z - oz);
                if Chunk::in_bounds(lx, pos.y, lz) {
                    chunk.set(lx, pos.y, lz, id);
                }
            }
        }
    }

    // Luz ambiente fixa (sem céu) + emissivos (lava, pedra luminosa,
    // portal): o canal "céu" vira o lusco-fusco avermelhado.
    let registry = BlockRegistry::new();
    light::compute_chunk_light_ambient(
        &mut chunk,
        &registry,
        |_| (crate::block::AIR, 7, 0),
        Some(7),
    );

    chunk.dirty = true;
    chunk.edited = false;
    chunk
}


/// Topo e fundo da ilha (central ou externa) numa coluna, se houver
/// ilha ali: disco com borda irregular por ruído e fundo afunilando
/// para o vazio (cone invertido contido, sem custo de ruído 3D).
pub(crate) fn final_island_column(
    seed: u64,
    wx: i32,
    wz: i32,
    center_x: i32,
    center_z: i32,
    base_top: i32,
    radius: i32,
) -> Option<(i32, i32)> {
    let dx = (wx - center_x) as f32;
    let dz = (wz - center_z) as f32;
    let dist = (dx * dx + dz * dz).sqrt();
    let edge = radius as f32 + (fbm(seed ^ 0xF17A_1, wx as f32 / 18.0, wz as f32 / 18.0) - 0.5) * 8.0;
    if dist > edge {
        return None;
    }
    let detail = fbm(seed ^ 0xF17A_2, wx as f32 / 11.0, wz as f32 / 11.0);
    let mut top = base_top + ((detail - 0.5) * 4.0).round() as i32;
    // Borda desce em degraus para o vazio.
    if dist > edge - 10.0 {
        top -= ((dist - (edge - 10.0)) / 2.0) as i32;
    }
    let thickness = 4.0 + 16.0 * (1.0 - dist / edge.max(1.0));
    let bottom = top - thickness as i32;
    Some((top, bottom.max(4)))
}

/// Chunk da dimensão final: ilha central de pedra do vazio sobre o
/// vazio (sem chão embaixo: cair é morte), pilares de obsidiana com
/// cristal no topo, plataforma de chegada ligada por ponte, ilhas
/// externas simples com coro e céu escuro de luz ambiente fixa.
/// Determinístico por seed derivada + posição, como as outras.
pub fn generate_final_chunk(seed: u64, pos: ChunkPos) -> Chunk {
    generate_final_chunk_with_bounds::<true>(seed,pos)
}

pub(crate) fn generate_final_chunk_without_legacy_rewards(seed:u64,pos:ChunkPos)->Chunk {
    generate_final_chunk_prepared::<true>(seed,pos,false)
}

fn generate_final_chunk_with_bounds<const CULL:bool>(seed:u64,pos:ChunkPos)->Chunk {
    generate_final_chunk_prepared::<CULL>(seed,pos,true)
}

fn generate_final_chunk_prepared<const CULL:bool>(seed:u64,pos:ChunkPos,legacy_rewards:bool)->Chunk {
    let mut chunk = Chunk::new(pos);
    let (ox, oz) = pos.origin();
    let outer = crate::endgame::outer_islands(seed);
    let pillars = crate::endgame::crystal_pillars();
    let near = |cx:i32,cz:i32,r:i32| {
        let distance = |v:i32,o:i32| {
            let (v,o)=(i64::from(v),i64::from(o));
            (o-v).max(v-(o+i64::from(CHUNK_SIZE)-1))
        };
        distance(cx,ox)<=i64::from(r) && distance(cz,oz)<=i64::from(r)
    };
    // FBM em [0,1] muda o contorno em no máximo 4; a margem extra
    // também cobre arredondamento de ponto flutuante na borda.
    let central = !CULL || near(0,0,crate::endgame::FINAL_ISLAND_RADIUS+5);
    let (mut islands,mut n_islands)=([(0,0,0,0);8],0);
    for entry @ (x,z,_,r) in outer {
        if !CULL || near(x,z,r+5) {
            islands[n_islands]=entry;
            n_islands+=1;
        }
    }
    let (mut local_pillars,mut n_pillars)=([(0,0,0);10],0);
    for p @ (x,z,_) in pillars {
        if !CULL || near(x,z,2) {
            local_pillars[n_pillars]=p;
            n_pillars+=1;
        }
    }
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            // Ilha central primeiro; externa só onde a central não está.
            let mut column = central.then(|| final_island_column(
                seed,wx,wz,0,0,crate::endgame::FINAL_ISLAND_TOP_Y,
                crate::endgame::FINAL_ISLAND_RADIUS,
            )).flatten();
            let mut outer_top: Option<i32> = None;
            if column.is_none() {
                for &(cx, cz, top, radius) in &islands[..n_islands] {
                    if let Some(col) = final_island_column(seed, wx, wz, cx, cz, top, radius) {
                        column = Some(col);
                        outer_top = Some(col.0);
                        break;
                    }
                }
            }
            if let Some((top, bottom)) = column {
                for y in bottom..=top {
                    chunk.set(lx, y, lz, VOID_STONE);
                }
            }
            // Coro nas ilhas externas (caule + flor que dropa a fruta).
            if let Some(top) = outer_top {
                let height = crate::endgame::chorus_height(seed, wx, wz);
                if height > 0 {
                    for dy in 1..height {
                        if Chunk::in_bounds(lx, top + dy, lz) {
                            chunk.set(lx, top + dy, lz, CHORUS_STEM);
                        }
                    }
                    if Chunk::in_bounds(lx, top + height, lz) {
                        chunk.set(lx, top + height, lz, CHORUS_FLOWER);
                    }
                }
            }
            // Plataforma de chegada + ponte até a ilha (borda leste).
            if (40..=52).contains(&wx) && (-3..=3).contains(&wz) {
                let border = wx == 40 || wx == 52 || wz.abs() == 3;
                chunk.set(lx, crate::endgame::FINAL_ISLAND_TOP_Y, lz, if border { OBSIDIAN } else { VOID_STONE });
                for y in (crate::endgame::FINAL_ISLAND_TOP_Y + 1)..=(crate::endgame::FINAL_ISLAND_TOP_Y + 4) {
                    chunk.set(lx, y, lz, crate::block::AIR);
                }
            }
            if (34..40).contains(&wx) && (-1..=1).contains(&wz) {
                chunk.set(lx, crate::endgame::FINAL_ISLAND_TOP_Y, lz, VOID_STONE);
            }
            // Pilares de obsidiana + cristal (só a coluna central dele).
            for &(px, pz, pillar_top) in &local_pillars[..n_pillars] {
                let dx = i64::from(wx) - i64::from(px);
                let dz = i64::from(wz) - i64::from(pz);
                if dx.abs() <= 2 && dz.abs() <= 2 && dx * dx + dz * dz <= 5 {
                    for y in 154..=pillar_top {
                        chunk.set(lx, y, lz, OBSIDIAN);
                    }
                    if dx == 0 && dz == 0 {
                        chunk.set(lx, pillar_top + 1, lz, END_CRYSTAL);
                    }
                }
            }
        }
    }

    // Baú da ilha externa no centro de cada ilha: pedestal de pedra
    // do vazio até `topo + 2` e baú em `topo + 3` (élitros dentro,
    // saque único pela casca). Limpa o coro que nasceria no centro.
    for (cx, cz, top, _radius) in outer.into_iter().filter(|_| legacy_rewards) {
        let lx = cx - ox;
        let lz = cz - oz;
        if !(0..CHUNK_SIZE).contains(&lx) || !(0..CHUNK_SIZE).contains(&lz) {
            continue;
        }
        // Topo real da coluna central (detalhe ±2): pedestal nasce dele.
        let column_top = final_island_column(seed, cx, cz, cx, cz, top, _radius)
            .map(|(col_top, _)| col_top)
            .unwrap_or(top);
        for y in (column_top + 1)..=(top + 2) {
            if Chunk::in_bounds(lx, y, lz) {
                chunk.set(lx, y, lz, VOID_STONE);
            }
        }
        if Chunk::in_bounds(lx, top + 3, lz) {
            chunk.set(lx, top + 3, lz, CHEST);
        }
        for y in (top + 4)..=(top + 9) {
            if Chunk::in_bounds(lx, y, lz) {
                chunk.set(lx, y, lz, crate::block::AIR);
            }
        }
    }

    // Luz ambiente fria fixa + emissivo do cristal/portal.
    let registry = BlockRegistry::new();
    light::compute_chunk_light_ambient(
        &mut chunk,
        &registry,
        |_| (crate::block::AIR, 9, 0),
        Some(9),
    );
    chunk.dirty = true;
    chunk.edited = false;
    chunk
}

#[cfg(test)]
mod testes_regressao_dot {
    use super::*;
    use crate::block::is_water;
    use std::collections::HashMap;

    fn blocos(seed: u64, ccx: i32, ccz: i32) -> HashMap<(i32, i32, i32), BlockId> {
        let mut map = HashMap::new();
        for cz in ccz - 1..=ccz + 1 {
            for cx in ccx - 1..=ccx + 1 {
                let chunk = generate_chunk(seed, ChunkPos::new(cx, cz));
                for lz in 0..16 {
                    for lx in 0..16 {
                        for y in 0..256 {
                            let id = chunk.get(lx, y, lz);
                            if !id.is_air() {
                                map.insert((cx * 16 + lx, y, cz * 16 + lz), id);
                            }
                        }
                    }
                }
            }
        }
        map
    }

    /// Regressão foto do David (água em blocos flutuantes/
    /// escalonados, rio sem fluxo) + PR #9 do dot (seed 0,
    /// X=-436, Z=-272: água 143-147 para nível 143,87): água
    /// gerada nunca tem ar embaixo e a superfície nunca salta
    /// mais de 1 bloco entre colunas vizinhas — fonte gerada não
    /// recebe tick de fluido, então ela já tem que nascer contida
    /// em degraus de 1, como água correndo.
    #[test]
    fn agua_gerada_nunca_flutua_nem_sobe() {
        // (seed, chunk centro): inclui o caso do PR #9.
        for (seed, ccx, ccz) in [(0u64, -28, -17), (20261212, 0, 0), (42, 0, 0)] {
            let map = blocos(seed, ccx, ccz);
            let mut tops: HashMap<(i32, i32), i32> = HashMap::new();
            for (&(wx, y, wz), &id) in &map {
                if !is_water(id) {
                    continue;
                }
                let below = map.get(&(wx, y - 1, wz)).copied().unwrap_or(crate::block::AIR);
                assert!(
                    !below.is_air(),
                    "água flutuando seed{seed} em ({wx},{y},{wz})"
                );
                let above = map.get(&(wx, y + 1, wz)).copied().unwrap_or(crate::block::AIR);
                if above.is_air() && y >= terrain_height(seed, wx, wz) {
                    let e = tops.entry((wx, wz)).or_insert(y);
                    *e = (*e).max(y);
                }
            }
            assert!(!tops.is_empty(), "seed{seed} sem água superficial no teste");
            for (&(wx, wz), &top) in &tops {
                for (dx, dz) in [(1, 0), (0, 1)] {
                    if let Some(&t2) = tops.get(&(wx + dx, wz + dz)) {
                        assert!(
                            (top - t2).abs() <= 1,
                            "degrau de água seed{seed} ({wx},{top},{wz})->({},{t2},{})",
                            wx + dx,
                            wz + dz
                        );
                    }
                }
            }
            if seed == 0 {
                let top = tops.get(&(-436, -272)).copied().unwrap_or(-1);
                assert!(top <= 143, "PR#9: topo {top} acima do nível 143");
            }
        }
    }

    fn eh_minerio(id: BlockId) -> bool {
        [
            COAL_ORE, COPPER_ORE, IRON_ORE, GOLD_ORE, LAPIS_ORE, REDSTONE_ORE,
            DIAMOND_ORE, EMERALD_ORE, DEEPSLATE_COAL_ORE, DEEPSLATE_COPPER_ORE,
            DEEPSLATE_IRON_ORE, DEEPSLATE_GOLD_ORE, DEEPSLATE_LAPIS_ORE,
            DEEPSLATE_REDSTONE_ORE, DEEPSLATE_DIAMOND_ORE, DEEPSLATE_EMERALD_ORE,
        ]
        .contains(&id)
    }

    /// Regressão fotos do David (minério exposto em quantidade
    /// absurda em caverna/parede) + medição do PR #10 do dot:
    /// teto de faces expostas (ar ou água) de minério por faixa
    /// de Y, e esmeralda rara de verdade.
    #[test]
    fn minerio_exposto_tem_teto_por_faixa() {
        // faixa de 32 -> (faces expostas rocha+minério, faces minério)
        let mut faixas: HashMap<i32, (usize, usize)> = HashMap::new();
        let mut esmeraldas = 0usize;
        for (seed, ccx, ccz) in [(0u64, -28, -17), (20261212, 0, 0), (42, 0, 0)] {
            let map = blocos(seed, ccx, ccz);
            for (&(wx, y, wz), &id) in &map {
                if id == EMERALD_ORE || id == DEEPSLATE_EMERALD_ORE {
                    esmeraldas += 1;
                }
                if id != STONE && id != DEEPSLATE && !eh_minerio(id) {
                    continue;
                }
                for d in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                    let n = map
                        .get(&(wx + d.0, y + d.1, wz + d.2))
                        .copied()
                        .unwrap_or(crate::block::AIR);
                    if n.is_air() || is_water(n) {
                        let e = faixas.entry(y / 32).or_default();
                        e.0 += 1;
                        if eh_minerio(id) {
                            e.1 += 1;
                        }
                    }
                }
            }
        }
        for (faixa, (total, minerio)) in &faixas {
            if *total < 1000 {
                continue;
            }
            let fracao = *minerio as f64 / *total as f64;
            assert!(
                fracao <= 0.025,
                "faixa y{}..{}: minério exposto {:.2}% > teto 2,5%",
                faixa * 32,
                faixa * 32 + 31,
                fracao * 100.0
            );
        }
        // 27 chunks: ~2 esmeraldas/chunk no teto (a chance antiga
        // por bloco daria centenas aqui).
        assert!(esmeraldas <= 60, "esmeraldas demais: {esmeraldas}");
    }

    /// Minério só dentro da faixa de Y dele (PR #10: zero fora das
    /// faixas — manter assim) e fração total da rocha contida.
    #[test]
    fn minerio_so_na_faixa_e_fracao_contida() {
        let mut rocha = 0usize;
        let mut minerio = 0usize;
        for y in (0..256).step_by(3) {
            for wx in (-300..300).step_by(3) {
                for wz in (-300..300).step_by(7) {
                    // superfície alta e weirdness alta: libera até esmeralda
                    if let Some(id) = ore_at(20261212, wx, y, wz, 220, 0.9) {
                        minerio += 1;
                        let faixa_ok = match id {
                            COAL_ORE | DEEPSLATE_COAL_ORE => (20..=228).contains(&y),
                            COPPER_ORE | DEEPSLATE_COPPER_ORE => (48..=160).contains(&y),
                            GOLD_ORE | DEEPSLATE_GOLD_ORE => y <= 96,
                            LAPIS_ORE | DEEPSLATE_LAPIS_ORE => y <= 96,
                            REDSTONE_ORE | DEEPSLATE_REDSTONE_ORE => y <= 79,
                            DIAMOND_ORE | DEEPSLATE_DIAMOND_ORE => y <= 80,
                            EMERALD_ORE | DEEPSLATE_EMERALD_ORE => (48..=240).contains(&y),
                            _ => true, // ferro: faixa inteira
                        };
                        assert!(faixa_ok, "minério {id:?} fora da faixa em y={y}");
                    }
                    rocha += 1;
                }
            }
        }
        let fracao = minerio as f64 / rocha as f64;
        assert!(fracao <= 0.02, "minério é {:.2}% da rocha", fracao * 100.0);
    }
}

#[cfg(test)]
mod rio_continuidade_ab {
    use super::*;
    use crate::block::{is_water, ICE};
    use crate::geography::rivers_near;
    use std::hint::black_box;
    use std::time::Instant;

    const PREVIA: u64 = 10972397103727567392;

    fn chunks() -> Vec<(u64, ChunkPos)> {
        let mut out = [(PREVIA, 23, -15), (PREVIA, 24, -15), (PREVIA, 22, -14), (PREVIA, 23, -14),
            (7, -9, 6), (7, -8, 6), (7, -9, 7), (7, -8, 7), (0, -28, -17), (0, -27, -17),
            (PREVIA, -16, -24), (0, -64, -64)]
            .into_iter().map(|(s,x,z)| (s,ChunkPos::new(x,z))).collect::<Vec<_>>();
        let (seed,lake) = [PREVIA,7,0,42].into_iter().find_map(|seed|
            rivers_near(seed, 0,0).into_iter().flat_map(|p| p.lakes).next().map(|l|(seed,l)))
            .expect("fixture de lago");
        let p=ChunkPos::from_world(lake.0 as i32, lake.1 as i32);
        out.push((seed,p));
        out.push((seed,p.offset(1,0)));
        out
    }

    #[test]
    fn rios_alteram_so_eixo_e_preservam_mar_lago_gelo() {
        let (mut changed,mut protected,mut ice,mut sea,mut lake) = (0,0,0,0,0);
        let mut max_cut = 0;
        for (seed,p) in chunks() {
            let before = generate_chunk_river::<false, true, false, false>(seed,p);
            // Isola apenas a incisão do eixo, sem a limpeza separada
            // de células avulsas da cascata (gate em dot_agua_java_referencia).
            let after = generate_chunk_river::<true, true, false, false>(seed,p);
            let (ox,oz) = p.origin();
            for z in 0..16 { for x in 0..16 {
                let c = river_at(seed,ox+x,oz+z);
                let core = river_core(c);
                let mut before_water = false;
                let mut after_water = false;
                let mut old_bed = 0;
                let mut new_bed = 0;
                for y in 0..WORLD_HEIGHT {
                    let a=before.get(x,y,z); let b=after.get(x,y,z);
                    let protect = y <= SEA_LEVEL || !core;
                    if protect {
                        protected+=1;
                        ice+=usize::from(a==ICE);
                        sea+=usize::from(y<=SEA_LEVEL && is_water(a));
                        lake+=usize::from(c.is_some_and(|r| r.lake) && y>SEA_LEVEL && is_water(a));
                        assert_eq!(a,b,"voxel protegido foi alterado: seed {seed}, chunk {p:?}, {x},{y},{z}");
                    } else if a!=b {
                        changed+=1;
                    }
                    if y>SEA_LEVEL {
                        before_water|=is_water(a); after_water|=is_water(b);
                        if !a.is_air() && !is_water(a) { old_bed=y; }
                        if !b.is_air() && !is_water(b) { new_bed=y; }
                    }
                }
                if core { assert!(!before_water || after_water, "coluna molhada secou"); }
                max_cut=max_cut.max(old_bed-new_bed);
            }}
        }
        println!("protegidos={protected} mar={sea} gelo={ice} lago={lake} alterados={changed} corte_max={max_cut}");
        assert!(changed>0 && ice>0 && sea>0 && lake>0);
    }

    #[test]
    #[ignore = "bench CPU headless; executar isoladamente"]
    fn rio_grade_custo_pareado() {
        let cases=chunks();
        let clear = || RIVER_GRADE_CACHE.get_or_init(Default::default).lock().unwrap().clear();
        let percentile=|v:&[u128],q:usize|v[(v.len()-1)*q/100] as f64 / 1e6;
        let (a,b)=(
            |s,p| { let t=Instant::now(); black_box(generate_chunk_river::<false, true, false, false>(s,p)); t.elapsed().as_nanos() },
            |s,p| { let t=Instant::now(); black_box(generate_chunk(s,p)); t.elapsed().as_nanos() },
        );
        // Aquecer geografia (custo comum), separar cache de costura.
        for &(s,p) in &cases { a(s,p); b(s,p); }
        for cold in [true,false] {
            let mut va=Vec::new(); let mut vb=Vec::new();let mut vd=Vec::new();
            let (mut read_max,mut miss_max)=(0,0);
            RIVER_GRADE_READS.with(|n| n.set((0,0)));
            for i in 0..8 { for &(s,p) in &cases {
                if cold { clear(); }
                let r0=RIVER_GRADE_READS.with(|n| n.get());
                let (ta,tb)=if i%2==0 { (a(s,p),b(s,p)) } else { let tb=b(s,p);(a(s,p),tb) };
                let r1=RIVER_GRADE_READS.with(|n| n.get());
                read_max=read_max.max(r1.0-r0.0);
                miss_max=miss_max.max(r1.1-r0.1);
                va.push(ta); vb.push(tb); vd.push(tb as i128-ta as i128);
            }}
            va.sort();vb.sort();vd.sort();
            println!("cache_frio={cold} n={} BASE P50/P95={:.3}/{:.3} NOVO P50/P95={:.3}/{:.3} DELTA P50/P95={:.3}/{:.3} ms lookup/miss_tot={:?} max_por_chunk={read_max}/{miss_max}",va.len(),
                percentile(&va,50),percentile(&va,95),percentile(&vb,50),percentile(&vb,95),
                vd[(vd.len()-1)*50/100] as f64/1e6,vd[(vd.len()-1)*95/100] as f64/1e6,RIVER_GRADE_READS.with(|n|n.get()));
        }
    }
}
#[cfg(test)]
mod tree_profile_seams {
    use super::*;
    use crate::block::AIR;
    use std::collections::BTreeMap;

    #[test]
    fn tronco_largo_e_copa_recompoem_nos_quatro_chunks() {
        for (x,z) in [(15,15),(-1,-1)] {
            for species in [TreeSpecies::GiantJungle,TreeSpecies::DarkOak] {
                let shape=tree_shape(21,species,x,z);
                let y=128;
                let cp=ChunkPos::from_world(x,z);
                let near=[cp,cp.offset(1,0),cp.offset(0,1),cp.offset(1,1)];
                let render=|order:[ChunkPos;4]| {
                    let mut blocks=BTreeMap::new();
                    for p in order {
                        let mut c=Chunk::new(p);
                        let (ox,oz)=p.origin();
                        stamp_tree(&mut c,ox,oz,x,y,z,&shape,JUNGLE_LOG,JUNGLE_LEAVES);
                        for (i,&b) in c.blocks().iter().enumerate() {
                            if b==AIR {continue}
                            let xx=ox+(i%16) as i32;
                            let zz=oz+((i/16)%16) as i32;
                            blocks.insert((xx,(i/256) as i32,zz),b);
                        }
                    }
                    blocks
                };
                let expected:BTreeMap<_,_>=shape.logs.iter()
                    .map(|&(dx,dy,dz)|((x+dx,y+dy,z+dz),JUNGLE_LOG))
                    .chain(shape.leaves.iter().map(|&(dx,dy,dz)|((x+dx,y+dy,z+dz),JUNGLE_LEAVES)))
                    .collect();
                let normal=render(near);
                assert_eq!(normal,expected);
                let mut other=near;other.reverse();
                assert_eq!(render(other),normal);
            }
        }
    }
}

#[cfg(test)]
mod static_water_lava_generation {
use super::*;
use crate::{block::is_water, fluid::FluidSystem, math::IVec3, world::World};
#[test]
fn muda_so_a_lava_ja_tocada_pela_agua_e_igual_ao_solver() {
    let mut cooled = 0;
    let mut lava_restante = 0;
    for seed in [0, 7, 17, 10972397103727567392] {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let p = ChunkPos::new(dx, dz);
                let a = generate_chunk_river::<true, false, true, false>(seed, p);
                let b = generate_chunk(seed, p);
                assert!(!b.edited);
                let (ox, oz) = p.origin();
                let mut expected = Vec::new();
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..WORLD_HEIGHT {
                            let va = a.get(x, y, z);
                            let vb = b.get(x, y, z);
                            assert_eq!(a.river_surface_current(x,y,z), b.river_surface_current(x,y,z));
                            let contact = y == 9 && va == LAVA && is_water(a.get(x, y + 1, z));
                            if contact {
                                assert_eq!(vb, OBSIDIAN);
                                expected.push(IVec3::new(ox + x, y, oz + z));
                            } else {
                                assert_eq!(va, vb);
                                lava_restante += usize::from(vb == LAVA);
                            }
                        }
                    }
                }
                if expected.is_empty() {
                    continue;
                }
                cooled += expected.len();
                let mut world = World::new(seed);
                world.insert_chunk(a);
                let mut fluid = FluidSystem::new();
                for &cell in &expected {
                    fluid.notify(cell);
                }
                fluid.tick(&mut world, 0.05);
                assert!(expected
                    .iter()
                    .all(|&cell| world.get_block(cell) == OBSIDIAN));
            }
        }
    }
    println!("{cooled} contatos convertidos, {lava_restante} células de lava mantidas.");
    assert!(cooled > 0 && lava_restante > 0);
}

}

#[cfg(test)]
mod end_chunk_bounds_gate {
    use super::*;
    fn inputs() -> Vec<(u64,ChunkPos)> {
        let mut pairs=Vec::new();
        for seed in 0..12 {
            for (x,z) in [(0,0),(3,0),(-3,-2),(4,-4),(-100,100),(-5,0),(16,-16)] {
                pairs.push((seed,ChunkPos::new(x,z)));
            }
            for (cx,cz,_,r) in crate::endgame::outer_islands(seed) {
                for (x,z) in [(cx,cz),(cx+r,cz),(cx-r,cz),(cx,cz+r),(cx,cz-r)] {
                    pairs.push((seed,ChunkPos::from_world(x,z)));
                }
            }
        }
        pairs
    }

    #[test]
    fn end_bounds_preserva_blocos_e_luz_no_centro_terreno_e_vazio() {
        let cases=inputs();
        assert_eq!(cases.len(),564);
        for (seed,at) in cases {
            let old=generate_final_chunk_with_bounds::<false>(seed,at);
            let new=generate_final_chunk(seed,at);
            assert_eq!(old.blocks(),new.blocks(),"{seed} {at:?}");
            assert_eq!(old.sky_light(),new.sky_light(),"{seed} {at:?}");
            assert_eq!(old.block_light(),new.block_light(),"{seed} {at:?}");
        }
    }

    #[test]
    fn end_bounds_compara_aneis_de_borda_e_chunks_vizinhos_dos_pilares() {
        use std::collections::BTreeSet;
        let mut measured = 0;
        for seed in [0, 1, 27, 123456, u64::MAX] {
            let mut anchors = Vec::new();
            let margin = crate::endgame::FINAL_ISLAND_RADIUS + 5;
            anchors.extend([(margin, 0), (-margin, 0), (0, margin), (0, -margin)]);
            for (x, z, _, r) in crate::endgame::outer_islands(seed) {
                let d = r + 5;
                anchors.extend([(x + d, z), (x - d, z), (x, z + d), (x, z - d)]);
            }
            anchors.extend(crate::endgame::crystal_pillars().into_iter().map(|(x, z, _)| (x, z)));

            let mut chunks = BTreeSet::new();
            for (x, z) in anchors {
                let at = ChunkPos::from_world(x, z);
                let (ox, oz) = at.origin();
                for dx in [-CHUNK_SIZE, 0, CHUNK_SIZE] {
                    for dz in [-CHUNK_SIZE, 0, CHUNK_SIZE] {
                        chunks.insert((ox + dx, oz + dz));
                    }
                }
            }
            for (x, z) in chunks {
                let at = ChunkPos::from_world(x, z);
                let a = generate_final_chunk_with_bounds::<false>(seed, at);
                let b = generate_final_chunk(seed, at);
                assert_eq!(a.blocks(), b.blocks(), "blocos: {seed} {at:?}");
                assert_eq!(a.block_light(), b.block_light(), "luz: {seed} {at:?}");
                assert_eq!(a.sky_light(), b.sky_light(), "céu: {seed} {at:?}");
                measured += 1;
            }
        }
        assert!(measured > 900, "cobertura insuficiente: {measured}");
        println!("Bordas e pilares: {measured} chunks idênticos em blocos e luz");
    }

    #[test]
    #[ignore = "medições de CPU isoladas; não são FPS"]
    fn end_bounds_ab_p95_cpu() {
        use std::hint::black_box;
        use std::time::Instant;
        let cases=inputs();
        let mut old:Vec<u128>=vec![];
        let mut new:Vec<u128>=vec![];
        for round in 0..4 {
            for &(seed,at) in &cases {
                let a=||{let instant=Instant::now();black_box(generate_final_chunk_with_bounds::<false>(seed,at));instant.elapsed().as_nanos()};
                let b=||{let instant=Instant::now();black_box(generate_final_chunk(seed,at));instant.elapsed().as_nanos()};
                if round%2==0 {old.push(a());new.push(b());} else {new.push(b());old.push(a());}
            }
        }
        let describe=|a:&mut Vec<u128>|->(u128,u128) {
            a.sort_unstable();
            (a[a.len()/2],a[a.len()*95/100])
        };
        let o=describe(&mut old);let n=describe(&mut new);
        println!("A/B {}/{} chamadas: P50 antigo/novo {} / {} ns, P95 {} / {} ns",old.len(),new.len(),o.0,n.0,o.1,n.1);
    }
}

#[cfg(all(test,feature="qa-natural-cocoa"))]
mod cocoa_generation_probe_tests{
 use super::*;
 #[test]
 fn cocoa_generation_reference_distribution_and_safe_real_chunks(){
    // 10k anchors: Java tree gate 0.2 and side gate 0.25, 12
    // possible faces per small tree. Hash isn't Java RNG sequence.
    let mut ages=[0usize;3];let mut side=[0usize;4];let mut count=0usize;
    for x in 0..10000{
        let shape=tree_shape(72,TreeSpecies::Jungle,x,0);
        let candidate=cocoa_tree_candidates(72,x,100,0,&shape);
        for (p,s) in candidate{
            assert!((100..=102).contains(&p.y));
            let support=s.support(p);assert_eq!((support.x,support.z),(x,0));
            ages[s.age as usize]+=1;side[s.facing as usize]+=1;count+=1;
        }
        let giant=tree_shape(72,TreeSpecies::GiantJungle,x,0);
        assert!(cocoa_tree_candidates(72,x,100,0,&giant).is_empty());
    }
    assert!((5400..6600).contains(&count),"{count}");
    assert!(ages.iter().all(|&n|(1550..2450).contains(&n)),"{ages:?}");
    assert!(side.iter().all(|&n|(1100..1900).contains(&n)),"{side:?}");
    let seed=20261212;
    let center=ChunkPos::new(70,34); // seed de regressão, coordenada quente/úmida verificada
    let (cx,cz)=center.origin();
    assert_eq!(crate::biome::biome_at(seed,cx,cz),Biome::Jungle);
    let mut changed=0;let mut chunks=0;let mut voxels=0;let mut last=None;
    'chunks:for dz in -3..=3{for dx in -3..=3{
        let pos=center.offset(dx,dz);let base=generate_chunk(seed,pos);let pilot=generate_chunk_cocoa_probe(seed,pos);
        let (ox,oz)=pos.origin();chunks+=1;voxels+=base.blocks().len();
        for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            let old=base.get(x,y,z);let new=pilot.get(x,y,z);
            assert!(crate::cocoa::State::from_id(old).is_none());
            if old==new{continue;}
            let state=crate::cocoa::State::from_id(new).expect("único delta permitido é cacau");
            assert_eq!(old,AIR);let at=IVec3::new(ox+x,y,oz+z);let q=state.support(at);
            assert!(Chunk::in_bounds(q.x-ox,q.y,q.z-oz));assert_eq!(pilot.get(q.x-ox,q.y,q.z-oz),JUNGLE_LOG);
            let base_y=terrain_height(seed,q.x,q.z)+1;assert!((0..=2).contains(&(q.y-base_y)));
            assert_eq!(crate::biome::biome_at(seed,q.x,q.z),Biome::Jungle);changed+=1;
        }}}
        // Toda luz permanece igual: o cacau não é opaco/emissor.
        assert_eq!(base.sky_light(),pilot.sky_light());assert_eq!(base.block_light(),pilot.block_light());
        last=Some((pos,pilot));
        if changed>=6{break 'chunks;}
    }}
    assert!(changed>=1,"sem cacau observado em {chunks} chunks em {center:?}");
    let (pos,first)=last.unwrap();let repeated=generate_chunk_cocoa_probe(seed,pos);
    assert_eq!(first.blocks(),repeated.blocks());assert_eq!(first.sky_light(),repeated.sky_light());assert_eq!(first.block_light(),repeated.block_light());
    println!("COCOA_NATURAL_PROBE_OK anchors=10000 giant_refused=10000 candidates={count} ages={ages:?} side={side:?} chunks={chunks} voxels={voxels} cocoa_only={changed} light_equal=1 same_chunk_support=1 default_off=1 center={center:?}");
 }
}

#[cfg(all(test,feature="qa-natural-cocoa"))]
mod cocoa_seam_probe_tests{
 use super::*;
 use std::collections::HashMap;
 #[test]
 fn cocoa_seam_pair_rejects_missing_or_edited_and_is_idempotent(){
    let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,0);let log=IVec3::new(15,110,8);
    let pod=IVec3::new(16,110,8);let state=crate::cocoa::State{age:2,facing:3};
    let mut x=Chunk::new(a);x.set(15,110,8,JUNGLE_LOG);let y=Chunk::new(b);
    let mut plan=vec![(pod,state),(pod,state)];let mut chunks=HashMap::new();chunks.insert(a,x.clone());
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);assert!(!chunks.contains_key(&b));
    chunks.insert(b,y.clone());assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),1);
    assert_eq!(chunks[&b].get(0,110,8),state.id());assert_eq!(chunks[&a].get(15,110,8),JUNGLE_LOG);
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);
    chunks.insert(b,y.clone());chunks.get_mut(&a).unwrap().edited=true;
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);
    chunks.insert(a,x.clone());chunks.get_mut(&b).unwrap().edited=true;
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);
    chunks.insert(b,y.clone());chunks.get_mut(&a).unwrap().set(15,110,8,AIR);
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);
    chunks.insert(a,x);chunks.get_mut(&b).unwrap().set(0,110,8,STONE);
    assert_eq!(apply_cocoa_seam_plan(&mut chunks,&mut plan),0);
    assert_eq!(chunks[&b].get(0,110,8),STONE);
    assert_eq!((log,state.support(pod)),(log,log));
    println!("COCOA_SEAM_CORE_OK missing=1 edited=2 lost_log=1 occupied=1 admit=1 duplicate=0");
 }
 #[test]
 fn cocoa_seam_real_region_preserves_terrain_light_and_order(){
    let seed=20261212;let center=ChunkPos::new(70,34);
    let mut coords=Vec::new();for z in -3..=3{for x in -3..=3{coords.push(center.offset(x,z));}}
    let (forward,seams)=generate_cocoa_region_probe(seed,&coords).unwrap();assert!(seams>0,"no real seam in fixture");
    coords.reverse();let (reverse,n)=generate_cocoa_region_probe(seed,&coords).unwrap();assert_eq!(n,seams);
    let mut count=0;let mut assigned=0;
    for cp in &coords{
       let a=&forward[cp];let b=&reverse[cp];let base=generate_chunk(seed,*cp);
       assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
       assert_eq!(a.sky_light(),base.sky_light());assert_eq!(a.block_light(),base.block_light());
       let (ox,oz)=cp.origin();
       for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
           let old=base.get(x,y,z);let id=a.get(x,y,z);if old==id{continue;}
           let s=crate::cocoa::State::from_id(id).unwrap();assert_eq!(old,AIR);count+=1;
           let p=IVec3::new(ox+x,y,oz+z);let q=s.support(p);let target=ChunkPos::from_world(q.x,q.z);
           let (qx,qz)=target.origin();assert_eq!(forward[&target].get(q.x-qx,q.y,q.z-qz),JUNGLE_LOG);
           if target!=*cp{assigned+=1;}
       }}}
    }
    assert_eq!(assigned,seams);assert!(count>=assigned);
    println!("COCOA_SEAM_REGION_OK chunks={} voxels={} total_cocoa={count} seam={seams} order_equal=1 light_equal=1 default_off=1",coords.len(),coords.len()*(CHUNK_SIZE*CHUNK_SIZE*WORLD_HEIGHT)as usize);
 }
}
