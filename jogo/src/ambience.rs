//! Ambience v11: clima regional, superfícies molhadas/nevadas, abrigo
//! acústico, neblina de vale e partículas ambientes — tudo função pura,
//! sem dependências e sem nenhum asset (só números; quem desenha/toca é
//! o integrador).
//!
//! Adaptado do protótipo aprovado em `dot-ambience/` (frentes gaussianas
//! determinísticas, `Environment`/`Terrain`/`Smoothed`, células 4×4),
//! com os ajustes do jogo: dia de 600 s com fase 0 = nascer do sol e
//! 0,25 = meio-dia (como `sky::DayCycle`), altitude no Y interno com
//! nível do mar 127 e picos ~210 (como `geography`), e biomas
//! espelhando os 12 de `biome::Biome` para o mapeamento ser 1:1.
//!
//! Modelo em três camadas:
//! 1. **Campo puro** ([`Campo`]/[`Preparado`]): clima é função
//!    determinística de (seed, posição, relógio do mundo em ms,
//!    terreno). Frentes elípticas nascem, viajam e dissipam com
//!    amplitude suave; nada é gravado, recarregar o mundo reproduz o
//!    mesmo clima no mesmo instante, em qualquer ordem de consulta.
//! 2. **Estado amostrado** ([`Suavizado`], [`Superficies`]): filtros e
//!    células que o integrador avança explicitamente. Chunk
//!    descarregado não acumula dívida: ao voltar, aplica no máximo um
//!    passo limitado ([`PASSO_MAX_MS`]) e o resto do tempo é esquecido.
//! 3. **Funções de apresentação puras** ([`mistura_abrigo`],
//!    [`neblina_vale`], [`particulas`]): ganhos de áudio por abrigo,
//!    densidade de neblina ao longo do raio e pool de partículas
//!    analítico com teto rígido.
//!
//! Orçamento (alvo ~0,20 ms/frame de CPU): `preparar` 1×/frame (50
//! frentes candidatas), 1 amostra do ouvinte/frame, superfícies em
//! rodízio (ex.: ≤ 8 chunks/frame = 128 amostras; por amostra, só as
//! frentes dentro do alcance pagam `exp`, o resto é um teste de raio), partículas ≤ [`MAX_PARTICULAS`] num buffer reutilizado.
//! Nenhuma alocação por frame além do `BTreeMap` de superfícies ao
//! registrar chunk novo.
//!
//! Convenções: intensidades 0..1 salvo indicação; vento em blocos/s
//! (vetor [x, z], para onde sopra); altitudes sempre no Y interno;
//! relógio em ms de simulação (não avançar com o mundo pausado).

use std::collections::BTreeMap;

/// Relógio do mundo em milissegundos de simulação.
pub type Millis = u64;
/// Dia do jogo: 600 s (igual a `sky::DayCycle::day_length_secs`).
/// Fase do dia: 0 = nascer do sol, 0,25 = meio-dia, 0,5 = pôr do sol.
pub const DIA_MS: Millis = 600_000;
/// Ano de 48 dias (~8 h de jogo): estações perceptíveis sem pressa.
pub const ANO_DIAS: Millis = 48;
pub const ANO_MS: Millis = DIA_MS * ANO_DIAS;
/// Y interno do nível do mar (igual a `geography::SEA_LEVEL`).
pub const ALTITUDE_MAR: f32 = 127.0;
/// Lado da macro-região de frentes, em blocos.
pub const MACRO_BLOCOS: i32 = 1536;
/// Época de nascimento de frentes (2 dias). Independente do dia para
/// que só a época anterior + atual possam estar vivas (ver `frente_em`).
pub const EPOCA_MS: Millis = 1_200_000;

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Fração de aproximação exponencial em `secs` com constante `tau`.
fn alpha(secs: f32, tau: f32) -> f32 {
    -(-secs / tau).exp_m1()
}
fn limitado(f: f32, lo: f32, hi: f32) -> f32 {
    if f.is_finite() {
        f.clamp(lo, hi)
    } else {
        0.0_f32.clamp(lo, hi)
    }
}
fn unitario(f: f32) -> f32 {
    limitado(f, 0.0, 1.0)
}
/// Hash inteiro determinístico (splitmix64 finalizer), sem estado.
fn mistura(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
fn unitario_hash(h: u64) -> f32 {
    ((h >> 40) as f32) * (1.0 / 16_777_216.0)
}

// ---------------------------------------------------------------------
// Bioma, exposição, terreno, ambiente
// ---------------------------------------------------------------------

/// Espelha `biome::Biome` variante a variante (mapeamento 1:1 no
/// integrador); aqui só carrega as normais climáticas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BiomaClima {
    #[default]
    Plains,
    Forest,
    Desert,
    SnowyTaiga,
    Jungle,
    Savanna,
    Ocean,
    DeepOcean,
    Beach,
    River,
    Lake,
    Mountains,
}
impl BiomaClima {
    /// (temperatura-base °C ao nível do mar, amplitude da estação °C,
    /// umidade-base 0..1, fator de precipitação da frente).
    const fn normais(self) -> [f32; 4] {
        match self {
            Self::Plains => [16.0, 10.0, 0.52, 1.0],
            Self::Forest => [15.0, 10.0, 0.62, 1.05],
            Self::Desert => [27.0, 7.0, 0.18, 0.12],
            Self::SnowyTaiga => [2.0, 13.0, 0.58, 0.95],
            Self::Jungle => [26.0, 3.0, 0.85, 1.15],
            Self::Savanna => [24.0, 5.0, 0.38, 0.55],
            Self::Ocean => [17.0, 6.0, 0.78, 1.0],
            Self::DeepOcean => [15.0, 5.0, 0.80, 1.0],
            Self::Beach => [19.0, 7.0, 0.65, 1.0],
            Self::River => [16.0, 9.0, 0.70, 1.05],
            Self::Lake => [15.0, 9.0, 0.72, 1.05],
            Self::Mountains => [8.0, 11.0, 0.55, 1.1],
        }
    }
}

/// Exposição local da sonda (jogador/célula), 0..1 cada. O integrador
/// mede no mundo (raycast de céu, cobertura de dossel etc.); o campo
/// só sanitiza e carrega junto do ambiente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposicao {
    /// Céu visível (sol/luz direta).
    pub ceu: f32,
    /// Precipitação que alcança a sonda (1 = a céu aberto).
    pub chuva: f32,
    /// Vento que alcança a sonda (1 = sem quebra-vento).
    pub vento: f32,
}
impl Default for Exposicao {
    fn default() -> Self {
        Self { ceu: 1.0, chuva: 1.0, vento: 1.0 }
    }
}
impl Exposicao {
    fn sanitizada(self) -> Self {
        Self {
            ceu: unitario(self.ceu),
            chuva: unitario(self.chuva),
            vento: unitario(self.vento),
        }
    }
}

/// O que o integrador sabe do terreno na sonda. Tudo contínuo: saltos
/// aqui viram saltos no clima, então meça com kernel macro (inclinação
/// e cristas em ~64–128 blocos, não no bloco vizinho).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terreno {
    /// Altitude absoluta no Y interno (mar = 127, picos ~210).
    pub altitude: f32,
    pub bioma: BiomaClima,
    /// Gradiente de altitude por bloco: [dY/dX, dY/dZ], kernel macro.
    /// É o que separa barlavento (vento subindo a encosta, mais chuva)
    /// de sotavento (vento descendo, sombra de chuva).
    pub inclinacao: [f32; 2],
    /// Altura da crista acima da sonda nas direções [-X, +X, -Z, +Z]:
    /// montanha a barlavento bloqueia a umidade antes de chegar.
    pub cristas: [f32; 4],
    /// Cobertura de dossel/vegetação 0..1 (amortece o ciclo diário).
    pub dossel: f32,
    /// Proximidade de água 0..1 (resfria, umidifica, alimenta neblina).
    pub agua: f32,
    /// Confinamento de vale 0..1 (ar frio represado à noite, neblina).
    pub vale: f32,
    pub exposicao: Exposicao,
}
impl Default for Terreno {
    fn default() -> Self {
        Self {
            altitude: ALTITUDE_MAR,
            bioma: BiomaClima::Plains,
            inclinacao: [0.0, 0.0],
            cristas: [0.0; 4],
            dossel: 0.0,
            agua: 0.0,
            vale: 0.0,
            exposicao: Exposicao::default(),
        }
    }
}

/// Clima derivado numa sonda e instante. Intensidades 0..1, exceto
/// temperatura (°C) e vento (blocos/s). `chuva + neve = precipitacao`
/// sempre; perto de 0 °C as duas coexistem (chuva/neve mista).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambiente {
    pub temperatura_c: f32,
    pub umidade: f32,
    /// Vento atmosférico [x, z] em blocos/s (antes do abrigo local).
    pub vento: [f32; 2],
    pub precipitacao: f32,
    /// Fração da precipitação que é neve (1 = só neve, 0 = só chuva).
    pub fracao_neve: f32,
    pub chuva: f32,
    pub neve: f32,
    pub nuvem: f32,
    /// Tempestade 0..1 (núcleo da frente; já reduzida quando neva —
    /// trovão em neve é raro, o integrador decide o raio).
    pub tempestade: f32,
    /// Força da neblina de vale 0..1: alimenta [`neblina_vale`].
    pub neblina: f32,
    /// Insolação disponível 0..1 (hora do dia × nuvem), sem abrigo.
    pub solar: f32,
    pub exposicao: Exposicao,
}
impl Ambiente {
    #[cfg(feature="qa-live-stream-telemetry")]
    pub(crate) fn live_exact_bits(self)->[u32;15]{self.floats().map(f32::to_bits)}
    /// Módulo do vento que de fato alcança a sonda, em blocos/s.
    pub fn vento_local(self) -> f32 {
        self.vento[0].hypot(self.vento[1]) * self.exposicao.vento
    }
    pub fn chuva_local(self) -> f32 {
        self.chuva * self.exposicao.chuva
    }
    pub fn neve_local(self) -> f32 {
        self.neve * self.exposicao.chuva
    }

    /// Deriva o ambiente do clima bruto das frentes + terreno + relógio.
    fn derivar(ms: Millis, t: Terreno, b: Bruto) -> Self {
        let tau = std::f32::consts::TAU;
        let dia = (ms % DIA_MS) as f32 / DIA_MS as f32;
        let ano = (ms % ANO_MS) as f32 / ANO_MS as f32;
        // Pico térmico no meio da tarde (fase ~0,30), estação com pico
        // em ano=0,25; sol máximo ao meio-dia (fase 0,25).
        let diario = ((dia - 0.30) * tau).cos();
        let sazonal = ((ano - 0.25) * tau).cos();
        let sol_limpo = (dia * tau).sin().max(0.0);
        let [base, amplitude_estacao, umidade_base, fator_precip] = t.bioma.normais();
        let dossel = unitario(t.dossel);
        let agua = unitario(t.agua);
        let vale = unitario(t.vale);
        let exposicao = t.exposicao.sanitizada();

        // Vento reinante + contribuição das frentes.
        let vento = [2.9 + b.vento[0], 0.7 + b.vento[1]];
        let vento_norma = vento[0].hypot(vento[1]);
        let dir = if vento_norma > 1e-5 {
            [vento[0] / vento_norma, vento[1] / vento_norma]
        } else {
            [0.0, 0.0]
        };
        let [dx, dz] = dir;

        // Orografia: vento subindo a encosta condensa (barlavento);
        // descendo ou atrás de crista, sombra de chuva (sotavento).
        let subida = (dx * limitado(t.inclinacao[0], -1.0, 1.0)
            + dz * limitado(t.inclinacao[1], -1.0, 1.0))
        .clamp(-1.0, 1.0);
        let crista_x = limitado(t.cristas[usize::from(dx < 0.0)], 0.0, 200.0);
        let crista_z = limitado(t.cristas[2 + usize::from(dz < 0.0)], 0.0, 200.0);
        let crista = (crista_x * dx.abs() + crista_z * dz.abs())
            / (dx.abs() + dz.abs()).max(1e-5);
        let barlavento = 1.0 + 1.9 * subida.max(0.0) * (vento_norma * 0.23).min(1.0);
        let sotavento =
            (1.0 - 0.55 * smoothstep(10.0, 90.0, crista)) * (1.0 - 0.45 * (-subida).max(0.0));
        let precipitacao = unitario(b.precip * fator_precip * barlavento * sotavento);
        let nuvem = unitario(b.nuvem * 1.02 + precipitacao * 0.18);
        let solar = sol_limpo * (1.0 - nuvem * 0.68);

        // Altitude comprimida: o mundo tem ~85 blocos do mar ao pico,
        // então o resfriamento por bloco é muito maior que o real, mas
        // satura no topo (sem isso o pico viraria -40 °C e o vale
        // perderia a chuva). ~-4 °C a +15, ~-7,5 a +40, ~-12,5 no pico.
        let delta_alt = limitado(t.altitude, -256.0, 512.0) - ALTITUDE_MAR;
        let resfriamento_alt = if delta_alt >= 0.0 {
            19.0 * (1.0 - (-delta_alt / 80.0).exp())
        } else {
            0.10 * delta_alt
        };
        let temperatura_c = base + sazonal * amplitude_estacao
            + diario * (4.5 - 2.2 * nuvem) * (1.0 - 0.45 * dossel)
            - resfriamento_alt
            + b.resfriamento
            - 1.2 * agua
            - 2.2 * vale * (1.0 - sol_limpo) * (1.0 - nuvem * 0.55);

        let umidade = unitario(
            umidade_base + b.umidade * 0.57 + 0.11 * agua + 0.055 * dossel
                - 0.15 * solar
                - 0.11 * (1.0 - sotavento),
        );
        // Mista perto de 0 °C: fração de neve cruza 0,5 a 0 °C e satura
        // a ±1,25 °C.
        let fracao_neve = 1.0 - smoothstep(-1.25, 1.25, temperatura_c);
        let neblina = unitario(
            smoothstep(0.66, 0.96, umidade)
                * (1.0 - 0.66 * solar)
                * (0.20 + 0.70 * vale + 0.10 * agua)
                / (1.0 + 0.12 * vento_norma),
        );
        let neve = precipitacao * fracao_neve;
        Self {
            temperatura_c,
            umidade,
            vento,
            precipitacao,
            fracao_neve,
            chuva: precipitacao - neve,
            neve,
            nuvem,
            tempestade: unitario(b.tempestade * (1.0 - 0.75 * fracao_neve)),
            neblina,
            solar,
            exposicao,
        }
    }

    fn floats(self) -> [f32; 15] {
        [
            self.temperatura_c,
            self.umidade,
            self.vento[0],
            self.vento[1],
            self.precipitacao,
            self.fracao_neve,
            self.chuva,
            self.neve,
            self.nuvem,
            self.tempestade,
            self.neblina,
            self.solar,
            self.exposicao.ceu,
            self.exposicao.chuva,
            self.exposicao.vento,
        ]
    }
    fn de_floats(a: [f32; 15]) -> Option<Self> {
        if a.iter().any(|f| !f.is_finite())
            || a.iter()
                .enumerate()
                .any(|(i, f)| !matches!(i, 0 | 2 | 3) && !(0.0..=1.0).contains(f))
        {
            return None;
        }
        Some(Self {
            temperatura_c: a[0],
            umidade: a[1],
            vento: [a[2], a[3]],
            precipitacao: a[4],
            fracao_neve: a[5],
            chuva: a[6],
            neve: a[7],
            nuvem: a[8],
            tempestade: a[9],
            neblina: a[10],
            solar: a[11],
            exposicao: Exposicao { ceu: a[12], chuva: a[13], vento: a[14] },
        })
    }
}

// ---------------------------------------------------------------------
// Campo de frentes (puro, determinístico)
// ---------------------------------------------------------------------

const CANDIDATAS: usize = 50; // 5×5 regiões × 2 épocas
const D_MAX: f32 = 2.85; // raio normalizado onde a frente zera
const D_TAPER: f32 = 2.25; // início do afunilamento suave até D_MAX

/// Vista pública de uma frente (debug, nuvens no mapa, trovão distante).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrenteVista {
    pub id: u64,
    /// Centro em blocos [x, z] neste instante.
    pub centro: [f64; 2],
    /// Velocidade em blocos/s.
    pub velocidade: [f32; 2],
    pub sigma_maior: f32,
    pub sigma_menor: f32,
    /// Envelope de nascimento/dissipação 0..1.
    pub amplitude: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Frente {
    vista: FrenteVista,
    rumo: [f32; 2],
    frio: f32,
    umidade: f32,
    precip: f32,
    tempestade: f32,
}

/// Clima bruto somado das frentes, antes de terreno/relógio.
#[derive(Clone, Copy, Debug, Default)]
struct Bruto {
    vento: [f32; 2],
    resfriamento: f32,
    umidade: f32,
    precip: f32,
    nuvem: f32,
    tempestade: f32,
}

/// O campo climático de um mundo. Só guarda a seed: todo o resto é
/// derivado por consulta, então não há estado para salvar nem dessincronizar.
#[derive(Clone, Copy, Debug)]
pub struct Campo {
    seed: u64,
}

/// Instante + região preparados: as frentes candidatas já resolvidas,
/// para amostrar muitos pontos (ouvinte, células, partículas) sem
/// re-hashear. Amostrar fora da região preparada cai no caminho
/// canônico do campo — mesmo resultado, só mais lento; cache nunca
/// muda o clima.
#[derive(Clone, Debug)]
pub struct Preparado {
    campo: Campo,
    ms: Millis,
    regiao: [i32; 2],
    frentes: [Frente; CANDIDATAS],
    len: usize,
}

impl Campo {
    pub const fn novo(seed: u64) -> Self {
        Self { seed }
    }
    pub const fn seed(self) -> u64 {
        self.seed
    }
    /// Amostra avulsa em (x, z) blocos, no instante `ms`.
    pub fn amostrar(&self, x: f32, z: f32, ms: Millis, terreno: Terreno) -> Ambiente {
        self.preparar(x, z, ms).amostrar(x, z, terreno)
    }
    /// Resolve as frentes que podem influenciar a região de (x, z) em
    /// `ms`. Chamar 1×/frame (ou por lote de chunks) e reusar.
    pub fn preparar(&self, x: f32, z: f32, ms: Millis) -> Preparado {
        let regiao = [
            (x.floor() as i32).div_euclid(MACRO_BLOCOS),
            (z.floor() as i32).div_euclid(MACRO_BLOCOS),
        ];
        let mut p = Preparado {
            campo: *self,
            ms,
            regiao,
            frentes: [Frente::default(); CANDIDATAS],
            len: 0,
        };
        let epoca = ms / EPOCA_MS;
        // Ordem de soma fixa (região, depois época): o resultado em
        // ponto flutuante é idêntico independente de cache/ordem de
        // consulta e após recarregar o mundo.
        for rz in regiao[1] - 2..=regiao[1] + 2 {
            for rx in regiao[0] - 2..=regiao[0] + 2 {
                for e in epoca.saturating_sub(1)..=epoca {
                    if let Some(frente) = frente_em(self.seed, rx, rz, e, ms) {
                        p.frentes[p.len] = frente;
                        p.len += 1;
                    }
                }
            }
        }
        p
    }
}

impl Preparado {
    pub const fn millis(&self) -> Millis {
        self.ms
    }
    pub const fn seed(&self) -> u64 {
        self.campo.seed
    }
    pub fn frentes(&self) -> impl Iterator<Item = FrenteVista> + '_ {
        self.frentes[..self.len].iter().map(|f| f.vista)
    }
    pub fn amostrar(&self, x: f32, z: f32, terreno: Terreno) -> Ambiente {
        if [(x.floor() as i32).div_euclid(MACRO_BLOCOS),
            (z.floor() as i32).div_euclid(MACRO_BLOCOS)] != self.regiao
        {
            return self.campo.amostrar(x, z, self.ms, terreno);
        }
        let mut b = Bruto::default();
        let mut influencia = 0.0;
        for f in &self.frentes[..self.len] {
            let u = (x as f64 - f.vista.centro[0]) as f32;
            let v = (z as f64 - f.vista.centro[1]) as f32;
            // Elipse orientada pelo rumo; a borda zera com derivada
            // zero (taper), sem degrau regional nem temporal.
            let a = (u * f.rumo[0] + v * f.rumo[1]) / f.vista.sigma_maior;
            let c = (-u * f.rumo[1] + v * f.rumo[0]) / f.vista.sigma_menor;
            let r2 = a * a + c * c;
            if r2 >= D_MAX * D_MAX {
                continue;
            }
            let taper = 1.0 - smoothstep(D_TAPER * D_TAPER, D_MAX * D_MAX, r2);
            let h = (-0.5 * r2).exp() * taper * f.vista.amplitude;
            if h == 0.0 {
                continue;
            }
            influencia += h;
            b.resfriamento += h * f.frio;
            b.umidade += h * f.umidade;
            b.precip += h * f.precip;
            b.nuvem += h;
            // Núcleo de tempestade mais concentrado que a chuva.
            b.tempestade += (-1.9 * r2).exp() * taper * f.vista.amplitude * f.tempestade;
            b.vento[0] += h * f.rumo[0] * 6.4;
            b.vento[1] += h * f.rumo[1] * 6.4;
        }
        // Frentes sobrepostas saturam em vez de somar sem teto.
        let norma = influencia.max(1.0);
        b.resfriamento /= norma;
        b.umidade /= norma;
        b.precip /= norma;
        b.nuvem /= norma;
        b.tempestade /= norma;
        b.vento[0] /= norma;
        b.vento[1] /= norma;
        Ambiente::derivar(self.ms, terreno, b)
    }
}

/// A frente (se houver) nascida na região (rx, rz) na época `ep`, vista
/// no instante `ms`. Nascimento/dissipação suaves (180 s / 230 s de
/// rampa), vida total ~20–27 min, deriva de 0,5–0,85 blocos/s.
fn frente_em(seed: u64, rx: i32, rz: i32, ep: u64, ms: Millis) -> Option<Frente> {
    let id = mistura(
        seed ^ mistura((rx as u32 as u64).wrapping_add(0x5745_5354))
            ^ mistura((rz as u32 as u64).wrapping_add(0x4e4f_5254))
            ^ mistura(ep.wrapping_add(0x4550_4f43)),
    );
    let u = |tag: u64| unitario_hash(mistura(id ^ tag));
    if u(0) < 0.30 {
        return None; // região/época sem frente
    }
    let inicio = ep
        .saturating_mul(EPOCA_MS)
        .saturating_add((u(1) * 230_000.0) as u64);
    let decorrido = ms.checked_sub(inicio)?;
    let vida = 1_200_000 + (u(2) * 400_000.0) as u64;
    if decorrido >= vida {
        return None;
    }
    // Vida máxima (1,76 M ms) + atraso máximo de nascimento (230 k)
    // < 2 épocas (2,4 M): só época atual e anterior podem estar vivas.
    let idade = decorrido as f32 * 0.001;
    let total = vida as f32 * 0.001;
    let amplitude =
        smoothstep(0.0, 180.0, idade) * (1.0 - smoothstep(total - 230.0, total, idade));
    if amplitude == 0.0 {
        return None;
    }
    let (sn, cs) = (u(3) * std::f32::consts::TAU).sin_cos();
    let velocidade_escalar = 0.50 + 0.35 * u(4);
    let velocidade = [cs * velocidade_escalar, sn * velocidade_escalar];
    let sigma_maior = 260.0 + 120.0 * u(5);
    let sigma_menor = 150.0 + 80.0 * u(6);
    // Centro sorteado na região inteira (não só perto do meio): sem
    // isso, cantos de região ficariam secos para sempre.
    let centro = [
        rx as f64 * MACRO_BLOCOS as f64
            + (u(7) as f64 * MACRO_BLOCOS as f64)
            + (velocidade[0] * (idade - total * 0.5)) as f64,
        rz as f64 * MACRO_BLOCOS as f64
            + (u(8) as f64 * MACRO_BLOCOS as f64)
            + (velocidade[1] * (idade - total * 0.5)) as f64,
    ];
    // Alcance máximo a partir do centro regional ≤ 768 (sorteio) +
    // 0,85·800 (deriva) + 2,85·380 (raio) = 2531 < 2·1536: varrer
    // 5×5 regiões basta, nenhuma frente de fora contribui.
    Some(Frente {
        vista: FrenteVista { id, centro, velocidade, sigma_maior, sigma_menor, amplitude },
        rumo: [cs, sn],
        frio: -1.0 - 4.2 * u(9),
        umidade: 0.35 + 0.31 * u(10),
        precip: 0.40 + 0.42 * u(11),
        tempestade: 0.4 + 0.55 * u(12),
    })
}

// ---------------------------------------------------------------------
// Filtro suavizado (estado do consumidor, nunca do campo)
// ---------------------------------------------------------------------

/// Suavização exponencial por variável, cada uma com sua constante:
/// exposição reage em frações de segundo (entrar sob o beiral), chuva
/// em segundos, temperatura/umidade em dezenas de segundos (atravessar
/// a frente não é um degrau). Um filtro por consumidor (ouvinte, HUD).
/// Voltar o relógio devolve `None`: reinicialize com [`Suavizado::reiniciar`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Suavizado {
    atual: Option<(Millis, Ambiente)>,
}
impl Suavizado {
    pub fn atual(&self) -> Option<(Millis, Ambiente)> {
        self.atual
    }
    pub fn reiniciar(&mut self) {
        self.atual = None;
    }
    /// Avança o filtro até `ms` mirando `alvo`; devolve o ambiente
    /// suavizado. Primeira chamada (ou após reiniciar) adota o alvo.
    pub fn atualizar(&mut self, ms: Millis, alvo: Ambiente) -> Option<Ambiente> {
        let Some((ultimo, anterior)) = self.atual else {
            Ambiente::de_floats(alvo.floats())?;
            self.atual = Some((ms, alvo));
            return Some(alvo);
        };
        let dt = (ms.checked_sub(ultimo)? as f32) * 0.001;
        if dt == 0.0 {
            return Some(anterior);
        }
        // Constantes de tempo (s) na ordem de Ambiente::floats.
        let tau = [
            22.0, // temperatura
            32.0, // umidade
            3.0,  // vento x
            3.0,  // vento z
            7.0,  // precipitação
            10.0, // fração de neve
            7.0,  // chuva (recomposta abaixo)
            7.0,  // neve (recomposta abaixo)
            18.0, // nuvem
            5.0,  // tempestade
            24.0, // neblina
            4.0,  // solar
            0.5,  // exposição céu
            0.25, // exposição chuva
            0.6,  // exposição vento
        ];
        let a = anterior.floats();
        let b = alvo.floats();
        let mut v = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * alpha(dt, tau[i]));
        // Mantém chuva + neve = precipitação exatos após filtrar.
        v[7] = v[4] * v[5];
        v[6] = v[4] - v[7];
        let valor = Ambiente::de_floats(v)?;
        self.atual = Some((ms, valor));
        Some(valor)
    }
}

// ---------------------------------------------------------------------
// Superfícies por chunk: molhado e neve acumulada (células 4×4)
// ---------------------------------------------------------------------

/// Células por lado do chunk (4×4 = 16 células, cada uma cobre 4×4 blocos).
pub const CELULAS_LADO: usize = 4;
pub const CELULAS: usize = CELULAS_LADO * CELULAS_LADO;
/// Passo máximo aplicado de uma vez. Tempo além disso (chunk
/// descarregado, mundo fechado) é esquecido — sem dívida.
pub const PASSO_MAX_MS: Millis = 60_000;
/// Teto de registros retidos (proteção de memória; descarte via
/// [`Superficies::retirar`] ao descarregar o chunk).
pub const MAX_REGISTROS: usize = 65_536;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ChaveChunk {
    pub x: i32,
    pub z: i32,
}
impl ChaveChunk {
    /// Centro em blocos da célula `indice` (0..16, linha-major em z).
    pub fn centro_celula(self, indice: usize) -> Option<[i32; 2]> {
        if indice >= CELULAS {
            return None;
        }
        let desloc = |i: usize| i as i32 * 4 + 2;
        Some([
            self.x.checked_mul(16)?.checked_add(desloc(indice % CELULAS_LADO))?,
            self.z.checked_mul(16)?.checked_add(desloc(indice / CELULAS_LADO))?,
        ])
    }
    /// Índice da célula que cobre o bloco local (0..16, 0..16).
    pub fn indice_local(local_x: i32, local_z: i32) -> Option<usize> {
        if !(0..16).contains(&local_x) || !(0..16).contains(&local_z) {
            return None;
        }
        Some((local_z / 4) as usize * CELULAS_LADO + (local_x / 4) as usize)
    }
}

/// Estado de uma célula 4×4: `molhado` (escurece/brilha o chão) e
/// `neve` (camada acumulada), 0..1 cada.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Celula {
    pub molhado: f32,
    pub neve: f32,
}
impl Celula {
    fn avancar(&mut self, env: Ambiente, secs: f32) {
        let sol = env.solar * env.exposicao.ceu;
        let chuva = env.chuva_local();
        let neve = env.neve_local();
        let vento = env.vento_local();
        let calor = env.temperatura_c.max(0.0);
        // Derreter: calor + sol + chuva morna; a água do degelo molha.
        let degelo = 1.0 - (-secs * (0.0017 * calor + 0.016 * sol + 0.012 * chuva)).exp();
        let derretido = self.neve * degelo;
        self.neve -= derretido;
        // Acumular: ~tau de 70 s sob neve cheia.
        let acumulo = 0.014 * neve;
        if acumulo > 0.0 {
            self.neve += (1.0 - self.neve) * alpha(secs, 1.0 / acumulo);
        }
        // Molhar vs secar como equilíbrio: chuva empurra para 1, sol/
        // vento/calor/ar seco puxam para 0; umidade alta quase não seca.
        let fonte = 0.082 * chuva;
        let secagem =
            (1.0 - env.umidade) * (0.0011 + 0.016 * sol + 0.0028 * vento + 0.00085 * calor);
        let soma = fonte + secagem;
        if soma > 0.0 {
            let alvo = fonte / soma;
            self.molhado += (alvo - self.molhado) * alpha(secs, 1.0 / soma);
        }
        self.molhado = (self.molhado + 0.72 * derretido * (1.0 - self.molhado)).clamp(0.0, 1.0);
        self.neve = self.neve.clamp(0.0, 1.0);
    }
}

/// Superfície retida de um chunk + instante da última atualização.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Superficie {
    pub celulas: [Celula; CELULAS],
    pub ultimo_ms: Millis,
}

/// Registro de superfícies dos chunks ativos/retidos. O integrador
/// chama [`Superficies::atualizar`] em rodízio só para chunks
/// carregados; ao descarregar, [`Superficies::retirar`] entrega o
/// estado para o save e libera o registro.
#[derive(Clone, Debug, Default)]
pub struct Superficies {
    mapa: BTreeMap<ChaveChunk, Superficie>,
}
impl Superficies {
    #[cfg(feature="qa-live-stream-telemetry")]
    pub(crate) fn live_hash<H:std::hash::Hasher>(&self,h:&mut H){
        use std::hash::Hash;
        self.mapa.len().hash(h);
        for (key,surface) in &self.mapa{key.x.hash(h);key.z.hash(h);surface.ultimo_ms.hash(h);
            for c in &surface.celulas{c.molhado.to_bits().hash(h);c.neve.to_bits().hash(h);}}
    }
    pub fn novo() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.mapa.len()
    }
    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }
    pub fn obter(&self, chave: ChaveChunk) -> Option<&Superficie> {
        self.mapa.get(&chave)
    }
    /// Célula que cobre o bloco local, se o chunk estiver registrado.
    pub fn celula(&self, chave: ChaveChunk, local_x: i32, local_z: i32) -> Option<Celula> {
        let indice = ChaveChunk::indice_local(local_x, local_z)?;
        self.mapa.get(&chave).map(|s| s.celulas[indice])
    }

    /// Avança um chunk por `dt_ms` de tempo *ativo* (clampado a
    /// [`PASSO_MAX_MS`]; o excesso é descartado, sem dívida) usando o
    /// clima de `preparado` no centro de cada célula e o terreno de
    /// cada célula (altitude/exposição próprias: telhado ≠ rua).
    /// Devolve os ms efetivamente aplicados (0 = recusado: seed
    /// divergente, chunk fora do mundo endereçável ou teto atingido).
    pub fn atualizar(
        &mut self,
        preparado: &Preparado,
        chave: ChaveChunk,
        terrenos: &[Terreno; CELULAS],
        dt_ms: Millis,
    ) -> Millis {
        if chave.centro_celula(CELULAS - 1).is_none() || dt_ms == 0 {
            return 0;
        }
        if !self.mapa.contains_key(&chave) && self.mapa.len() >= MAX_REGISTROS {
            return 0;
        }
        if self
            .mapa
            .get(&chave)
            .is_some_and(|s| preparado.millis() < s.ultimo_ms)
        {
            return 0;
        }
        let aplicado = dt_ms.min(PASSO_MAX_MS);
        let superficie = self.mapa.entry(chave).or_default();
        for (i, (celula, terreno)) in superficie.celulas.iter_mut().zip(terrenos.iter()).enumerate()
        {
            let [x, z] = chave.centro_celula(i).expect("chunk verificado acima");
            celula.avancar(
                preparado.amostrar(x as f32, z as f32, *terreno),
                aplicado as f32 * 0.001,
            );
        }
        superficie.ultimo_ms = preparado.millis();
        aplicado
    }

    /// Restaura estado vindo do save. Recusa valores fora de 0..1,
    /// duplicata ou teto atingido (o integrador decide o descarte).
    pub fn restaurar(&mut self, chave: ChaveChunk, superficie: Superficie) -> bool {
        if chave.centro_celula(CELULAS - 1).is_none()
            || self.mapa.len() >= MAX_REGISTROS
            || self.mapa.contains_key(&chave)
            || superficie
                .celulas
                .iter()
                .any(|c| !(0.0..=1.0).contains(&c.molhado) || !(0.0..=1.0).contains(&c.neve))
        {
            return false;
        }
        self.mapa.insert(chave, superficie);
        true
    }
    /// Remove e devolve o estado (para salvar ao descarregar o chunk).
    pub fn retirar(&mut self, chave: ChaveChunk) -> Option<Superficie> {
        self.mapa.remove(&chave)
    }
}

// ---------------------------------------------------------------------
// Abrigo acústico contínuo
// ---------------------------------------------------------------------

/// Sondas de exposição ao redor do ouvinte: `acima` = fração de céu
/// aberto na vertical (1 = céu aberto, 0 = telhado/dossel fechado);
/// `redor` = fração de céu aberto em sondas laterais (ex.: 8 direções
/// a alguns blocos, ou aberturas/janelas). Valores fora de 0..1 são
/// clampados; `redor` vazio equivale a `acima`.
#[derive(Clone, Copy, Debug)]
pub struct SondasAbrigo<'a> {
    pub acima: f32,
    pub redor: &'a [f32],
}

/// Ganhos 0..1 para misturar as camadas de áudio ambiente. Multiplique
/// cada um pela intensidade do clima (chuva, vento) no integrador.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MisturaAbrigo {
    /// Chuva caindo ao redor do ouvinte (céu aberto).
    pub chuva_direta: f32,
    /// Chuva batendo na cobertura acima (telhado, dossel, beiral).
    pub chuva_teto: f32,
    /// Exterior abafado vazando pelas aberturas (dentro de casa).
    pub exterior_abafado: f32,
    /// Vento percebido no ouvinte.
    pub vento: f32,
}

/// Mistura contínua entre aberto → árvore → beiral → casa → caverna,
/// só das sondas de exposição: sem degraus, monotônica em cada sonda.
/// Referências (acima, média do redor) → (direta, teto, abafado, vento):
/// aberto (1, 1) → (1, 0, 1, 1); árvore (0,4, 0,75) → (~0,25, ~0,5,
/// ~0,6, ~0,7); beiral (0, 0,55) → (0, 1, ~0,37, ~0,45); casa
/// (0, 0,15) → (0, ~0,55, ~0,05, ~0,14); caverna (0, 0) → tudo 0.
/// Limitação honesta: sondas iguais não distinguem telha fina de
/// pedra grossa — na prática o `redor` separa casa (aberturas) de
/// caverna (nada), mas espessura do teto não entra na conta.
pub fn mistura_abrigo(sondas: SondasAbrigo) -> MisturaAbrigo {
    let acima = unitario(sondas.acima);
    let redor = if sondas.redor.is_empty() {
        acima
    } else {
        sondas.redor.iter().map(|&f| unitario(f)).sum::<f32>() / sondas.redor.len() as f32
    };
    let cobertura = 1.0 - acima;
    MisturaAbrigo {
        chuva_direta: acima.powf(1.5),
        // Teto audível quando há cobertura E exterior por perto: some
        // na caverna (redor→0) e cede para a chuva direta no aberto.
        chuva_teto: cobertura
            * smoothstep(0.02, 0.35, redor)
            * (1.0 - 0.45 * smoothstep(0.6, 1.0, redor)),
        exterior_abafado: (0.9 * redor.powf(1.5) + 0.1 * acima * redor).clamp(0.0, 1.0),
        vento: (0.25 * acima + 0.75 * redor).powf(0.9),
    }
}

// ---------------------------------------------------------------------
// Neblina de vale analítica
// ---------------------------------------------------------------------

/// Centro da camada de neblina no Y interno (logo acima do mar/vales).
pub const NEBLINA_Y_MEIO: f32 = 140.0;
/// Espessura característica da camada, em blocos.
pub const NEBLINA_ESPESSURA: f32 = 7.0;
/// Coeficiente de extinção por bloco com força 1 dentro da camada.
const NEBLINA_K: f32 = 0.008;

fn softplus(x: f32) -> f32 {
    // ln(1 + e^x) estável para |x| grande.
    if x > 20.0 {
        x
    } else if x < -20.0 {
        0.0
    } else {
        (1.0 + x.exp()).ln()
    }
}

/// Opacidade 0..1 da neblina de vale ao longo do raio câmera→alvo,
/// integrando analiticamente a densidade da camada (logística em Y:
/// vale cheio, pico limpo) entre `camera_y` e `alvo_y` (Y interno) ao
/// longo de `distancia` blocos, com `forca` = `Ambiente::neblina`.
/// Perto mantém contraste (opacidade ~ proporcional à distância
/// curta); olhar do pico para o vale enche só o trecho baixo do raio;
/// pico→pico fica limpo. O integrador mistura a cor da neblina com
/// este alfa por fragmento/vértice, sem raymarch.
pub fn neblina_vale(camera_y: f32, alvo_y: f32, distancia: f32, forca: f32) -> f32 {
    let forca = unitario(forca);
    let distancia = limitado(distancia, 0.0, 100_000.0);
    if forca == 0.0 || distancia == 0.0 {
        return 0.0;
    }
    let yc = limitado(camera_y, -256.0, 1024.0);
    let yt = limitado(alvo_y, -256.0, 1024.0);
    // ∫0^L ds / (1 + e^((y(s)-y_meio)/H)), y linear em s.
    // Com u = (y - y_meio)/H: ∫ du/(1+e^u) = -softplus(-u).
    let integral = if (yt - yc).abs() < 1e-4 {
        let u = (yc - NEBLINA_Y_MEIO) / NEBLINA_ESPESSURA;
        distancia / (1.0 + u.exp().min(1e9))
    } else {
        let uc = (yc - NEBLINA_Y_MEIO) / NEBLINA_ESPESSURA;
        let ut = (yt - NEBLINA_Y_MEIO) / NEBLINA_ESPESSURA;
        // (H·L/(yt-yc)) · [softplus(-uc) - softplus(-ut)]
        (NEBLINA_ESPESSURA * distancia / (yt - yc)) * (softplus(-uc) - softplus(-ut))
    };
    let tau = forca * NEBLINA_K * integral.max(0.0);
    1.0 - (-tau).exp()
}

// ---------------------------------------------------------------------
// Partículas ambientes (pool puro, teto rígido, posições analíticas)
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TipoParticula {
    #[default]
    Folha,
    VagaLume,
    Spray,
    Polen,
    Poeira,
    Respingo,
}
impl TipoParticula {
    pub const TODOS: [Self; 6] = [
        Self::Folha,
        Self::VagaLume,
        Self::Spray,
        Self::Polen,
        Self::Poeira,
        Self::Respingo,
    ];
    /// Teto por tipo; a soma é [`MAX_PARTICULAS`].
    pub const fn teto(self) -> usize {
        match self {
            Self::Folha => 160,
            Self::VagaLume => 96,
            Self::Spray => 128,
            Self::Polen => 96,
            Self::Poeira => 80,
            Self::Respingo => 80,
        }
    }
}
/// Teto total do pool (soma dos tetos por tipo).
pub const MAX_PARTICULAS: usize = 640;

/// Uma partícula pronta para desenhar (quad/billboard do integrador).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particula {
    pub tipo: TipoParticula,
    /// Posição no mundo [x, y, z] (Y interno).
    pub pos: [f32; 3],
    /// Velocidade instantânea em blocos/s (orientar/esticar o quad).
    pub vel: [f32; 3],
    /// Tamanho em blocos.
    pub tamanho: f32,
    /// Opacidade 0..1 (já inclui fade de nascimento/morte e distância).
    pub alfa: f32,
    /// Fase do ciclo de vida 0..1 (piscar do vaga-lume, giro da folha).
    pub fase: f32,
}

/// Condições locais que dosam cada tipo. Intensidades 0..1.
///
/// Correção pós-v12: folha/pólen/vaga-lume NÃO nascem mais numa
/// caixa uniforme ao redor do olho (era folha no céu aberto voando,
/// quadradinho bege flutuando na ravina — capturas do David). Elas
/// nascem em `copas`: âncoras reais de bloco de folhas varridas do
/// mundo pelo integrador. Sem copa por perto, dose zero.
#[derive(Clone, Copy, Debug)]
pub struct ContextoParticulas<'a> {
    /// Vento atmosférico [x, z] em blocos/s (de `Ambiente::vento`).
    pub vento: [f32; 2],
    pub chuva: f32,
    /// Insolação 0..1 (de `Ambiente::solar`): pólen de dia, vaga-lume à noite.
    pub solar: f32,
    pub umidade: f32,
    /// Vegetação/dossel ao redor 0..1 (folha, vaga-lume, pólen).
    pub vegetacao: f32,
    /// Intensidade de spray (cachoeira/rebentação) 0..1 e sua âncora
    /// no mundo; sem âncora (`None`) não há spray.
    pub spray: f32,
    pub spray_ancora: Option<[f32; 3]>,
    /// Y do solo sob o centro (respingo nasce nele).
    pub altura_solo: f32,
    /// Âncoras de copa: voxel inteiro [x, y, z] de folhas reais com
    /// ar imediatamente abaixo, só de chunks carregados (contrato
    /// do PR #8). Folha nasce dentro da projeção X/Z do voxel e cai
    /// dele; pólen/vaga-lume rondam o centro. Lista vazia = dose 0.
    pub copas: &'a [[i32; 3]],
}
impl Default for ContextoParticulas<'_> {
    fn default() -> Self {
        Self {
            vento: [0.0, 0.0],
            chuva: 0.0,
            solar: 1.0,
            umidade: 0.5,
            vegetacao: 0.0,
            spray: 0.0,
            spray_ancora: None,
            altura_solo: ALTITUDE_MAR,
            copas: &[],
        }
    }
}

/// Invalida âncoras de copa afetadas por edição/descarregamento,
/// sem varrer o mundo de novo: sai a âncora cujo voxel foi editado
/// (folha quebrada), cujo ar imediatamente abaixo foi tapado
/// (edição em `ancora - [0, 1, 0]`) ou cujo chunk descarregou.
/// A coleta a 4 Hz continua sendo quem descobre âncoras novas;
/// isto só impede a âncora morta de emitir folha até o próximo
/// tick (~250 ms; revisão do dot na v14). Chunk = 16 blocos,
/// `div_euclid` para coordenada negativa cair no chunk certo.
pub fn invalidar_copas(
    copas: &mut Vec<[i32; 3]>,
    edicoes: &[[i32; 3]],
    descarregados: &[[i32; 2]],
) {
    if copas.is_empty() || (edicoes.is_empty() && descarregados.is_empty()) {
        return;
    }
    // Custo (revisão do dot na v14): copas <= 289 (grade 17x17 da
    // coleta) e edições <= 16384 (teto do registro do mundo). A
    // varredura copas x edições chegaria a ~4,7 milhões de
    // comparações num lote de fluidos; acima do limiar, conjuntos
    // hash tornam o custo linear em copas + edições. Abaixo dele,
    // a varredura direta evita alocar.
    if edicoes.len() + descarregados.len() > 32 {
        use std::collections::HashSet;
        // Conjunto pequeno do lado das copas (<= 289 âncoras +
        // ar abaixo de cada uma) e varredura das edições contra
        // ele: linear em copas + edições, sem montar conjunto
        // das 16384 edições possíveis.
        #[derive(Default)]
        struct HashRapido(u64);
        impl std::hash::Hasher for HashRapido {
            fn finish(&self) -> u64 { self.0 }
            fn write(&mut self, bytes: &[u8]) {
                for &b in bytes { self.write_u64(b as u64); }
            }
            fn write_i32(&mut self, n: i32) { self.write_u64(n as u32 as u64); }
            fn write_u64(&mut self, n: u64) {
                self.0 = (self.0 ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                self.0 ^= self.0 >> 29;
            }
        }
        type Conjunto<T> = HashSet<T, std::hash::BuildHasherDefault<HashRapido>>;
        // Marca o voxel editado, não um único índice de copa: uma
        // edição pode atingir duas âncoras vizinhas na vertical.
        let mut sensiveis: std::collections::HashMap<[i32; 3], bool,
            std::hash::BuildHasherDefault<HashRapido>> =
            std::collections::HashMap::with_capacity_and_hasher(copas.len() * 2, Default::default());
        let mut baixos = [i32::MAX; 3];
        let mut altos = [i32::MIN; 3];
        for &[x,y,z] in copas.iter() {
            sensiveis.insert([x,y,z], false);
            sensiveis.insert([x,y-1,z], false);
            baixos = [baixos[0].min(x), baixos[1].min(y-1), baixos[2].min(z)];
            altos = [altos[0].max(x), altos[1].max(y), altos[2].max(z)];
        }
        let chunks: Conjunto<[i32; 2]> = descarregados.iter().copied().collect();
        for e in edicoes {
            let [x,y,z] = *e;
            // Lotes distantes não precisam sequer entrar no hash.
            if x < baixos[0] || x > altos[0] || z < baixos[2] || z > altos[2]
                || y < baixos[1] || y > altos[1] { continue; }
            if let Some(editada) = sensiveis.get_mut(e) {
                *editada = true;
            }
        }
        let editada = |p| sensiveis.get(&p).copied().unwrap_or(false);
        copas.retain(|&[x,y,z]| {
            !editada([x,y,z]) && !editada([x,y-1,z])
                && !chunks.contains(&[x.div_euclid(16), z.div_euclid(16)])
        });
        return;
    }
    copas.retain(|ancora| {
        let editada = edicoes.iter().any(|e| {
            *e == *ancora || *e == [ancora[0], ancora[1] - 1, ancora[2]]
        });
        let descarregada = descarregados
            .iter()
            .any(|c| *c == [ancora[0].div_euclid(16), ancora[2].div_euclid(16)]);
        !editada && !descarregada
    });
}

/// Raio da caixa de partículas ao redor do centro, em blocos.
const RAIO_PARTICULAS: f32 = 26.0;

/// Preenche `saida` com as partículas ambientes do instante `ms` ao
/// redor de `centro` (jogador/câmera) e devolve quantas escreveu
/// (≤ `saida.len()` e ≤ [`MAX_PARTICULAS`], respeitando o teto de cada
/// tipo). Determinístico por (seed, ms, centro, contexto): posições
/// analíticas ancoradas no mundo (grade de 8 blocos + hash por
/// partícula/ciclo), sem estado entre frames — pausar, salvar e
/// recarregar reproduz o mesmo quadro. Reuse o mesmo buffer todo frame.
pub fn particulas(
    seed: u64,
    ms: Millis,
    centro: [f32; 3],
    ctx: &ContextoParticulas<'_>,
    saida: &mut [Particula],
) -> usize {
    let t = ms as f64 * 0.001;
    let vento_norma = ctx.vento[0].hypot(ctx.vento[1]);
    let chuva = unitario(ctx.chuva);
    let solar = unitario(ctx.solar);
    let umidade = unitario(ctx.umidade);
    let vegetacao = unitario(ctx.vegetacao);
    // Origem ancorada: só muda quando o centro cruza a grade de 8
    // blocos, e o fade por distância esconde a troca de conjunto.
    let origem = [
        (centro[0] / 8.0).round() * 8.0,
        centro[1],
        (centro[2] / 8.0).round() * 8.0,
    ];
    // Dose de cada tipo a partir das condições. Sem copa real por
    // perto não há folha/pólen/vaga-lume (céu aberto não tem dossel).
    let tem_copa = if ctx.copas.is_empty() { 0.0 } else { 1.0 };
    let doses = [
        // Folha: dossel + vento arrancando, chuva derruba.
        tem_copa * vegetacao * (0.25 + 0.75 * (vento_norma / 9.0).min(1.0)) * (1.0 - 0.6 * chuva),
        // Vaga-lume: noite, úmido, vegetação, sem chuva forte.
        tem_copa * vegetacao * (1.0 - smoothstep(0.03, 0.30, solar)) * smoothstep(0.35, 0.75, umidade)
            * (1.0 - smoothstep(0.25, 0.70, chuva)),
        // Spray: só com âncora (cachoeira/rebentação).
        if ctx.spray_ancora.is_some() { unitario(ctx.spray) } else { 0.0 },
        // Pólen: dia, vegetação, ar seco e calmo.
        tem_copa * vegetacao * smoothstep(0.15, 0.60, solar) * (1.0 - umidade * 0.7)
            * (1.0 - 0.7 * chuva),
        // Poeira: ar seco + vento (deserto, estrada, sotavento).
        (1.0 - smoothstep(0.25, 0.60, umidade)) * (0.2 + 0.8 * (vento_norma / 8.0).min(1.0))
            * (1.0 - chuva),
        // Respingo: chuva batendo no solo.
        chuva,
    ];

    let mut escritas = 0;
    for (ti, tipo) in TipoParticula::TODOS.iter().enumerate() {
        let mut quantidade = (tipo.teto() as f32 * doses[ti].clamp(0.0, 1.0)).round() as usize;
        if *tipo == TipoParticula::Folha {
            // Contrato PR #8: no máximo 4 folhas por âncora.
            quantidade = quantidade.min(4 * ctx.copas.len());
        }
        for i in 0..quantidade {
            if escritas >= saida.len() {
                return escritas;
            }
            if let Some(p) = particula(seed, *tipo, i, t, origem, centro, ctx) {
                saida[escritas] = p;
                escritas += 1;
            }
        }
    }
    escritas
}

/// Vida típica de cada tipo, em segundos.
fn vida(tipo: TipoParticula) -> f64 {
    match tipo {
        TipoParticula::Folha => 4.5,
        TipoParticula::VagaLume => 9.0,
        TipoParticula::Spray => 1.6,
        TipoParticula::Polen => 11.0,
        TipoParticula::Poeira => 5.0,
        TipoParticula::Respingo => 0.45,
    }
}

fn particula(
    seed: u64,
    tipo: TipoParticula,
    indice: usize,
    t: f64,
    origem: [f32; 3],
    centro: [f32; 3],
    ctx: &ContextoParticulas<'_>,
) -> Option<Particula> {
    // Identidade estável: (seed, tipo, índice). O ciclo de vida troca
    // os sorteios a cada renascimento; a fase desenha o movimento.
    let base = mistura(
        seed ^ mistura((tipo as u64).wrapping_add(0x5041_5254))
            ^ mistura((indice as u64).wrapping_add(0x494e_4458)),
    );
    let vida = vida(tipo) * (0.7 + 0.6 * unitario_hash(mistura(base ^ 0x5649_4441)) as f64);
    let relogio = t + unitario_hash(mistura(base ^ 0x4641_5345)) as f64 * vida;
    let ciclo = (relogio / vida).floor();
    let fase = (relogio / vida - ciclo) as f32;
    // Sorteios deste ciclo, ancorados também na célula da origem:
    // andar dentro da grade não arrasta as partículas junto.
    let celula = mistura(
        ((origem[0] / 8.0) as i32 as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ ((origem[2] / 8.0) as i32 as u32 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f),
    );
    let sorteio = mistura(base ^ mistura(ciclo as u64 ^ 0x4349_434c) ^ celula);
    let u = |tag: u64| unitario_hash(mistura(sorteio ^ tag));
    let tau = std::f32::consts::TAU;
    let idade = fase * vida as f32;
    let fade_vida = smoothstep(0.0, 0.12, fase) * (1.0 - smoothstep(0.82, 1.0, fase));
    let vento = ctx.vento;

    // Âncora de copa desta partícula/ciclo (folha, vaga-lume, pólen).
    let copa = |tag: u64| -> Option<[i32; 3]> {
        if ctx.copas.is_empty() {
            None
        } else {
            let i = (u(tag) * ctx.copas.len() as f32) as usize;
            Some(ctx.copas[i.min(ctx.copas.len() - 1)])
        }
    };
    // Folha: índice fixo copas[indice % N] garante o teto de 4
    // POR copa de verdade, com quantidade <= 4*N. Sorteio livre
    // aglomerava até 40 numa âncora; rodízio girando pelo ciclo
    // também falhava (revalidação do dot na v14: com duas copas,
    // 103/128 amostras acima de 4 numa copa, pico 7), porque o
    // ciclo difere por índice e o giro desequilibra a divisão.
    let copa_folha = |indice: usize| -> Option<[i32; 3]> {
        if ctx.copas.is_empty() {
            None
        } else {
            Some(ctx.copas[indice % ctx.copas.len()])
        }
    };
    let centro_copa = |v: [i32; 3]| [v[0] as f32 + 0.5, v[1] as f32 + 0.5, v[2] as f32 + 0.5];

    let (pos, vel, tamanho, alfa) = match tipo {
        TipoParticula::Folha => {
            // Nasce DENTRO da projeção X/Z do voxel de folhas, logo
            // abaixo da face inferior (ar garantido pelo contrato),
            // e cai balançando — nunca no céu nem fora da copa ao
            // nascer (98/112 fora na v14, revisão do dot).
            let voxel = copa_folha(indice)?;
            let x0 = voxel[0] as f32 + 0.05 + u(1) * 0.9;
            let z0 = voxel[2] as f32 + 0.05 + u(2) * 0.9;
            let y0 = voxel[1] as f32 - 0.05 - u(3) * 0.25;
            let balanco = (idade * (1.6 + u(4)) + u(5) * tau).sin();
            // Deriva cresce com a idade e tem teto: folha recém-
            // nascida fica sob o voxel; depois deriva no máximo
            // ~1,6 bloco do centro da âncora, sempre abaixo dela.
            let rampa = (idade / 2.5).min(1.0).powi(2);
            let cx = voxel[0] as f32 + 0.5;
            let cz = voxel[2] as f32 + 0.5;
            let dx = (x0 - cx + (vento[0] * 0.10 * idade + balanco * 0.5) * rampa)
                .clamp(-1.6, 1.6);
            let dz = (z0 - cz + (vento[1] * 0.10 * idade
                + (idade * 1.3 + u(7) * tau).cos() * 0.5) * rampa)
                .clamp(-1.6, 1.6);
            let pos = [
                cx + dx,
                y0 - idade * (0.35 + 0.35 * u(6)),
                cz + dz,
            ];
            let vel = [vento[0] * 0.10 + balanco * rampa, -0.5, vento[1] * 0.10];
            (pos, vel, 0.10 + 0.06 * u(8), 0.9 * fade_vida)
        }
        TipoParticula::VagaLume => {
            // Voo errante baixo ao redor de uma copa + piscar próprio.
            let ancora = centro_copa(copa(10)?);
            let x0 = ancora[0] + (u(1) - 0.5) * 6.0;
            let z0 = ancora[2] + (u(2) - 0.5) * 6.0;
            let y0 = (ancora[1] - 2.5 - u(3) * 2.0).max(ctx.altura_solo + 0.5);
            let pos = [
                x0 + (idade * 0.45 + u(4) * tau).sin() * 2.4,
                y0 + (idade * 0.8 + u(5) * tau).sin() * 0.55,
                z0 + (idade * 0.38 + u(6) * tau).cos() * 2.4,
            ];
            let pisca = (0.5 + 0.5 * (idade * (1.8 + u(7) * 1.6) + u(8) * tau).sin()).powi(3);
            (pos, [0.0, 0.0, 0.0], 0.07 + 0.04 * u(9), pisca * fade_vida)
        }
        TipoParticula::Spray => {
            // Jato balístico a partir da âncora (base da cachoeira).
            let ancora = ctx.spray_ancora?;
            let ang = u(1) * tau;
            let raio = u(2) * 1.6;
            let v0 = [
                ang.cos() * (0.6 + 1.8 * u(3)) + vento[0] * 0.25,
                2.2 + 3.4 * u(4),
                ang.sin() * (0.6 + 1.8 * u(5)) + vento[1] * 0.25,
            ];
            let g = 7.5;
            let pos = [
                ancora[0] + ang.cos() * raio + v0[0] * idade,
                ancora[1] + v0[1] * idade - 0.5 * g * idade * idade,
                ancora[2] + ang.sin() * raio + v0[2] * idade,
            ];
            let vel = [v0[0], v0[1] - g * idade, v0[2]];
            (pos, vel, 0.10 + 0.16 * u(6), 0.55 * fade_vida)
        }
        TipoParticula::Polen => {
            // Flutua devagar na luz ao redor de uma copa (não na
            // altura do olho em céu aberto), deriva fraca com o vento.
            let ancora = centro_copa(copa(10)?);
            let x0 = ancora[0] + (u(1) - 0.5) * 5.0;
            let z0 = ancora[2] + (u(2) - 0.5) * 5.0;
            // Nunca acima da copa (antes subia até +1,5 dela: pólen
            // flutuando sobre a árvore, no céu aberto).
            let y0 = ancora[1] - 2.0 + u(3) * 1.5;
            let pos = [
                x0 + vento[0] * 0.30 * idade + (idade * 0.6 + u(4) * tau).sin() * 0.7,
                y0 + (idade * 0.5 + u(5) * tau).sin() * 0.5,
                z0 + vento[1] * 0.30 * idade + (idade * 0.53 + u(6) * tau).cos() * 0.7,
            ];
            (pos, [vento[0] * 0.3, 0.0, vento[1] * 0.3], 0.045 + 0.035 * u(7), 0.65 * fade_vida)
        }
        TipoParticula::Poeira => {
            // Rajada horizontal perto do solo, esticada pelo vento.
            let x0 = origem[0] + (u(1) - 0.5) * 2.0 * RAIO_PARTICULAS;
            let z0 = origem[2] + (u(2) - 0.5) * 2.0 * RAIO_PARTICULAS;
            let y0 = ctx.altura_solo + 0.2 + u(3) * 2.6;
            let deriva = 0.85 + 0.4 * u(4);
            let pos = [
                x0 + vento[0] * deriva * idade,
                y0 + (idade * 1.1 + u(5) * tau).sin() * 0.35,
                z0 + vento[1] * deriva * idade,
            ];
            let vel = [vento[0] * deriva, 0.0, vento[1] * deriva];
            (pos, vel, 0.06 + 0.06 * u(6), 0.25 * fade_vida)
        }
        TipoParticula::Respingo => {
            // Pingo que bate no solo e salta uma vez, vida curtíssima.
            let x0 = origem[0] + (u(1) - 0.5) * 2.0 * RAIO_PARTICULAS;
            let z0 = origem[2] + (u(2) - 0.5) * 2.0 * RAIO_PARTICULAS;
            let salto = (fase * std::f32::consts::PI).sin() * (0.10 + 0.16 * u(3));
            let pos = [x0, ctx.altura_solo + 0.03 + salto, z0];
            (pos, [0.0, 0.0, 0.0], 0.05 + 0.05 * u(4), 0.8 * fade_vida)
        }
    };

    // Fade por distância ao centro (spray: à âncora) esconde a borda
    // da caixa e a troca de célula da grade.
    let foco = if tipo == TipoParticula::Spray {
        ctx.spray_ancora.unwrap_or(centro)
    } else {
        centro
    };
    let dist = ((pos[0] - foco[0]).powi(2) + (pos[2] - foco[2]).powi(2)).sqrt();
    let alfa = alfa * (1.0 - smoothstep(RAIO_PARTICULAS * 0.72, RAIO_PARTICULAS * 1.25, dist));
    if alfa <= 0.003 || !pos.iter().all(|f| f.is_finite()) {
        return None;
    }
    Some(Particula { tipo, pos, vel, tamanho, alfa: alfa.clamp(0.0, 1.0), fase })
}

// ---------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------

#[cfg(test)]
mod testes {
    use super::*;

    fn terreno_vale() -> Terreno {
        Terreno { altitude: 132.0, vale: 0.6, ..Terreno::default() }
    }
    fn terreno_pico() -> Terreno {
        Terreno {
            altitude: 212.0,
            bioma: BiomaClima::Mountains,
            ..Terreno::default()
        }
    }
    /// Procura um instante (passo de 15 s a partir de `inicio`, até
    /// `passos`) em que o predicado sobre o ambiente vale.
    fn procurar(
        campo: &Campo,
        x: f32,
        z: f32,
        terreno: Terreno,
        inicio: Millis,
        passos: u64,
        pred: impl Fn(Ambiente) -> bool,
    ) -> Option<(Millis, Ambiente)> {
        (0..passos).find_map(|i| {
            let ms = inicio + i * 15_000;
            let env = campo.amostrar(x, z, ms, terreno);
            pred(env).then_some((ms, env))
        })
    }

    #[test]
    fn determinismo_independente_de_ordem_e_cache() {
        let campo = Campo::novo(42);
        let ms = 12_345_678;
        let pontos = [
            (0.0, 0.0),
            (100.5, -40.25),
            (2047.0, 10.0),
            (2048.0, 10.0), // outra macro-região
            (-5000.0, 7300.0),
            (31.0, 31.0),
        ];
        let direto: Vec<Ambiente> =
            pontos.iter().map(|&(x, z)| campo.amostrar(x, z, ms, terreno_vale())).collect();
        // Ordem inversa, via Preparado (inclusive fora da região dele).
        let preparado = campo.preparar(0.0, 0.0, ms);
        let mut inverso: Vec<Ambiente> = pontos
            .iter()
            .rev()
            .map(|&(x, z)| preparado.amostrar(x, z, terreno_vale()))
            .collect();
        inverso.reverse();
        assert_eq!(direto, inverso);
        // Repetir a consulta reproduz bit a bit (recarregar o mundo).
        assert_eq!(direto[1], Campo::novo(42).amostrar(100.5, -40.25, ms, terreno_vale()));
        // Seed diferente, clima diferente em algum ponto/instante.
        let outro = Campo::novo(43);
        assert!((0..40).any(|i| {
            campo.amostrar(0.0, 0.0, ms + i * 60_000, terreno_vale())
                != outro.amostrar(0.0, 0.0, ms + i * 60_000, terreno_vale())
        }));
    }

    #[test]
    fn sem_degrau_na_borda_da_regiao_nem_no_tempo() {
        let campo = Campo::novo(7);
        for i in 0..60u64 {
            let ms = 3_000_000 + i * 47_000;
            let a = campo.amostrar(2047.5, 300.0, ms, terreno_vale());
            let b = campo.amostrar(2048.5, 300.0, ms, terreno_vale());
            assert!((a.precipitacao - b.precipitacao).abs() < 0.02, "borda x: {a:?} {b:?}");
            assert!((a.temperatura_c - b.temperatura_c).abs() < 0.5);
            let c = campo.amostrar(300.0, 300.0, ms + 1_000, terreno_vale());
            let d = campo.amostrar(300.0, 300.0, ms, terreno_vale());
            assert!((c.precipitacao - d.precipitacao).abs() < 0.02, "tempo: {c:?} {d:?}");
            assert!((c.temperatura_c - d.temperatura_c).abs() < 0.5);
        }
    }

    #[test]
    fn pico_neva_enquanto_vale_chove() {
        let campo = Campo::novo(2026);
        // Janela de inverno (ano ~0,7): varre até achar frente ativa.
        let inicio = ANO_MS * 7 / 10;
        let achado = (0..6 * 40u64).find_map(|i| {
            let ms = inicio + i * 15_000;
            let vale = campo.amostrar(200.0, 200.0, ms, terreno_vale());
            let pico = campo.amostrar(200.0, 200.0, ms, terreno_pico());
            (vale.chuva > 0.15 && vale.fracao_neve < 0.2 && pico.neve > 0.15
                && pico.fracao_neve > 0.9)
                .then_some((vale, pico))
        });
        let (vale, pico) = achado.expect("inverno deve ter frente com chuva no vale");
        assert!(pico.temperatura_c < vale.temperatura_c - 8.0);
        assert!((vale.chuva + vale.neve - vale.precipitacao).abs() < 1e-6);
        assert!((pico.chuva + pico.neve - pico.precipitacao).abs() < 1e-6);
    }

    #[test]
    fn precipitacao_mista_perto_de_zero() {
        // Frente fria artesanal; varre altitude até a temperatura cruzar 0.
        let bruto = Bruto { precip: 0.8, nuvem: 0.8, umidade: 0.5, resfriamento: -7.0, ..Bruto::default() };
        let ms = ANO_MS / 4 + DIA_MS / 4; // verão, meio-dia
        let misto = (127..=212).find_map(|alt| {
            let env = Ambiente::derivar(
                ms,
                Terreno { altitude: alt as f32, bioma: BiomaClima::SnowyTaiga, ..Default::default() },
                bruto,
            );
            (env.temperatura_c.abs() < 0.4).then_some(env)
        });
        let env = misto.expect("altitude deve cruzar 0 °C");
        assert!(env.chuva > 0.1 && env.neve > 0.1, "mista: {env:?}");
        assert!((env.chuva + env.neve - env.precipitacao).abs() < 1e-6);
    }

    #[test]
    fn barlavento_chove_mais_que_sotavento() {
        // Vento soprando para +X (reinante + frente), mesma frente.
        let bruto = Bruto { vento: [4.0, 0.0], precip: 0.6, umidade: 0.5, ..Bruto::default() };
        let ms = ANO_MS / 4 + DIA_MS / 4;
        let barlavento = Ambiente::derivar(
            ms,
            Terreno { inclinacao: [0.35, 0.0], ..Terreno::default() },
            bruto,
        );
        let sotavento = Ambiente::derivar(
            ms,
            Terreno {
                inclinacao: [-0.35, 0.0],
                cristas: [60.0, 0.0, 0.0, 0.0], // crista a -X, de onde vem o vento
                ..Terreno::default()
            },
            bruto,
        );
        assert!(
            barlavento.precipitacao > sotavento.precipitacao * 1.8,
            "barlavento {} vs sotavento {}",
            barlavento.precipitacao,
            sotavento.precipitacao
        );
        assert!(barlavento.umidade > sotavento.umidade);
    }

    #[test]
    fn deserto_quase_nao_chove_na_mesma_frente() {
        let bruto = Bruto { precip: 0.9, nuvem: 0.9, umidade: 0.6, ..Bruto::default() };
        let ms = ANO_MS / 4 + DIA_MS / 4;
        let planicie = Ambiente::derivar(ms, Terreno::default(), bruto);
        let deserto = Ambiente::derivar(
            ms,
            Terreno { bioma: BiomaClima::Desert, ..Terreno::default() },
            bruto,
        );
        assert!(deserto.precipitacao < planicie.precipitacao * 0.2);
        assert!(deserto.temperatura_c > planicie.temperatura_c);
    }

    #[test]
    fn suavizado_cada_variavel_no_seu_ritmo() {
        let campo = Campo::novo(9);
        let (ms, chuvoso) = procurar(&campo, 0.0, 0.0, terreno_vale(), 0, 4000, |e| {
            e.chuva > 0.4
        })
        .expect("deve chover em algum momento");
        let mut filtro = Suavizado::default();
        assert_eq!(filtro.atualizar(ms, chuvoso), Some(chuvoso));
        // Entrar sob o telhado: exposição reage em 250 ms, temperatura não.
        let mut abrigado = chuvoso;
        abrigado.exposicao.chuva = 0.0;
        abrigado.temperatura_c += 10.0;
        let depois = filtro.atualizar(ms + 250, abrigado).unwrap();
        assert!(depois.exposicao.chuva < 0.45, "exposição rápida: {depois:?}");
        assert!(depois.temperatura_c < chuvoso.temperatura_c + 0.5, "temperatura lenta");
        // dt=0 mantém; relógio para trás recusa; longo prazo converge.
        assert_eq!(filtro.atualizar(ms + 250, chuvoso), Some(depois));
        assert_eq!(filtro.atualizar(ms, chuvoso), None);
        let convergido = filtro.atualizar(ms + 600_000, abrigado).unwrap();
        assert!((convergido.temperatura_c - abrigado.temperatura_c).abs() < 0.01);
        assert!((convergido.chuva + convergido.neve - convergido.precipitacao).abs() < 1e-6);
    }

    #[test]
    fn superficie_molha_e_depois_seca() {
        let campo = Campo::novo(2026);
        let chave = ChaveChunk { x: 12, z: 12 }; // centro ~ (200, 200)
        let terrenos = [terreno_vale(); CELULAS];
        let (ms_chuva, _) =
            procurar(&campo, 200.0, 200.0, terreno_vale(), 0, 8000, |e| e.chuva > 0.45)
                .expect("chuva forte em algum momento");
        let mut superficies = Superficies::novo();
        for passo in 0..3 {
            let prep = campo.preparar(200.0, 200.0, ms_chuva + passo * PASSO_MAX_MS);
            assert_eq!(superficies.atualizar(&prep, chave, &terrenos, PASSO_MAX_MS), PASSO_MAX_MS);
        }
        let molhado = superficies.celula(chave, 8, 8).unwrap().molhado;
        assert!(molhado > 0.65, "molhou: {molhado}");

        // Tempo seco e ensolarado depois: seca monotonicamente.
        let (ms_seco, _) = procurar(
            &campo,
            200.0,
            200.0,
            terreno_vale(),
            ms_chuva + 3 * PASSO_MAX_MS,
            8000,
            |e| e.chuva == 0.0 && e.solar > 0.7 && e.umidade < 0.65,
        )
        .expect("tempo seco depois da chuva");
        let mut anterior = molhado;
        for passo in 0..10 {
            let prep = campo.preparar(200.0, 200.0, ms_seco + passo * PASSO_MAX_MS);
            superficies.atualizar(&prep, chave, &terrenos, PASSO_MAX_MS);
            let agora = superficies.celula(chave, 8, 8).unwrap().molhado;
            assert!(agora <= anterior + 1e-6, "secagem monotônica: {anterior} -> {agora}");
            anterior = agora;
        }
        assert!(anterior < molhado * 0.35, "secou: {molhado} -> {anterior}");
    }

    #[test]
    fn superficie_acumula_neve_e_derrete() {
        let campo = Campo::novo(2026);
        let chave = ChaveChunk { x: 12, z: 12 };
        let terrenos_pico = [terreno_pico(); CELULAS];
        let inverno = ANO_MS * 7 / 10;
        let (ms_neve, _) =
            procurar(&campo, 200.0, 200.0, terreno_pico(), inverno, 4000, |e| e.neve > 0.4)
                .expect("neve no pico no inverno");
        let mut superficies = Superficies::novo();
        for passo in 0..4 {
            let prep = campo.preparar(200.0, 200.0, ms_neve + passo * PASSO_MAX_MS);
            superficies.atualizar(&prep, chave, &terrenos_pico, PASSO_MAX_MS);
        }
        let neve = superficies.celula(chave, 8, 8).unwrap().neve;
        assert!(neve > 0.4, "acumulou: {neve}");
        // Verão ensolarado no vale: derrete até quase sumir.
        let terrenos_vale = [terreno_vale(); CELULAS];
        let (ms_calor, _) = procurar(
            &campo,
            200.0,
            200.0,
            terreno_vale(),
            ANO_MS / 4,
            4000,
            |e| e.solar > 0.8 && e.temperatura_c > 18.0 && e.precipitacao == 0.0,
        )
        .expect("calor de verão");
        // Relógio das superfícies precisa andar para a frente.
        let base = ms_calor.max(ms_neve + 10 * PASSO_MAX_MS);
        for passo in 0..10 {
            let prep = campo.preparar(200.0, 200.0, base + passo * PASSO_MAX_MS);
            superficies.atualizar(&prep, chave, &terrenos_vale, PASSO_MAX_MS);
        }
        let resto = superficies.celula(chave, 8, 8).unwrap();
        assert!(resto.neve < 0.1, "derreteu: {resto:?}");
    }

    #[test]
    fn superficie_sem_divida_de_chunk_descarregado() {
        let campo = Campo::novo(5);
        let chave = ChaveChunk { x: 0, z: 0 };
        let terrenos = [terreno_vale(); CELULAS];
        let (ms, _) = procurar(&campo, 8.0, 8.0, terreno_vale(), 0, 8000, |e| e.chuva > 0.4)
            .expect("chuva");
        let prep = campo.preparar(8.0, 8.0, ms);
        // Um chunk "voltando" após 3 horas aplica só o passo máximo:
        // idêntico a quem aplicou exatamente PASSO_MAX_MS.
        let mut voltou = Superficies::novo();
        let mut normal = Superficies::novo();
        assert_eq!(voltou.atualizar(&prep, chave, &terrenos, 3 * 3_600_000), PASSO_MAX_MS);
        assert_eq!(normal.atualizar(&prep, chave, &terrenos, PASSO_MAX_MS), PASSO_MAX_MS);
        assert_eq!(voltou.obter(chave), normal.obter(chave));
        // Retirar/restaurar (save) e recusas de validação.
        let estado = voltou.retirar(chave).expect("registrado");
        assert!(voltou.obter(chave).is_none());
        assert!(voltou.restaurar(chave, estado.clone()));
        assert!(!voltou.restaurar(chave, estado), "duplicata recusada");
        let mut invalida = Superficie::default();
        invalida.celulas[0].molhado = 1.5;
        assert!(!Superficies::novo().restaurar(chave, invalida));
    }

    #[test]
    fn abrigo_continuo_e_monotonico() {
        // Fechando o céu acima (redor fixo): direta cai, teto sobe, sem saltos.
        let mut anterior: Option<MisturaAbrigo> = None;
        for i in 0..=20 {
            let acima = 1.0 - i as f32 / 20.0;
            let m = mistura_abrigo(SondasAbrigo { acima, redor: &[0.6; 8] });
            if let Some(a) = anterior {
                assert!(m.chuva_direta <= a.chuva_direta + 1e-6);
                assert!(m.chuva_teto >= a.chuva_teto - 1e-6);
                assert!((m.chuva_direta - a.chuva_direta).abs() < 0.09, "salto direta");
                assert!((m.chuva_teto - a.chuva_teto).abs() < 0.09, "salto teto");
                assert!((m.vento - a.vento).abs() < 0.09, "salto vento");
            }
            anterior = Some(m);
        }
        // Fechando o redor (já coberto): abafado e vento caem monotonicamente.
        let mut anterior: Option<MisturaAbrigo> = None;
        for i in 0..=20 {
            let redor = 1.0 - i as f32 / 20.0;
            let m = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[redor; 8] });
            if let Some(a) = anterior {
                assert!(m.exterior_abafado <= a.exterior_abafado + 1e-6);
                assert!(m.vento <= a.vento + 1e-6);
                assert!((m.exterior_abafado - a.exterior_abafado).abs() < 0.09);
            }
            anterior = Some(m);
        }
        // Referências: aberto, beiral, casa, caverna.
        let aberto = mistura_abrigo(SondasAbrigo { acima: 1.0, redor: &[1.0; 8] });
        assert_eq!((aberto.chuva_direta, aberto.chuva_teto, aberto.vento), (1.0, 0.0, 1.0));
        let beiral = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.55; 8] });
        let casa = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.15; 8] });
        let caverna = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.0; 8] });
        assert!(beiral.chuva_teto > casa.chuva_teto && casa.chuva_teto > 0.3);
        assert!(casa.exterior_abafado < beiral.exterior_abafado);
        assert_eq!(caverna, MisturaAbrigo::default());
        // Árvore: direta parcial + teto de dossel ao mesmo tempo.
        let arvore = mistura_abrigo(SondasAbrigo { acima: 0.4, redor: &[0.75; 8] });
        assert!(arvore.chuva_direta > 0.15 && arvore.chuva_direta < 0.4);
        assert!(arvore.chuva_teto > 0.35);
    }

    #[test]
    fn neblina_vale_envolve_pico_limpo_e_perto_contrasta() {
        let vale_longe = neblina_vale(132.0, 132.0, 200.0, 1.0);
        let pico_longe = neblina_vale(212.0, 212.0, 200.0, 1.0);
        assert!(vale_longe > 0.6, "vale cheio: {vale_longe}");
        assert!(pico_longe < 0.02, "pico limpo: {pico_longe}");
        assert!(pico_longe < vale_longe);
        // Perto mantém contraste; cresce monotonicamente com a distância.
        let perto = neblina_vale(132.0, 132.0, 12.0, 1.0);
        assert!(perto < 0.12 && perto < vale_longe, "perto: {perto}");
        let mut anterior = 0.0;
        for d in [0.0, 8.0, 24.0, 64.0, 160.0, 400.0] {
            let a = neblina_vale(135.0, 140.0, d, 0.9);
            assert!(a >= anterior, "monotônica em distância");
            anterior = a;
        }
        // Do pico olhando o vale: entre pico→pico e vale→vale.
        let descendo = neblina_vale(212.0, 132.0, 300.0, 1.0);
        assert!(descendo > neblina_vale(212.0, 212.0, 300.0, 1.0));
        assert!(descendo < neblina_vale(132.0, 132.0, 300.0, 1.0));
        assert_eq!(neblina_vale(132.0, 132.0, 200.0, 0.0), 0.0);
        assert_eq!(neblina_vale(132.0, 132.0, 0.0, 1.0), 0.0);
    }

    /// Copas de teste ao redor da origem (folha/pólen/vaga-lume só
    /// nascem em copa real desde a correção pós-v12).
    const COPAS_TESTE: [[i32; 3]; 4] =
        [[2, 137, 1], [-4, 138, 3], [6, 136, -5], [-2, 137, -6]];

    #[test]
    fn particulas_teto_por_tipo_e_total() {
        assert_eq!(
            TipoParticula::TODOS.iter().map(|t| t.teto()).sum::<usize>(),
            MAX_PARTICULAS
        );
        assert!(MAX_PARTICULAS <= 640);
        let contextos = [
            // Noite úmida com vegetação e spray: folha/vaga-lume/spray/respingo.
            ContextoParticulas {
                vento: [9.0, 2.0],
                chuva: 0.2,
                solar: 0.0,
                umidade: 0.95,
                vegetacao: 1.0,
                spray: 1.0,
                spray_ancora: Some([4.0, 130.0, 4.0]),
                altura_solo: 131.0,
                copas: &COPAS_TESTE,
            },
            // Dia seco e ventoso: pólen/poeira/folha no máximo.
            ContextoParticulas {
                vento: [10.0, 0.0],
                chuva: 0.0,
                solar: 1.0,
                umidade: 0.05,
                vegetacao: 1.0,
                spray: 1.0,
                spray_ancora: Some([0.0, 130.0, 0.0]),
                altura_solo: 131.0,
                copas: &COPAS_TESTE,
            },
            // Chuva cheia: respingo no teto.
            ContextoParticulas {
                chuva: 1.0,
                solar: 0.4,
                umidade: 1.0,
                vegetacao: 1.0,
                altura_solo: 131.0,
                ..ContextoParticulas::default()
            },
        ];
        for ctx in contextos {
            let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
            let n = particulas(99, 5_000_000, [0.0, 133.0, 0.0], &ctx, &mut buffer);
            assert!(n <= MAX_PARTICULAS);
            for tipo in TipoParticula::TODOS {
                let conta = buffer[..n].iter().filter(|p| p.tipo == tipo).count();
                assert!(conta <= tipo.teto(), "{tipo:?}: {conta} > {}", tipo.teto());
            }
            assert!(buffer[..n].iter().all(|p| (0.0..=1.0).contains(&p.alfa)
                && p.pos.iter().all(|f| f.is_finite())));
        }
        // Buffer pequeno é respeitado.
        let mut pequeno = vec![Particula::default(); 10];
        assert_eq!(
            particulas(99, 5_000_000, [0.0, 133.0, 0.0], &contextos[0], &mut pequeno),
            10
        );
    }

    #[test]
    fn particulas_deterministicas_e_dosadas_pelo_clima() {
        let noite = ContextoParticulas {
            solar: 0.0,
            umidade: 0.9,
            vegetacao: 1.0,
            altura_solo: 131.0,
            copas: &COPAS_TESTE,
            ..ContextoParticulas::default()
        };
        let mut a = vec![Particula::default(); MAX_PARTICULAS];
        let mut b = vec![Particula::default(); MAX_PARTICULAS];
        let na = particulas(7, 8_000_000, [10.0, 133.0, -3.0], &noite, &mut a);
        let nb = particulas(7, 8_000_000, [10.0, 133.0, -3.0], &noite, &mut b);
        assert_eq!(na, nb);
        assert_eq!(a[..na], b[..nb], "mesma seed+tempo = mesmo quadro");
        assert!(a[..na].iter().any(|p| p.tipo == TipoParticula::VagaLume), "vaga-lume à noite");
        assert!(!a[..na].iter().any(|p| p.tipo == TipoParticula::Respingo), "sem chuva, sem respingo");
        assert!(!a[..na].iter().any(|p| p.tipo == TipoParticula::Spray), "sem âncora, sem spray");
        // Tempo anda: posições mudam.
        let mut c = vec![Particula::default(); MAX_PARTICULAS];
        let nc = particulas(7, 8_000_700, [10.0, 133.0, -3.0], &noite, &mut c);
        assert!(a[..na.min(nc)] != c[..na.min(nc)]);
        // Meio-dia seco: vaga-lume some, pólen aparece; chuva traz respingo.
        let dia = ContextoParticulas { solar: 1.0, umidade: 0.4, ..noite };
        let nd = particulas(7, 8_000_000, [10.0, 133.0, -3.0], &dia, &mut b);
        assert!(!b[..nd].iter().any(|p| p.tipo == TipoParticula::VagaLume));
        assert!(b[..nd].iter().any(|p| p.tipo == TipoParticula::Polen));
        let chuva = ContextoParticulas { chuva: 0.9, ..dia };
        let nch = particulas(7, 8_000_000, [10.0, 133.0, -3.0], &chuva, &mut b);
        assert!(b[..nch].iter().filter(|p| p.tipo == TipoParticula::Respingo).count() > 40);
    }

    #[test]
    fn folha_so_sob_copa_e_sem_copa_nao_nasce() {
        // Sem copa real: zero folha/pólen/vaga-lume mesmo com
        // vegetação e vento no máximo (céu aberto não tem dossel).
        let sem_copa = ContextoParticulas {
            vento: [10.0, 6.0],
            solar: 0.0,
            umidade: 0.9,
            vegetacao: 1.0,
            altura_solo: 131.0,
            copas: &[],
            ..ContextoParticulas::default()
        };
        let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
        for ms in [0, 3_000_000, 8_000_000, 20_000_000] {
            let n = particulas(7, ms, [0.0, 150.0, 0.0], &sem_copa, &mut buffer);
            assert!(
                !buffer[..n].iter().any(|p| matches!(
                    p.tipo,
                    TipoParticula::Folha | TipoParticula::Polen | TipoParticula::VagaLume
                )),
                "sem copa nasceu partícula de dossel em ms={ms}"
            );
        }
        // Com copa e vento forte: toda folha nasce sob uma copa
        // (y abaixo da âncora, deslocamento horizontal limitado),
        // em qualquer instante do ciclo de vida.
        let com_copa = ContextoParticulas { copas: &COPAS_TESTE, ..sem_copa };
        let mut folhas = 0;
        for passo in 0..40u64 {
            let ms = 8_000_000 + passo * 733;
            let n = particulas(7, ms, [0.0, 136.0, 0.0], &com_copa, &mut buffer);
            for p in &buffer[..n] {
                if p.tipo != TipoParticula::Folha {
                    continue;
                }
                folhas += 1;
                let sob_copa = COPAS_TESTE.iter().any(|c| {
                    p.pos[1] < c[1] as f32
                        && (p.pos[0] - (c[0] as f32 + 0.5)).abs() <= 1.61
                        && (p.pos[2] - (c[2] as f32 + 0.5)).abs() <= 1.61
                });
                assert!(sob_copa, "folha fora de copa: pos={:?} ms={ms}", p.pos);
            }
        }
        assert!(folhas > 100, "teste precisa de folhas de verdade: {folhas}");
    }


    #[test]
    fn folha_contrato_pr8_teto_e_nascimento_no_voxel() {
        // Regressão da revisão do dot na v14: 1 âncora com dose
        // máxima gerava até 40 folhas (contrato: 4) e 98/112
        // recém-nascidas fora da projeção X/Z do voxel.
        let uma = [[3, 140, -2]];
        let ctx = ContextoParticulas {
            vento: [10.0, 6.0], solar: 1.0, umidade: 0.2,
            vegetacao: 1.0, altura_solo: 131.0, copas: &uma,
            ..ContextoParticulas::default()
        };
        let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
        for passo in 0..60u64 {
            let ms = 8_000_000 + passo * 733;
            let n = particulas(7, ms, [3.0, 139.0, -2.0], &ctx, &mut buffer);
            let folhas: Vec<_> = buffer[..n].iter()
                .filter(|p| p.tipo == TipoParticula::Folha).collect();
            assert!(folhas.len() <= 4, "teto por âncora: {} folhas", folhas.len());
            for f in &folhas {
                // Recém-nascida (fase < 0,15): dentro da projeção
                // X/Z do voxel e logo abaixo dele.
                if f.fase < 0.15 {
                    assert!((3.0..4.0).contains(&f.pos[0])
                        && (-2.0..-1.0).contains(&f.pos[2]),
                        "nascimento fora do voxel: {:?} fase {}", f.pos, f.fase);
                    assert!(f.pos[1] < 140.0 && f.pos[1] > 138.5,
                        "nascimento longe da face inferior: {:?}", f.pos);
                }
            }
        }
        // 40 âncoras: teto global de folha continua 160 e nenhuma
        // âncora passa de 4 (rodízio equilibrado).
        let muitas: Vec<[i32; 3]> = (0..40).map(|i| [i * 3 - 60, 140, (i % 7) * 3 - 9]).collect();
        let ctx2 = ContextoParticulas { copas: &muitas, ..ctx };
        let n = particulas(7, 8_000_000, [0.0, 139.0, 0.0], &ctx2, &mut buffer);
        let folhas = buffer[..n].iter().filter(|p| p.tipo == TipoParticula::Folha).count();
        assert!(folhas <= 160, "teto global: {folhas}");
    }

    #[test]
    fn folha_teto_de_quatro_por_copa_com_duas_copas() {
        // Regressão da revalidação do dot na v14: o teto de 4 era
        // global (4*N), não por copa — com duas copas separadas,
        // 103/128 amostras tinham mais de 4 folhas numa copa só
        // (pico 7), porque o rodízio girava pelo ciclo de cada
        // partícula e os ciclos diferem por índice.
        let duas = [[0, 140, 0], [30, 140, 0]];
        let ctx = ContextoParticulas {
            vento: [10.0, 6.0], solar: 1.0, umidade: 0.2,
            vegetacao: 1.0, altura_solo: 131.0, copas: &duas,
            ..ContextoParticulas::default()
        };
        let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
        let mut total = 0;
        for passo in 0..128u64 {
            let ms = 8_000_000 + passo * 733;
            let n = particulas(7, ms, [15.0, 139.0, 0.0], &ctx, &mut buffer);
            let mut por_copa = [0usize; 2];
            for p in &buffer[..n] {
                if p.tipo != TipoParticula::Folha {
                    continue;
                }
                total += 1;
                // Copas separadas por 30 blocos, deriva máxima 1,6:
                // a copa dona é inequívoca pela distância em X.
                let dona = if (p.pos[0] - 0.5).abs() < (p.pos[0] - 30.5).abs() { 0 } else { 1 };
                por_copa[dona] += 1;
            }
            assert!(por_copa[0] <= 4 && por_copa[1] <= 4,
                "teto por copa estourado em ms={ms}: {por_copa:?}");
        }
        assert!(total > 100, "teste precisa de folhas de verdade: {total}");
    }


    #[test]
    fn folha_ancora_invalidada_antes_do_proximo_tick() {
        // Regressão da revalidação final do dot na v14: a lista de
        // âncoras só era refeita a 4 Hz, então quebrar a folha,
        // tapar o ar abaixo ou descarregar o chunk deixava a
        // âncora elegível por ~250 ms. Dois frames antes do tick:
        // frame 1 emite das três copas; entre frames, uma folha é
        // quebrada, outra tem o ar abaixo tapado e a terceira é o
        // controle intacto — mais uma quarta cujo chunk descarrega.
        // Frame 2 (16 ms depois, sem tick) só emite do controle.
        let removida = [0, 140, 0];
        let tapada = [30, 140, 0];
        let controle = [45, 140, 0];
        let descarregada = [63, 140, 0]; // chunk x = 3
        let mut copas = vec![removida, tapada, controle, descarregada];
        fn ctx(copas: &[[i32; 3]]) -> ContextoParticulas<'_> {
            ContextoParticulas {
                vento: [0.0, 0.0], solar: 1.0, umidade: 0.2,
                vegetacao: 1.0, altura_solo: 131.0, copas,
                ..ContextoParticulas::default()
            }
        }
        let folhas_por_copa = |copas: &[[i32; 3]], ms: u64| {
            let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
            let n = particulas(7, ms, [32.0, 139.0, 0.0], &ctx(copas), &mut buffer);
            let donas = [removida, tapada, controle, descarregada];
            let mut conta = [0usize; 4];
            for p in &buffer[..n] {
                if p.tipo != TipoParticula::Folha {
                    continue;
                }
                // Copas separadas por >=15 blocos, deriva <=1,6 sem
                // vento: a dona é inequívoca pela distância em X.
                let dona = donas.iter().enumerate()
                    .min_by_key(|(_, c)| ((p.pos[0] - (c[0] as f32 + 0.5)).abs() * 100.0) as i32)
                    .map(|(i, _)| i).unwrap();
                conta[dona] += 1;
            }
            conta
        };
        // Frame 1: todas emitem (dose cheia, teto 4 por copa).
        let mut emitiu = [false; 4];
        for passo in 0..40u64 {
            let conta = folhas_por_copa(&copas, 8_000_000 + passo * 397);
            for i in 0..4 {
                emitiu[i] |= conta[i] > 0;
                assert!(conta[i] <= 4, "teto por copa no frame 1: {conta:?}");
            }
        }
        assert!(emitiu.iter().all(|e| *e), "frame 1 emite das quatro: {emitiu:?}");
        // Entre frames: quebra a folha, tapa o ar abaixo da outra,
        // descarrega o chunk da quarta. Sem tick de coleta.
        invalidar_copas(
            &mut copas,
            &[removida, [tapada[0], tapada[1] - 1, tapada[2]]],
            &[[3, 0]],
        );
        assert_eq!(copas, vec![controle], "só o controle sobrevive");
        // Frame 2, 16 ms depois e ainda antes do tick de 250 ms:
        // zero folha das mortas, controle continua emitindo.
        let mut controle_emitiu = false;
        for passo in 0..40u64 {
            let conta = folhas_por_copa(&copas, 8_000_016 + passo * 397);
            assert_eq!(conta[0], 0, "folha quebrada emitiu antes do tick");
            assert_eq!(conta[1], 0, "ar tapado emitiu antes do tick");
            assert_eq!(conta[3], 0, "chunk descarregado emitiu antes do tick");
            controle_emitiu |= conta[2] > 0;
        }
        assert!(controle_emitiu, "controle intacto continua emitindo");
        // Coordenada negativa: chunk certo via div_euclid.
        let mut neg = vec![[-1, 140, -1], [-17, 140, 0]];
        invalidar_copas(&mut neg, &[], &[[-1, -1]]);
        assert_eq!(neg, vec![[-17, 140, 0]]);
    }

    #[test]
    fn edicao_entre_tick_e_desenho_e_troca_de_save() {
        // Revalidação do dot em f1ad053: drenar só no amb_tick
        // deixava edição feita durante o update (depois do tick,
        // antes do desenho) emitindo neste frame; e trocar de
        // save/mundo novo mantinha âncoras do mundo anterior.
        // Sequência real com o World: coleta -> edição no update
        // -> drenagem pré-partículas -> desenho sem folha morta;
        // depois, troca de save limpa a lista e nada emite.
        use crate::block::{AIR, LEAVES, STONE};
        use crate::math::IVec3;
        use crate::world::{MudancaMundo, World};
        let mut world = World::new(7);
        let quebrada = [0, 140, 0];
        let tapada = [30, 140, 0];
        let controle = [45, 140, 0];
        for c in [quebrada, tapada, controle] {
            world.set_block(IVec3::new(c[0], c[1], c[2]), LEAVES);
        }
        let _ = world.drenar_mudancas(); // coleta do tick
        let mut copas = vec![quebrada, tapada, controle];
        // Update, depois do amb_tick: quebra uma folha e tapa o
        // ar abaixo da outra.
        world.set_block(IVec3::new(quebrada[0], quebrada[1], quebrada[2]), AIR);
        world.set_block(IVec3::new(tapada[0], tapada[1] - 1, tapada[2]), STONE);
        // Drenagem após o update, antes das partículas.
        let (mudancas, estourou) = world.drenar_mudancas();
        assert!(!estourou && mudancas.len() == 2);
        let edicoes: Vec<[i32; 3]> = mudancas.iter().filter_map(|m| match m {
            MudancaMundo::Edicao(p) => Some([p.x, p.y, p.z]),
            _ => None,
        }).collect();
        invalidar_copas(&mut copas, &edicoes, &[]);
        assert_eq!(copas, vec![controle], "edição no update mata no mesmo frame");
        // Troca de save / mundo novo: lista limpa, zero folha.
        copas.clear();
        let ctx = ContextoParticulas {
            vento: [0.0, 0.0], solar: 1.0, umidade: 0.2,
            vegetacao: 1.0, altura_solo: 131.0, copas: &copas,
            ..ContextoParticulas::default()
        };
        let mut buffer = vec![Particula::default(); MAX_PARTICULAS];
        for passo in 0..40u64 {
            let n = particulas(7, 9_000_000 + passo * 397, [22.0, 139.0, 0.0], &ctx, &mut buffer);
            assert!(buffer[..n].iter().all(|p| p.tipo != TipoParticula::Folha),
                "save novo emitiu folha de âncora do mundo anterior");
        }
    }

    #[test]
    fn invalidar_copas_equivale_com_ancoras_sobrepostas_e_chunks_negativos() {
        let base = vec![[-1,64,-1], [-1,65,-1], [-1,64,-1], [20,64,3],[-20,64,-30],[0,64,0]];
        let mut curta = base.clone();
        let mut longa = base;
        let mut edicoes = vec![[-1,64,-1]];
        let descarregados = [[-2,-2]];
        invalidar_copas(&mut curta, &edicoes, &descarregados);
        edicoes.extend((0..40).map(|i| [1000+i,64,1000]));
        invalidar_copas(&mut longa, &edicoes, &descarregados);
        assert_eq!(curta, [[20,64,3],[0,64,0]]);
        assert_eq!(longa, curta);
    }

    #[test]
    fn invalidar_copas_custo_linear_no_pior_caso() {
        // Pior caso real: 289 copas (grade 17x17) x 16384 edições
        // (teto do registro). O caminho hash tem de acertar o
        // mesmo resultado da varredura e ficar muito abaixo do
        // orçamento de frame mesmo repetido.
        let mut copas: Vec<[i32; 3]> = Vec::new();
        for dz in 0..17 {
            for dx in 0..17 {
                copas.push([dx * 3 - 24, 140, dz * 3 - 24]);
            }
        }
        assert_eq!(copas.len(), 289);
        // Edições longe de tudo, mais três fatais: na âncora, no
        // ar abaixo e um chunk descarregado.
        let mut edicoes: Vec<[i32; 3]> = (0..16381)
            .map(|i| [1000 + (i % 128), 200, 1000 + (i / 128)])
            .collect();
        edicoes.push(copas[0]);
        edicoes.push([copas[1][0], copas[1][1] - 1, copas[1][2]]);
        let inicio = std::time::Instant::now();
        let mut resultado = copas.clone();
        for _ in 0..20 {
            resultado = copas.clone();
            invalidar_copas(&mut resultado, &edicoes, &[[8, 8]]);
        }
        let por_chamada = inicio.elapsed() / 20;
        println!("invalidar_copas pior caso: {por_chamada:?}/chamada");
        assert!(!resultado.contains(&copas[0]) && !resultado.contains(&copas[1]));
        assert!(resultado.iter().all(|c| [c[0].div_euclid(16), c[2].div_euclid(16)] != [8, 8]));
        assert!(resultado.len() < copas.len() && resultado.len() > 200);
        assert!(por_chamada < std::time::Duration::from_millis(2),
            "custo estourou: {por_chamada:?}");
    }

    #[test]
    fn frentes_vistas_tem_parametros_sanos() {
        let campo = Campo::novo(1234);
        let mut vistas = 0;
        for i in 0..200u64 {
            let prep = campo.preparar(0.0, 0.0, i * 60_000);
            for f in prep.frentes() {
                vistas += 1;
                assert!((0.0..=1.0).contains(&f.amplitude) && f.amplitude > 0.0);
                assert!((260.0..=380.0).contains(&f.sigma_maior));
                assert!((150.0..=230.0).contains(&f.sigma_menor));
                let velocidade = f.velocidade[0].hypot(f.velocidade[1]);
                assert!((0.49..=0.86).contains(&velocidade));
            }
        }
        assert!(vistas > 100, "frentes devem existir: {vistas}");
    }
}
