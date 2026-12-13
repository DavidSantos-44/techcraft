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
    BlockId, BlockRegistry, BEDROCK, COAL_ORE, COPPER_ORE, CRIMSON_LEAVES, CRIMSON_STEM,
    DEEPSLATE, DIAMOND_ORE, DIRT, GLOWSTONE, GOLD_ORE, GRASS, GRAVEL, INFERNAL_FUNGUS,
    IRON_ORE, LAPIS_ORE, LAVA, LEAVES, LOG, MAGMA, NETHERRACK, QUARTZ_ORE, REDSTONE_ORE,
    SAND, SOUL_SAND, STONE, SUGAR_CANE, WATER, CHORUS_FLOWER, CHORUS_STEM, END_CRYSTAL,
    CHEST, OBSIDIAN, VOID_STONE,
    ACACIA_LEAVES, ACACIA_LOG, CACTUS, DEAD_BUSH, FLOWER, ICE, JUNGLE_LEAVES,
    JUNGLE_LOG, MOSSY_COBBLESTONE, SANDSTONE, SNOW_BLOCK, SNOW_LAYER, SPRUCE_LEAVES,
    SPRUCE_LOG, TALL_GRASS, WATER_FALLING, NETHER_WART_3,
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
    const ORES: &[(BlockId, BlockId, i32, i32, i32, f32)] = &[
        (COAL_ORE, DEEPSLATE_COAL_ORE, 20, 228, 200, 0.050),
        (COPPER_ORE, DEEPSLATE_COPPER_ORE, 48, 176, 112, 0.034),
        (IRON_ORE, DEEPSLATE_IRON_ORE, 0, 240, 80, 0.042),
        (GOLD_ORE, DEEPSLATE_GOLD_ORE, 0, 96, 48, 0.020),
        (LAPIS_ORE, DEEPSLATE_LAPIS_ORE, 0, 128, 64, 0.014),
        (REDSTONE_ORE, DEEPSLATE_REDSTONE_ORE, 0, 79, 8, 0.034),
        (DIAMOND_ORE, DEEPSLATE_DIAMOND_ORE, 0, 80, 4, 0.016),
    ];
    let deepslate = y < DEEPSLATE_Y - 8
        || (y < DEEPSLATE_Y + 8
            && rand3(seed ^ 0xDEE9, wx, y, wz)
                < (DEEPSLATE_Y + 8 - y) as f32 / 16.0);
    let (cx, cy, cz) = (wx.div_euclid(2), y.div_euclid(2), wz.div_euclid(2));
    // Esmeralda: veio de 1 bloco, só onde a montanha sobe de verdade.
    if weirdness > 0.45
        && surface >= SEA_LEVEL + 34
        && (48..=240).contains(&y)
        && rand3(seed ^ 0xE9E2, wx, y, wz) < 0.0016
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

fn is_tree_at(seed: u64, x: i32, z: i32) -> Option<(Biome, BlockId, BlockId)> {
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
    if base_slope(seed, x, z) > 0.85 {
        return None;
    }
    Some((biome, log, leaves))
}

/// A coluna vizinha é do mesmo bioma? Galho (tronco lateral de
/// carvalho/acácia) só nasce dentro do bioma da árvore: copa pode
/// cruzar a fronteira, tronco não — senão tronco de uma espécie
/// aparece plantado no bioma vizinho (feedback 2026-12-12).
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

/// Copa em camadas (raio por camada, de baixo para cima) centrada no
/// tronco, cantos falhados por hash — forma muda por espécie.
fn canopy(
    chunk: &mut Chunk,
    ox: i32,
    oz: i32,
    seed: u64,
    wx: i32,
    wz: i32,
    base_y: i32,
    layers: &[i32],
    leaves: BlockId,
) {
    // Copa volumosa e arredondada (não placa quadrada): cada camada é
    // um disco com borda irregular por hash da célula, cantos cortados
    // e folhas pendentes sob a borda da camada inferior.
    for (i, &r) in layers.iter().enumerate() {
        for dx in -r..=r {
            for dz in -r..=r {
                let d2 = dx * dx + dz * dz;
                let h = hash2(seed ^ 0xF01A ^ (i as u64) << 8, wx + dx, wz + dz);
                // Disco: aceita dentro do raio, com ±1 de irregularidade
                // na borda para a silhueta não ser um círculo perfeito.
                let limit = r * r + (h % 3) as i32 - 1;
                if d2 > limit.max(0) {
                    continue;
                }
                put(chunk, ox, oz, wx + dx, base_y + i as i32, wz + dz, leaves);
                // Folha pendente: sob a borda da primeira camada, alguns
                // blocos descem um nível (copa com volume, não laje).
                if i == 0 && r >= 2 && d2 >= r * r - 2 && h % 3 == 0 {
                    put(chunk, ox, oz, wx + dx, base_y - 1, wz + dz, leaves);
                }
            }
        }
    }
}

pub fn generate_chunk(seed: u64, pos: ChunkPos) -> Chunk {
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
            // Lençol freático: caverna abaixo dele alaga (aquífero);
            // perto de rio/lago o lençol acompanha o nível da água.
            let water_table = match river {
                Some(info) => (info.level as i32 - 5).min(SEA_LEVEL - 6),
                None => SEA_LEVEL - 36
                    + (fbm(seed ^ 0xA901, wx as f32 / 160.0, wz as f32 / 160.0) * 18.0)
                        as i32,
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
                    if y <= 9 {
                        // Lago de lava no fundo do mundo.
                        chunk.set(lx, y, lz, LAVA);
                    } else if y <= water_table {
                        // Aquífero: caverna alagada abaixo do lençol.
                        chunk.set(lx, y, lz, WATER);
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
            let water_top = match river {
                Some(info) if info.in_channel() => {
                    (info.level.floor() as i32).max(SEA_LEVEL.min(h))
                }
                _ => SEA_LEVEL,
            };
            for y in (h + 1)..=water_top {
                if y <= SEA_LEVEL || in_channel {
                    chunk.set(lx, y, lz, WATER);
                }
            }
            // Cachoeira: coluna de água caindo no degrau do curso.
            if let Some(info) = river {
                if info.fall && info.distance <= info.width * 0.5 {
                    let top = (info.level + 4.0).floor() as i32;
                    for y in (h + 1)..=top {
                        if Chunk::in_bounds(lx, y, lz)
                            && chunk.get(lx, y, lz).is_air()
                        {
                            chunk.set(lx, y, lz, WATER_FALLING);
                        }
                    }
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
                } else if h < SEA_LEVEL && hash2(seed ^ 0x1CE0, wx, wz) % 4 != 0 {
                    chunk.set(lx, SEA_LEVEL, lz, ICE);
                }
            }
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

    // Árvores por bioma: varre com margem de 2 para a copa cruzar a
    // borda do chunk. Dentro de vila/estrutura não nasce árvore (copa
    // sobre telhado/caminho ficaria flutuando).
    for wz in (oz - 2)..(oz + CHUNK_SIZE + 2) {
        for wx in (ox - 2)..(ox + CHUNK_SIZE + 2) {
            let Some((biome, log, leaves)) = is_tree_at(seed, wx, wz) else {
                continue;
            };
            if near_village(wx, wz) || near_structure(wx, wz) {
                continue;
            }
            let ground = terrain_height(seed, wx, wz);
            let roll = hash2(seed ^ 0xBEEF, wx, wz);
            match biome {
                // Pinheiro: tronco alto, copa em cone.
                Biome::SnowyTaiga | Biome::Mountains => {
                    let trunk_top = ground + 6 + (roll % 3) as i32;
                    for y in (ground + 1)..=trunk_top {
                        put(&mut chunk, ox, oz, wx, y, wz, log);
                    }
                    canopy(&mut chunk, ox, oz, seed, wx, wz, ground + 3, &[2, 2, 1, 1, 1, 0], leaves);
                }
                // Selva: tronco bem alto, copa larga e cheia no topo
                // (4 camadas; raio continua 2 para a margem de
                // varredura cobrir a copa sem costura de chunk).
                Biome::Jungle => {
                    let trunk_top = ground + 8 + (roll % 4) as i32;
                    for y in (ground + 1)..=trunk_top {
                        put(&mut chunk, ox, oz, wx, y, wz, log);
                    }
                    canopy(&mut chunk, ox, oz, seed, wx, wz, trunk_top - 2, &[2, 2, 2, 1], leaves);
                }
                // Acácia: tronco curto com galho inclinado e copa chata.
                Biome::Savanna => {
                    let trunk_top = ground + 4 + (roll % 2) as i32;
                    for y in (ground + 1)..=trunk_top {
                        put(&mut chunk, ox, oz, wx, y, wz, log);
                    }
                    let dir = [(1, 0), (-1, 0), (0, 1), (0, -1)][(roll % 4) as usize];
                    // Galho inclinado sem sair da savana (tronco de
                    // acácia em coluna de outro bioma, não).
                    if same_biome(seed, wx + dir.0, wz + dir.1, biome) {
                        put(&mut chunk, ox, oz, wx + dir.0, trunk_top + 1, wz + dir.1, log);
                        if same_biome(seed, wx + dir.0 * 2, wz + dir.1 * 2, biome) {
                            put(&mut chunk, ox, oz, wx + dir.0 * 2, trunk_top + 2, wz + dir.1 * 2, log);
                        }
                    }
                    canopy(&mut chunk, ox, oz, seed, wx, wz, trunk_top + 1, &[2, 1], leaves);
                }
                // Carvalho (planície/floresta): tronco de 4-6, galhos
                // curtos e copa alta e volumosa (4 camadas).
                _ => {
                    let trunk_top = ground + 4 + (roll % 3) as i32;
                    for y in (ground + 1)..=trunk_top {
                        put(&mut chunk, ox, oz, wx, y, wz, log);
                    }
                    // Galhos: 1-2 troncos laterais sob a copa, sem
                    // cruzar para coluna de outro bioma.
                    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                    let d1 = dirs[(roll % 4) as usize];
                    if same_biome(seed, wx + d1.0, wz + d1.1, biome) {
                        put(&mut chunk, ox, oz, wx + d1.0, trunk_top - 1, wz + d1.1, log);
                    }
                    if roll % 2 == 0 {
                        let d2 = dirs[((roll >> 3) % 4) as usize];
                        if same_biome(seed, wx + d2.0, wz + d2.1, biome) {
                            put(&mut chunk, ox, oz, wx + d2.0, trunk_top, wz + d2.1, log);
                        }
                    }
                    canopy(&mut chunk, ox, oz, seed, wx, wz, trunk_top - 1, &[2, 2, 2, 1], leaves);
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
                Biome::Plains | Biome::Forest | Biome::Jungle | Biome::Savanna | Biome::Mountains => {
                    if chunk.get(lx, h, lz) != GRASS {
                        continue;
                    }
                    let grass_density = match biome {
                        Biome::Forest => 9,
                        Biome::Jungle => 7,
                        Biome::Savanna => 16,
                        Biome::Mountains => 30,
                        _ => 13,
                    };
                    if roll % 70 == 0 && biome != Biome::Savanna {
                        chunk.set(lx, h + 1, lz, FLOWER);
                    } else if roll % grass_density == 0 {
                        chunk.set(lx, h + 1, lz, TALL_GRASS);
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
fn final_island_column(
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
    let mut chunk = Chunk::new(pos);
    let (ox, oz) = pos.origin();
    let outer = crate::endgame::outer_islands(seed);
    let pillars = crate::endgame::crystal_pillars();

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let (wx, wz) = (ox + lx, oz + lz);
            // Ilha central primeiro; externa só onde a central não está.
            let mut column = final_island_column(
                seed,
                wx,
                wz,
                0,
                0,
                crate::endgame::FINAL_ISLAND_TOP_Y,
                crate::endgame::FINAL_ISLAND_RADIUS,
            );
            let mut outer_top: Option<i32> = None;
            if column.is_none() {
                for (cx, cz, top, radius) in outer {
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
            for (px, pz, pillar_top) in pillars {
                let dx = wx - px;
                let dz = wz - pz;
                if dx * dx + dz * dz <= 5 {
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
    for (cx, cz, top, _radius) in outer {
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
