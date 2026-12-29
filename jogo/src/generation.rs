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
    is_leaves, BlockId, BlockRegistry, BEDROCK, COAL_ORE, COPPER_ORE, CRIMSON_LEAVES, CRIMSON_STEM,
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
        #[cfg(feature="qa-swamp-native")]
        Biome::Swamp=>Some((LOG,LEAVES,42)),
        Biome::DarkForest => Some((crate::block::DARK_OAK_LOG, crate::block::DARK_OAK_LEAVES, 42)),
        Biome::PaleGarden => Some((crate::mobs_novos::PALE_OAK_LOG, crate::mobs_novos::PALE_OAK_LEAVES, 38)),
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

/// Ninho natural de abelhas em carvalho/bétula: ~5% das árvores
/// (aproximação declarada), encostado no tronco a 3 blocos do
/// chão, frente livre para a saída e flores carimbadas perto da
/// base. Só quando o tronco cai dentro do chunk — a árvore do
/// halo ganha o ninho quando o chunk dela gera, sem duplicar na
/// costura. As abelhas entram ao inserir o chunk no mundo
/// (World::insert_natural_bees_qa), nunca pela inserção comum.
fn stamp_bee_nest(chunk: &mut Chunk, ox: i32, oz: i32, seed: u64, wx: i32, ground: i32, wz: i32, nests: &mut Vec<(crate::math::IVec3, BlockId)>) {
    let (lx, lz) = (wx - ox, wz - oz);
    if !(0..CHUNK_SIZE).contains(&lx) || !(0..CHUNK_SIZE).contains(&lz) {
        return;
    }
    let roll = hash2(seed ^ 0xAB31, wx, wz);
    if roll % 20 != 0 {
        return;
    }
    // Direção do ninho a partir do tronco, na codificação de
    // facing do jogo (0=-Z, 1=+Z, 2=+X, 3=-X).
    let facing = ((roll / 20) % 4) as u8;
    let (dx, dz) = crate::block::facing_offset(facing);
    let (nx, ny, nz) = (lx + dx, ground + 3, lz + dz);
    if !Chunk::in_bounds(nx, ny, nz) {
        return;
    }
    let cell = chunk.get(nx, ny, nz);
    if !(cell.is_air() || is_leaves(cell)) {
        return;
    }
    // A célula da frente precisa estar livre para as abelhas
    // saírem; folha gerada ali é removida.
    let (ex, ez) = (nx + dx, nz + dz);
    if Chunk::in_bounds(ex, ny, ez) && is_leaves(chunk.get(ex, ny, ez)) {
        chunk.set(ex, ny, ez, crate::block::AIR);
    }
    let nest = crate::bee::HivePose { nest: true, facing, full: false }.id();
    chunk.set(nx, ny, nz, nest);
    nests.push((crate::math::IVec3::new(ox + nx, ny, oz + nz), nest));
    // Flores perto da base: até 3, sobre grama com ar acima,
    // em posições sorteadas por hash num raio de 3.
    let mut placed = 0;
    for i in 0..12u64 {
        if placed >= 3 {
            break;
        }
        let h = hash2(seed ^ 0xF10A ^ i.wrapping_mul(0x9E37), wx, wz);
        let fx = lx + (h % 7) as i32 - 3;
        let fz = lz + ((h / 7) % 7) as i32 - 3;
        if fx == lx && fz == lz {
            continue;
        }
        for fy in (ground - 2)..=(ground + 2) {
            if Chunk::in_bounds(fx, fy, fz)
                && chunk.get(fx, fy, fz) == GRASS
                && Chunk::in_bounds(fx, fy + 1, fz)
                && chunk.get(fx, fy + 1, fz).is_air()
            {
                let flower = match h % 4 {
                    0 => FLOWER,
                    1 => crate::block::DANDELION,
                    n => crate::vela_corda::flower_block((n - 2) as usize),
                };
                #[cfg(feature="qa-swamp-native")]
                let flower=if flower==crate::vela_corda::flower_block(0){FLOWER}else{flower};
                chunk.set(fx, fy + 1, fz, flower);
                placed += 1;
                break;
            }
        }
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
    generate_chunk_river::<true, true, true, false>(seed, pos, &mut Vec::new())
}

/// Proveniência do gerador experimental, consumida somente pela inserção QA.
/// Nenhum estado ou grau de certeza é inferido de um ID em save/streaming comum.
#[cfg(any(test, feature = "qa-natural-bees"))]
pub struct NaturalBeesQaChunk {
    pub(crate) seed: u64,
    pub(crate) chunk: Chunk,
    pub(crate) nests: Vec<(crate::math::IVec3, BlockId)>,
}
#[cfg(any(test, feature = "qa-natural-bees"))]
impl NaturalBeesQaChunk {
    pub fn chunk(&self) -> &Chunk { &self.chunk }
}
#[cfg(any(test, feature = "qa-natural-bees"))]
pub fn generate_chunk_natural_bees_qa(seed: u64, pos: ChunkPos) -> NaturalBeesQaChunk {
    let mut nests = Vec::new();
    let chunk = generate_chunk_river::<true, true, true, true>(seed, pos, &mut nests);
    nests.retain(|(at,id)| chunk.get(at.x.rem_euclid(16),at.y,at.z.rem_euclid(16)) == *id);
    NaturalBeesQaChunk { seed, chunk, nests }
}


/// Preparo explícito do cenário ancestral QA; nunca usado pelo streaming comum.
/// O chunk é persistido inclusive nas partes sem sculk (geometria da ruína).
#[cfg(feature="qa-cidade-ancestral")]
pub fn generate_cidade_qa_chunk(seed:u64,pos:ChunkPos)->Chunk {
    let mut chunk=generate_chunk(seed,pos);
    crate::cidade_ancestral::ruinas::gerar(seed,&mut chunk);
    light::compute_chunk_light(&mut chunk,&BlockRegistry::new(),|_|(crate::block::AIR,0,0));
    chunk.edited=true;
    chunk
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
fn generate_chunk_river<const CONTINUITY: bool, const NATURAL_COOL: bool, const CLEAN_FALL_MARGIN: bool, const NATURAL_BEES: bool>(
    seed: u64, pos: ChunkPos, nests: &mut Vec<(crate::math::IVec3, BlockId)>,
) -> Chunk {
    let mut chunk = Chunk::new(pos);
    let (ox, oz) = pos.origin();
    // Estruturas que alcançam este chunk, calculadas uma vez: servem
    // para suprimir árvore/planta dentro delas e para o carimbo no
    // fim (checar centro por coluna seria caro demais na geração).
    let structure_plans = crate::structures::plans_intersecting_chunk(seed, pos);
    // Estruturas menores (posto/templo da selva/cabana/portal/
    // tesouro): mesmo padrão, plano uma vez por chunk.
    let minor_plans = crate::estruturas_menores::plans_intersecting_chunk(seed, pos);
    // Mansão da floresta: plano uma vez por chunk (candidato longe
    // só paga hash), para suprimir árvore e carimbar no fim.
    let mansion_plans = crate::mansao::plans_intersecting_chunk(seed, pos);
    // Estruturas restantes (iglu/ruínas oceânicas/fóssil): idem.
    let restante_plans = crate::estruturas_restantes::plans_intersecting_chunk(seed, pos);
    // Arqueologia (ruinas de trilha enterradas/poço do deserto): idem.
    let arqueologia_plans = crate::arqueologia::plans_intersecting_chunk(seed, pos);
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
        }) || minor_plans.iter().any(|plan| {
            let dx = plan.center.x - x;
            let dz = plan.center.z - z;
            dx * dx + dz * dz
                <= (crate::estruturas_menores::RADIUS + 3)
                    * (crate::estruturas_menores::RADIUS + 3)
        }) || mansion_plans.iter().any(|plan| {
            (plan.center.x - x).abs() <= crate::mansao::RADIUS + 2
                && (plan.center.z - z).abs() <= crate::mansao::RADIUS + 2
        }) || restante_plans.iter().any(|plan| {
            // Fóssil é subterrâneo: não suprime árvore na superfície.
            plan.kind != crate::estruturas_restantes::RestanteKind::Fossil
                && (plan.center.x - x).abs() <= crate::estruturas_restantes::RADIUS + 2
                && (plan.center.z - z).abs() <= crate::estruturas_restantes::RADIUS + 2
        }) || arqueologia_plans.iter().any(|plan| {
            // Ruina de trilha e enterrada: arvore em cima fica.
            plan.kind == crate::arqueologia::ArqueologiaKind::DesertWell
                && (plan.center.x - x).abs() <= 5
                && (plan.center.z - z).abs() <= 5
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
            if (remote && !matches!(biome,Biome::DarkForest|Biome::PaleGarden|Biome::Jungle)) || near_village(wx, wz) || near_structure(wx, wz) {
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
                }
                Biome::DarkForest | Biome::PaleGarden => {
                    if ground+11 >= WORLD_HEIGHT || ![(1,0),(0,1),(1,1)].into_iter().all(|(dx,dz)| {
                        let (x,z)=(wx+dx,wz+dz);
                        terrain_height(seed,x,z)==ground &&
                        same_biome(seed,x,z,biome) &&
                        !near_village(x,z) && !near_structure(x,z)
                    }) { continue; }
                    let shape = tree_shape(seed,TreeSpecies::DarkOak,wx,wz);
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                    // Jardim pálido: parte dos troncos guarda um
                    // coração de creaking (âncora do mob à noite).
                    if biome == Biome::PaleGarden && roll % 4 == 0 {
                        let (lx, lz) = (wx - ox, wz - oz);
                        if Chunk::in_bounds(lx, ground + 4, lz)
                            && chunk.get(lx, ground + 4, lz) == log
                        {
                            chunk.set(lx, ground + 4, lz, crate::mobs_novos::CREAKING_HEART);
                        }
                    }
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
                #[cfg(feature="qa-swamp-native")]
                Biome::Swamp=>{
                    let shape=tree_shape(seed,TreeSpecies::Oak,wx,wz);
                    stamp_tree(&mut chunk,ox,oz,wx,ground+1,wz,&shape,LOG,LEAVES);
                }
                // Carvalho/betula (planicie/floresta): sem galho
                // lateral. Betula entra misturada (floresta 1/3,
                // planicie 1/5; nao ha bioma de betulas proprio) e
                // as duas especies podem nascer com ninho de
                // abelhas e flores perto (frente abelha/mel).
                _ => {
                    let birch_roll = hash2(seed ^ 0xBE7A, wx, wz);
                    let birch = NATURAL_BEES && match biome {
                        Biome::Forest => birch_roll % 3 == 0,
                        _ => birch_roll % 5 == 0,
                    };
                    let (log, leaves) = if birch {
                        (crate::betula::LOG, crate::betula::LEAVES)
                    } else {
                        (log, leaves)
                    };
                    let shape = tree_shape(seed, TreeSpecies::Oak, wx, wz);
                    stamp_tree(&mut chunk, ox, oz, wx, ground + 1, wz, &shape, log, leaves);
                    if NATURAL_BEES { stamp_bee_nest(&mut chunk, ox, oz, seed, wx, ground, wz, nests); }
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
                #[cfg(feature="qa-swamp-native")]
                Biome::Swamp=>{
                    if chunk.get(lx,h,lz)==GRASS{
                        if roll%35==0{chunk.set(lx,h+1,lz,crate::vela_corda::flower_block(0));}
                        else if roll%11==0{chunk.set(lx,h+1,lz,TALL_GRASS);}
                    }
                }
                Biome::Plains | Biome::Forest | Biome::DarkForest | Biome::PaleGarden | Biome::Jungle | Biome::Savanna | Biome::Mountains => {
                    if chunk.get(lx, h, lz) != GRASS {
                        continue;
                    }
                    let grass_density = match biome {
                        Biome::Forest | Biome::DarkForest | Biome::PaleGarden => 9,
                        Biome::Jungle => 7,
                        Biome::Savanna => 16,
                        Biome::Mountains => 30,
                        _ => 13,
                    };
                    if biome == Biome::PaleGarden && roll % 6 == 0 {
                        // Tapete de musgo pálido sobre a grama.
                        chunk.set(lx, h, lz, crate::mobs_novos::PALE_MOSS_BLOCK);
                    } else if roll % 70 == 0 && biome != Biome::Savanna && biome != Biome::PaleGarden {
                        // Variedade classica deterministica: papoula e
                        // dente-de-leao mais comuns, flores novas do
                        // ensopado entram; rosa do wither nao nasce aqui.
                        let pick = (roll / 70) % 16;
                        let id = match pick {
                            0..=2 => FLOWER,
                            3..=5 => crate::block::DANDELION,
                            n => crate::vela_corda::flower_block([0,1,2,3,4,5,6,7,8,10][(n - 6) as usize]),
                        };
                        #[cfg(feature="qa-swamp-native")]
                        let id=if id==crate::vela_corda::flower_block(0){FLOWER}else{id};
                        chunk.set(lx, h + 1, lz, id);
                    } else if roll % grass_density == 0 {
                        chunk.set(lx, h + 1, lz, TALL_GRASS);
                    } else if matches!(biome,Biome::Plains|Biome::Savanna) && roll % 5039 == 0 {
                        // Raro em terreno aberto, sem sobrepor flora nem água.
                        chunk.set(lx,h+1,lz,crate::block::PUMPKIN);
                    } else if matches!(biome, Biome::Forest | Biome::DarkForest | Biome::PaleGarden | Biome::Jungle)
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

    // Moitas de bambu da selva (selva de bambu clássica
    // aproximada): coluna alta sobre grama que vira podzol,
    // sorteio determinístico por posição, só no próprio chunk
    // e sem sobrescrever árvore/estrutura já carimbada.
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            if h <= SEA_LEVEL
                || biomes[lz as usize][lx as usize] != Biome::Jungle
                || chunk.get(lx, h, lz) != GRASS
                || !chunk.get(lx, h + 1, lz).is_air()
                || near_village(wx, wz) || near_structure(wx, wz)
            {
                continue;
            }
            let roll = hash2(seed ^ 0xBA11_B00, wx, wz);
            if roll % 90 != 0 {
                continue;
            }
            chunk.set(lx, h, lz, crate::panda::PODZOL);
            let height = 5 + (roll / 90 % 8) as i32;
            for dy in 1..=height {
                if !Chunk::in_bounds(lx, h + dy, lz)
                    || !chunk.get(lx, h + dy, lz).is_air()
                {
                    break;
                }
                let id = if dy == height {
                    crate::panda::CAULE_FOLHOSO
                } else {
                    crate::panda::CAULE
                };
                chunk.set(lx, h + dy, lz, id);
            }
        }
    }

    // Alga marinha no fundo submerso: coluna com água sobre o
    // fundo, sorteio determinístico por posição. Muda chunks novos
    // de mundos existentes (declarado na frente da tartaruga).
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            if h >= SEA_LEVEL || h < 2 {
                continue;
            }
            if near_village(wx, wz) || near_structure(wx, wz) {
                continue;
            }
            let floor = chunk.get(lx, h, lz);
            if !matches!(floor, SAND | GRAVEL | DIRT | GRASS) || floor == crate::block::CLAY {
                continue;
            }
            if !crate::block::is_water(chunk.get(lx, h + 1, lz))
                || !crate::block::is_water(chunk.get(lx, h + 2, lz))
            {
                continue;
            }
            if hash2(seed ^ 0xA16A_5EED, wx, wz) % 6 == 0 {
                chunk.set(lx, h + 1, lz, crate::tartaruga::SEAGRASS);
            }
        }
    }

    // Cavernas especiais: geodos e decoração lush/dripstone nas
    // cavernas normais já escavadas (+ azaleia marcando lush na
    // superfície). Antes de vila/estrutura, que sobrescrevem se
    // cruzarem; árvores já carimbadas não são tocadas embaixo.
    // Jardim pálido: musgo pendurado sob a copa, aglomerados de
    // resina nos troncos e flor-olho/tapete no chão. Tudo sorteado
    // por posição do mundo (determinístico, igual em qualquer ordem
    // de carga) e só dentro deste chunk.
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let h = heights[lz as usize][lx as usize];
            if biomes[lz as usize][lx as usize] == Biome::PaleGarden {
                // Chão: flor-olho fechada rara, tapete de musgo
                // espalhado sobre grama/musgo pálido.
                let ground = chunk.get(lx, h, lz);
                if chunk.get(lx, h + 1, lz).is_air()
                    && crate::jardim_palido::pale_ground(ground)
                {
                    let roll = hash2(seed ^ 0x9A1E_6A12, wx, wz) % 100;
                    if roll < 3 {
                        chunk.set(lx, h + 1, lz, crate::jardim_palido::EYEBLOSSOM_CLOSED);
                    } else if roll < 22 {
                        chunk.set(lx, h + 1, lz, crate::jardim_palido::MOSS_CARPET);
                    }
                }
            }
            // Copa/tronco pálidos (árvore pode vir do halo vizinho).
            for y in (h + 1)..=(h + 18) {
                if !Chunk::in_bounds(lx, y, lz) {
                    continue;
                }
                let id = chunk.get(lx, y, lz);
                if id == crate::mobs_novos::PALE_OAK_LEAVES {
                    // Musgo pendurado de 1–3 sob folhas sorteadas.
                    if chunk.get(lx, y - 1, lz).is_air()
                        && hash2(seed ^ 0x9A1E_6A13, wx, wz ^ y.wrapping_mul(31)) % 100 < 14
                    {
                        let len = 1 + (hash2(seed ^ 0x9A1E_6A14, wx, wz ^ y) % 3) as i32;
                        for dy in 1..=len {
                            if Chunk::in_bounds(lx, y - dy, lz)
                                && chunk.get(lx, y - dy, lz).is_air()
                            {
                                chunk.set(lx, y - dy, lz, crate::jardim_palido::HANGING_MOSS);
                            } else {
                                break;
                            }
                        }
                    }
                } else if id == crate::mobs_novos::PALE_OAK_LOG
                    || id == crate::mobs_novos::CREAKING_HEART
                {
                    // Aglomerados esparsos nas faces livres do tronco
                    // (perto do coração a chance sobe: é de lá que a
                    // resina brota).
                    let near_heart = id == crate::mobs_novos::CREAKING_HEART;
                    for (dir, dx, dz) in [(0u8, 0, -1), (1, 0, 1), (2, 1, 0), (3, -1, 0)] {
                        let (nx, nz) = (lx + dx, lz + dz);
                        if !Chunk::in_bounds(nx, y, nz) || !chunk.get(nx, y, nz).is_air() {
                            continue;
                        }
                        let chance = if near_heart { 45 } else { 4 };
                        if hash2(seed ^ 0x9A1E_6A15, wx + dx, wz + dz ^ y.wrapping_mul(17 + dir as i32)) % 100 < chance {
                            chunk.set(nx, y, nz, crate::jardim_palido::resin_clump(dir));
                        }
                    }
                }
            }
        }
    }

    decorate_special_caves(seed, &mut chunk, ox, oz, &heights,
        &|x, z| near_village(x, z) || near_structure(x, z));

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
    for center in crate::endgame::fortaleza::proximos(seed,ox,oz) {
        if crate::endgame::stronghold_intersects_chunk(center, (ox, oz)) {
            crate::endgame::fortaleza::carimbar(seed,center,&mut chunk);
        }
    }

    // Mina abandonada determinística: corredores subterrâneos
    // carimbados em coordenadas de mundo, só nos chunks que ela
    // cruza (chunk editado nunca regenera). Depois das estruturas
    // de superfície/fortaleza: a escavação dela vence o subsolo.
    for plan in crate::mineshaft::plans_intersecting_chunk(seed, pos) {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
            }
        }
    }

    // Monumento oceânico determinístico: carimbo em coordenadas de
    // mundo só nos chunks que ele cruza (chunk editado nunca
    // regenera). Depois da mina: a estrutura vence o fundo do mar.
    for plan in crate::monumento::plans_intersecting_chunk(seed, pos) {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
            }
        }
    }

    // Estruturas menores determinísticas: carimbo em coordenadas de
    // mundo só nos chunks que elas cruzam (chunk editado nunca
    // regenera). Por último: a estrutura vence árvore/terreno.
    for plan in &minor_plans {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
                if crate::dispenser::state(*id).is_some() && plan.dispensers.contains(p) {
                    chunk.mark_natural_dispenser(*p);
                }
            }
        }
    }

    // Mansão da floresta determinística: carimbo em coordenadas de
    // mundo só nos chunks que ela cruza (chunk editado nunca
    // regenera). Depois da mina/monumento: a casa vence o terreno.
    for plan in &mansion_plans {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
            }
        }
    }

    // Estruturas restantes determinísticas: carimbo em coordenadas
    // de mundo só nos chunks que elas cruzam (chunk editado nunca
    // regenera). Por último: iglu/ruína/fóssil vencem terreno,
    // caverna e mina no voxel deles.
    for plan in &restante_plans {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
            }
        }
    }

    // Arqueologia deterministica: carimbo em coordenadas de mundo
    // so nos chunks que ela cruza (chunk editado nunca regenera).
    // Por ultimo: ruina/poço vencem terreno e caverna no voxel.
    for plan in &arqueologia_plans {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
            }
        }
    }

    if NATURAL_COOL {
        cool_generated_vertical_contact(&mut chunk);
    }

    #[cfg(feature="qa-masmorra")]
    crate::masmorra::gerar(seed,&mut chunk);
    // Promoção QA->normal (#153/#154): com as features no executável
    // (prévia geral G33+), as duas estruturas carimbam na geração
    // comum determinística por seed, como monumento/mansão. Custo:
    // um hash de região por chunk (câmara) e um hash de distrito com
    // saída rápida fora do raio (cidade); nada por frame. Chunk
    // editado nunca regenera, então save antigo não ganha estrutura
    // por cima da edição do jogador. Por último: vencem caverna/mina
    // no voxel delas. O preparo QA explícito continua existindo e é
    // idempotente sobre este carimbo.
    #[cfg(feature="qa-cidade-ancestral")]
    crate::cidade_ancestral::ruinas::gerar(seed,&mut chunk);
    #[cfg(feature="qa-camaras")]
    crate::camara_desafio::gerar(seed,&mut chunk);
    #[cfg(feature="qa-swamp-native")]
    crate::swamp_native::decorate_lilies(seed,pos,&mut chunk,&heights,&biomes,|x,z|near_village(x,z)||near_structure(x,z));
    #[cfg(feature="qa-vine-worldgen")]
    crate::vine_worldgen::decorate(seed,pos,&mut chunk,&heights,&biomes,|x,z|near_village(x,z)||near_structure(x,z));
    // Luz inicial do chunk isolado; ao entrar no mundo, os vizinhos
    // recalculam junto (World::insert_chunk) para fechar as bordas.
    let registry = BlockRegistry::new();
    light::compute_chunk_light(&mut chunk, &registry, |_| (crate::block::AIR, 0, 0));

    chunk.dirty = true;
    chunk.edited = false; // geração não é edição do jogador
    chunk
}


// ------------------------------------------------------------------
// Cavernas especiais: geodo de ametista, lush e dripstone.
// Tudo determinístico por (seed, posição de mundo): o mesmo voxel
// decide igual em qualquer chunk, sem costura e sem ordem de carga.
// ------------------------------------------------------------------

/// Região de caverna especial da coluna: 0 nenhuma, 1 lush,
/// 2 dripstone. Ruído por coluna (a azaleia da superfície marca a
/// lush embaixo, como no Java); as duas regiões não se sobrepõem.
pub(crate) fn special_cave_region(seed: u64, wx: i32, wz: i32) -> u8 {
    // fbm tem media ~0,47 e desvio ~0,09: limiares miram ~15% das
    // colunas em cada regiao, em manchas de ~70-90 blocos.
    let lush = fbm(seed ^ 0x1054_CAFE, wx as f32 / 64.0, wz as f32 / 64.0);
    let drip = fbm(seed ^ 0xD219_5707, wx as f32 / 72.0 + 37.0, wz as f32 / 72.0 - 21.0);
    let lush_score = lush - 0.59;
    let drip_score = drip - 0.60;
    if lush_score > 0.0 && lush_score >= drip_score {
        1
    } else if drip_score > 0.0 {
        2
    } else {
        0
    }
}

/// Geodo candidato do chunk (cx, cz): ~1 em 24 chunks, como a
/// raridade do Java. Centro/raios derivados só do hash do chunk.
fn geode_in_chunk(seed: u64, cx: i32, cz: i32) -> Option<(i32, i32, i32, [f32; 3])> {
    let h = hash2(seed ^ 0x6E0D_E, cx, cz);
    if h % 24 != 0 {
        return None;
    }
    let cxw = cx * CHUNK_SIZE + (h >> 8) as i32 % CHUNK_SIZE;
    let czw = cz * CHUNK_SIZE + (h >> 16) as i32 % CHUNK_SIZE;
    // Y interno 16..=84 (exibido -48..=20), dentro da faixa do Java.
    let cy = 16 + ((h >> 24) % 69) as i32;
    let radius = [
        4.0 + ((h >> 32) % 4) as f32,
        4.0 + ((h >> 36) % 3) as f32,
        4.0 + ((h >> 40) % 4) as f32,
    ];
    Some((cxw, cy, czw, radius))
}

/// Carimba a interseção dos geodos vizinhos (3×3 chunks) neste chunk:
/// casca de basalto liso, calcita, ametista (parte brotante) e
/// interior oco com cristais crescendo para dentro.
fn stamp_geodes(seed: u64, chunk: &mut Chunk, ox: i32, oz: i32) {
    use crate::cavernas as cv;
    let (pcx, pcz) = (ox.div_euclid(CHUNK_SIZE), oz.div_euclid(CHUNK_SIZE));
    for dcz in -1..=1 {
        for dcx in -1..=1 {
            let Some((gx, gy, gz, radius)) = geode_in_chunk(seed, pcx + dcx, pcz + dcz)
            else {
                continue;
            };
            let reach = radius[0].max(radius[2]).ceil() as i32 + 1;
            for wz in (gz - reach)..=(gz + reach) {
                for wx in (gx - reach)..=(gx + reach) {
                    let (lx, lz) = (wx - ox, wz - oz);
                    if !(0..CHUNK_SIZE).contains(&lx) || !(0..CHUNK_SIZE).contains(&lz) {
                        continue;
                    }
                    for wy in (gy - radius[1] as i32 - 1)..=(gy + radius[1] as i32 + 1) {
                        if !(6..WORLD_HEIGHT).contains(&wy) {
                            continue;
                        }
                        // Distância normalizada com ruído leve: casca
                        // irregular, igual dos dois lados da costura.
                        let jitter = (rand3(seed ^ 0x6E0D_11, wx, wy, wz) - 0.5) * 0.16;
                        let d = (((wx - gx) as f32 / radius[0]).powi(2)
                            + ((wy - gy) as f32 / radius[1]).powi(2)
                            + ((wz - gz) as f32 / radius[2]).powi(2))
                        .sqrt()
                            + jitter;
                        if d > 1.0 {
                            continue;
                        }
                        let current = chunk.get(lx, wy, lz);
                        if current == BEDROCK {
                            continue;
                        }
                        let id = if d > 0.84 {
                            cv::SMOOTH_BASALT
                        } else if d > 0.70 {
                            cv::CALCITE
                        } else if d > 0.54 {
                            // Parede interna: ~1/8 brotante.
                            if rand3(seed ^ 0x6E0D_B0, wx, wy, wz) < 0.13 {
                                cv::BUDDING_AMETHYST
                            } else {
                                cv::AMETHYST_BLOCK
                            }
                        } else {
                            crate::block::AIR
                        };
                        chunk.set(lx, wy, lz, id);
                    }
                }
            }
            // Cristais na parede interna, apontando para o oco.
            for wz in (gz - reach)..=(gz + reach) {
                for wx in (gx - reach)..=(gx + reach) {
                    let (lx, lz) = (wx - ox, wz - oz);
                    if !(0..CHUNK_SIZE).contains(&lx) || !(0..CHUNK_SIZE).contains(&lz) {
                        continue;
                    }
                    for wy in (gy - radius[1] as i32)..=(gy + radius[1] as i32) {
                        if !(6..WORLD_HEIGHT).contains(&wy)
                            || !chunk.get(lx, wy, lz).is_air()
                        {
                            continue;
                        }
                        // Vizinho de ametista/brotante vira apoio; a
                        // face do cristal aponta do apoio para cá.
                        for (face, dir) in cv::FACE_DIRS.iter().enumerate() {
                            let (sx, sy, sz) = (wx - dir.x, wy - dir.y, wz - dir.z);
                            let (slx, slz) = (sx - ox, sz - oz);
                            let support = if (0..CHUNK_SIZE).contains(&slx)
                                && (0..CHUNK_SIZE).contains(&slz)
                                && (0..WORLD_HEIGHT).contains(&sy)
                            {
                                chunk.get(slx, sy, slz)
                            } else {
                                // Apoio fora do chunk: decide pela
                                // mesma fórmula do geodo (sem ler o
                                // vizinho, que pode não existir).
                                geode_shell_at(seed, gx, gy, gz, radius, sx, sy, sz)
                            };
                            let budding = support == cv::BUDDING_AMETHYST;
                            if !budding && support != cv::AMETHYST_BLOCK {
                                continue;
                            }
                            let roll = rand3(seed ^ 0x6E0D_C0, wx, wy, wz);
                            let chance = if budding { 0.55 } else { 0.16 };
                            if roll >= chance {
                                break;
                            }
                            let stage = match rand3(seed ^ 0x6E0D_C1, wx, wy, wz) {
                                r if r < 0.30 => 3,
                                r if r < 0.55 => 2,
                                r if r < 0.80 => 1,
                                _ => 0,
                            };
                            chunk.set(
                                lx,
                                wy,
                                lz,
                                cv::Bud { stage, facing: face as u8 }.id(),
                            );
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Casca do geodo numa posição qualquer (para apoio de cristal na
/// borda do chunk decidir igual sem ler o chunk vizinho).
fn geode_shell_at(
    seed: u64,
    gx: i32,
    gy: i32,
    gz: i32,
    radius: [f32; 3],
    wx: i32,
    wy: i32,
    wz: i32,
) -> BlockId {
    use crate::cavernas as cv;
    let jitter = (rand3(seed ^ 0x6E0D_11, wx, wy, wz) - 0.5) * 0.16;
    let d = (((wx - gx) as f32 / radius[0]).powi(2)
        + ((wy - gy) as f32 / radius[1]).powi(2)
        + ((wz - gz) as f32 / radius[2]).powi(2))
    .sqrt()
        + jitter;
    if d > 1.0 || d <= 0.54 {
        crate::block::AIR
    } else if d > 0.84 {
        cv::SMOOTH_BASALT
    } else if d > 0.70 {
        cv::CALCITE
    } else if rand3(seed ^ 0x6E0D_B0, wx, wy, wz) < 0.13 {
        cv::BUDDING_AMETHYST
    } else {
        cv::AMETHYST_BLOCK
    }
}

/// Rocha natural que a decoração pode trocar (piso/teto/parede de
/// caverna). Nunca toca estrutura, minério raro ou bloco do jogador
/// (geração é só de chunk novo).
fn decorable_rock(id: BlockId) -> bool {
    matches!(
        id,
        STONE | DEEPSLATE | DIRT | GRAVEL | MOSSY_COBBLESTONE | crate::block::CLAY
    )
}

/// Espessuras de uma coluna pontiaguda de `height` segmentos, da
/// base à ponta (a ponta fundida só aparece quando duas colunas se
/// encontram, tratado na decoração).
fn pointed_column(height: i32) -> Vec<crate::cavernas::Thickness> {
    use crate::cavernas::Thickness::*;
    match height {
        1 => vec![Tip],
        2 => vec![Frustum, Tip],
        3 => vec![Base, Frustum, Tip],
        4 => vec![Base, Middle, Frustum, Tip],
        _ => {
            let mut v = vec![Base];
            v.extend(std::iter::repeat(Middle).take((height - 3).max(0) as usize));
            v.push(Frustum);
            v.push(Tip);
            v
        }
    }
}

fn decorate_special_caves(
    seed: u64,
    chunk: &mut Chunk,
    ox: i32,
    oz: i32,
    heights: &[[i32; 16]; 16],
    near_built: &dyn Fn(i32, i32) -> bool,
) {
    use crate::cavernas as cv;
    stamp_geodes(seed, chunk, ox, oz);

    // Árvores de azaleia em halo de 2 colunas: copa cruza a borda
    // igual dos dois lados, como as árvores normais.
    for wz in (oz - 2)..(oz + CHUNK_SIZE + 2) {
        for wx in (ox - 2)..(ox + CHUNK_SIZE + 2) {
            if hash2(seed ^ 0xA2A1_EA, wx, wz) % 140 != 0
                || special_cave_region(seed, wx, wz) != 1
                || near_built(wx, wz)
            {
                continue;
            }
            let h = terrain_height(seed, wx, wz);
            if h <= SEA_LEVEL || h + 8 >= WORLD_HEIGHT {
                continue;
            }
            let biome = biome_from(climate_at_height(seed, wx, wz, h), h);
            if !matches!(
                biome,
                Biome::Plains | Biome::Forest | Biome::DarkForest | Biome::Jungle
                    | Biome::Savanna | Biome::Mountains
            ) {
                continue;
            }
            stamp_azalea_tree(seed, chunk, ox, oz, wx, wz, h);
        }
    }

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            let region = special_cave_region(seed, wx, wz);
            if region == 0 {
                continue;
            }
            let h = heights[lz as usize][lx as usize];
            // Arbusto de azaleia na superfície marca a lush embaixo
            // (a árvore vai no halo, para a copa cruzar a costura).
            if region == 1
                && h > SEA_LEVEL
                && chunk.get(lx, h, lz) == GRASS
                && chunk.get(lx, h + 1, lz).is_air()
                && !near_built(wx, wz)
            {
                let roll = hash2(seed ^ 0xA2A1_EA, wx, wz);
                if roll % 120 == 0 {
                    chunk.set(
                        lx,
                        h + 1,
                        lz,
                        if roll % 240 == 0 { cv::FLOWERING_AZALEA } else { cv::AZALEA },
                    );
                }
            }
            // Decoração subterrânea: varre a coluna uma vez; só
            // colunas da região pagam o custo.
            let top = (h - 5).min(WORLD_HEIGHT - 2);
            let mut y = 10;
            while y <= top {
                let id = chunk.get(lx, y, lz);
                let above = chunk.get(lx, y + 1, lz);
                let below = chunk.get(lx, y - 1, lz);
                if region == 1 {
                    decorate_lush_cell(seed, chunk, lx, y, lz, wx, wz, id, above, below);
                } else {
                    y += decorate_dripstone_cell(
                        seed, chunk, lx, y, lz, wx, wz, id, above, below, top,
                    );
                }
                y += 1;
            }
        }
    }
}

/// Árvore de azaleia da superfície: terra enraizada, tronco de
/// carvalho, copa de folhas de azaleia (parte florida) e raízes
/// pendentes. Só escreve em ar/folha, dentro do chunk.
fn stamp_azalea_tree(
    seed: u64,
    chunk: &mut Chunk,
    ox: i32,
    oz: i32,
    wx: i32,
    wz: i32,
    h: i32,
) {
    let (lx, lz) = (wx - ox, wz - oz);
    let in_chunk = |x: i32, z: i32| {
        (0..CHUNK_SIZE).contains(&x) && (0..CHUNK_SIZE).contains(&z)
    };
    use crate::cavernas as cv;
    let roll = hash2(seed ^ 0xA2A1_EB, wx, wz);
    let trunk = 3 + (roll % 2) as i32;
    if h + trunk + 2 >= WORLD_HEIGHT {
        return;
    }
    // Tronco livre? (só confere a parte dentro deste chunk; a
    // decisão de nascer é do hash, igual nos vizinhos.)
    if in_chunk(lx, lz) {
        for dy in 1..=trunk {
            let id = chunk.get(lx, h + dy, lz);
            if !id.is_air()
                && !crate::block::is_leaves(id)
                && !crate::block::is_plant(id)
            {
                return;
            }
        }
        if matches!(chunk.get(lx, h, lz), GRASS | DIRT) {
            chunk.set(lx, h, lz, cv::ROOTED_DIRT);
        }
        for dy in 1..=trunk {
            chunk.set(lx, h + dy, lz, LOG);
        }
    }
    let top = h + trunk;
    for dy in -1..=1 {
        let radius: i32 = if dy == 1 { 1 } else { 2 };
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let (nx, nz) = (lx + dx, lz + dz);
                if !(0..CHUNK_SIZE).contains(&nx) || !(0..CHUNK_SIZE).contains(&nz) {
                    continue;
                }
                if dx.abs() == radius
                    && dz.abs() == radius
                    && rand3(seed ^ 0xA2A1_EC, wx + dx, top + dy, wz + dz) < 0.5
                {
                    continue;
                }
                let at = chunk.get(nx, top + dy, nz);
                if at.is_air() || crate::block::is_leaves(at) || crate::block::is_plant(at) {
                    let flowering =
                        rand3(seed ^ 0xA2A1_ED, wx + dx, top + dy, wz + dz) < 0.28;
                    chunk.set(
                        nx,
                        top + dy,
                        nz,
                        if flowering {
                            cv::FLOWERING_AZALEA_LEAVES
                        } else {
                            cv::AZALEA_LEAVES
                        },
                    );
                    if dy == -1
                        && (dx.abs() == 2 || dz.abs() == 2)
                        && chunk.get(nx, top + dy - 1, nz).is_air()
                        && rand3(seed ^ 0xA2A1_EE, wx + dx, top + dy, wz + dz) < 0.35
                    {
                        chunk.set(nx, top + dy - 1, nz, cv::HANGING_ROOTS);
                    }
                }
            }
        }
    }
}

/// Uma célula de lush cave: piso de musgo/argila com plantas, teto
/// de musgo com raízes/trepadeira de bagas/flor de esporos, parede
/// musgosa. Só em caverna seca (ar), nunca em água/lava.
#[allow(clippy::too_many_arguments)]
fn decorate_lush_cell(
    seed: u64,
    chunk: &mut Chunk,
    lx: i32,
    y: i32,
    lz: i32,
    wx: i32,
    wz: i32,
    id: BlockId,
    above: BlockId,
    below: BlockId,
) {
    use crate::cavernas as cv;
    // Piso: rocha com ar em cima.
    if decorable_rock(id) && above.is_air() {
        let roll = rand3(seed ^ 0x1054_F1, wx, y, wz);
        let clay_pool = y < 44 && rand3(seed ^ 0x1054_C1, wx / 3, y / 2, wz / 3) < 0.30;
        if clay_pool && roll < 0.75 {
            chunk.set(lx, y, lz, crate::block::CLAY);
        } else if roll < 0.85 {
            chunk.set(lx, y, lz, cv::MOSS_BLOCK);
        } else {
            return;
        }
        let floor = chunk.get(lx, y, lz);
        let plant = rand3(seed ^ 0x1054_A1, wx, y, wz);
        let headroom = chunk.get(lx, y + 2, lz).is_air();
        if floor == crate::block::CLAY && plant < 0.10 && headroom {
            // Folha grande em poça de argila: caule + lâmina.
            let facing = (hash3(seed ^ 0x1054_A2, wx, y, wz) % 4) as u8;
            chunk.set(lx, y + 1, lz, cv::big_dripleaf_stem(facing));
            chunk.set(lx, y + 2, lz, cv::BigDripleaf { facing, tilt: 0 }.id());
        } else if plant < 0.16 && headroom {
            let facing = (hash3(seed ^ 0x1054_A3, wx, y, wz) % 4) as u8;
            chunk.set(lx, y + 1, lz, cv::SmallDripleaf { facing, upper: false }.id());
            chunk.set(lx, y + 2, lz, cv::SmallDripleaf { facing, upper: true }.id());
        } else if plant < 0.20 {
            chunk.set(
                lx,
                y + 1,
                lz,
                if plant < 0.185 { cv::FLOWERING_AZALEA } else { cv::AZALEA },
            );
        } else if floor == cv::MOSS_BLOCK && plant < 0.48 {
            chunk.set(lx, y + 1, lz, cv::MOSS_CARPET);
        }
        return;
    }
    // Teto: rocha com ar embaixo.
    if decorable_rock(id) && below.is_air() {
        if rand3(seed ^ 0x1054_B1, wx, y, wz) < 0.70 {
            chunk.set(lx, y, lz, cv::MOSS_BLOCK);
        }
        let hang = rand3(seed ^ 0x1054_B2, wx, y, wz);
        if hang < 0.20 {
            // Trepadeira de bagas luminosas descendo do teto.
            let len = 1 + (hash3(seed ^ 0x1054_B3, wx, y, wz) % 4) as i32;
            for i in 1..=len {
                let at = y - i;
                if at < 8 || !chunk.get(lx, at, lz).is_air() {
                    break;
                }
                let berries = rand3(seed ^ 0x1054_B4, wx, at, wz) < 0.35;
                let state = if i == len {
                    crate::cave_vine::State {
                        age: Some((hash3(seed ^ 0x1054_B5, wx, y, wz) % 20) as u8),
                        berries,
                    }
                } else {
                    crate::cave_vine::State { age: None, berries }
                };
                chunk.set(lx, at, lz, state.id());
            }
        } else if hang < 0.42 && chunk.get(lx, y, lz) == cv::MOSS_BLOCK {
            chunk.set(lx, y - 1, lz, cv::HANGING_ROOTS);
        } else if hang < 0.46 {
            chunk.set(lx, y - 1, lz, cv::SPORE_BLOSSOM);
        }
        return;
    }
    // Parede: rocha encostada em ar de caverna na horizontal.
    if decorable_rock(id) {
        let touches_air = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
            let (nx, nz) = (lx + dx, lz + dz);
            (0..CHUNK_SIZE).contains(&nx)
                && (0..CHUNK_SIZE).contains(&nz)
                && chunk.get(nx, y, nz).is_air()
        });
        if touches_air && rand3(seed ^ 0x1054_C2, wx, y, wz) < 0.50 {
            chunk.set(lx, y, lz, cv::MOSS_BLOCK);
        }
    }
}

/// Uma célula de dripstone cave. Devolve quantas células extras a
/// varredura pode pular (coluna de estalagmite já carimbada).
#[allow(clippy::too_many_arguments)]
fn decorate_dripstone_cell(
    seed: u64,
    chunk: &mut Chunk,
    lx: i32,
    y: i32,
    lz: i32,
    wx: i32,
    wz: i32,
    id: BlockId,
    above: BlockId,
    below: BlockId,
    top: i32,
) -> i32 {
    use crate::cavernas as cv;
    // Piso: bloco de gotejamento + estalagmite subindo.
    if decorable_rock(id) && above.is_air() {
        if rand3(seed ^ 0xD219_F1, wx, y, wz) < 0.38 {
            chunk.set(lx, y, lz, cv::DRIPSTONE_BLOCK);
        }
        let roll = rand3(seed ^ 0xD219_F2, wx, y, wz);
        if roll >= 0.17 {
            return 0;
        }
        // Altura sorteada, limitada pelo teto da caverna.
        let wanted = 1 + (hash3(seed ^ 0xD219_F3, wx, y, wz) % 5) as i32;
        let mut height = 0;
        while height < wanted
            && y + 1 + height <= top
            && chunk.get(lx, y + 1 + height, lz).is_air()
        {
            height += 1;
        }
        if height == 0 {
            return 0;
        }
        // Se a ponta encosta no teto, funde (tip_merge).
        let touches_ceiling = !chunk.get(lx, y + 1 + height, lz).is_air();
        for (i, thickness) in pointed_column(height).into_iter().enumerate() {
            let thickness = if touches_ceiling && i as i32 == height - 1 && height > 1 {
                cv::Thickness::TipMerge
            } else {
                thickness
            };
            chunk.set(
                lx,
                y + 1 + i as i32,
                lz,
                cv::Pointed { up: true, thickness }.id(),
            );
        }
        return height;
    }
    // Teto: bloco de gotejamento + estalactite descendo.
    if decorable_rock(id) && below.is_air() {
        if rand3(seed ^ 0xD219_B1, wx, y, wz) < 0.38 {
            chunk.set(lx, y, lz, cv::DRIPSTONE_BLOCK);
        }
        let roll = rand3(seed ^ 0xD219_B2, wx, y, wz);
        if roll >= 0.17 {
            return 0;
        }
        let wanted = 1 + (hash3(seed ^ 0xD219_B3, wx, y, wz) % 5) as i32;
        let mut height = 0;
        while height < wanted
            && y - 1 - height >= 8
            && chunk.get(lx, y - 1 - height, lz).is_air()
        {
            height += 1;
        }
        if height == 0 {
            return 0;
        }
        let touches_floor = !chunk.get(lx, y - 1 - height, lz).is_air();
        for (i, thickness) in pointed_column(height).into_iter().enumerate() {
            // i=0 é a base (encostada no teto); a ponta fica embaixo.
            let thickness = if touches_floor && i as i32 == height - 1 && height > 1 {
                cv::Thickness::TipMerge
            } else {
                thickness
            };
            chunk.set(
                lx,
                y - 1 - i as i32,
                lz,
                cv::Pointed { up: false, thickness }.id(),
            );
        }
    }
    0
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
                    } else if (10..=42).contains(&y)
                        && rand3(seed ^ 0xDEB1, wx, y, wz) < 0.00035
                    {
                        // Detritos antigos: bem raros e fundos, como
                        // no clássico (faixa baixa do infernal).
                        crate::ferraria::ANCIENT_DEBRIS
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
            // Fungo infernal sobre rocha/areia de almas, fora da
            // lava; metade das manchas é fungo distorcido
            // (fauna infernal: medo do hoglin, vara do strider).
            if floor > INFERNAL_LAVA_LEVEL
                && hash2(seed ^ 0xF06A, wx, wz) % 70 == 0
                && chunk.get(lx, floor + 1, lz).is_air()
            {
                let fungo = if hash2(seed ^ 0xF06B, wx, wz) % 2 == 0 {
                    crate::fauna_infernal::BLOCO_FUNGO_DISTORCIDO
                } else {
                    INFERNAL_FUNGUS
                };
                chunk.set(lx, floor + 1, lz, fungo);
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

    // Bastião determinístico (piglins): carimbo em coordenadas de
    // mundo depois da fortaleza, antes da luz. Chunk editado nunca
    // regenera, então bastião não aparece em área já explorada.
    for plan in crate::bastiao::plans_intersecting_chunk(seed, pos) {
        for (p, id) in &plan.placements {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, *id);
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
            let before = generate_chunk_river::<false, true, false, false>(seed,p,&mut Vec::new());
            // Isola apenas a incisão do eixo, sem a limpeza separada
            // de células avulsas da cascata (gate em dot_agua_java_referencia).
            let after = generate_chunk_river::<true, true, false, false>(seed,p,&mut Vec::new());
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
            |s,p| { let t=Instant::now(); black_box(generate_chunk_river::<false, true, false, false>(s,p,&mut Vec::new())); t.elapsed().as_nanos() },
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
                let a = generate_chunk_river::<true, false, true, false>(seed, p, &mut Vec::new());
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

#[cfg(test)]
#[test]
fn abelha_ninho_natural_e_betula_na_geracao() {
    // Varre chunks de algumas seeds até achar ninho natural e
    // tronco de bétula; o ninho tem que estar encostado num
    // tronco (carvalho ou bétula) com flor perto da base.
    let mut nest_at = None;
    let mut birch_seen = false;
    'scan: for seed in [42u64, 777, 2026, 12345] {
        for cz in -6..6 {
            for cx in -6..6 {
                let chunk = generate_chunk_natural_bees_qa(seed, ChunkPos::new(cx, cz));
                for (i, &id) in chunk.chunk().blocks().iter().enumerate() {
                    if id == crate::betula::LOG {
                        birch_seen = true;
                    }
                    if crate::bee::HivePose::from_id(id).is_some_and(|p| p.nest) {
                        let at = (cx * 16 + (i % 16) as i32, (i / 256) as i32, cz * 16 + ((i / 16) % 16) as i32);
                        nest_at = Some((seed, chunk, at));
                        break 'scan;
                    }
                }
            }
        }
    }
    let (seed, chunk, (nx, ny, nz)) = nest_at.expect("ninho natural deve gerar");
    assert!(birch_seen, "betula deve gerar misturada");
    let (ox, oz) = (chunk.chunk().pos.x * 16, chunk.chunk().pos.z * 16);
    let (lx, lz) = (nx - ox, nz - oz);
    let trunk = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| {
        Chunk::in_bounds(lx + dx, ny, lz + dz)
            && matches!(chunk.chunk().get(lx + dx, ny, lz + dz), LOG | crate::betula::LOG)
    });
    assert!(trunk, "ninho encostado em tronco de carvalho/betula");
    let mut flowers = 0;
    for dz in -4..=4 {
        for dx in -4..=4 {
            for dy in -6..=0 {
                if Chunk::in_bounds(lx + dx, ny + dy, lz + dz)
                    && crate::bee::is_flower(chunk.chunk().get(lx + dx, ny + dy, lz + dz))
                {
                    flowers += 1;
                }
            }
        }
    }
    assert!(flowers > 0, "flores perto do ninho");
    // Inserir no mundo registra a colônia com 3 abelhas dentro e
    // persiste no save sem duplicar ao reabrir.
    let mut world = crate::world::World::new(seed);
    assert!(world.insert_natural_bees_qa(chunk));
    let at = crate::math::IVec3::new(nx, ny, nz);
    assert!(world.bees.hives.contains_key(&at));
    assert_eq!(
        world.bees.bees.iter().filter(|b| b.hive == Some(at) && b.phase == crate::bee::Phase::Inside).count(),
        crate::bee::CAPACITY
    );
    let bytes = crate::save::world_to_bytes(&world);
    let back = crate::save::game_from_bytes(&bytes).unwrap().world;
    assert_eq!(back.bees.bees.len(), world.bees.bees.len());
    assert!(back.bees.hives.contains_key(&at));
    println!("ABELHA_NINHO_NATURAL_OK seed={seed} at=({nx},{ny},{nz}) flores={flowers} abelhas=3 persiste=1 betula=1");
}

#[cfg(test)]
#[test]
fn natural_bees_qa_provenance_common_and_save() {
    use crate::{bee::{HivePose, Phase}, math::IVec3, save::{world_from_bytes, world_to_bytes,save_version_of}, world::World};
    // Choose actual QA generation, then compare normal generation at the
    // identical seed and chunk. The old test checks the unchanged recipe.
    let (seed, pos, prepared) = [42u64,777,2026,12345].into_iter().find_map(|seed| {
        (-6..6).flat_map(|z|(-6..6).map(move|x|ChunkPos::new(x,z))).find_map(|p| {
            let q = generate_chunk_natural_bees_qa(seed,p);
            (!q.nests.is_empty()).then_some((seed,p,q))
        })
    }).unwrap();
    let at = prepared.nests[0].0;
    let common = generate_chunk(seed,pos);
    assert!(!common.blocks().iter().any(|&b| HivePose::from_id(b).is_some() || crate::betula::is_new_block(b)));
    let mut normal = World::new(seed);
    normal.insert_chunk(common.clone());
    assert!(!normal.chunks().next().unwrap().edited);
    assert!(normal.bees.hives.is_empty());
    assert!(normal.bees.bees.is_empty());
    let normal_bytes = world_to_bytes(&normal);
    assert_ne!(save_version_of(&normal_bytes),Some(120));
    assert!(world_from_bytes(&normal_bytes).is_ok());

    let mut batch=World::new(seed);
    batch.insert_chunks_batch(vec![common]);
    assert!(!batch.chunks().next().unwrap().edited);
    assert!(batch.bees.hives.is_empty());
    assert_eq!(world_to_bytes(&batch),normal_bytes);

    let mut wrong=World::new(seed^1);
    assert!(!wrong.insert_natural_bees_qa(generate_chunk_natural_bees_qa(seed,pos)));
    assert_eq!(wrong.chunks().count(),0);
    let mut exhausted=World::new(seed);
    exhausted.bees.next_id=u32::MAX;
    let before=exhausted.bees.clone();
    assert!(!exhausted.insert_natural_bees_qa(generate_chunk_natural_bees_qa(seed,pos)));
    assert_eq!(exhausted.chunks().count(),0);
    assert_eq!(exhausted.bees,before);
    let mut qa=World::new(seed);
    assert!(qa.insert_natural_bees_qa(prepared));
    assert_eq!(qa.bees.bees.iter().filter(|b|b.hive==Some(at)&&b.phase==Phase::Inside).count(),crate::bee::CAPACITY);
    assert!(qa.chunks().all(|c|c.edited));
    let snapshot=world_to_bytes(&qa);
    assert!(!qa.insert_natural_bees_qa(generate_chunk_natural_bees_qa(seed,pos)));
    assert_eq!(world_to_bytes(&qa),snapshot);
    let reopened=world_from_bytes(&snapshot).unwrap();
    assert_eq!(reopened.bees,qa.bees);
    assert_eq!(world_to_bytes(&reopened),snapshot);

    // Explicitly placed nests remain empty, including reopening/full honey.
    let mut placed=World::new(seed);
    let p=IVec3::new(1,155,1);
    placed.set_block_quiet(p,HivePose{nest:true,facing:0,full:true}.id());
    assert_eq!(placed.bees.hives[&p].honey,crate::bee::HONEY_MAX);
    assert!(placed.bees.bees.is_empty());
    let bytes=world_to_bytes(&placed);
    let back=world_from_bytes(&bytes).unwrap();
    assert_eq!(back.bees,placed.bees);
    assert_eq!(world_to_bytes(&back),bytes);
    // A raw edited block without colony cannot synthesize inhabitants.
    let mut raw=Chunk::new(pos);
    raw.set(1,155,1,HivePose{nest:true,facing:0,full:false}.id());
    raw.edited=true;
    let mut invalid=World::new(seed);
    invalid.insert_chunk(raw);
    assert!(invalid.bees.hives.is_empty()&&invalid.bees.bees.is_empty());
    assert!(world_from_bytes(&world_to_bytes(&invalid)).is_err());
    println!("NATURAL_BEES_QA_ISOLATION_OK seed={seed} pos={pos:?} normal_edited=0 batch_edited=0 qa_bees={} placed_bees=0 raw_rejected=1",qa.bees.bees.len());
}

// Full fluid ID/column-height witness for the two real wetland sites.
// Run with the same profile once with and once without the swamp feature.
#[cfg(test)]
#[test]
fn swamp_native_generated_water_witness(){
    use std::io::Write;
    let mut bytes=Vec::new();
    let mut water=0usize;
    for (seed,cx,cz) in [(191u64,60,-36),(404,-96,28)]{
        bytes.extend(seed.to_le_bytes());
        for dz in -1..=1 {for dx in -1..=1{
            let pos=ChunkPos::new(cx+dx,cz+dz);
            let chunk=generate_chunk(seed,pos);
            let(ox,oz)=pos.origin();
            for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE{
                bytes.extend(terrain_height(seed,ox+x,oz+z).to_le_bytes());
                for y in 0..WORLD_HEIGHT{
                    let id=chunk.get(x,y,z);
                    let v=if crate::block::is_water(id){water+=1;id.0}else{0};
                    bytes.extend(v.to_le_bytes());
                }
            }}
        }}
    }
    assert!(water>100);
    if let Some(path)=std::env::var_os("TECHCRAFT_SWAMP_WATER_WITNESS"){
        let mut f=std::fs::File::create(path).unwrap();f.write_all(&bytes).unwrap();f.sync_all().unwrap();
    }
    println!("SWAMP_NATIVE_WATER_WITNESS bytes={} water={water}",bytes.len());
}

#[cfg(test)]
pub(crate) fn vine_worldgen_jungle_site(seed:u64)->Option<ChunkPos>{
    for z in (-2048..=2048).step_by(64){for x in (-2048..=2048).step_by(64){
        if terrain_height(seed,x,z)>SEA_LEVEL+2&&crate::biome::biome_at(seed,x,z)==Biome::Jungle{
            return Some(ChunkPos::from_world(x,z));
        }
    }}
    None
}
/// Compare every native voxel except the explicitly new vine IDs. Same
/// sites with/without the generation feature; no changed terrain,
/// tree, water or structure is hidden by a tolerant hash.
#[cfg(all(test,feature="qa-swamp-native"))]
#[test]
fn vine_worldgen_existing_voxel_witness(){
    let sites=[(191u64,crate::swamp_native::find_wet_site(191).unwrap()),(7,vine_worldgen_jungle_site(7).unwrap())];
    let mut out=Vec::new();let mut masked=0usize;
    for (seed,p) in sites{
        out.extend(seed.to_le_bytes());out.extend(p.x.to_le_bytes());out.extend(p.z.to_le_bytes());
        for dz in -1..=1{for dx in -1..=1{
            let chunk=generate_chunk(seed,p.offset(dx,dz));
            for id in chunk.blocks(){
                let raw=if (3641..=3671).contains(&id.0){masked+=1;0}else{id.0};
                out.extend(raw.to_le_bytes());
            }
        }}
    }
    #[cfg(feature="qa-vine-worldgen")]assert!(masked>0);
    #[cfg(not(feature="qa-vine-worldgen"))]assert_eq!(masked,0);
    if let Some(p)=std::env::var_os("TECHCRAFT_VINE_WORLDGEN_WITNESS"){std::fs::write(p,&out).unwrap();}
    println!("VINE_WORLDGEN_EXISTING_WITNESS bytes={} masked={masked} sha={}",out.len(),crate::updater::sha256_hex(&out));
}


// Read-only native-generation investigation of the inherited fixed-root test.
// Do not change the old integration assertion, production gates or stamping.
#[cfg(test)]
#[test]
fn inherited_native_jungle_anchor_diagnostic() {
    use crate::block::{AIR, is_fluid, is_full_cube};
    use std::collections::{BTreeMap,BTreeSet};

    // Exact existing per-output-chunk exclusion predicates from
    // generate_chunk_river. Kept test-local; no new production gate.
    fn exclusions(seed:u64,cp:ChunkPos,x:i32,z:i32)->[bool;6] {
        let village=crate::village::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            let dx=p.center.x-x;let dz=p.center.z-z;
            dx*dx+dz*dz<=(crate::village::VILLAGE_RADIUS+4)*(crate::village::VILLAGE_RADIUS+4)
        });
        let structures=crate::structures::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            let dx=p.center.x-x;let dz=p.center.z-z;
            dx*dx+dz*dz<=(crate::structures::STRUCTURE_RADIUS+3)*(crate::structures::STRUCTURE_RADIUS+3)
        });
        let minor=crate::estruturas_menores::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            let dx=p.center.x-x;let dz=p.center.z-z;
            dx*dx+dz*dz<=(crate::estruturas_menores::RADIUS+3)*(crate::estruturas_menores::RADIUS+3)
        });
        let mansion=crate::mansao::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            (p.center.x-x).abs()<=crate::mansao::RADIUS+2&&(p.center.z-z).abs()<=crate::mansao::RADIUS+2
        });
        let remaining=crate::estruturas_restantes::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            p.kind!=crate::estruturas_restantes::RestanteKind::Fossil
                &&(p.center.x-x).abs()<=crate::estruturas_restantes::RADIUS+2
                &&(p.center.z-z).abs()<=crate::estruturas_restantes::RADIUS+2
        });
        let archaeology=crate::arqueologia::plans_intersecting_chunk(seed,cp).iter().any(|p|{
            p.kind==crate::arqueologia::ArqueologiaKind::DesertWell
                &&(p.center.x-x).abs()<=5&&(p.center.z-z).abs()<=5
        });
        [village,structures,minor,mansion,remaining,archaeology]
    }
    fn excluded(seed:u64,cp:ChunkPos,x:i32,z:i32)->bool {
        exclusions(seed,cp,x,z).into_iter().any(|b|b)
    }
    // Called only for the root footprint chunks where the anchor is in
    // the ordinary (not remote) halo. Native geometry is never used to
    // select these candidates.
    fn admitted(seed:u64,cp:ChunkPos,x:i32,z:i32)->Option<TreeSpecies> {
        let (ox,oz)=cp.origin();
        assert!(x>=ox-2&&x<ox+CHUNK_SIZE+2&&z>=oz-2&&z<oz+CHUNK_SIZE+2);
        let (biome,log,_)=is_tree_at(seed,x,z)?;
        if biome!=Biome::Jungle||log!=JUNGLE_LOG||excluded(seed,cp,x,z){return None;}
        let ground=terrain_height(seed,x,z);
        let giant=hash2(seed^0x61A37,x,z)%4==0&&ground+29<WORLD_HEIGHT
            &&[(1,0),(0,1),(1,1)].into_iter().all(|(dx,dz)|{
                let(x,z)=(x+dx,z+dz);
                terrain_height(seed,x,z)==ground&&same_biome(seed,x,z,Biome::Jungle)
                    &&!excluded(seed,cp,x,z)
            });
        Some(if giant{TreeSpecies::GiantJungle}else{TreeSpecies::Jungle})
    }
    fn native_cell(chunks:&BTreeMap<ChunkPos,Chunk>,x:i32,y:i32,z:i32)->BlockId {
        chunks.get(&ChunkPos::from_world(x,z)).unwrap()
            .get(x.rem_euclid(CHUNK_SIZE),y,z.rem_euclid(CHUNK_SIZE))
    }
    fn root_chunks(x:i32,z:i32)->BTreeSet<ChunkPos>{
        [(0,0),(1,0),(0,1),(1,1)].into_iter()
            .map(|(dx,dz)|ChunkPos::from_world(x+dx,z+dz)).collect()
    }
    fn verify_native(seed:u64,x:i32,z:i32,species:TreeSpecies,label:&str) {
        let shape=tree_shape(seed,species,x,z);
        let base=terrain_height(seed,x,z)+1;
        let chunks:BTreeSet<_>=shape.logs.iter().chain(&shape.leaves)
            .map(|&(dx,_,dz)|ChunkPos::from_world(x+dx,z+dz)).collect();
        let native:BTreeMap<_,_>=chunks.iter().map(|&cp|(cp,generate_chunk(seed,cp))).collect();
        let reg=BlockRegistry::new();
        for &(dx,dy,dz) in &shape.logs {
            let cell=native_cell(&native,x+dx,base+dy,z+dz);
            assert_eq!(cell,JUNGLE_LOG,"NATIVE_TREE_TRUNK_DIVERGENCE {label} anchor=({x},{base},{z}) cell=({},{},{})",x+dx,base+dy,z+dz);
            if dy==0{
                let support=native_cell(&native,x+dx,base-1,z+dz);
                assert!(reg.get(support).solid&&is_full_cube(support)&&!is_fluid(support),
                    "NATIVE_TREE_ROOT_DIVERGENCE {label} at ({},{},{}) supporting {support:?}",x+dx,base-1,z+dz);
            }
        }
        for dx in 0..shape.trunk_width {for dz in 0..shape.trunk_width {
            assert_ne!(native_cell(&native,x+dx,base+shape.trunk_height,z+dz),JUNGLE_LOG,
                "NATIVE_TREE_HEIGHT_DIVERGENCE {label}");
        }}
        let max_leaf_y=shape.leaves.iter().map(|&(_,dy,_)|dy).max().unwrap();
        let mut leaves=0;let mut top=0;
        for &(dx,dy,dz) in &shape.leaves {
            if native_cell(&native,x+dx,base+dy,z+dz)==JUNGLE_LEAVES {leaves+=1;if dy==max_leaf_y{top+=1;}}
        }
        assert!(leaves>0&&top>0,"NATIVE_TREE_CANOPY_DIVERGENCE {label}");
        // Regenerate the actual same chunks in opposite order, never
        // inject stamp_tree or substitute synthetic geometry.
        for &cp in chunks.iter().rev(){
            let again=generate_chunk(seed,cp);
            assert_eq!(again.blocks(),native.get(&cp).unwrap().blocks(),"NATIVE_TREE_ORDER_DIVERGENCE {label} cp={cp:?}");
        }
        println!("NATIVE_TREE_GEOMETRY_OK {label} anchor=({x},{base},{z}) species={species:?} trunk={}x{} logs={} support={} leaves={leaves}/{} top={top} chunks={} reverse_exact=1",
            shape.trunk_width,shape.trunk_height,shape.logs.len(),shape.trunk_width*shape.trunk_width,shape.leaves.len(),chunks.len());
    }

    let(seed,x,z)=(0u64,966,-814);
    let cp=ChunkPos::from_world(x,z);
    let terrain=terrain_height(seed,x,z);
    let climate=climate_at_height(seed,x,z,terrain);
    let roll=hash2(seed^0x7EEE,x,z);
    let giant=hash2(seed^0x61A37,x,z);
    let shape_roll=hash2(seed^0xBEEF,x,z);
    let river=river_at(seed,x,z);
    let candidate=tree_candidate(seed,x,z);let selected=is_tree_at(seed,x,z);
    let species=admitted(seed,cp,x,z);
    assert_eq!((roll,giant,shape_roll),(3056895921586216086,9699076322620192060,17827271026319155048));
    println!("NATIVE_TREE_OLD_GATES anchor=({x},132,{z}) cp={cp:?} ground={terrain} biome={:?} roll18={} roll26={} giant4={} shape27={} slope={} temp={} water_channel={} candidate={candidate:?} selected={selected:?} species={species:?} exclusions={:?}",
        crate::biome::biome_at(seed,x,z),roll%18,roll%26,giant%4,16+shape_roll%13,
        base_slope(seed,x,z),climate.temperature,river.is_some_and(|r|r.in_channel()),exclusions(seed,cp,x,z));
    let priority=hash2(seed^0x59AC,x,z);
    for dz in -1..=1 {for dx in -1..=1 {
        if dx==0&&dz==0{continue;}
        let(nx,nz)=(x+dx,z+dz);let np=hash2(seed^0x59AC,nx,nz);
        let nr=hash2(seed^0x7EEE,nx,nz);
        if (np<priority||(np==priority&&(nx,nz)<(x,z)))&&TREE_ROLL_GATES.iter().any(|&g|nr%g==0){
            println!("NATIVE_TREE_OLD_NEIGHBOR x={nx} z={nz} priority={np} candidate={:?}",tree_candidate(seed,nx,nz));
        }
    }}
    for (dx,dz) in [(0,0),(1,0),(0,1),(1,1)]{
        let(px,pz)=(x+dx,z+dz);
        println!("NATIVE_TREE_OLD_ROOT x={px} z={pz} height={} same_biome={} exclusions={:?}",
            terrain_height(seed,px,pz),same_biome(seed,px,pz,Biome::Jungle),exclusions(seed,cp,px,pz));
    }
    let chunk=generate_chunk(seed,cp);
    let at=|dx:i32,y:i32,dz:i32|chunk.get((x+dx).rem_euclid(16),y,(z+dz).rem_euclid(16));
    let old_exact=(0..2).all(|dx|(0..2).all(|dz|
        (132..159).all(|y|at(dx,y,dz)==JUNGLE_LOG)&&at(dx,159,dz)!=JUNGLE_LOG));
    for(dx,dz)in[(0,0),(1,0),(0,1),(1,1)]{
        let lo=131.min(terrain-2).max(0);let hi=161.max(terrain+31).min(WORLD_HEIGHT-1);
        let profile:Vec<_>=(lo..=hi).map(|y|(y,at(dx,y,dz).0)).collect();
        println!("NATIVE_TREE_OLD_PROFILE dx={dx} dz={dz} cells={profile:?}");
    }
    assert!(!old_exact,"Inherited old anchor failure did not reproduce in unit context");
    match species {
        Some(s)=>{
            verify_native(seed,x,z,s,"old-root-native");
            assert!(s!=TreeSpecies::GiantJungle||terrain+1!=132,
                "Old giant still admitted at original height, inherited failure cannot be stale");
            println!("NATIVE_TREE_OLD_CLASSIFICATION source_admitted=1 current_base={} species={s:?} old_fixed_profile_obsolete=1",terrain+1);
        },
        None=>{
            // This proves absence of the old intended giant, not that no
            // other nearby tree could occupy a cell. An unexplained
            // aligned trunk at its expected live base remains a blocker.
            assert_ne!(at(0,terrain+1,0),JUNGLE_LOG,
                "NATIVE_TREE_OLD_REJECTED_BUT_ANCHORED_LOG_PRESENT");
            println!("NATIVE_TREE_OLD_CLASSIFICATION source_admitted=0 current_base={} intended_anchor_log_absent=1",terrain+1);
        }
    }

    // Bounded deterministic scan around the old jungle chunk.
    // Candidate selection is complete *before* any generated cells
    // are inspected; no replacement by geometry-selected passing case.
    let mut interior=None;let mut seam_x=None;let mut seam_z=None;
    let mut inspected=0usize;let mut gates=0usize;
    'search:for radius in 0..=16i32{
        for cz in -radius..=radius {for cx in -radius..=radius{
            if cx.abs().max(cz.abs())!=radius {continue;}
            let p=cp.offset(cx,cz);let(ox,oz)=p.origin();
            for lz in 0..16{for lx in 0..16{
                let(wx,wz)=(ox+lx,oz+lz);
                if hash2(seed^0x7EEE,wx,wz)%18!=0||hash2(seed^0x61A37,wx,wz)%4!=0{continue;}
                inspected+=1;
                if !matches!(is_tree_at(seed,wx,wz),Some((Biome::Jungle,JUNGLE_LOG,_))){continue;}
                let touched=root_chunks(wx,wz);
                let native:Vec<_>=touched.iter().map(|&c|(c,admitted(seed,c,wx,wz))).collect();
                let giant_count=native.iter().filter(|(_,s)|*s==Some(TreeSpecies::GiantJungle)).count();
                if giant_count==0 {continue;}
                if giant_count!=native.len(){
                    println!("NATIVE_TREE_SEAM_SOURCE_DIVERGENCE anchor=({wx},{wz}) authority={native:?}");
                    verify_native(seed,wx,wz,TreeSpecies::GiantJungle,"source-split-seam");
                    panic!("Native trunk admission differs across actual root chunks");
                }
                gates+=1;
                if lx!=15&&lz!=15&&interior.is_none(){interior=Some((wx,wz));}
                if lx==15&&seam_x.is_none(){seam_x=Some((wx,wz));}
                if lz==15&&seam_z.is_none(){seam_z=Some((wx,wz));}
                if interior.is_some()&&seam_x.is_some()&&seam_z.is_some(){break 'search;}
            }}
        }}
    }
    println!("NATIVE_TREE_SCAN_SELECTION inspected={inspected} accepted_giant={gates} interior={interior:?} seam_x={seam_x:?} seam_z={seam_z:?}");
    let i=interior.expect("no source-admitted interior giant in bounded scan");
    let sx=seam_x.expect("no source-admitted x seam giant in bounded scan");
    let sz=seam_z.expect("no source-admitted z seam giant in bounded scan");
    for(label,(wx,wz))in [("interior",i),("seam-x",sx),("seam-z",sz)]{
        verify_native(seed,wx,wz,TreeSpecies::GiantJungle,label);
    }
    println!("NATIVE_TREE_ANCHOR_DIAGNOSTIC_OK old_reproduced=1 native_interior=1 native_seam_x=1 native_seam_z=1 no_runtime_change=1");
}
