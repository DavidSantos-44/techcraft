//! Ecossistema vivo atrás de chave de desenvolvimento (v10).
//!
//! Modelo portado do simulador headless do dot
//! (`dot-ecossistema/techcraft-ecossistema`, RELATORIO.md): a população
//! regional persistente é a fonte de verdade e o animal visível é só
//! uma projeção dela. Duas cadeias — vegetação → ovelha/porco/coelho/
//! galinha/vaca → lobo/raposa — com biomassa logística compartilhada
//! (margem sustentável de 65%), reprodução suprimida por densidade
//! `max(0, 1-(N/K)^2)`, predação por fome/saciedade com resposta
//! Holling III, carcaças persistentes de 1–3 dias, um casal reprodutor
//! por alcateia, tempo biológico comprimido (1 dia de jogo = 1 passo
//! ecológico, ano = 48 dias), conservação populacional exata, migração
//! só por corredor e extinção local sem spawn mágico.
//!
//! Adaptações para o jogo (documentadas, sem mudar a matemática por
//! região calibrada no laboratório):
//!
//! - O laboratório era uma grade fixa 2×2 de regiões 512×512; o mundo
//!   do jogo é procedural e infinito, então as regiões são dinâmicas:
//!   nascem sob demanda ao redor do jogador (3×3) e persistem no save.
//!   Região nova é semeada uma única vez a 77% da capacidade de
//!   referência do terreno (como o cenário normal do dot); depois
//!   disso nunca há reposição espontânea — extinção local é definitiva
//!   até imigração por corredor.
//! - Capacidade/água vêm do terreno real (worldgen v8): cada célula
//!   64×64 amostra bioma/altitude/umidade em 3×3 pontos e vira
//!   cobertura vegetal; clima e água da região derivam da média.
//!   Oceano/deserto têm capacidade ~zero; planície úmida reproduz o
//!   perfil calibrado (cobertura ~1, clima ~1, água ~1).
//! - Corredor entre regiões vizinhas é derivado do terreno: a fronteira
//!   compartilhada é amostrada a cada 32 blocos e o corredor abre se
//!   pelo menos 25% dos pontos são terra firme transponível. Não
//!   atravessa oceano nem abismo. Aproximação honesta desta etapa:
//!   construção do jogador (cerca, parede, fosso) NÃO fecha o corredor
//!   regional — o animal materializado continua colidindo com a cerca,
//!   mas o registro abstrato pode migrar/reproduzir como se ela não
//!   existisse. Confinamento real espera a navegação completa (PR #4
//!   do dot), etapa seguinte.
//! - O passo diário roda numa thread trabalhadora dona do estado; a
//!   thread principal só publica comandos e consome instantâneos/
//!   eventos em lote. Nada do passo entra no caminho crítico do frame.
//! - Projeção visível: ovelha/porco/coelho (espécies que já têm modelo
//!   no jogo) materializam a partir dos registros, no máximo uma
//!   entidade por ID, com teto e histerese. Galinha/vaca/lobo/raposa
//!   ainda não têm modelo no jogo e vivem só no registro regional
//!   nesta etapa (contam no F3 e na ecologia, não aparecem). Sem caça
//!   animada: a predação é resolvida no modelo regional; se a presa
//!   estava materializada, a entidade some no lote de eventos.
//!
//! Chave de desenvolvimento: `TECHCRAFT_ECOSSISTEMA=1` no ambiente.
//! Desligada (padrão), nenhum passo ecológico roda, nenhum animal é
//! materializado pela projeção e o save continua no formato v16
//! byte a byte como na v9 — exceto se o mundo já tiver estado de
//! ecossistema gravado (save v17), que é preservado intacto ao salvar
//! com a chave desligada, nunca apagado.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};

use crate::biome::{biome_from, climate_at_height, Biome};
use crate::block::{DIRT, GRASS, LAVA, WATER};
use crate::chunk::ChunkPos;
use crate::geography::{terrain_height, water_body_at, SEA_LEVEL};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind, MobState};
use crate::world::World;

/// Lado da região ecológica, em blocos.
pub const REGIAO_BLOCOS: i32 = 512;
/// Lado da célula de biomassa, em blocos.
pub const CELULA_BLOCOS: i32 = 64;
/// Células por lado de região (8×8 = 64 células).
pub const CELULAS_LADO: usize = (REGIAO_BLOCOS / CELULA_BLOCOS) as usize;
pub const CELULAS: usize = CELULAS_LADO * CELULAS_LADO;
/// Espécies do modelo (5 herbívoros + 2 predadores).
pub const ESPECIES: usize = 7;
pub const HERBIVOROS: usize = 5;
/// Alcateias de lobo por região (um casal reprodutor por alcateia).
pub const ALCATEIAS: usize = 3;
pub const DIAS_ANO: u32 = 48;
pub const DIAS_ESTACAO: u32 = 12;
pub const NOMES: [&str; ESPECIES] = [
    "ovelha", "porco", "coelho", "galinha", "vaca", "lobo", "raposa",
];
pub const OVELHA: usize = 0;
pub const PORCO: usize = 1;
pub const COELHO: usize = 2;
pub const GALINHA: usize = 3;
pub const VACA: usize = 4;
pub const LOBO: usize = 5;
pub const RAPOSA: usize = 6;

/// Teto de fauna materializada pela projeção (orçamento de IA/frame).
pub const TETO_MATERIALIZADOS: usize = 48;
/// Âncora da manada a até esta distância materializa (entrada).
pub const RAIO_ENTRADA: f32 = 56.0;
/// Animal materializado além disto desmaterializa (saída, histerese;
/// abaixo do DESPAWN_DIST=64 dos mobs comuns de propósito).
pub const RAIO_SAIDA: f32 = 60.0;
/// Posição guardada a até esta distância rematerializa onde parou.
pub const RAIO_RETORNO: f32 = 48.0;
/// Base de ID dos mobs da projeção (não colide com spawner/vila).
pub const ECO_MOB_ID_BASE: u64 = 1 << 62;

/// Chave de desenvolvimento ligada? (`TECHCRAFT_ECOSSISTEMA=1`)
pub fn chave_ligada() -> bool {
    std::env::var("TECHCRAFT_ECOSSISTEMA")
        .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("sim"))
}

/// Espécie ecológica → mob do jogo, quando já existe modelo.
/// Galinha/vaca/lobo/raposa ainda não têm modelo: ficam abstratos.
pub fn especie_para_mob(especie: usize) -> Option<MobKind> {
    match especie {
        OVELHA => Some(MobKind::Sheep),
        PORCO => Some(MobKind::Pig),
        COELHO => Some(MobKind::Rabbit),
        _ => None,
    }
}

/// Chave da região (grade 512×512 alinhada à origem) de um ponto.
pub fn regiao_de(x: f32, z: f32) -> (i32, i32) {
    (
        (x.floor() as i32).div_euclid(REGIAO_BLOCOS),
        (z.floor() as i32).div_euclid(REGIAO_BLOCOS),
    )
}

// ---------------------------------------------------------------------
// Núcleo portado do simulador do dot (parâmetros calibrados intactos)
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn unit(&mut self) -> f32 {
        ((self.next() >> 40) as f32) * (1.0 / 16_777_216.0)
    }
    pub fn index(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    pub fn chance(&mut self, p: f32) -> bool {
        p > 0.0 && self.unit() < p
    }
}

fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animal {
    pub id: u64,
    pub species: u8,
    /// Índice em `EcoWorld::regions` (estável: região nunca é removida).
    pub region: u32,
    pub pack: u8,
    pub female: bool,
    pub age: u32,
    /// Dia absoluto do parto; zero = não gestante.
    pub due: u32,
    /// Próximo dia fértil.
    pub next: u32,
    /// Reserva em equivalentes de gasto diário.
    pub energy: f32,
    pub water: f32,
    pub stress: f32,
    pub health: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ledger {
    pub births: u64,
    pub deaths: u64,
    pub immigration: u64,
    pub emigration: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum Cause {
    Basal,
    Age,
    Hunger,
    Thirst,
    Predation,
    Player,
    Shock,
    /// Morte visível sem ser pelo jogador (veneno, golem, queda...).
    Ambiente,
}
pub const CAUSAS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Species {
    pub mature: u32,
    pub gestation: u32,
    pub interval: u32,
    pub litter: f32,
    pub life: u32,
    pub food: f32,
    pub flesh: f32,
    pub conception: f32,
}
impl Species {
    const fn new(days: [u32; 4], values: [f32; 4]) -> Self {
        Self {
            mature: days[0],
            gestation: days[1],
            interval: days[2],
            life: days[3],
            litter: values[0],
            food: values[1],
            flesh: values[2],
            conception: values[3],
        }
    }
}

/// Parâmetros calibrados do dot (ver RELATORIO.md do laboratório).
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub species: [Species; ESPECIES],
    pub cap: f32,
    pub growth: f32,
    pub turnover: f32,
    pub seed_fraction: f32,
    pub sustainable: f32,
    pub seasons: [f32; 4],
    pub fertility: [f32; 4],
    pub share: [f32; HERBIVOROS],
    pub predator_ref: [f32; 2],
    pub basal: f32,
    pub age_hazard: f32,
    pub migration: f32,
    pub hunt: [f32; 2],
    pub half_sat: f32,
    pub carrion_days: u32,
    pub hunt_below: f32,
    pub reserve: f32,
    pub water_reserve: f32,
    pub graze_bonus: f32,
    pub graze_access: f32,
    pub repro_energy: f32,
    pub repro_health: f32,
    pub repro_stress: f32,
    pub low_density_bonus: f32,
    pub territory_weight: f32,
}
impl Default for Params {
    fn default() -> Self {
        Self {
            species: [
                Species::new([24, 9, 12, 170], [1.7, 0.90, 15.0, 0.187 * 0.94]),
                Species::new([22, 7, 13, 160], [2.8, 0.88, 13.0, 0.088 * 0.90]),
                Species::new([12, 4, 9, 98], [2.8, 0.32, 4.1, 0.197 * 0.95]),
                Species::new([15, 4, 8, 120], [2.2, 0.44, 4.2, 0.175]),
                Species::new([35, 13, 15, 210], [1.4, 1.50, 21.0, 0.104]),
                Species::new([29, 9, 15, 170], [2.7, 0.292, 9.0, 0.28]),
                Species::new(
                    [21, 7, 13, 145],
                    [2.4, 0.38 * 0.83 * 0.90, 5.0, 0.143 * 0.75],
                ),
            ],
            cap: 36.0,
            growth: 0.35,
            turnover: 0.052,
            seed_fraction: 0.010,
            sustainable: 0.65,
            seasons: [1.22, 1.04, 0.97, 0.77],
            fertility: [1.16, 1.04, 0.96, 0.70],
            share: [0.21, 0.20, 0.17, 0.16, 0.26],
            predator_ref: [13.5, 12.0],
            basal: 0.00075,
            age_hazard: 0.17,
            migration: 0.028,
            hunt: [0.455, 0.476],
            half_sat: 0.83 * 0.88,
            carrion_days: 3,
            hunt_below: 5.1 * 1.28,
            reserve: 9.0 * 1.58,
            water_reserve: 4.0,
            graze_bonus: 0.13,
            graze_access: 0.24,
            repro_energy: 0.38,
            repro_health: 0.65,
            repro_stress: 0.70,
            low_density_bonus: 0.75 * 1.35,
            territory_weight: 0.78 * 1.08,
        }
    }
}

/// Dieta dos predadores: lobo (ovelha/porco/coelho), raposa
/// (coelho/galinha). Vaca não sofre predação destas duas espécies.
pub const DIET: [[bool; HERBIVOROS]; 2] = [
    [true, true, true, false, false],
    [false, false, true, true, false],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carcass {
    pub prey_id: u64,
    pub prey: u8,
    pub region: u32,
    pub hunter: u8,
    pub expires: u32,
    pub food: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub green: f32,
    /// Multiplicador fixo do teto vegetal (terreno da célula).
    pub cover: f32,
}

/// Habitat de uma região: células de biomassa + clima/água derivados
/// do terreno. `qualidade` (0..1) escala a referência dos predadores:
/// região sem pasto não sustenta alcateia mesmo com clima ameno.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habitat {
    pub cells: [Cell; CELULAS],
    pub climate: f32,
    pub water: f32,
    pub qualidade: f32,
}
impl Habitat {
    /// Habitat uniforme (teste/laboratório): cobertura e clima dados.
    pub fn uniforme(cover: f32, climate: f32, water: f32, green_frac: f32, p: &Params) -> Self {
        Self {
            cells: [Cell {
                green: cover * p.cap * green_frac,
                cover,
            }; CELULAS],
            climate,
            water,
            qualidade: cover.clamp(0.0, 1.0),
        }
    }
    pub fn biomass(&self, p: &Params) -> (f32, f32) {
        self.cells
            .iter()
            .fold((0.0, 0.0), |(x, k), c| (x + c.green, k + p.cap * c.cover))
    }
    pub fn net_productivity(&self, p: &Params) -> f32 {
        let rate = p.growth * self.climate;
        let net = (rate - p.turnover).max(0.0);
        (self.biomass(p).1 * net * net) / (4.0 * rate.max(0.00001))
    }
    fn advance(&mut self, p: &Params, climate: f32, demand: f32) -> f32 {
        let mut accessible = 0.0;
        for c in &mut self.cells {
            let ceiling = p.cap * c.cover;
            let floor = ceiling * p.seed_fraction;
            let x = c.green.max(floor);
            c.green = (x + p.growth * climate * self.climate * x * (1.0 - x / ceiling)
                - p.turnover * x)
                .clamp(floor, ceiling);
            accessible += (c.green - floor).max(0.0) * p.graze_access;
        }
        let fraction = if accessible > 0.0 {
            (demand / accessible).clamp(0.0, 1.0)
        } else {
            0.0
        };
        for c in &mut self.cells {
            let floor = p.cap * c.cover * p.seed_fraction;
            c.green = (c.green - (c.green - floor).max(0.0) * p.graze_access * fraction).max(floor);
        }
        if demand > 0.0 {
            (accessible / demand).min(1.0)
        } else {
            1.0
        }
    }
}

/// Ambiente externo de um passo, por região (clima do jogo: chuva
/// acelera crescimento e repõe água; padrão neutro 1/1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ambiente {
    pub growth: f32,
    pub water: f32,
}
impl Default for Ambiente {
    fn default() -> Self {
        Self {
            growth: 1.0,
            water: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Evento {
    Nascimento {
        id: u64,
        regiao: (i32, i32),
        especie: u8,
        mae: u64,
    },
    Morte {
        id: u64,
        regiao: (i32, i32),
        especie: u8,
        causa: Cause,
    },
    Transferencia {
        id: u64,
        de: (i32, i32),
        para: (i32, i32),
        especie: u8,
    },
}

/// Direções de vizinhança regional: norte, sul, leste, oeste.
pub const VIZINHOS: [(i32, i32); 4] = [(0, -1), (0, 1), (1, 0), (-1, 0)];

#[derive(Clone, Debug)]
pub struct Region {
    pub chave: (i32, i32),
    pub habitat: Habitat,
    /// Corredor aberto por direção (simétrico com o vizinho).
    pub corredores: [bool; 4],
    pub counts: [u32; ESPECIES],
    pub initial: [u32; ESPECIES],
    pub ledger: [Ledger; ESPECIES],
}

// ---------------------------------------------------------------------
// Terreno real (worldgen v8) → capacidade/água/corredores
// ---------------------------------------------------------------------

/// Qualidade de pasto de um ponto: (cobertura, água doce 0/1, umidade).
/// Oceano não pasta; rio/lago é margem bebível com pouco pasto;
/// bioma manda na base e umidade/altitude/relevo modulam. Planície
/// úmida fica ~1,0 (perfil calibrado do laboratório).
fn qualidade_ponto(seed: u64, x: i32, z: i32) -> (f32, f32, f32) {
    let h = terrain_height(seed, x, z);
    if h < SEA_LEVEL {
        return (0.02, 0.0, 0.5);
    }
    let clima = climate_at_height(seed, x, z, h);
    if water_body_at(seed, x, z).is_some() {
        return (0.18, 1.0, clima.humidity);
    }
    // Base por bioma calibrada para a região típica de terra firme
    // (mistura de planície/floresta/água/relevo, qualidade ~0,5)
    // sustentar manada viável, e a planície úmida cheia reproduzir o
    // perfil do laboratório (cobertura ~1). Medido na prévia v10:
    // a primeira versão punia duas vezes (cobertura baixa E clima
    // baixo) e a região do spawn ficava com K de 3,7 ovelhas.
    let base = match biome_from(clima, h) {
        Biome::Plains => 1.15,
        #[cfg(feature="qa-swamp-native")]
        Biome::Swamp=>0.95,
        Biome::Forest | Biome::DarkForest | Biome::PaleGarden => 1.05,
        Biome::Jungle => 1.10,
        Biome::Savanna => 0.85,
        Biome::Desert => 0.12,
        Biome::SnowyTaiga => 0.55,
        Biome::Mountains => 0.40,
        Biome::Beach => 0.15,
        Biome::River | Biome::Lake => 0.18,
        Biome::Ocean | Biome::DeepOcean => 0.02,
    };
    let umidade = 0.8 + 0.5 * clima.humidity;
    let altitude = (1.0 - ((h - (SEA_LEVEL + 30)).max(0) as f32) / 160.0).clamp(0.3, 1.0);
    let relevo = 1.0 - 0.25 * clima.weirdness;
    (
        (base * umidade * altitude * relevo).clamp(0.02, 1.30),
        0.0,
        clima.humidity,
    )
}

/// Habitat de uma região amostrado do terreno: cada célula 64×64 média
/// de 3×3 pontos; clima/água/qualidade derivam das médias regionais.
/// Determinístico por (seed, chave): ordem de criação não muda nada.
pub fn amostrar_habitat(seed: u64, chave: (i32, i32), p: &Params) -> Habitat {
    let (ox, oz) = (chave.0 * REGIAO_BLOCOS, chave.1 * REGIAO_BLOCOS);
    let mut cells = [Cell {
        green: 0.0,
        cover: 0.0,
    }; CELULAS];
    let (mut soma_cover, mut soma_umidade, mut soma_agua_doce, mut pontos) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for cz in 0..CELULAS_LADO {
        for cx in 0..CELULAS_LADO {
            let mut soma = 0.0;
            for dz in [10, 32, 54] {
                for dx in [10, 32, 54] {
                    let x = ox + cx as i32 * CELULA_BLOCOS + dx;
                    let z = oz + cz as i32 * CELULA_BLOCOS + dz;
                    let (cover, agua_doce, umidade) = qualidade_ponto(seed, x, z);
                    soma += cover;
                    soma_umidade += umidade;
                    soma_agua_doce += agua_doce;
                    pontos += 1.0;
                }
            }
            let cover = (soma / 9.0).clamp(0.02, 1.30);
            soma_cover += cover;
            cells[cz * CELULAS_LADO + cx] = Cell {
                // Biomassa inicial a 72% do teto (cenário normal do dot).
                green: cover * p.cap * 0.72,
                cover,
            };
        }
    }
    let media_cover = soma_cover / CELULAS as f32;
    let umidade = soma_umidade / pontos;
    let agua_doce = soma_agua_doce / pontos;
    Habitat {
        cells,
        // Clima estrutural acompanha o pasto sem punir duas vezes:
        // deserto/oceano crescem devagar demais para sustentar
        // manada; terra firme típica fica ~0,8 e planície cheia ~1.
        climate: (0.55 + 0.5 * media_cover).clamp(0.30, 1.10),
        water: (0.72 + 0.55 * umidade + 0.45 * agua_doce).clamp(0.40, 1.20),
        qualidade: media_cover.clamp(0.0, 1.0),
    }
}

/// Corredor de migração entre regiões vizinhas, derivado do terreno:
/// amostra a fronteira compartilhada a cada 32 blocos (16 pontos) e
/// abre se ≥25% são terra firme sem degrau brutal para dentro das
/// duas regiões. Oceano/abismo fecha. Construção do jogador não
/// entra nesta etapa (ver documentação do módulo).
pub fn corredor_aberto(seed: u64, a: (i32, i32), b: (i32, i32)) -> bool {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() + dz.abs() != 1 {
        return false;
    }
    let mut transponiveis = 0;
    for i in 0..16 {
        let t = i * 32 + 16;
        // Ponto na fronteira e 8 blocos para dentro de cada lado.
        let (fx, fz) = if dx != 0 {
            let fronteira = if dx > 0 {
                (a.0 + 1) * REGIAO_BLOCOS
            } else {
                a.0 * REGIAO_BLOCOS
            };
            (fronteira, a.1 * REGIAO_BLOCOS + t)
        } else {
            let fronteira = if dz > 0 {
                (a.1 + 1) * REGIAO_BLOCOS
            } else {
                a.1 * REGIAO_BLOCOS
            };
            (a.0 * REGIAO_BLOCOS + t, fronteira)
        };
        let h_fronteira = terrain_height(seed, fx, fz);
        let h_a = terrain_height(seed, fx - dx * 8, fz - dz * 8);
        let h_b = terrain_height(seed, fx + dx * 8, fz + dz * 8);
        let terra = h_fronteira >= SEA_LEVEL && h_a >= SEA_LEVEL - 2 && h_b >= SEA_LEVEL - 2;
        let degrau = (h_a - h_b).abs() <= 18 && (h_fronteira - h_a).abs() <= 18;
        if terra && degrau {
            transponiveis += 1;
        }
    }
    transponiveis >= 4
}

/// Âncora da manada de uma espécie numa região num dado dia: ponto
/// determinístico que vagueia devagar pela região (período ~24 dias),
/// para a projeção materializar a manada onde ela "está" em vez de
/// espalhar indivíduos abstratos sem posição pelo mapa inteiro.
pub fn ancora(seed: u64, chave: (i32, i32), especie: usize, dia: u32) -> (f32, f32) {
    let h = hash2(seed ^ 0xA11C_0A11, chave.0 * 7 + especie as i32, chave.1 * 13 - especie as i32);
    let mut rng = Rng(h);
    let base_x = 96.0 + rng.unit() * 320.0;
    let base_z = 96.0 + rng.unit() * 320.0;
    let fase = rng.unit() * std::f32::consts::TAU;
    let sentido = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let raio = 60.0 + rng.unit() * 70.0;
    let angulo = fase + sentido * (dia as f32) * std::f32::consts::TAU / 24.0;
    let x = (base_x + angulo.cos() * raio).clamp(48.0, 464.0);
    let z = (base_z + angulo.sin() * raio).clamp(48.0, 464.0);
    (
        chave.0 as f32 * REGIAO_BLOCOS as f32 + x,
        chave.1 as f32 * REGIAO_BLOCOS as f32 + z,
    )
}

/// Âncora ajustada para terra firme: se o ponto abstrato cai em
/// oceano/rio/lago, procura em anéis determinísticos o ponto de
/// terra mais próximo (a manada não "mora" dentro do lago; sem isto
/// a projeção tentaria materializar na água e desistiria).
pub fn ancora_em_terra(seed: u64, chave: (i32, i32), especie: usize, dia: u32) -> (f32, f32) {
    let (ax, az) = ancora(seed, chave, especie, dia);
    let em_terra = |x: f32, z: f32| {
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        terrain_height(seed, ix, iz) >= SEA_LEVEL && water_body_at(seed, ix, iz).is_none()
    };
    if em_terra(ax, az) {
        return (ax, az);
    }
    let giro = (hash2(seed ^ 0x7E44_A, chave.0, chave.1) % 8) as f32;
    for raio in [32.0f32, 64.0, 96.0, 128.0, 192.0, 256.0] {
        for passo in 0..8 {
            let angulo = (passo as f32 + giro) * std::f32::consts::TAU / 8.0;
            let x = ax + angulo.cos() * raio;
            let z = az + angulo.sin() * raio;
            // Continua dentro da própria região (margem de 16).
            let (ox, oz) = (
                chave.0 as f32 * REGIAO_BLOCOS as f32,
                chave.1 as f32 * REGIAO_BLOCOS as f32,
            );
            if x < ox + 16.0 || x > ox + REGIAO_BLOCOS as f32 - 16.0 {
                continue;
            }
            if z < oz + 16.0 || z > oz + REGIAO_BLOCOS as f32 - 16.0 {
                continue;
            }
            if em_terra(x, z) {
                return (x, z);
            }
        }
    }
    (ax, az)
}

// ---------------------------------------------------------------------
// Mundo ecológico: regiões dinâmicas + população persistente
// ---------------------------------------------------------------------

#[derive(Default)]
struct Scratch {
    pools: Vec<[Vec<usize>; HERBIVOROS]>,
    killed: Vec<Animal>,
    births: Vec<(Animal, u32)>,
}

pub struct EcoWorld {
    seed: u64,
    animals: Vec<Animal>,
    regions: Vec<Region>,
    index: HashMap<(i32, i32), usize>,
    carcasses: Vec<[Vec<Carcass>; 2]>,
    params: Params,
    day: u32,
    rng: Rng,
    next_id: u64,
    deaths: [u64; CAUSAS],
    events: Vec<Evento>,
    scratch: Scratch,
}

impl EcoWorld {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            animals: Vec::new(),
            regions: Vec::new(),
            index: HashMap::new(),
            carcasses: Vec::new(),
            params: Params::default(),
            day: 0,
            // Fluxo do passo separado do fluxo de semeadura por região.
            rng: Rng(seed ^ 0xEC05_15EED),
            next_id: 1,
            deaths: [0; CAUSAS],
            events: Vec::new(),
            scratch: Scratch::default(),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn day(&self) -> u32 {
        self.day
    }
    pub fn animals(&self) -> &[Animal] {
        &self.animals
    }
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }
    pub fn deaths(&self) -> &[u64; CAUSAS] {
        &self.deaths
    }
    pub fn events(&self) -> &[Evento] {
        &self.events
    }
    pub fn region_index(&self, chave: (i32, i32)) -> Option<usize> {
        self.index.get(&chave).copied()
    }
    pub fn counts(&self, chave: (i32, i32)) -> Option<[u32; ESPECIES]> {
        self.region_index(chave).map(|i| self.regions[i].counts)
    }

    /// Capacidade de referência (K de avaliação) por região/espécie:
    /// herbívoros dividem 65% da produtividade líquida pela fração de
    /// demanda; predadores têm referência própria escalada por clima
    /// e qualidade do pasto. Mesma conta do laboratório.
    pub fn reference(&self) -> Vec<[f32; ESPECIES]> {
        self.regions
            .iter()
            .map(|r| {
                let budget =
                    r.habitat.net_productivity(&self.params) * self.params.sustainable;
                let total_share: f32 = self.params.share.iter().sum();
                std::array::from_fn(|s| {
                    if s < HERBIVOROS {
                        budget * self.params.share[s] / total_share
                            / self.params.species[s].food
                    } else {
                        self.params.predator_ref[s - HERBIVOROS]
                            * r.habitat.climate
                            * r.habitat.qualidade
                    }
                })
            })
            .collect()
    }

    pub fn biomass_fraction(&self, region: usize) -> f32 {
        let (x, k) = self.regions[region].habitat.biomass(&self.params);
        if k > 0.0 {
            x / k
        } else {
            0.0
        }
    }

    fn create(&mut self, region: usize, species: usize, pack: u8, rng: &mut Rng) -> Animal {
        let id = self.next_id;
        self.next_id += 1;
        Animal {
            id,
            species: species as u8,
            region: region as u32,
            pack,
            female: rng.chance(0.5),
            age: 0,
            due: 0,
            next: 0,
            energy: self.params.reserve * 0.72,
            water: self.params.water_reserve,
            stress: 0.0,
            health: 1.0,
        }
    }

    /// Garante a região (amostra o terreno, semeia a 77% de K uma
    /// única vez, liga corredores com vizinhos existentes). Devolve
    /// true se criou agora. Região existente nunca é ressemeada.
    pub fn garantir_regiao(&mut self, chave: (i32, i32)) -> bool {
        if self.index.contains_key(&chave) {
            return false;
        }
        let habitat = amostrar_habitat(self.seed, chave, &self.params);
        self.inserir_regiao(chave, habitat, true)
    }

    /// Como `garantir_regiao`, com habitat dado (teste/laboratório) e
    /// corredores abertos para vizinhos existentes.
    pub fn garantir_regiao_com_habitat(&mut self, chave: (i32, i32), habitat: Habitat) -> bool {
        if self.index.contains_key(&chave) {
            return false;
        }
        self.inserir_regiao(chave, habitat, false)
    }

    fn inserir_regiao(&mut self, chave: (i32, i32), habitat: Habitat, do_terreno: bool) -> bool {
        let idx = self.regions.len();
        self.regions.push(Region {
            chave,
            habitat,
            corredores: [false; 4],
            counts: [0; ESPECIES],
            initial: [0; ESPECIES],
            ledger: [Ledger::default(); ESPECIES],
        });
        self.carcasses.push([Vec::new(), Vec::new()]);
        self.index.insert(chave, idx);
        // Corredores simétricos com vizinhos já existentes.
        for (dir, (dx, dz)) in VIZINHOS.iter().enumerate() {
            let vizinha = (chave.0 + dx, chave.1 + dz);
            if let Some(&j) = self.index.get(&vizinha) {
                let aberto = if do_terreno {
                    corredor_aberto(self.seed, chave, vizinha)
                } else {
                    true
                };
                self.regions[idx].corredores[dir] = aberto;
                let oposta = [1usize, 0, 3, 2][dir];
                self.regions[j].corredores[oposta] = aberto;
            }
        }
        // Semeadura inicial determinística por (seed, chave): a ordem
        // em que o jogador explora não muda a população de estreia.
        let reference = self.reference()[idx];
        let mut rng = Rng(hash2(self.seed ^ 0x5EED_5EED, chave.0, chave.1));
        for (s, k) in reference.iter().enumerate() {
            let n = (k * 0.77).round() as u32;
            for j in 0..n {
                let pack = if j < 2 * ALCATEIAS as u32 {
                    j as usize / 2
                } else {
                    j as usize % ALCATEIAS
                };
                let mut a = self.create(idx, s, pack as u8, &mut rng);
                a.female = j % 2 == 0;
                a.energy = self.params.reserve * (0.55 + 0.40 * rng.unit());
                a.age = (rng.unit() * self.params.species[s].life as f32 * 0.94) as u32;
                if j < 2 * ALCATEIAS as u32 {
                    a.age = a.age.max(self.params.species[s].mature);
                }
                a.next = rng.index(10) as u32;
                self.animals.push(a);
                self.regions[idx].counts[s] += 1;
            }
        }
        self.regions[idx].initial = self.regions[idx].counts;
        true
    }

    fn record_death(&mut self, a: Animal, cause: Cause) {
        let (r, s) = (a.region as usize, a.species as usize);
        self.regions[r].counts[s] -= 1;
        self.regions[r].ledger[s].deaths += 1;
        self.deaths[cause as usize] += 1;
        self.events.push(Evento::Morte {
            id: a.id,
            regiao: self.regions[r].chave,
            especie: a.species,
            causa: cause,
        });
    }

    /// Morte externa (jogador/ambiente): entra no ledger na hora.
    /// Idempotente: ID desconhecido ou já morto devolve false.
    pub fn remove_animal(&mut self, id: u64, cause: Cause) -> bool {
        let Some(i) = self.animals.iter().position(|a| a.id == id) else {
            return false;
        };
        let a = self.animals.remove(i);
        self.record_death(a, cause);
        true
    }

    /// Conservação exata por espécie e região:
    /// N = inicial + nascimentos + imigração − mortes − emigração.
    pub fn conserved(&self) -> bool {
        let mut actual = vec![[0u32; ESPECIES]; self.regions.len()];
        for a in &self.animals {
            actual[a.region as usize][a.species as usize] += 1;
        }
        self.regions.iter().enumerate().all(|(r, region)| {
            actual[r] == region.counts
                && (0..ESPECIES).all(|s| {
                    let l = region.ledger[s];
                    region.initial[s] as i128 + l.births as i128 + l.immigration as i128
                        - l.deaths as i128
                        - l.emigration as i128
                        == actual[r][s] as i128
                })
        }) && (0..ESPECIES).all(|s| {
            let (ins, outs) = self.regions.iter().fold((0u128, 0u128), |(x, y), region| {
                (
                    x + region.ledger[s].immigration as u128,
                    y + region.ledger[s].emigration as u128,
                )
            });
            ins == outs
        })
    }

    /// Eventos desde a última drenagem (o integrador consome em lote
    /// depois de cada comando/passo; o passo não apaga evento pendente).
    pub fn drain_events(&mut self) -> Vec<Evento> {
        std::mem::take(&mut self.events)
    }

    /// Um passo ecológico = um dia de jogo. `ambientes` é por região
    /// (índice de `regions()`); faltando, vale neutro. Ordem interna
    /// idêntica à do laboratório: vegetação/água, manutenção,
    /// carcaça/caça, mortalidade, reprodução, migração, nascimentos.
    pub fn step(&mut self, ambientes: &[Ambiente]) {
        self.day += 1;
        let p = self.params.clone();
        let season = ((self.day - 1) % DIAS_ANO / DIAS_ESTACAO) as usize;
        let growth = p.seasons[season];
        let fertile = p.fertility[season];
        let target = self.reference();
        let n_regions = self.regions.len();
        let mut demand = vec![0.0f32; n_regions];
        for a in &self.animals {
            let sp = p.species[a.species as usize];
            if (a.species as usize) < HERBIVOROS {
                demand[a.region as usize] +=
                    sp.food * if a.age < sp.mature { 0.72 } else { 1.0 };
            }
        }
        let mut fed = vec![1.0f32; n_regions];
        let mut water = vec![1.0f32; n_regions];
        let mut effective = target.clone();
        for r in 0..n_regions {
            let env = ambientes.get(r).copied().unwrap_or_default();
            let climate = growth * env.growth.clamp(0.0, 2.0);
            fed[r] = self.regions[r].habitat.advance(&p, climate, demand[r]);
            water[r] = self.regions[r].habitat.water * env.water.clamp(0.0, 2.0);
            for (s, k) in effective[r].iter_mut().enumerate().take(HERBIVOROS) {
                if target[r][s] > 0.0 {
                    // Seca/estação reduz capacidade corrente, não a
                    // referência de avaliação.
                    *k *= ((1.0 + 0.55 * (growth - 1.0)) * env.growth).clamp(0.10, 1.25)
                        * water[r].clamp(0.35, 1.0);
                }
            }
        }
        // Contagens do início do dia para estresse (como no dot, onde
        // counts só muda na caça/mortalidade depois desta fase).
        let counts_start: Vec<[u32; ESPECIES]> =
            self.regions.iter().map(|r| r.counts).collect();
        for a in &mut self.animals {
            let (r, s) = (a.region as usize, a.species as usize);
            a.age += 1;
            a.water = (a.water + 1.26 * water[r] - 1.0).clamp(0.0, p.water_reserve);
            if s < HERBIVOROS {
                a.energy =
                    (a.energy + fed[r] * (1.0 + p.graze_bonus) - 1.0).clamp(0.0, p.reserve);
            } else {
                a.energy = (a.energy - 1.0).max(0.0);
            }
            let n = counts_start[r][s] as f32 / effective[r][s].max(1.0);
            let stress = ((n - 0.72).max(0.0) * 0.55
                + (1.0 - fed[r]) * 0.80
                + (0.88 - water[r]).max(0.0)
                + (0.36 - a.energy / p.reserve).max(0.0))
            .min(1.0);
            a.stress = a.stress * 0.83 + stress * 0.17;
            let delta = if a.energy > p.reserve * 0.27 && a.water > p.water_reserve * 0.32 {
                0.075
            } else {
                -0.16
            };
            a.health = (a.health + delta).clamp(0.0, 1.0);
        }
        // Predação: carcaça antes da caça, saciedade manda, Holling III.
        self.scratch.pools.clear();
        self.scratch
            .pools
            .resize_with(n_regions, Default::default);
        for (i, a) in self.animals.iter().enumerate() {
            if (a.species as usize) < HERBIVOROS {
                self.scratch.pools[a.region as usize][a.species as usize].push(i);
            }
        }
        hunt(
            &mut self.animals,
            &mut self.scratch.pools,
            &mut self.carcasses,
            &mut self.scratch.killed,
            &target,
            &p,
            self.day,
            &mut self.rng,
        );
        for a in std::mem::take(&mut self.scratch.killed) {
            self.record_death(a, Cause::Predation);
        }
        // Mortalidade: sede/fome só com reserva zerada; velhice em
        // rampa suave a partir de 70% da vida típica.
        let mut mortos: Vec<(Animal, Cause)> = Vec::new();
        self.animals.retain(|&a| {
            if a.health < 0.0 {
                return false; // presa da caça, já contabilizada
            }
            let sp = p.species[a.species as usize];
            let old = ((a.age as f32 / sp.life as f32 - 0.70) / 0.30).max(0.0);
            let cause = if a.water <= 0.0 {
                Some(Cause::Thirst)
            } else if a.energy <= 0.0 {
                Some(Cause::Hunger)
            } else if self.rng.chance(p.basal) {
                Some(Cause::Basal)
            } else if self.rng.chance((p.age_hazard * old * old).min(0.95)) {
                Some(Cause::Age)
            } else {
                None
            };
            if let Some(cause) = cause {
                mortos.push((a, cause));
            }
            cause.is_none()
        });
        for (a, cause) in mortos {
            self.record_death(a, cause);
        }
        // Reprodução: supressão por densidade + condição individual +
        // parceiro (lobo: mesma alcateia, um casal por vez).
        let mates = Mates::new(&self.animals, n_regions, &p);
        let pressure: Vec<f32> = (0..n_regions)
            .map(|r| {
                let total: f32 = (0..HERBIVOROS)
                    .map(|s| effective[r][s] * p.species[s].food)
                    .sum();
                density(demand[r], total)
            })
            .collect();
        let counts_now: Vec<[u32; ESPECIES]> = self.regions.iter().map(|r| r.counts).collect();
        for a in &mut self.animals {
            if !a.female {
                continue;
            }
            let (r, s) = (a.region as usize, a.species as usize);
            let sp = p.species[s];
            if a.due == self.day {
                let n = litter(sp.litter, &mut self.rng);
                self.scratch.births.push((*a, n));
                a.due = 0;
                a.next = self.day + sp.interval;
                a.energy = (a.energy - 0.44).max(0.001);
            } else if a.due == 0
                && a.next <= self.day
                && ready(a, sp.mature, &p)
                && mates.permit(a)
            {
                let density = density(counts_now[r][s] as f32, effective[r][s]);
                let food = if s < HERBIVOROS {
                    fed[r] * (0.27 + 0.73 * pressure[r])
                } else {
                    1.0 - p.territory_weight * (1.0 - density)
                };
                let rebound = if s < HERBIVOROS {
                    1.0 + p.low_density_bonus * density * density
                } else {
                    1.0
                };
                if food > 0.22
                    && self
                        .rng
                        .chance((sp.conception * density * food * fertile * rebound).min(1.0))
                {
                    a.due = self.day + sp.gestation;
                }
            }
        }
        // Migração: só vizinha existente com corredor aberto e melhor
        // que a origem; mesmo ID exportado/importado.
        let vizinhos: Vec<[Option<usize>; 4]> = self
            .regions
            .iter()
            .map(|region| {
                std::array::from_fn(|dir| {
                    if !region.corredores[dir] {
                        return None;
                    }
                    let (dx, dz) = VIZINHOS[dir];
                    self.index
                        .get(&(region.chave.0 + dx, region.chave.1 + dz))
                        .copied()
                })
            })
            .collect();
        let mut transferencias: Vec<(u64, usize, usize, u8)> = Vec::new();
        // Contagens vivas: quem migrou já conta no destino para o
        // próximo animal decidir (igual ao laboratório).
        let mut counts_vivas = counts_now.clone();
        for a in &mut self.animals {
            let (r, s) = (a.region as usize, a.species as usize);
            if a.female && a.next == self.day + p.species[s].interval {
                continue; // pariu hoje: fica na região natal
            }
            if s == LOBO && a.due != 0 {
                continue; // gestação de lobo não troca de alcateia
            }
            if let Some((j, pack)) = destination(
                a,
                &counts_vivas,
                &effective,
                &water,
                &fed,
                &vizinhos[r],
                &p,
                &mut self.rng,
            ) {
                transferencias.push((a.id, r, j, a.species));
                counts_vivas[r][s] -= 1;
                counts_vivas[j][s] += 1;
                a.region = j as u32;
                a.pack = pack;
            }
        }
        for (id, de, para, especie) in transferencias {
            let s = especie as usize;
            self.regions[de].counts[s] -= 1;
            self.regions[para].counts[s] += 1;
            self.regions[de].ledger[s].emigration += 1;
            self.regions[para].ledger[s].immigration += 1;
            self.events.push(Evento::Transferencia {
                id,
                de: self.regions[de].chave,
                para: self.regions[para].chave,
                especie,
            });
        }
        // Nascimentos por último (filhote não migra no dia em que nasce).
        let mut births = std::mem::take(&mut self.scratch.births);
        for (mother, n) in births.drain(..) {
            let (r, s) = (mother.region as usize, mother.species as usize);
            for _ in 0..n {
                let pack = if s == LOBO { mother.pack } else { 0 };
                let mut rng = self.rng;
                let a = self.create(r, s, pack, &mut rng);
                self.rng = rng;
                self.events.push(Evento::Nascimento {
                    id: a.id,
                    regiao: self.regions[r].chave,
                    especie: a.species,
                    mae: mother.id,
                });
                self.animals.push(a);
                self.regions[r].counts[s] += 1;
                self.regions[r].ledger[s].births += 1;
            }
        }
        self.scratch.births = births;
    }
}

fn density(n: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return 0.0;
    }
    let ratio = n / k;
    (1.0 - ratio * ratio).max(0.0)
}

fn ready(a: &Animal, mature: u32, p: &Params) -> bool {
    a.age >= mature
        && a.energy >= p.reserve * p.repro_energy
        && a.water >= p.water_reserve * 0.30
        && a.stress <= p.repro_stress
        && a.health >= p.repro_health
}

struct Mates {
    males: Vec<[bool; ESPECIES]>,
    wolf_male: Vec<[bool; ALCATEIAS]>,
    wolf_female: Vec<[u64; ALCATEIAS]>,
    wolf_pregnant: Vec<[bool; ALCATEIAS]>,
}
impl Mates {
    fn new(animals: &[Animal], n_regions: usize, p: &Params) -> Self {
        let mut m = Self {
            males: vec![[false; ESPECIES]; n_regions],
            wolf_male: vec![[false; ALCATEIAS]; n_regions],
            wolf_female: vec![[0; ALCATEIAS]; n_regions],
            wolf_pregnant: vec![[false; ALCATEIAS]; n_regions],
        };
        for a in animals {
            let (r, s, pack) = (a.region as usize, a.species as usize, a.pack as usize);
            if s == LOBO && a.due != 0 {
                m.wolf_pregnant[r][pack] = true;
            }
            if !ready(a, p.species[s].mature, p) {
                continue;
            }
            if !a.female {
                m.males[r][s] = true;
                if s == LOBO {
                    m.wolf_male[r][pack] = true;
                }
            } else if s == LOBO {
                let current = &mut m.wolf_female[r][pack];
                if *current == 0 || a.id < *current {
                    *current = a.id;
                }
            }
        }
        m
    }
    fn permit(&self, a: &Animal) -> bool {
        let (r, s, pack) = (a.region as usize, a.species as usize, a.pack as usize);
        if s == LOBO {
            self.wolf_male[r][pack]
                && !self.wolf_pregnant[r][pack]
                && self.wolf_female[r][pack] == a.id
        } else {
            self.males[r][s]
        }
    }
}

fn litter(mean: f32, rng: &mut Rng) -> u32 {
    (mean.floor() as u32 + rng.chance(mean.fract()) as u32).max(1)
}

fn holling(n: f32, half: f32) -> f32 {
    let sq = n * n;
    sq / (sq + half * half)
}

#[allow(clippy::too_many_arguments)]
fn hunt(
    animals: &mut [Animal],
    pools: &mut [[Vec<usize>; HERBIVOROS]],
    carcasses: &mut [[Vec<Carcass>; 2]],
    killed: &mut Vec<Animal>,
    targets: &[[f32; ESPECIES]],
    p: &Params,
    day: u32,
    rng: &mut Rng,
) {
    for region in carcasses.iter_mut() {
        for channel in region {
            channel.retain(|c| c.expires > day && c.food > 0.0001);
        }
    }
    if animals.is_empty() {
        return;
    }
    // Rotação diária evita vantagem permanente para IDs baixos.
    let len = animals.len();
    let offset = rng.index(len);
    for j in 0..len {
        let i = (offset + j) % len;
        let s = animals[i].species as usize;
        if s < HERBIVOROS {
            continue;
        }
        let r = animals[i].region as usize;
        let channel = s - HERBIVOROS;
        let consumption = p.species[s].food;
        let mut ate = feed(
            &mut animals[i],
            &mut carcasses[r][channel],
            p,
            consumption,
            2.6,
        );
        if animals[i].energy >= p.hunt_below || ate >= 2.6 {
            continue;
        }
        let mut weights = [0.0; HERBIVOROS];
        let mut sum = 0.0;
        let mut allowed = 0.0;
        for (k, weight) in weights.iter_mut().enumerate() {
            if !DIET[channel][k] {
                continue;
            }
            let relative_n = pools[r][k].len() as f32 / targets[r][k].max(1.0);
            *weight = holling(relative_n, p.half_sat);
            sum += *weight;
            allowed += 1.0;
        }
        // Holling III: presa rara fica difícil de achar (protege a
        // população baixa da extinção por predação).
        if !rng.chance(p.hunt[channel] * sum / allowed) {
            continue;
        }
        let mut draw = rng.unit() * sum;
        let Some(prey) = weights.iter().position(|w| {
            draw -= *w;
            draw < 0.0
        }) else {
            continue;
        };
        let pool = &mut pools[r][prey];
        if pool.is_empty() {
            continue;
        }
        let prey_idx = pool.swap_remove(rng.index(pool.len()));
        let victim = animals[prey_idx];
        animals[prey_idx].health = -1.0; // marcador de morte reservado
        killed.push(victim);
        let cover = if victim.age < p.species[prey].mature {
            0.65
        } else {
            1.0
        };
        carcasses[r][channel].push(Carcass {
            prey_id: victim.id,
            prey: prey as u8,
            region: r as u32,
            hunter: s as u8,
            expires: day + p.carrion_days,
            food: p.species[prey].flesh * cover,
        });
        ate += feed(
            &mut animals[i],
            &mut carcasses[r][channel],
            p,
            consumption,
            2.6 - ate,
        );
        debug_assert!(ate <= 2.601);
    }
}

fn feed(a: &mut Animal, bodies: &mut [Carcass], p: &Params, cost: f32, max: f32) -> f32 {
    let need = max.min(p.reserve - a.energy).max(0.0);
    let mut left = need * cost;
    for c in bodies {
        if left <= 0.00001 {
            break;
        }
        let bite = c.food.min(left);
        c.food -= bite;
        left -= bite;
    }
    let ate = need - left / cost;
    a.energy = (a.energy + ate).min(p.reserve);
    ate
}

#[allow(clippy::too_many_arguments)]
fn destination(
    a: &Animal,
    counts: &[[u32; ESPECIES]],
    target: &[[f32; ESPECIES]],
    water: &[f32],
    food: &[f32],
    vizinhos: &[Option<usize>; 4],
    p: &Params,
    rng: &mut Rng,
) -> Option<(usize, u8)> {
    let (r, s) = (a.region as usize, a.species as usize);
    let ratio = counts[r][s] as f32 / target[r][s].max(1.0);
    let push = ((ratio - 0.70).max(0.0)
        + 2.0 * (0.90 - water[r]).max(0.0)
        + (0.75 - food[r]).max(0.0)
        + if a.energy < 2.0 { 0.5 } else { 0.0 })
    .min(3.0);
    if !rng.chance(p.migration * (0.12 + push)) {
        return None;
    }
    let score = |j: usize| {
        counts[j][s] as f32 / target[j][s].max(1.0)
            + 1.8 * (1.0 - water[j]).max(0.0)
            + (0.8 - food[j]).max(0.0)
    };
    let mut best = r;
    let mut best_score = score(r) - 0.12;
    for j in vizinhos.iter().flatten() {
        let sj = score(*j);
        if sj < best_score {
            best = *j;
            best_score = sj;
        }
    }
    if best == r {
        None
    } else {
        Some((best, rng.index(ALCATEIAS) as u8))
    }
}

// ---------------------------------------------------------------------
// Persistência: snapshot textual versionado com checksum (formato do
// dot adaptado para regiões dinâmicas). Gravação atômica e migração
// de save são responsabilidade de save.rs/casca.
// ---------------------------------------------------------------------

pub const ECO_SAVE_VERSION: &str = "TECHCRAFT_ECO_JOGO_1";
const MAX_ECO_BYTES: usize = 48 * 1024 * 1024;
const MAX_ECO_RECORDS: usize = 400_000;
const MAX_ECO_REGIONS: usize = 4096;

fn digest(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}

impl EcoWorld {
    pub fn save_text(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        writeln!(
            out,
            "{} {} {} {}",
            self.seed, self.day, self.rng.0, self.next_id
        )
        .unwrap();
        macro_rules! emit {
            ($($x:expr),+ $(,)?) => {{ $(write!(out, "{} ", $x).unwrap();)+ out.push('\n'); }};
        }
        let p = &self.params;
        for s in p.species {
            emit!(
                s.mature, s.gestation, s.interval, s.life, s.litter, s.food, s.flesh,
                s.conception
            );
        }
        emit!(
            p.cap, p.growth, p.turnover, p.seed_fraction, p.sustainable, p.basal,
            p.age_hazard, p.migration, p.half_sat, p.carrion_days, p.hunt_below, p.reserve,
            p.water_reserve, p.graze_bonus, p.graze_access, p.repro_energy, p.repro_health,
            p.repro_stress, p.low_density_bonus, p.territory_weight
        );
        for x in p
            .seasons
            .into_iter()
            .chain(p.fertility)
            .chain(p.share)
            .chain(p.predator_ref)
            .chain(p.hunt)
        {
            emit!(x);
        }
        emit!(self.regions.len());
        for region in &self.regions {
            let corredores: u8 = region
                .corredores
                .iter()
                .enumerate()
                .map(|(i, aberto)| if *aberto { 1u8 << i } else { 0 })
                .sum();
            emit!(
                region.chave.0,
                region.chave.1,
                corredores,
                region.habitat.climate,
                region.habitat.water,
                region.habitat.qualidade
            );
            for c in region.habitat.cells {
                emit!(c.green, c.cover);
            }
            for s in 0..ESPECIES {
                let l = region.ledger[s];
                emit!(
                    region.initial[s],
                    l.births,
                    l.deaths,
                    l.immigration,
                    l.emigration
                );
            }
        }
        for n in self.deaths {
            emit!(n);
        }
        emit!(self.animals.len());
        for a in &self.animals {
            emit!(
                a.id,
                a.species,
                a.region,
                a.pack,
                a.female as u8,
                a.age,
                a.due,
                a.next,
                a.energy,
                a.water,
                a.stress,
                a.health
            );
        }
        emit!(self.carcasses.iter().flatten().map(Vec::len).sum::<usize>());
        for c in self.carcasses.iter().flatten().flatten() {
            emit!(c.prey_id, c.prey, c.region, c.hunter, c.expires, c.food);
        }
        format!("{ECO_SAVE_VERSION} {:016x}\n{out}", digest(&out))
    }

    pub fn load_text(data: &str) -> Result<Self, String> {
        fn invalid() -> String {
            "snapshot ecológico inválido/incompatível".to_string()
        }
        if data.len() > MAX_ECO_BYTES {
            return Err(invalid());
        }
        let (header, body) = data.split_once('\n').ok_or_else(invalid)?;
        let (version, hash) = header.split_once(' ').ok_or_else(invalid)?;
        if version != ECO_SAVE_VERSION || u64::from_str_radix(hash, 16).ok() != Some(digest(body))
        {
            return Err(invalid());
        }
        let mut w = body.split_ascii_whitespace();
        macro_rules! get {
            ($t:ty) => {
                w.next()
                    .ok_or_else(invalid)?
                    .parse::<$t>()
                    .map_err(|_| invalid())?
            };
        }
        fn positive(x: f32) -> bool {
            x.is_finite() && x > 0.0
        }
        let seed: u64 = get!(u64);
        let day: u32 = get!(u32);
        let rng = Rng(get!(u64));
        let next_id: u64 = get!(u64);
        if day > 100_000_000 || next_id == 0 {
            return Err(invalid());
        }
        let mut p = Params::default();
        for s in &mut p.species {
            *s = Species {
                mature: get!(u32),
                gestation: get!(u32),
                interval: get!(u32),
                life: get!(u32),
                litter: get!(f32),
                food: get!(f32),
                flesh: get!(f32),
                conception: get!(f32),
            };
            if [s.mature, s.gestation, s.interval, s.life].contains(&0)
                || ![s.litter, s.food, s.flesh, s.conception]
                    .into_iter()
                    .all(positive)
                || s.litter > 32.0
            {
                return Err(invalid());
            }
        }
        p.cap = get!(f32);
        p.growth = get!(f32);
        p.turnover = get!(f32);
        p.seed_fraction = get!(f32);
        p.sustainable = get!(f32);
        p.basal = get!(f32);
        p.age_hazard = get!(f32);
        p.migration = get!(f32);
        p.half_sat = get!(f32);
        p.carrion_days = get!(u32);
        p.hunt_below = get!(f32);
        p.reserve = get!(f32);
        p.water_reserve = get!(f32);
        p.graze_bonus = get!(f32);
        p.graze_access = get!(f32);
        p.repro_energy = get!(f32);
        p.repro_health = get!(f32);
        p.repro_stress = get!(f32);
        p.low_density_bonus = get!(f32);
        p.territory_weight = get!(f32);
        if !(0.0..=1.0).contains(&p.territory_weight)
            || !(0.0..=3.0).contains(&p.low_density_bonus)
            || ![
                p.cap,
                p.growth,
                p.turnover,
                p.half_sat,
                p.hunt_below,
                p.reserve,
                p.water_reserve,
                p.graze_bonus,
            ]
            .into_iter()
            .all(positive)
            || ![
                p.seed_fraction,
                p.sustainable,
                p.basal,
                p.age_hazard,
                p.migration,
                p.graze_access,
                p.repro_energy,
                p.repro_health,
                p.repro_stress,
            ]
            .into_iter()
            .all(|x| (0.0..=1.0).contains(&x))
            || !(1..=3).contains(&p.carrion_days)
        {
            return Err(invalid());
        }
        for x in p
            .seasons
            .iter_mut()
            .chain(&mut p.fertility)
            .chain(&mut p.share)
            .chain(&mut p.predator_ref)
            .chain(&mut p.hunt)
        {
            *x = get!(f32);
            if !positive(*x) {
                return Err(invalid());
            }
        }
        let mut world = EcoWorld::new(seed);
        world.params = p;
        world.day = day;
        world.rng = rng;
        world.next_id = next_id;
        let n_regions: usize = get!(usize);
        if n_regions > MAX_ECO_REGIONS {
            return Err(invalid());
        }
        for _ in 0..n_regions {
            let chave = (get!(i32), get!(i32));
            let corredores_bits: u8 = get!(u8);
            if corredores_bits & !0b1111 != 0 || world.index.contains_key(&chave) {
                return Err(invalid());
            }
            let climate: f32 = get!(f32);
            let water: f32 = get!(f32);
            let qualidade: f32 = get!(f32);
            if !positive(climate) || !positive(water) || !(0.0..=1.0).contains(&qualidade) {
                return Err(invalid());
            }
            let mut cells = [Cell {
                green: 0.0,
                cover: 0.0,
            }; CELULAS];
            for c in &mut cells {
                *c = Cell {
                    green: get!(f32),
                    cover: get!(f32),
                };
                if !positive(c.cover) || !(0.0..=c.cover * world.params.cap).contains(&c.green) {
                    return Err(invalid());
                }
            }
            let mut region = Region {
                chave,
                habitat: Habitat {
                    cells,
                    climate,
                    water,
                    qualidade,
                },
                corredores: std::array::from_fn(|i| corredores_bits & (1 << i) != 0),
                counts: [0; ESPECIES],
                initial: [0; ESPECIES],
                ledger: [Ledger::default(); ESPECIES],
            };
            for s in 0..ESPECIES {
                region.initial[s] = get!(u32);
                region.ledger[s] = Ledger {
                    births: get!(u64),
                    deaths: get!(u64),
                    immigration: get!(u64),
                    emigration: get!(u64),
                };
            }
            world.index.insert(chave, world.regions.len());
            world.regions.push(region);
            world.carcasses.push([Vec::new(), Vec::new()]);
        }
        // Corredor tem que ser simétrico e só entre vizinhas existentes.
        for region in &world.regions {
            for (dir, (dx, dz)) in VIZINHOS.iter().enumerate() {
                let vizinha = (region.chave.0 + dx, region.chave.1 + dz);
                match world.index.get(&vizinha) {
                    Some(&j) => {
                        let oposta = [1usize, 0, 3, 2][dir];
                        if region.corredores[dir] != world.regions[j].corredores[oposta] {
                            return Err(invalid());
                        }
                    }
                    None => {
                        if region.corredores[dir] {
                            return Err(invalid());
                        }
                    }
                }
            }
        }
        for n in &mut world.deaths {
            *n = get!(u64);
        }
        let death_total: u128 = world.deaths.iter().map(|&n| n as u128).sum();
        if death_total
            != world
                .regions
                .iter()
                .flat_map(|r| r.ledger.iter())
                .map(|l| l.deaths as u128)
                .sum::<u128>()
        {
            return Err(invalid());
        }
        let n: usize = get!(usize);
        if n > MAX_ECO_RECORDS {
            return Err(invalid());
        }
        let mut ids = HashSet::with_capacity(n);
        let mut pregnancies: HashSet<(u32, u8)> = HashSet::new();
        for _ in 0..n {
            let a = Animal {
                id: get!(u64),
                species: get!(u8),
                region: get!(u32),
                pack: get!(u8),
                female: match get!(u8) {
                    0 => false,
                    1 => true,
                    _ => return Err(invalid()),
                },
                age: get!(u32),
                due: get!(u32),
                next: get!(u32),
                energy: get!(f32),
                water: get!(f32),
                stress: get!(f32),
                health: get!(f32),
            };
            let (r, s, k) = (a.region as usize, a.species as usize, a.pack as usize);
            if s >= ESPECIES
                || r >= n_regions
                || k >= ALCATEIAS
                || a.id == 0
                || a.id >= next_id
                || !ids.insert(a.id)
                || !(0.0..=world.params.reserve).contains(&a.energy)
                || !(0.0..=world.params.water_reserve).contains(&a.water)
                || !(0.0..=1.0).contains(&a.stress)
                || !(0.0..=1.0).contains(&a.health)
                || (a.due != 0 && (!a.female || a.due <= day))
            {
                return Err(invalid());
            }
            if s == LOBO && a.due != 0 && !pregnancies.insert((a.region, a.pack)) {
                return Err(invalid());
            }
            world.regions[r].counts[s] += 1;
            world.animals.push(a);
        }
        let n: usize = get!(usize);
        if n > MAX_ECO_RECORDS {
            return Err(invalid());
        }
        for _ in 0..n {
            let c = Carcass {
                prey_id: get!(u64),
                prey: get!(u8),
                region: get!(u32),
                hunter: get!(u8),
                expires: get!(u32),
                food: get!(f32),
            };
            let (r, s) = (c.region as usize, c.hunter as usize);
            if r >= n_regions
                || !(HERBIVOROS..ESPECIES).contains(&s)
                || c.prey as usize >= HERBIVOROS
                || !DIET[s - HERBIVOROS][c.prey as usize]
                || c.prey_id == 0
                || c.prey_id >= next_id
                || !ids.insert(c.prey_id)
                || c.expires <= day
                || !(0.0..=world.params.species[c.prey as usize].flesh).contains(&c.food)
            {
                return Err(invalid());
            }
            world.carcasses[r][s - HERBIVOROS].push(c);
        }
        if w.next().is_some() || !world.conserved() {
            return Err(invalid());
        }
        Ok(world)
    }
}

// ---------------------------------------------------------------------
// Thread trabalhadora + cliente: o passo diário e a amostragem de
// terreno rodam fora da thread principal; ela só publica comandos e
// consome instantâneos/eventos em lote (orçamento de frame intacto).
// ---------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ResumoRegiao {
    pub chave: (i32, i32),
    pub contagens: [u32; ESPECIES],
    pub referencia: [f32; ESPECIES],
    pub biomassa_frac: f32,
    pub corredores: [bool; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct ResumoAnimal {
    pub id: u64,
    pub especie: u8,
    pub regiao: (i32, i32),
    pub alcateia: u8,
    pub idade: u32,
    pub saude: f32,
}

/// Estado publicado pelo trabalhador depois de cada comando.
#[derive(Clone, Debug)]
pub struct Instantaneo {
    pub dia: u32,
    pub regioes: Vec<ResumoRegiao>,
    pub animais: Vec<ResumoAnimal>,
    /// Eventos deste lote (consumir uma vez; o próximo lote traz os dele).
    pub eventos: Vec<Evento>,
    /// Snapshot textual para o save do jogo (sempre o mais recente).
    pub texto_save: String,
}

impl Instantaneo {
    pub fn contagens(&self, chave: (i32, i32)) -> Option<[u32; ESPECIES]> {
        self.regioes
            .iter()
            .find(|r| r.chave == chave)
            .map(|r| r.contagens)
    }
    pub fn animal(&self, id: u64) -> Option<&ResumoAnimal> {
        self.animais.iter().find(|a| a.id == id)
    }
}

fn instantaneo(world: &mut EcoWorld) -> Instantaneo {
    let referencia = world.reference();
    Instantaneo {
        dia: world.day,
        regioes: world
            .regions
            .iter()
            .enumerate()
            .map(|(i, r)| ResumoRegiao {
                chave: r.chave,
                contagens: r.counts,
                referencia: referencia[i],
                biomassa_frac: world.biomass_fraction(i),
                corredores: r.corredores,
            })
            .collect(),
        animais: world
            .animals
            .iter()
            .map(|a| ResumoAnimal {
                id: a.id,
                especie: a.species,
                regiao: world.regions[a.region as usize].chave,
                alcateia: a.pack,
                idade: a.age,
                saude: a.health,
            })
            .collect(),
        eventos: world.drain_events(),
        texto_save: world.save_text(),
    }
}

enum Comando {
    GarantirRegioes(Vec<(i32, i32)>),
    Passo(Ambiente),
    RemoverAnimal(u64, Cause),
    Encerrar,
}

/// Cliente do ecossistema na thread principal. Criar só com a chave
/// ligada; com a chave desligada nada disto existe (comportamento v9).
pub struct ClienteEco {
    tx: Sender<Comando>,
    rx: Receiver<Instantaneo>,
    atual: Option<Instantaneo>,
    pedidas: HashSet<(i32, i32)>,
    /// Erro ao carregar o snapshot do save, se houve (mundo recomeçou
    /// o ecossistema do zero; o texto antigo continua no save até o
    /// próximo salvamento — a casca avisa no log).
    pub erro_carga: Option<String>,
}

impl ClienteEco {
    /// Sobe o trabalhador com o estado do save (`texto`) ou um mundo
    /// ecológico novo da seed. Espera o primeiro instantâneo (carga
    /// validada na hora, sem surpresa no meio do jogo).
    pub fn novo(seed: u64, texto: Option<&str>) -> Self {
        let (mut world, erro_carga) = match texto {
            Some(texto) => match EcoWorld::load_text(texto) {
                Ok(world) => (world, None),
                Err(e) => (EcoWorld::new(seed), Some(e)),
            },
            None => (EcoWorld::new(seed), None),
        };
        // Seed do save manda: se o mundo trocou de seed, o ecossistema
        // gravado continua sendo o daquele mundo.
        let (tx, cmd_rx) = channel::<Comando>();
        let (snap_tx, rx) = channel::<Instantaneo>();
        std::thread::Builder::new()
            .name("techcraft-ecossistema".to_string())
            .spawn(move || {
                let _ = snap_tx.send(instantaneo(&mut world));
                while let Ok(comando) = cmd_rx.recv() {
                    match comando {
                        Comando::GarantirRegioes(chaves) => {
                            let mut criou = false;
                            for chave in chaves {
                                criou |= world.garantir_regiao(chave);
                            }
                            if criou {
                                let _ = snap_tx.send(instantaneo(&mut world));
                            }
                        }
                        Comando::Passo(ambiente) => {
                            // Ambiente global do clima aplicado a todas
                            // as regiões (chuva é global nesta etapa).
                            let ambientes = vec![ambiente; world.regions.len()];
                            world.step(&ambientes);
                            let _ = snap_tx.send(instantaneo(&mut world));
                        }
                        Comando::RemoverAnimal(id, causa) => {
                            if world.remove_animal(id, causa) {
                                let _ = snap_tx.send(instantaneo(&mut world));
                            }
                        }
                        Comando::Encerrar => break,
                    }
                }
            })
            .expect("thread do ecossistema");
        let atual = rx.recv().ok();
        Self {
            tx,
            rx,
            atual,
            pedidas: HashSet::new(),
            erro_carga,
        }
    }

    /// Pede as regiões 3×3 ao redor de um ponto (só as ainda não
    /// pedidas nesta sessão; criação é amostrada no trabalhador).
    pub fn garantir_ao_redor(&mut self, x: f32, z: f32) {
        let (rx, rz) = regiao_de(x, z);
        let novas: Vec<(i32, i32)> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (rx + dx, rz + dz)))
            .filter(|chave| self.pedidas.insert(*chave))
            .collect();
        if !novas.is_empty() {
            let _ = self.tx.send(Comando::GarantirRegioes(novas));
        }
    }

    /// Um dia de jogo virou: um passo ecológico no trabalhador.
    pub fn passo_dia(&self, ambiente: Ambiente) {
        let _ = self.tx.send(Comando::Passo(ambiente));
    }

    /// Morte visível (jogador/ambiente) entra no ledger.
    pub fn remover_animal(&self, id: u64, causa: Cause) {
        let _ = self.tx.send(Comando::RemoverAnimal(id, causa));
    }

    /// Consome todos os instantâneos prontos, em ordem, devolvendo os
    /// eventos acumulados e as linhas de log resumidas de cada lote.
    pub fn poll(&mut self) -> (Vec<Evento>, Vec<String>) {
        let mut eventos = Vec::new();
        let mut logs = Vec::new();
        while let Ok(snap) = self.rx.try_recv() {
            if !snap.eventos.is_empty() {
                logs.push(resumo_eventos(snap.dia, &snap.eventos));
                eventos.extend(snap.eventos.iter().copied());
            }
            self.atual = Some(snap);
        }
        (eventos, logs)
    }

    pub fn atual(&self) -> Option<&Instantaneo> {
        self.atual.as_ref()
    }

    /// Texto de save mais recente conhecido (para gravar no save v17).
    pub fn texto_save(&self) -> Option<&str> {
        self.atual.as_ref().map(|s| s.texto_save.as_str())
    }

    /// Linha do F3: populações da região do jogador + estado da chave.
    pub fn linha_f3(&self, x: f32, z: f32, materializados: usize) -> String {
        let chave = regiao_de(x, z);
        match self.atual.as_ref().and_then(|s| {
            s.regioes
                .iter()
                .find(|r| r.chave == chave)
                .map(|r| (s.dia, r))
        }) {
            Some((dia, r)) => format!(
                "ECO ON DIA {} REG {},{} OV{} PO{} CO{} GA{} VA{} LO{} RA{} MAT{} BIO{:.0}%",
                dia,
                chave.0,
                chave.1,
                r.contagens[OVELHA],
                r.contagens[PORCO],
                r.contagens[COELHO],
                r.contagens[GALINHA],
                r.contagens[VACA],
                r.contagens[LOBO],
                r.contagens[RAPOSA],
                materializados,
                r.biomassa_frac * 100.0,
            ),
            None => format!(
                "ECO ON REG {},{} AINDA SEM REGIAO (AMOSTRANDO TERRENO)",
                chave.0, chave.1
            ),
        }
    }
}

impl Drop for ClienteEco {
    fn drop(&mut self) {
        let _ = self.tx.send(Comando::Encerrar);
    }
}

/// Log resumido de um lote de eventos (uma linha por dia/lote).
pub fn resumo_eventos(dia: u32, eventos: &[Evento]) -> String {
    let (mut nasc, mut mortes, mut pred, mut jogador, mut mig) = (0, 0, 0, 0, 0);
    for evento in eventos {
        match evento {
            Evento::Nascimento { .. } => nasc += 1,
            Evento::Morte { causa, .. } => {
                mortes += 1;
                match causa {
                    Cause::Predation => pred += 1,
                    Cause::Player => jogador += 1,
                    _ => {}
                }
            }
            Evento::Transferencia { .. } => mig += 1,
        }
    }
    format!(
        "ecossistema dia {dia}: +{nasc} nascimentos, {mortes} mortes ({pred} predacao, {jogador} jogador), {mig} migracoes"
    )
}

// ---------------------------------------------------------------------
// Projeção visível: registros regionais → entidades do jogo.
// No máximo uma entidade por ID; desmaterializar guarda a posição e
// não reseta idade/fome/gestação (isso mora no registro); teto com
// histerese de entrada/saída. Manada básica: coesão para o centroide
// da espécie + separação, ajustando só a direção de passeio dos mobs
// existentes (sem IA nova complexa; navegação completa é a etapa
// seguinte, PR #4 do dot).
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelatorioProjecao {
    pub materializou: usize,
    pub desmaterializou: usize,
    pub removidos_morte: usize,
    pub ativos: usize,
}

#[derive(Default)]
pub struct Projecao {
    /// ID ecológico → última posição conhecida da entidade ativa.
    ativos: HashMap<u64, Vec3>,
    /// ID ecológico → (posição, região) de onde desmaterializou.
    guardadas: HashMap<u64, (Vec3, (i32, i32))>,
}

impl Projecao {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn ativos(&self) -> usize {
        self.ativos.len()
    }
    /// Esquece um ID (morte pelo jogador já tratada pela casca).
    pub fn esquecer(&mut self, id: u64) {
        self.ativos.remove(&id);
        self.guardadas.remove(&id);
    }

    /// Sincroniza entidades com o instantâneo. Chamado em lote pela
    /// casca (~4×/s e depois de cada lote de eventos), nunca por frame
    /// no caminho crítico de desenho.
    pub fn sincronizar(
        &mut self,
        snap: &Instantaneo,
        seed: u64,
        world: &World,
        mobs: &mut Vec<Mob>,
        player_pos: Vec3,
        eventos: &[Evento],
    ) -> RelatorioProjecao {
        let mut rel = RelatorioProjecao::default();
        // 1) Mortes do lote: entidade some sem loot (predação/velhice
        //    resolvidas no modelo; jogador já deu loot pelo caminho dele).
        let mortos: HashSet<u64> = eventos
            .iter()
            .filter_map(|e| match e {
                Evento::Morte { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        if !mortos.is_empty() {
            let antes = mobs.len();
            mobs.retain(|m| m.eco_id.is_none_or(|id| !mortos.contains(&id)));
            rel.removidos_morte = antes - mobs.len();
            for id in &mortos {
                self.esquecer(*id);
            }
        }
        // 2) Reconcilia ativos com as entidades presentes: quem sumiu
        //    sem evento de morte (despawn por distância, queda em chunk
        //    descarregado) desmaterializa guardando a posição.
        let presentes: HashMap<u64, Vec3> = mobs
            .iter()
            .filter_map(|m| m.eco_id.map(|id| (id, m.pos)))
            .collect();
        let vivos: HashSet<u64> = snap.animais.iter().map(|a| a.id).collect();
        self.ativos.retain(|id, pos| {
            if let Some(atual) = presentes.get(id) {
                *pos = *atual;
                true
            } else {
                if vivos.contains(id) {
                    if let Some(animal) = snap.animal(*id) {
                        self.guardadas.insert(*id, (*pos, animal.regiao));
                    }
                }
                false
            }
        });
        // Posição guardada de quem morreu/migrou de região não vale mais.
        self.guardadas.retain(|id, (_, regiao)| {
            snap.animal(*id).is_some_and(|a| a.regiao == *regiao)
        });
        // 3) Saída com histerese: longe demais ou caído do mundo.
        let mut sair: Vec<u64> = Vec::new();
        for (id, pos) in &self.ativos {
            let dist = (*pos - player_pos).length();
            if dist > RAIO_SAIDA || pos.y < 1.0 {
                sair.push(*id);
            }
        }
        if !sair.is_empty() {
            let sair_set: HashSet<u64> = sair.iter().copied().collect();
            mobs.retain(|m| m.eco_id.is_none_or(|id| !sair_set.contains(&id)));
            for id in sair {
                if let Some(pos) = self.ativos.remove(&id) {
                    if pos.y >= 1.0 {
                        if let Some(animal) = snap.animal(id) {
                            self.guardadas.insert(id, (pos, animal.regiao));
                        }
                    }
                    rel.desmaterializou += 1;
                }
            }
        }
        // 4) Entrada: candidatos ordenados por proximidade da âncora
        //    (ou da posição guardada), até o teto. Filhote de mãe ativa
        //    entra na frente, perto dela.
        let maes_ativas: HashMap<u64, Vec3> = eventos
            .iter()
            .filter_map(|e| match e {
                Evento::Nascimento { id, mae, .. } => {
                    self.ativos.get(mae).map(|pos| (*id, *pos))
                }
                _ => None,
            })
            .collect();
        let mut candidatos: Vec<(u8, f32, u64, ResumoAnimal, Vec3)> = Vec::new();
        let mut ancoras: HashMap<((i32, i32), usize), (f32, f32)> = HashMap::new();
        for animal in &snap.animais {
            if self.ativos.contains_key(&animal.id)
                || especie_para_mob(animal.especie as usize).is_none()
            {
                continue;
            }
            if let Some(pos_mae) = maes_ativas.get(&animal.id) {
                candidatos.push((0, 0.0, animal.id, *animal, *pos_mae));
                continue;
            }
            if let Some((pos, _)) = self.guardadas.get(&animal.id) {
                let dist = (*pos - player_pos).length();
                if dist <= RAIO_RETORNO {
                    candidatos.push((0, dist, animal.id, *animal, *pos));
                    continue;
                }
            }
            let (ax, az) = *ancoras
                .entry((animal.regiao, animal.especie as usize))
                .or_insert_with(|| {
                    ancora_em_terra(seed, animal.regiao, animal.especie as usize, snap.dia)
                });
            let dist_ancora =
                ((ax - player_pos.x).powi(2) + (az - player_pos.z).powi(2)).sqrt();
            if dist_ancora <= RAIO_ENTRADA {
                let mut rng = Rng(hash2(seed ^ 0x0FF5_E7, animal.id as i32, (animal.id >> 32) as i32));
                let raio = match animal.especie as usize {
                    OVELHA => 14.0,
                    PORCO => 10.0,
                    _ => 18.0,
                };
                let angulo = rng.unit() * std::f32::consts::TAU;
                let dist = raio * rng.unit().sqrt();
                let alvo = Vec3::new(
                    ax + angulo.cos() * dist,
                    player_pos.y,
                    az + angulo.sin() * dist,
                );
                candidatos.push((1, dist_ancora, animal.id, *animal, alvo));
            }
        }
        // Quem já estava aqui (filhote da mãe ativa, posição guardada)
        // tem prioridade sobre candidato novo da âncora: voltar ao
        // lugar rematerializa os mesmos indivíduos, não uma troca.
        candidatos.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        for (_, _, id, animal, alvo) in candidatos {
            if self.ativos.len() >= TETO_MATERIALIZADOS {
                break;
            }
            let Some(kind) = especie_para_mob(animal.especie as usize) else {
                continue;
            };
            let Some(pos) = posicao_valida(world, alvo, id, player_pos) else {
                continue;
            };
            let mut mob = Mob::new(kind, pos, hash2(seed, id as i32, 0xEC0));
            mob.id = ECO_MOB_ID_BASE | id;
            mob.eco_id = Some(id);
            mob.health = mob.def().max_health * animal.saude.clamp(0.3, 1.0);
            mob.yaw = (hash2(seed, id as i32, 0x9A11) % 6283) as f32 / 1000.0;
            mobs.push(mob);
            self.ativos.insert(id, pos);
            self.guardadas.remove(&id);
            rel.materializou += 1;
        }
        // 5) Manada básica: coesão/separação via direção de passeio.
        manada_basica(mobs);
        rel.ativos = self.ativos.len();
        rel
    }
}

/// Chão válido para materializar perto do alvo: chunk carregado,
/// superfície de grama/terra, pés e cabeça livres, sem água/lava.
/// Tenta o alvo e anéis determinísticos ao redor (sem aparecer dentro
/// de parede/árvore; se nada servir, o animal espera o próximo lote).
fn posicao_valida(world: &World, alvo: Vec3, id: u64, player_pos: Vec3) -> Option<Vec3> {
    let mut rng = Rng(hash2(0x9051_C40, id as i32, (id >> 32) as i32));
    for tentativa in 0..12 {
        let (dx, dz) = if tentativa == 0 {
            (0.0, 0.0)
        } else {
            let angulo = rng.unit() * std::f32::consts::TAU;
            let dist = 2.0 + rng.unit() * 8.0;
            (angulo.cos() * dist, angulo.sin() * dist)
        };
        let x = (alvo.x + dx).floor() as i32;
        let z = (alvo.z + dz).floor() as i32;
        // Não nasce na cara do jogador (posição guardada de retorno
        // também passa por aqui: se ele está em cima do ponto, o
        // animal espera o próximo lote em vez de surgir no pé dele).
        let dist_jogador =
            ((x as f32 + 0.5 - player_pos.x).powi(2) + (z as f32 + 0.5 - player_pos.z).powi(2))
                .sqrt();
        if dist_jogador < 6.0 {
            continue;
        }
        if !world.contains_chunk(ChunkPos::from_world(x, z)) {
            continue;
        }
        let ground = world.surface_height(x, z);
        if ground < SEA_LEVEL - 2 {
            continue;
        }
        let below = IVec3::new(x, ground, z);
        let feet = IVec3::new(x, ground + 1, z);
        let head = IVec3::new(x, ground + 2, z);
        let bloco_chao = world.get_block(below);
        if bloco_chao != GRASS && bloco_chao != DIRT {
            continue;
        }
        if world.is_solid(feet) || world.is_solid(head) {
            continue;
        }
        let bloco_pes = world.get_block(feet);
        if bloco_pes == WATER || bloco_pes == LAVA {
            continue;
        }
        return Some(Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5));
    }
    None
}

/// Coesão/separação simples entre materializados da mesma espécie:
/// longe do centroide (>18) passeia de volta; colado em outro (<1,2)
/// afasta. Só mexe em quem está ocioso/pastando/passeando.
fn manada_basica(mobs: &mut [Mob]) {
    let eco: Vec<(usize, MobKind, Vec3)> = mobs
        .iter()
        .enumerate()
        .filter(|(_, m)| m.eco_id.is_some())
        .map(|(i, m)| (i, m.kind, m.pos))
        .collect();
    if eco.len() < 2 {
        return;
    }
    let mut ajustes: Vec<(usize, Vec3)> = Vec::new();
    for (i, kind, pos) in &eco {
        let vizinhos: Vec<Vec3> = eco
            .iter()
            .filter(|(j, k, _)| j != i && k == kind)
            .map(|(_, _, p)| *p)
            .collect();
        if vizinhos.is_empty() {
            continue;
        }
        let centroide = vizinhos
            .iter()
            .fold(Vec3::ZERO, |acc, p| acc + *p)
            * (1.0 / vizinhos.len() as f32);
        let para_centro = Vec3::new(centroide.x - pos.x, 0.0, centroide.z - pos.z);
        let dist_centro = para_centro.length();
        let mut desejo = Vec3::ZERO;
        if dist_centro > 18.0 {
            desejo = para_centro.normalized();
        }
        for outro in &vizinhos {
            let afastar = Vec3::new(pos.x - outro.x, 0.0, pos.z - outro.z);
            let d = afastar.length();
            if d > 0.001 && d < 1.2 {
                desejo = desejo + afastar.normalized() * 1.5;
            }
        }
        if desejo.length() > 0.01 {
            ajustes.push((*i, desejo.normalized()));
        }
    }
    for (i, direcao) in ajustes {
        let mob = &mut mobs[i];
        if matches!(mob.state, MobState::Idle | MobState::Graze | MobState::Wander) {
            mob.state = MobState::Wander;
            mob.wander_dir = direcao;
            mob.think_timer = mob.think_timer.max(0.8);
        }
    }
}
