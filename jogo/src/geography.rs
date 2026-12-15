//! Geografia fiel à realidade (direção permanente do David, v8).
//!
//! O relevo não é "ruído com altura": continentalidade decide oceano,
//! plataforma continental, planície costeira e interior por uma spline;
//! erosão decide se o relevo é jovem/íngreme ou velho/suave; o campo de
//! cristas (`weirdness`) forma cadeias de montanhas contínuas com vales
//! entre elas. Sobre esse relevo corre a hidrografia de verdade: rios
//! nascem em terra alta e úmida, descem por gradiente com meandros na
//! planície, recebem afluentes (a vazão soma rio abaixo), viram
//! cachoeira onde o terreno quebra, formam lago em depressão com saída
//! pelo ponto mais baixo da borda, e deságuam no mar com delta ou
//! estuário. A água nunca sobe: o nível de cada rio é monotônico
//! decrescente da nascente à foz — há teste disso.
//!
//! Determinismo: tudo é função pura de (seed, posição). Os traçados de
//! rio são cacheados por célula de bacia (256×256) e por tile de
//! consulta (64×64) num cache global limitado; cache frio e quente
//! produzem exatamente o mesmo terreno (teste), o cache só evita
//! retraçar a mesma bacia a cada chunk vizinho.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::biome::{continentalness_at, erosion_at, weirdness_at, Biome};

/// Nível do mar em Y interno (exibido 63 = 127 − 64).
pub const SEA_LEVEL: i32 = 127;
/// Y interno onde começa a ardósia profunda (exibido 0).
pub const DEEPSLATE_Y: i32 = 64;

fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(seed: u64, x: f32, z: f32) -> f32 {
    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
    let (u, v) = (smooth(x - xi as f32), smooth(z - zi as f32));
    let corner = |dx: i32, dz: i32| unit(hash2(seed, xi + dx, zi + dz));
    let (a, b, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(seed: u64, x: f32, z: f32, octaves: usize) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for octave in 0..octaves {
        sum += amp * value_noise(seed + octave as u64 * 101, x * freq, z * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Spline continental: oceano profundo → plataforma continental →
/// costa → planície costeira → interior alto. É a curva que faz praia
/// ser onde a altura cruza o mar, e não um bioma pintado.
fn continental_spline(c: f32) -> f32 {
    const POINTS: [(f32, f32); 8] = [
        (0.00, -48.0),
        (0.22, -36.0),
        (0.40, -16.0),
        (0.48, -4.0),
        (0.54, 2.0),
        (0.66, 8.0),
        (0.82, 15.0),
        (1.00, 24.0),
    ];
    for pair in POINTS.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if c <= x1 {
            let t = smoothstep(x0, x1, c);
            return lerp(y0, y1, t);
        }
    }
    24.0
}

/// Altura do relevo SEM rios escavados (a superfície que a hidrografia
/// lê para traçar os cursos). Y interno, contínuo.
pub fn base_height(seed: u64, x: i32, z: i32) -> f32 {
    let continental = continentalness_at(seed, x, z);
    let erosion = erosion_at(seed, x, z);
    let weirdness = weirdness_at(seed, x, z);
    let land = smoothstep(0.46, 0.60, continental);

    let mut h = SEA_LEVEL as f32 + continental_spline(continental);

    // Colinas: amplitude cai com a erosão (relevo velho é suave) e é
    // amortecida no oceano para o fundo não virar montanha submersa.
    let hills = fbm(seed ^ 0x4111, x as f32 / 190.0, z as f32 / 190.0, 4) - 0.5;
    h += hills * lerp(36.0, 13.0, erosion) * (0.25 + 0.75 * land);
    // Detalhe local (encosta, barranco pequeno, duna no fundo do mar).
    let detail = fbm(seed ^ 0xDE7A, x as f32 / 34.0, z as f32 / 34.0, 3) - 0.5;
    h += detail * lerp(8.0, 3.5, erosion) * (0.4 + 0.6 * land);

    // Cordilheira: o eixo da crista sobe muito, as encostas descem
    // para vales. Erosão alta rebaixa a cadeia (montanha velha).
    if weirdness > 0.0 && land > 0.0 {
        let ridge_detail =
            1.0 - (2.0 * fbm(seed ^ 0x21D6, x as f32 / 95.0, z as f32 / 95.0, 3) - 1.0).abs();
        let chain = weirdness.powf(1.25) * lerp(64.0, 34.0, erosion);
        h += land * (chain + weirdness * ridge_detail * 16.0);
    }

    // Planalto erodido no interior: erosão alta + continente alto
    // achata o topo em patamares suaves (chapada), sem degrau duro.
    let plateau = smoothstep(0.68, 0.92, erosion) * smoothstep(0.66, 0.9, continental);
    if plateau > 0.0 && h > SEA_LEVEL as f32 + 10.0 {
        let target = SEA_LEVEL as f32 + 16.0 + (h - SEA_LEVEL as f32 - 16.0) * 0.45;
        h = lerp(h, target, plateau * 0.7);
    }

    // Teto suave: pico máximo por volta do Y exibido 150, sem cortar
    // a montanha com uma mesa.
    if h > 206.0 {
        h = 206.0 + (h - 206.0) * 0.35;
    }
    h.clamp(16.0, 224.0)
}

/// Inclinação local do relevo base (diferença máxima para os vizinhos
/// a 4 blocos): encosta íngreme expõe rocha e não segura árvore.
pub fn base_slope(seed: u64, x: i32, z: i32) -> f32 {
    let h = base_height(seed, x, z);
    let mut slope = 0.0f32;
    for (dx, dz) in [(4, 0), (-4, 0), (0, 4), (0, -4)] {
        slope = slope.max((base_height(seed, x + dx, z + dz) - h).abs() / 4.0);
    }
    slope
}

// ---------------------------------------------------------------------
// Hidrografia: traçado de rios por bacia
// ---------------------------------------------------------------------

/// Célula de bacia: cada uma pode ter até duas nascentes.
const BASIN_CELL: i32 = 256;
/// Tile de consulta do cache de segmentos.
const RIVER_TILE: i32 = 64;
/// Passo do traçado (blocos entre pontos do curso).
const TRACE_STEP: f32 = 7.0;
const TRACE_MAX_STEPS: usize = 280;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    /// Nível da água neste ponto (Y interno, monotônico decrescente).
    pub level: f32,
    /// Vazão acumulada (cresce rio abaixo e com afluentes).
    pub flow: f32,
    /// O trecho que chega aqui é uma cachoeira (queda brusca).
    pub fall: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiverMouth {
    /// Deságua no mar (com delta/estuário conforme vazão e declive).
    Sea,
    /// Termina em lago sem saída (bacia endorreica).
    EndorheicLake,
    /// Junta-se a outro rio (afluente).
    Tributary,
    /// Nascente fraca que seca no caminho (rio intermitente de área
    /// seca): o leito existe, a água some rio abaixo.
    Dry,
}

#[derive(Clone, Debug)]
pub struct RiverPath {
    /// Identidade determinística: (célula x, célula z, índice).
    pub id: (i32, i32, u8),
    pub points: Vec<RiverPoint>,
    pub mouth: RiverMouth,
    /// Lago no caminho: (centro x, centro z, raio, nível).
    pub lakes: Vec<(f32, f32, f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    ax: f32,
    az: f32,
    bx: f32,
    bz: f32,
    level_a: f32,
    level_b: f32,
    flow: f32,
    fall: bool,
    /// Distributário de delta (canal secundário na foz).
    delta: bool,
}

#[derive(Clone, Debug, Default)]
struct RiverTile {
    segments: Vec<Segment>,
    lakes: Vec<(f32, f32, f32, f32)>,
    /// Indice espacial: celula de 16 blocos -> segmentos que podem
    /// influenciar uma coluna nela (bbox + margem de influencia).
    /// Sem ele, cada coluna varria todos os segmentos do tile.
    buckets: HashMap<(i32, i32), Vec<u32>>,
}

/// Informação de rio/lago numa coluna, para geração e testes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverInfo {
    /// Distância ao eixo do canal (ou ao centro do lago).
    pub distance: f32,
    /// Largura do canal (diâmetro) ou do lago.
    pub width: f32,
    /// Nível da água (Y interno).
    pub level: f32,
    pub flow: f32,
    pub fall: bool,
    pub lake: bool,
    pub delta: bool,
    /// Trecho vencedor, da nascente para a foz. Lago não tem corrente.
    downstream: [f32; 2],
}

impl RiverInfo {
    /// Direção do escoamento no canal (X, Z). Margens e trechos no
    /// nível do mar não recebem corrente visual de rio.
    pub fn current_direction(&self) -> Option<[f32; 2]> {
        let [dx, dz] = self.downstream;
        (!self.lake
            && self.level.floor() > SEA_LEVEL as f32
            && self.in_channel()
            && (dx != 0.0 || dz != 0.0))
            .then_some([dx, dz])
    }

    /// Profundidade do canal abaixo do nível da água.
    pub fn depth(&self) -> f32 {
        if self.lake {
            2.5 + self.flow.sqrt()
        } else {
            // D ~ Q^0,35 (geometria hidraulica empirica, escala
            // comprimida do voxel): rio maior, canal mais fundo.
            (1.35 * self.flow.powf(0.35)).clamp(1.7, 4.2)
        }
    }
    /// Está dentro do canal (água), não só na margem? No lago o
    /// anel externo de 2 blocos é praia: o leito ali sobe até o
    /// nível (ver carved_by), então a coluna nasce seca — chamar
    /// isso de água fazia bioma LAGO sobre cascalho seco e quebrava
    /// a garantia "canal tem água no nível do curso".
    pub fn in_channel(&self) -> bool {
        if self.lake {
            self.distance <= self.width * 0.5 - 2.0
        } else {
            self.distance <= self.width * 0.5
        }
    }
}

type PathCache = HashMap<(u64, i32, i32), (Arc<Vec<RiverPath>>, u64)>;
type TileCache = HashMap<(u64, i32, i32), (Arc<RiverTile>, u64)>;

/// Relógio lógico do LRU (uso mais recente = tick maior).
fn cache_tick() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TICK: AtomicU64 = AtomicU64::new(1);
    TICK.fetch_add(1, Ordering::Relaxed)
}

/// Evicção LRU: quando passa do teto, sai o quarto menos usado
/// recentemente (não limpa tudo: região quente continua cacheada).
fn evict_lru<K: Copy + Eq + std::hash::Hash, V>(
    cache: &mut HashMap<K, (V, u64)>,
    cap: usize,
) {
    if cache.len() <= cap {
        return;
    }
    let mut by_age: Vec<(u64, K)> = cache.iter().map(|(k, (_, t))| (*t, *k)).collect();
    by_age.sort_unstable_by_key(|(t, _)| *t);
    for (_, key) in by_age.into_iter().take(cap / 4 + 1) {
        cache.remove(&key);
    }
}

fn path_cache() -> &'static Mutex<PathCache> {
    static CACHE: OnceLock<Mutex<PathCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn tile_cache() -> &'static Mutex<TileCache> {
    static CACHE: OnceLock<Mutex<TileCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Esvazia os caches de hidrografia (teste frio=quente e troca de
/// mundo). O terreno gerado não muda: só força retraçar.
pub fn clear_river_cache() {
    path_cache().lock().unwrap().clear();
    tile_cache().lock().unwrap().clear();
}

/// Nascentes de uma célula de bacia: candidatos numa grade de 32
/// blocos, pontuados por altitude e umidade (rio nasce em terra alta
/// e úmida). Área seca/oceano pode não ter nascente — o rio que passa
/// ali vem da célula vizinha.
fn basin_sources(seed: u64, cell_x: i32, cell_z: i32) -> Vec<(i32, i32, f32)> {
    let mut candidates: Vec<(f32, i32, i32, f32)> = Vec::new();
    for gz in 0..8 {
        for gx in 0..8 {
            let jitter = hash2(seed ^ 0x5012, cell_x * 8 + gx, cell_z * 8 + gz);
            let x = cell_x * BASIN_CELL + gx * 32 + 8 + (jitter % 17) as i32;
            let z = cell_z * BASIN_CELL + gz * 32 + 8 + ((jitter >> 8) % 17) as i32;
            let h = base_height(seed, x, z);
            if h < SEA_LEVEL as f32 + 13.0 {
                continue;
            }
            let climate = crate::biome::climate_at_height(seed, x, z, h as i32);
            if climate.humidity < 0.36 || climate.continentalness < 0.52 {
                continue;
            }
            // Nascente boa: alta, úmida, e de preferência em encosta
            // (água brota onde o lençol encontra a superfície).
            let score = (h - SEA_LEVEL as f32) + climate.humidity * 46.0
                + climate.weirdness * 18.0;
            candidates.push((score, x, z, climate.humidity));
        }
    }
    candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(i32, i32, f32)> = Vec::new();
    for (_, x, z, humidity) in candidates {
        if out
            .iter()
            .all(|(ox, oz, _)| (x - ox).abs() + (z - oz).abs() > 110)
        {
            out.push((x, z, humidity));
            if out.len() >= 2 {
                break;
            }
        }
    }
    out
}

/// Traça um rio da nascente até o mar/lago/secando. Descida por
/// gradiente com inércia e meandro: na planície o curso serpenteia,
/// na encosta desce reto e rápido (e vira cachoeira no degrau).
fn trace_river(seed: u64, id: (i32, i32, u8), source: (i32, i32, f32)) -> RiverPath {
    let (sx, sz, humidity) = source;
    let start_h = base_height(seed, sx, sz);
    let mut level = start_h - 0.8;
    let mut flow = 0.55 + humidity * 0.9;
    let mut pos = (sx as f32, sz as f32);
    // Direção inicial: maior descida ao redor da nascente.
    let mut dir = (1.0f32, 0.0f32);
    let mut best = f32::MAX;
    for k in 0..16 {
        let angle = k as f32 / 16.0 * std::f32::consts::TAU;
        let (dx, dz) = (angle.cos(), angle.sin());
        let h = base_height(
            seed,
            (pos.0 + dx * TRACE_STEP * 2.0) as i32,
            (pos.1 + dz * TRACE_STEP * 2.0) as i32,
        );
        if h < best {
            best = h;
            dir = (dx, dz);
        }
    }
    let phase = unit(hash2(seed ^ 0x9EA7, id.0 * 3 + id.2 as i32, id.1)) * 40.0;
    let mut points = vec![RiverPoint {
        x: pos.0,
        z: pos.1,
        level,
        flow,
        fall: false,
    }];
    let mut lakes = Vec::new();
    let mut mouth = RiverMouth::Dry;
    let mut dry_steps = 0usize;

    for step in 0..TRACE_MAX_STEPS {
        let current_h = base_height(seed, pos.0 as i32, pos.1 as i32);
        if current_h <= SEA_LEVEL as f32 + 0.4 {
            // Foz: o nível assenta no mar, sem nunca subir de volta
            // se o degrau final já desceu abaixo dele.
            points.push(RiverPoint {
                x: pos.0 + dir.0 * TRACE_STEP,
                z: pos.1 + dir.1 * TRACE_STEP,
                level: level.min(SEA_LEVEL as f32),
                flow,
                fall: false,
            });
            mouth = RiverMouth::Sea;
            break;
        }
        // Escolhe o rumo: leque de direções ao redor do rumo atual,
        // premiando descida, punindo curva fechada; o meandro entra
        // como viés lateral que cresce quando o declive é pequeno.
        let slope = ((level - current_h).abs() + 0.4).min(3.0);
        let meander = ((step as f32 * TRACE_STEP) / 26.0 + phase).sin()
            * 0.55
            * (1.0 - (slope / 3.0).min(1.0));
        let base_angle = dir.1.atan2(dir.0) + meander * 0.35;
        let mut chosen: Option<((f32, f32), (f32, f32), f32)> = None;
        for offset in [-1.05f32, -0.7, -0.38, -0.16, 0.0, 0.16, 0.38, 0.7, 1.05] {
            let angle = base_angle + offset;
            let (dx, dz) = (angle.cos(), angle.sin());
            let nx = pos.0 + dx * TRACE_STEP;
            let nz = pos.1 + dz * TRACE_STEP;
            let h = base_height(seed, nx as i32, nz as i32);
            let cost = h + offset.abs() * 2.2;
            if chosen.map(|(_, _, c)| cost < c).unwrap_or(true) {
                chosen = Some(((nx, nz), (dx, dz), cost));
            }
        }
        let (next, next_dir, _) = chosen.unwrap();
        let next_h = base_height(seed, next.0 as i32, next.1 as i32);

        if next_h > level + 1.6 && level > SEA_LEVEL as f32 + 2.0 {
            // Depressão: forma lago e procura a saída pelo ponto mais
            // baixo da borda (o emissário do lago).
            let radius = (13.0 + flow * 4.0).min(30.0);
            lakes.push((pos.0, pos.1, radius, level));
            let mut spill: Option<((f32, f32), f32)> = None;
            for ring in [1.15f32, 1.6, 2.2, 3.0] {
                for k in 0..28 {
                    let angle = k as f32 / 28.0 * std::f32::consts::TAU;
                    let px = pos.0 + angle.cos() * radius * ring;
                    let pz = pos.1 + angle.sin() * radius * ring;
                    let h = base_height(seed, px as i32, pz as i32);
                    if h < level - 0.4
                        && spill.map(|(_, sh)| h < sh).unwrap_or(true)
                    {
                        spill = Some(((px, pz), h));
                    }
                }
                if spill.is_some() {
                    break;
                }
            }
            match spill {
                Some((spill_pos, spill_h)) => {
                    let dx = spill_pos.0 - pos.0;
                    let dz = spill_pos.1 - pos.1;
                    let len = (dx * dx + dz * dz).sqrt().max(1.0);
                    dir = (dx / len, dz / len);
                    level = level.min(spill_h + 0.6);
                    pos = spill_pos;
                    flow += 0.35;
                    points.push(RiverPoint {
                        x: pos.0,
                        z: pos.1,
                        level,
                        flow,
                        fall: false,
                    });
                    continue;
                }
                None => {
                    mouth = RiverMouth::EndorheicLake;
                    break;
                }
            }
        }

        // Nível monotônico: acompanha o terreno descendo, nunca sobe.
        // Queda brusca de nível num passo = cachoeira.
        let target = next_h - 0.8;
        let new_level = level.min(target).min(level - 0.012);
        let fall = level - new_level > 3.4;
        level = level.min(new_level.max(SEA_LEVEL as f32));
        flow += 0.011 + humidity * 0.006;
        // Rio de área seca perde água rio abaixo (intermitente).
        if humidity < 0.44 && level > SEA_LEVEL as f32 + 16.0 {
            dry_steps += 1;
            if dry_steps > 90 {
                mouth = RiverMouth::Dry;
                points.push(RiverPoint {
                    x: next.0,
                    z: next.1,
                    level,
                    flow: flow * 0.4,
                    fall,
                });
                break;
            }
        }
        pos = next;
        dir = next_dir;
        points.push(RiverPoint {
            x: pos.0,
            z: pos.1,
            level,
            flow,
            fall,
        });
        if level <= SEA_LEVEL as f32 + 0.05 && next_h <= SEA_LEVEL as f32 + 2.5 {
            mouth = RiverMouth::Sea;
            break;
        }
    }

    RiverPath {
        id,
        points,
        mouth,
        lakes,
    }
}

/// Rios cujas nascentes estão numa célula de bacia (cacheado).
fn basin_paths(seed: u64, cell_x: i32, cell_z: i32) -> Arc<Vec<RiverPath>> {
    let key = (seed, cell_x, cell_z);
    {
        let mut cache = path_cache().lock().unwrap();
        if let Some((paths, tick)) = cache.get_mut(&key) {
            *tick = cache_tick();
            return paths.clone();
        }
    }
    let paths: Vec<RiverPath> = basin_sources(seed, cell_x, cell_z)
        .into_iter()
        .enumerate()
        .map(|(i, source)| trace_river(seed, (cell_x, cell_z, i as u8), source))
        .collect();
    let paths = Arc::new(paths);
    let mut cache = path_cache().lock().unwrap();
    evict_lru(&mut cache, 1024);
    cache.insert(key, (paths.clone(), cache_tick()));
    paths
}

/// Todos os rios que podem alcançar um tile: nascentes num raio de
/// 3 células de bacia (o traçado máximo é ~1.960 blocos, mas rio que
/// nasce a mais de 768 blocos e cruza o tile já virou rio grande de
/// outra bacia — o raio de 3 células cobre o que chega com vazão
/// relevante; ver limitação no relatório).
fn regional_paths(seed: u64, tile_x: i32, tile_z: i32) -> Vec<RiverPath> {
    let center_x = tile_x * RIVER_TILE + RIVER_TILE / 2;
    let center_z = tile_z * RIVER_TILE + RIVER_TILE / 2;
    let cell_x = center_x.div_euclid(BASIN_CELL);
    let cell_z = center_z.div_euclid(BASIN_CELL);
    let mut out = Vec::new();
    for dz in -3..=3 {
        for dx in -3..=3 {
            out.extend(basin_paths(seed, cell_x + dx, cell_z + dz).iter().cloned());
        }
    }
    out.sort_by_key(|p| p.id);
    out
}

/// Resolve afluentes entre os rios de uma região: rio que encosta
/// (<= 11 blocos) num rio anterior (ordem por id determinístico) de
/// nível menor ou igual termina ali e soma a vazão rio abaixo do
/// outro. Índice espacial em grade de 16 blocos mantém isto barato
/// mesmo com ~100 rios de até 280 pontos na região. Devolve
/// (truncamento por rio, bônus de vazão por ponto).
fn resolve_tributaries(paths: &[RiverPath]) -> (Vec<Option<usize>>, Vec<Vec<f32>>) {
    use std::collections::HashMap as Map;
    let mut truncate_at: Vec<Option<usize>> = vec![None; paths.len()];
    let mut flow_bonus: Vec<Vec<f32>> =
        paths.iter().map(|p| vec![0.0; p.points.len()]).collect();
    // Grade: célula -> (rio, ponto) dos rios já processados.
    let mut grid: Map<(i32, i32), Vec<(usize, usize)>> = Map::new();
    let cell_of = |x: f32, z: f32| ((x / 16.0).floor() as i32, (z / 16.0).floor() as i32);
    for i in 0..paths.len() {
        let mut merged: Option<(usize, usize, usize)> = None; // (ponto meu, rio outro, ponto outro)
        'points: for (pi, point) in paths[i].points.iter().enumerate().skip(4) {
            let (cx, cz) = cell_of(point.x, point.z);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(entries) = grid.get(&(cx + dx, cz + dz)) else {
                        continue;
                    };
                    for &(j, pj) in entries {
                        let other = paths[j].points[pj];
                        let ddx = point.x - other.x;
                        let ddz = point.z - other.z;
                        if ddx * ddx + ddz * ddz <= 121.0
                            && other.level <= point.level + 1.5
                        {
                            merged = Some((pi, j, pj));
                            break 'points;
                        }
                    }
                }
            }
        }
        if let Some((pi, j, pj)) = merged {
            truncate_at[i] = Some(pi + 1);
            let flow = paths[i].points[pi].flow;
            for bonus in flow_bonus[j].iter_mut().skip(pj) {
                *bonus += flow;
            }
        }
        // Registra os pontos válidos deste rio para os próximos.
        let end = truncate_at[i].unwrap_or(paths[i].points.len());
        if end > 4 {
            for (pi, point) in paths[i].points.iter().enumerate().take(end) {
                grid.entry(cell_of(point.x, point.z))
                    .or_default()
                    .push((i, pi));
            }
        }
    }
    (truncate_at, flow_bonus)
}

/// Quantos rios da região terminam como afluente de outro (teste/
/// prévia: bacia de verdade tem afluente somando vazão).
pub fn tributary_count_near(seed: u64, x: i32, z: i32) -> usize {
    let paths = regional_paths(seed, x.div_euclid(RIVER_TILE), z.div_euclid(RIVER_TILE));
    let (truncate_at, _) = resolve_tributaries(&paths);
    truncate_at.iter().filter(|t| t.is_some()).count()
}

/// Monta o tile: resolve afluentes (rio que encosta em outro mais
/// baixo termina ali e soma a vazão rio abaixo), gera distributários
/// de delta na foz e guarda só os segmentos que tocam o tile.
fn build_tile(seed: u64, tile_x: i32, tile_z: i32) -> RiverTile {
    let paths = regional_paths(seed, tile_x, tile_z);
    // Margem 56: a encosta do vale influencia ate ~48 alem do eixo
    // (ver terrain_height); segmento capaz de influenciar uma coluna
    // do tile precisa estar guardado nele.
    let (min_x, min_z) = (
        (tile_x * RIVER_TILE - 56) as f32,
        (tile_z * RIVER_TILE - 56) as f32,
    );
    let (max_x, max_z) = (
        ((tile_x + 1) * RIVER_TILE + 56) as f32,
        ((tile_z + 1) * RIVER_TILE + 56) as f32,
    );
    let touches = |x: f32, z: f32| x >= min_x && x <= max_x && z >= min_z && z <= max_z;
    // Retangulo do tile expandido pela influencia maxima de um
    // segmento (~48: meia largura + encosta do vale). Segmento longo
    // (emissario de lago, ate ~90) pode cruzar perto do tile com os
    // dois extremos fora da margem de 56: testar so os extremos
    // descartava o segmento neste tile e a escavacao sumia de um
    // lado da fronteira do tile -- parede reta alinhada a grade.
    let seg_touches = |ax: f32, az: f32, bx: f32, bz: f32| {
        ax.min(bx) <= (tile_x + 1) as f32 * RIVER_TILE as f32 + 48.0
            && ax.max(bx) >= tile_x as f32 * RIVER_TILE as f32 - 48.0
            && az.min(bz) <= (tile_z + 1) as f32 * RIVER_TILE as f32 + 48.0
            && az.max(bz) >= tile_z as f32 * RIVER_TILE as f32 - 48.0
    };

    let (truncate_at, flow_bonus) = resolve_tributaries(&paths);

    let mut tile = RiverTile::default();
    for (i, path) in paths.iter().enumerate() {
        let end = truncate_at[i].unwrap_or(path.points.len());
        for (x, z, radius, level) in &path.lakes {
            // Lago influencia ate raio+40 do centro (raio ate 30 =
            // 70), mais que a margem fixa de 56: com a margem fixa, o
            // tile vizinho nao guardava o lago e a margem escavada
            // terminava em parede vertical na fronteira do tile.
            let margin = radius + 40.0;
            if *x >= tile_x as f32 * RIVER_TILE as f32 - margin
                && *x <= (tile_x + 1) as f32 * RIVER_TILE as f32 + margin
                && *z >= tile_z as f32 * RIVER_TILE as f32 - margin
                && *z <= (tile_z + 1) as f32 * RIVER_TILE as f32 + margin
            {
                tile.lakes.push((*x, *z, *radius, *level));
            }
        }
        for w in 0..end.saturating_sub(1) {
            let a = path.points[w];
            let b = path.points[w + 1];
            if !seg_touches(a.x, a.z, b.x, b.z) {
                continue;
            }
            let flow = b.flow + flow_bonus[i][w + 1];
            tile.segments.push(Segment {
                ax: a.x,
                az: a.z,
                bx: b.x,
                bz: b.z,
                level_a: a.level,
                level_b: b.level,
                flow,
                fall: b.fall,
                delta: false,
            });
        }
        // Delta: foz no mar com vazão alta e declive baixo abre dois
        // distributários divergindo do canal principal.
        if path.mouth == RiverMouth::Sea && truncate_at[i].is_none() && end >= 6 {
            let mouth_point = path.points[end - 1];
            let upstream = path.points[end - 5];
            // Delta so em costa baixa com plataforma rasa e aporte
            // alto: foz em falesia/mar profundo vira estuario simples.
            if mouth_point.flow > 2.1
                && upstream.level - (SEA_LEVEL as f32) < 7.0
                && base_height(seed, mouth_point.x as i32, mouth_point.z as i32)
                    > SEA_LEVEL as f32 - 14.0
                && touches(mouth_point.x, mouth_point.z)
            {
                let dx = mouth_point.x - upstream.x;
                let dz = mouth_point.z - upstream.z;
                let len = (dx * dx + dz * dz).sqrt().max(1.0);
                let (ux, uz) = (dx / len, dz / len);
                let (px, pz) = (-uz, ux);
                for side in [-1.0f32, 1.0] {
                    tile.segments.push(Segment {
                        ax: upstream.x,
                        az: upstream.z,
                        bx: mouth_point.x + ux * 16.0 + px * side * 20.0,
                        bz: mouth_point.z + uz * 16.0 + pz * side * 20.0,
                        level_a: upstream.level,
                        level_b: SEA_LEVEL as f32,
                        flow: mouth_point.flow * 0.45,
                        fall: false,
                        delta: true,
                    });
                }
            }
        }
    }
    for (i, seg) in tile.segments.iter().enumerate() {
        let (x0, x1) = (seg.ax.min(seg.bx) - 52.0, seg.ax.max(seg.bx) + 52.0);
        let (z0, z1) = (seg.az.min(seg.bz) - 52.0, seg.az.max(seg.bz) + 52.0);
        for cz in (z0.div_euclid(16.0) as i32)..=(z1.div_euclid(16.0) as i32) {
            for cx in (x0.div_euclid(16.0) as i32)..=(x1.div_euclid(16.0) as i32) {
                tile.buckets.entry((cx, cz)).or_default().push(i as u32);
            }
        }
    }
    tile
}

fn river_tile(seed: u64, tile_x: i32, tile_z: i32) -> Arc<RiverTile> {
    let key = (seed, tile_x, tile_z);
    {
        let mut cache = tile_cache().lock().unwrap();
        if let Some((tile, tick)) = cache.get_mut(&key) {
            *tick = cache_tick();
            return tile.clone();
        }
    }
    let tile = Arc::new(build_tile(seed, tile_x, tile_z));
    let mut cache = tile_cache().lock().unwrap();
    evict_lru(&mut cache, 2048);
    cache.insert(key, (tile.clone(), cache_tick()));
    tile
}

fn segment_distance(px: f32, pz: f32, seg: &Segment) -> (f32, f32) {
    let dx = seg.bx - seg.ax;
    let dz = seg.bz - seg.az;
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        (((px - seg.ax) * dx + (pz - seg.az) * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = seg.ax + dx * t;
    let cz = seg.az + dz * t;
    (((px - cx).powi(2) + (pz - cz).powi(2)).sqrt(), t)
}

/// Rio/lago que influencia a coluna, se houver. Só o tile da coluna:
/// build_tile guarda todo segmento/lago cuja influência (segmento
/// ~48 do eixo, lago raio+40 do centro) alcança o tile, então quem
/// influencia a coluna está sempre no tile dela — sem parede na
/// fronteira do tile. Índice espacial por célula de 16 evita varrer
/// o tile inteiro por coluna.
pub fn river_at(seed: u64, x: i32, z: i32) -> Option<RiverInfo> {
    let tile = river_tile(seed, x.div_euclid(RIVER_TILE), z.div_euclid(RIVER_TILE));
    let mut best: Option<(f32, RiverInfo)> = None;
    let cell = (x.div_euclid(16), z.div_euclid(16));
    if let Some(indices) = tile.buckets.get(&cell) {
        for &i in indices {
            let seg = &tile.segments[i as usize];
            let (distance, t) = segment_distance(x as f32, z as f32, seg);
            let level = lerp(seg.level_a, seg.level_b, t);
            // Estuário: perto do mar o canal alarga (maré).
            let estuary = if level - (SEA_LEVEL as f32) < 2.5 { 1.55 } else { 1.0 };
            // W ~ 4,5·√Q (geometria hidráulica empírica; Q = vazão
            // acumulada de afluentes + precipitação ao longo do curso).
            let width = ((4.5 * seg.flow.sqrt()) * estuary).clamp(2.0, 15.0);
            if distance > width * 0.5 + 40.0 {
                continue;
            }
            let score = distance - width * 0.5;
            let info = RiverInfo {
                distance,
                width,
                level,
                flow: seg.flow,
                fall: seg.fall,
                lake: false,
                delta: seg.delta,
                downstream: [seg.bx - seg.ax, seg.bz - seg.az],
            };
            if best.map(|(s, _)| score < s).unwrap_or(true) {
                best = Some((score, info));
            }
        }
    }
    for (lx, lz, radius, level) in &tile.lakes {
        let distance = ((x as f32 - lx).powi(2) + (z as f32 - lz).powi(2)).sqrt();
        if distance > radius + 40.0 {
            continue;
        }
        let score = distance - radius;
        let info = RiverInfo {
            distance,
            width: radius * 2.0,
            level: *level,
            flow: 2.0,
            fall: false,
            lake: true,
            delta: false,
            downstream: [0.0; 2],
        };
        if best.map(|(s, _)| score < s).unwrap_or(true) {
            best = Some((score, info));
        }
    }
    best.map(|(_, info)| info)
}

/// Oito rumos no plano X/Z, no sentido +X,+Z,-X,-Z.
/// Código 0 significa água parada. Não usa atan2.
pub(crate) fn current_octant([x, z]: [f32; 2]) -> u8 {
    let (a, b) = (x.abs(), z.abs());
    if a.max(b) < 0.001 { return 0; }
    if b <= a * 0.414_213_56 { return if x >= 0.0 { 1 } else { 5 }; }
    if a <= b * 0.414_213_56 { return if z >= 0.0 { 3 } else { 7 }; }
    match (x >= 0.0, z >= 0.0) {
        (true, true) => 2,
        (false, true) => 4,
        (false, false) => 6,
        (true, false) => 8,
    }
}

/// Altura escavada por UM rio/lago sobre o relevo base. Funcao
/// continua da posicao: canal, varzea e encosta do vale/margem do
/// lago sobem de volta ao relevo base numa transicao proporcional
/// ao desnivel (antes a varzea terminava em parede vertical de ate
/// 15 blocos em 1 coluna -- o "buraco"/fenda das fotos do David).
fn carved_by(base: f32, info: &RiverInfo) -> f32 {
    let bed = info.level - info.depth();
    if info.lake {
        let radius = info.width * 0.5;
        let t = (info.distance / radius).clamp(0.0, 1.0);
        // Leito sobe ate o nivel na borda (praia), sem o degrau de
        // ~2 blocos que a tampa antiga (level-1.7) criava entre a
        // ultima coluna molhada e a margem. Perfil t^4 (era t^2):
        // com t^2 o leito ja estava no nivel a 89% do raio e um anel
        // largo do lago nascia seco (cascalho no nivel do curso,
        // bioma LAGO sem agua); t^4 mantem fundo plano e a subida
        // concentra no anel de praia de ~2 blocos.
        let lake_bed =
            info.level - info.depth() * (1.0 - t.powi(4)) - 0.6 * (1.0 - t);
        if info.distance <= radius {
            base.min(lake_bed)
        } else {
            let shore = base.min(info.level + 0.5);
            let rise = (base - shore).max(0.0);
            let blend_w = (rise * 1.6).clamp(8.0, 36.0);
            let blend = smoothstep(radius, radius + blend_w, info.distance);
            lerp(shore, base, blend)
        }
    } else if info.distance <= info.width * 0.5 {
        base.min(bed)
    } else {
        let edge = info.width * 0.5;
        let bank = edge + 5.0 + info.flow.sqrt() * 2.0;
        let floodplain_end = info.level + 0.8 + (bank - edge) * 0.16;
        if info.distance <= bank {
            let t = smoothstep(edge, bank, info.distance);
            let floodplain = info.level + 0.8 + (info.distance - edge) * 0.16;
            base.min(lerp(bed + 0.6, floodplain.max(bed + 0.6), t))
                .min(lerp(info.level + 0.4, base, t))
        } else {
            let valley_floor = base.min(floodplain_end);
            let rise = (base - valley_floor).max(0.0);
            // A transicao precisa terminar antes do corte de
            // influencia (edge+40 em terrain_height/river_at): com
            // blend de 36 num rio largo, a encosta ainda estava a
            // ~7% do desnivel no corte e a coluna seguinte saltava
            // de volta ao relevo base (ate ~3 blocos em garganta).
            let blend_w = (rise * 1.6)
                .clamp(8.0, 36.0)
                .min((40.0 - (bank - edge)).max(8.0));
            let t = smoothstep(bank, bank + blend_w, info.distance);
            lerp(valley_floor, base, t)
        }
    }
}

/// Altura final da superfície sólida (topo do bloco) na coluna, já
/// com o canal do rio/lago escavado e a várzea aplainada. É a altura
/// que geração, árvores, vilas e estruturas enxergam — uma só verdade.
///
/// Toma o MINIMO da escavacao de todos os rios/lagos que influenciam
/// a coluna, nao so o de menor score: onde dois trechos de niveis
/// muito diferentes competiam (montante/jusante de cachoeira, rio x
/// lago, dois rios), a troca do "vencedor" por score fazia a altura
/// saltar ate 16 blocos em 1 coluna. Minimo de funcoes continuas e
/// continuo, entao a parede some sem achatar o vale.
pub fn terrain_height(seed: u64, x: i32, z: i32) -> i32 {
    let base = base_height(seed, x, z);
    let tile = river_tile(seed, x.div_euclid(RIVER_TILE), z.div_euclid(RIVER_TILE));
    let mut carved = base;
    let cell = (x.div_euclid(16), z.div_euclid(16));
    if let Some(indices) = tile.buckets.get(&cell) {
        for &i in indices {
            let seg = &tile.segments[i as usize];
            let (distance, t) = segment_distance(x as f32, z as f32, seg);
            let level = lerp(seg.level_a, seg.level_b, t);
            let estuary = if level - (SEA_LEVEL as f32) < 2.5 { 1.55 } else { 1.0 };
            let width = ((4.5 * seg.flow.sqrt()) * estuary).clamp(2.0, 15.0);
            if distance > width * 0.5 + 40.0 {
                continue;
            }
            let info = RiverInfo {
                distance,
                width,
                level,
                flow: seg.flow,
                fall: seg.fall,
                lake: false,
                delta: seg.delta,
                downstream: [0.0; 2],
            };
            carved = carved.min(carved_by(base, &info));
        }
    }
    for (lx, lz, radius, level) in &tile.lakes {
        let distance = ((x as f32 - lx).powi(2) + (z as f32 - lz).powi(2)).sqrt();
        if distance > radius + 40.0 {
            continue;
        }
        let info = RiverInfo {
            distance,
            width: radius * 2.0,
            level: *level,
            flow: 2.0,
            fall: false,
            lake: true,
            delta: false,
            downstream: [0.0; 2],
        };
        carved = carved.min(carved_by(base, &info));
    }
    (carved.round() as i32).clamp(8, 232)
}

/// Corpo d'água doce na coluna (para o rótulo do bioma), se a coluna
/// está dentro do canal/lago e acima do fundo do oceano.
pub fn water_body_at(seed: u64, x: i32, z: i32) -> Option<Biome> {
    let info = river_at(seed, x, z)?;
    if !info.in_channel() {
        return None;
    }
    if info.lake {
        return Some(Biome::Lake);
    }
    // Canal de delta em mar raso ainda é rio; em oceano fundo, não.
    if base_height(seed, x, z) < SEA_LEVEL as f32 - 9.0 {
        return None;
    }
    Some(Biome::River)
}

/// Rios traçados que alcançam a região (prévia/teste): caminhos
/// completos com nascente, curso e foz, para conferir a bacia.
pub fn rivers_near(seed: u64, x: i32, z: i32) -> Vec<RiverPath> {
    regional_paths(
        seed,
        x.div_euclid(RIVER_TILE),
        z.div_euclid(RIVER_TILE),
    )
}

/// Ponto de spawn seguro perto da origem: procura em anéis a coluna
/// de terra firme baixa, suave, fora de rio/lago e de montanha —
/// como o jogo clássico procura spawn, em vez de deformar o terreno.
pub fn find_spawn(seed: u64) -> (i32, i32) {
    let mut best: Option<(f32, i32, i32)> = None;
    for ring in 0..40 {
        let radius = ring * 16;
        for step in 0..(ring * 8).max(1) {
            let angle = step as f32 / (ring * 8).max(1) as f32 * std::f32::consts::TAU;
            let x = 8 + (angle.cos() * radius as f32) as i32;
            let z = 8 + (angle.sin() * radius as f32) as i32;
            let h = terrain_height(seed, x, z);
            if !(SEA_LEVEL + 2..=SEA_LEVEL + 22).contains(&h) {
                continue;
            }
            if water_body_at(seed, x, z).is_some() {
                continue;
            }
            let slope = base_slope(seed, x, z);
            if slope > 0.55 {
                continue;
            }
            let climate = crate::biome::climate_at_height(seed, x, z, h);
            if climate.temperature < 0.30 || climate.temperature > 0.78 {
                continue;
            }
            let score = radius as f32 + slope * 60.0 + (h - SEA_LEVEL - 6).abs() as f32;
            if best.map(|(s, _, _)| score < s).unwrap_or(true) {
                best = Some((score, x, z));
            }
        }
        if let Some((_, x, z)) = best {
            if ring > 2 {
                return (x, z);
            }
        }
    }
    best.map(|(_, x, z)| (x, z)).unwrap_or((8, 8))
}

#[cfg(test)]
mod current_direction_tests {
    use super::*;

    #[test]
    fn real_river_has_a_downstream_direction_but_its_banks_do_not() {
        let (mut current, mut banks) = (0, 0);
        for z in -288..-256 {
            for x in -448..-416 {
                let Some(info) = river_at(0, x, z) else { continue };
                if let Some([dx, dz]) = info.current_direction() {
                    current += 1;
                    assert!(info.in_channel() && !info.lake && info.level.floor() > SEA_LEVEL as f32);
                    let tile = river_tile(0, x.div_euclid(RIVER_TILE), z.div_euclid(RIVER_TILE));
                    assert!(tile.segments.iter().any(|seg| {
                        let (distance, t) = segment_distance(x as f32, z as f32, seg);
                        distance == info.distance
                            && lerp(seg.level_a, seg.level_b, t) == info.level
                            && dx == seg.bx - seg.ax && dz == seg.bz - seg.az
                            && seg.level_b <= seg.level_a
                    }));
                } else if !info.in_channel() {
                    banks += 1;
                }
            }
        }
        eprintln!("corrente em {} colunas de canal; {} colunas de margem sem corrente", current, banks);
        assert!(current > 0 && banks > 0);
    }

    #[test]
    fn standing_water_cannot_emit_river_current() {
        let mut info = RiverInfo {
            distance: 0.0, width: 8.0, level: (SEA_LEVEL + 3) as f32, flow: 2.0,
            fall: false, lake: false, delta: false, downstream: [6.0, -9.0],
        };
        assert_eq!(info.current_direction(), Some([6.0, -9.0]));
        info.lake = true;
        assert_eq!(info.current_direction(), None);
        info.lake = false;
        info.level = SEA_LEVEL as f32 + 0.8;
        assert_eq!(info.current_direction(), None);
    }
}
