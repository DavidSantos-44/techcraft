//! Relógio de tentativas e sorteios isolados. O chamador autoriza
//! cada tick e fornece a fonte de sorteio. Não cria mobs nem roda no jogo normal.
use crate::{
    chunk::ChunkPos,
    math::Vec3,
    phantom_flight::{Flight, SpawnPlayer},
    phantom_rest::RestClock,
    world::World,
};
use std::{collections::HashMap, num::NonZeroU32};

const TICKS_PER_SECOND: u32 = 20;
const REST_TICKS: u32 = 3 * 24_000;
const REST_TICK_NS: u128 = 50_000_000;

/// Limites e ordem observados na referência Java 1.21.1. Recebe um
/// sorteio uniforme em [0, bound); isto não escolhe um PRNG para o jogo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JavaDisplacement {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

fn draw(mut from: impl FnMut(u32) -> u32, bound: u32) -> Option<u32> {
    let n = from(bound);
    (n < bound).then_some(n)
}

pub fn java_interval(
    first_due_since_creation: bool,
    rng: impl FnMut(u32) -> u32,
) -> Option<NonZeroU32> {
    let seconds = 60 + draw(rng, 60)?;
    // O contador original começa em zero, decrementa e soma o
    // intervalo. Depois da primeira tentativa vence sempre em zero.
    NonZeroU32::new(seconds * TICKS_PER_SECOND - u32::from(first_due_since_creation))
}

pub fn java_rest_roll(rest: &RestClock, rng: impl FnMut(u32) -> u32) -> bool {
    let ticks = ((rest.elapsed().as_nanos() / REST_TICK_NS).clamp(1, i32::MAX as u128)) as u32;
    draw(rng, ticks).is_some_and(|roll| roll >= REST_TICKS)
}

pub fn java_displacement(mut rng: impl FnMut(u32) -> u32) -> Option<JavaDisplacement> {
    let y = 20 + draw(&mut rng, 15)? as i32;
    let x = draw(&mut rng, 21)? as i32 - 10;
    let z = draw(rng, 21)? as i32 - 10;
    Some(JavaDisplacement { x, y, z })
}

const JAVA_DAY_TICKS: u64 = 24_000;

/// Relógios que alimentam a dificuldade regional. Avanço do sol,
/// tempo simulado e tempo de ocupação de chunk são entradas distintas.
/// O mundo do jogo ainda não chama este estado nem o registra no save.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JavaWorldClock {
    day_ticks: u64,
    simulated_ticks: u64,
}

impl JavaWorldClock {
    pub const fn from_ticks(day_ticks: u64, simulated_ticks: u64) -> Self {
        Self { day_ticks, simulated_ticks }
    }

    pub const fn day_ticks(self) -> u64 {
        self.day_ticks
    }

    pub const fn simulated_ticks(self) -> u64 {
        self.simulated_ticks
    }

    /// O chamador passa apenas ticks concluídos pelo mundo autorizado,
    /// nunca segundos reais de jogo pausado ou tempo de streaming.
    pub fn advance(&mut self, ticks: u64, daylight_cycle: bool) {
        self.simulated_ticks = self.simulated_ticks.saturating_add(ticks);
        if daylight_cycle {
            self.day_ticks = self.day_ticks.saturating_add(ticks);
        }
    }

    pub fn skip_to_next_morning(&mut self, daylight_cycle: bool) {
        if daylight_cycle {
            let delta = JAVA_DAY_TICKS - (self.day_ticks % JAVA_DAY_TICKS);
            self.day_ticks = self.day_ticks.saturating_add(delta);
        }
    }
}

/// Incremento de ocupação do chunk num passo do mundo. Os sinalizadores
/// separam presença em memória de participação na simulação: o chunk
/// completo precisa estar no conjunto de spawn e permitir spawn natural.
/// O chamador fornece somente jogadores presentes e não espectadores.
pub fn java_chunk_occupation_delta(
    simulated_ticks: u64,
    chunk: crate::chunk::ChunkPos,
    in_spawn_list: bool,
    natural_spawning_allowed: bool,
    players: impl IntoIterator<Item = [f64; 2]>,
) -> u64 {
    if simulated_ticks == 0 || !in_spawn_list || !natural_spawning_allowed {
        return 0;
    }
    let [cx, cz] = [chunk.x, chunk.z].map(|v| f64::from(v) * 16.0 + 8.0);
    if players.into_iter().any(|[x, z]| {
        let dx = cx - x;
        let dz = cz - z;
        dx * dx + dz * dz < 128.0 * 128.0
    }) {
        simulated_ticks
    } else {
        0
    }
}

/// Estado esparso de ocupação de uma dimensão, independente do ciclo de
/// carga e descarte dos chunks. Marcar a ocupação nunca edita o terreno.
/// O App ainda não chama o rastreador nem o persiste no save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JavaChunkOccupation {
    chunks: HashMap<ChunkPos, u64>,
}

impl JavaChunkOccupation {
    pub fn len(&self)->usize{self.chunks.len()}
    pub fn contains(&self,p:ChunkPos)->bool{self.chunks.contains_key(&p)}
    /// `None` representa chunk indisponível; `Some(0)`, um chunk
    /// disponível que nunca recebeu ticks. A lua distingue esses casos.
    pub fn at(&self, chunk: ChunkPos, active: bool) -> Option<u64> {
        active.then(|| self.chunks.get(&chunk).copied().unwrap_or(0))
    }

    /// A lista esparsa é consultada só para chunks da simulação. O
    /// chamador deve passar cada chunk uma vez por passo, como no Java.
    pub fn record(
        &mut self,
        ticks: u64,
        chunk: ChunkPos,
        in_spawn_list: bool,
        allowed: bool,
        players: impl IntoIterator<Item = [f64; 2]>,
    ) {
        let increment = java_chunk_occupation_delta(ticks, chunk, in_spawn_list, allowed, players);
        if increment != 0 {
            let total = self.chunks.entry(chunk).or_default();
            *total = total.saturating_add(increment);
        }
    }

    /// Ordem independente de hash/streaming para futuro transporte.
    pub fn records(&self) -> Vec<(ChunkPos, u64)> {
        let mut rows: Vec<_> = self.chunks.iter().map(|(&p, &ticks)| (p, ticks)).collect();
        rows.sort_unstable_by_key(|&(p, _)| (p.x, p.z));
        rows
    }

    /// Restaura somente uma sequência canônica e compatível com o
    /// relógio simulado. O leitor de save ainda deverá limitar tamanho
    /// antes de alocar/ler a lista.
    pub fn from_records(clock: JavaWorldClock, rows: &[(ChunkPos, u64)]) -> Option<Self> {
        Self::from_ordered_records(clock, rows.iter().copied())
    }

    fn from_ordered_records(clock: JavaWorldClock, rows: impl IntoIterator<Item = (ChunkPos, u64)>) -> Option<Self> {
        let mut previous = None;
        let mut chunks = HashMap::new();
        for (p, ticks) in rows {
            let key = (p.x, p.z);
            if ticks == 0 || ticks > clock.simulated_ticks() || previous.is_some_and(|prev| prev >= key) {
                return None;
            }
            chunks.insert(p, ticks);
            previous = Some(key);
        }
        Some(Self { chunks })
    }
}

/// Payload independente para futura integração ao save. O formato fica
/// atrás de uma versão ainda não registrada; não muda a gravação normal.
/// O limite é aplicado antes de ler entradas ou alocar um mapa de chunks.
const WORLD_TIMING_HEADER: usize = 20;
const WORLD_TIMING_ROW: usize = 16;
const WORLD_TIMING_LIMIT: usize = 1 << 20;

pub fn encode_java_world_timing(clock: JavaWorldClock, state: &JavaChunkOccupation) -> Option<Vec<u8>> {
    let size = state.chunks.len();
    if size > WORLD_TIMING_LIMIT
        || state.chunks.values().any(|&ticks| ticks > clock.simulated_ticks() || ticks == 0)
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(WORLD_TIMING_HEADER + size * WORLD_TIMING_ROW);
    bytes.extend_from_slice(&clock.day_ticks().to_le_bytes());
    bytes.extend_from_slice(&clock.simulated_ticks().to_le_bytes());
    bytes.extend_from_slice(&(size as u32).to_le_bytes());
    for (pos, ticks) in state.records() {
        bytes.extend_from_slice(&pos.x.to_le_bytes());
        bytes.extend_from_slice(&pos.z.to_le_bytes());
        bytes.extend_from_slice(&ticks.to_le_bytes());
    }
    Some(bytes)
}

pub fn decode_java_world_timing(bytes: &[u8]) -> Option<(JavaWorldClock, JavaChunkOccupation)> {
    let header = bytes.get(..WORLD_TIMING_HEADER)?;
    let day = u64::from_le_bytes(header[..8].try_into().ok()?);
    let simulated = u64::from_le_bytes(header[8..16].try_into().ok()?);
    let count = u32::from_le_bytes(header[16..20].try_into().ok()?) as usize;
    if count > WORLD_TIMING_LIMIT || bytes.len() != WORLD_TIMING_HEADER + count * WORLD_TIMING_ROW {
        return None;
    }
    let clock = JavaWorldClock::from_ticks(day, simulated);
    let rows = bytes[WORLD_TIMING_HEADER..].chunks_exact(WORLD_TIMING_ROW).map(|r| {
        let x = i32::from_le_bytes(r[..4].try_into().expect("linha de 16 bytes"));
        let z = i32::from_le_bytes(r[4..8].try_into().expect("linha de 16 bytes"));
        let ticks = u64::from_le_bytes(r[8..].try_into().expect("linha de 16 bytes"));
        (ChunkPos::new(x, z), ticks)
    });
    Some((clock, JavaChunkOccupation::from_ordered_records(clock, rows)?))
}

/// Cálculo da dificuldade regional usado pela decisão de spawn, antes
/// de sortear posição e grupo. Os tempos são ticks do mundo e do chunk,
/// não o tempo sem dormir do jogador; o mundo ainda não fornece esses dados.
pub fn java_regional_difficulty(
    difficulty: crate::shell::Difficulty,
    day_ticks: u64,
    inhabited_ticks: u64,
    moon_brightness: f32,
) -> Option<f32> {
    use crate::shell::Difficulty;
    if !(0.0..=1.0).contains(&moon_brightness) {
        return None;
    }
    let (weight, chunk_factor) = match difficulty {
        Difficulty::Peaceful => return Some(0.0),
        Difficulty::Easy => (1.0, 0.75),
        Difficulty::Normal => (2.0, 0.75),
        Difficulty::Hard => (3.0, 1.0),
    };
    let age_bonus = ((day_ticks as f32 - 72_000.0) / 1_440_000.0).clamp(0.0, 1.0) * 0.25;
    let occupation = (inhabited_ticks as f32 / 3_600_000.0).clamp(0.0, 1.0) * chunk_factor;
    let moon_bonus = (moon_brightness * 0.25).min(age_bonus);
    let mut region_bonus = occupation + moon_bonus;
    if difficulty == Difficulty::Easy {
        region_bonus *= 0.5;
    }
    Some(weight * ((0.75 + age_bonus) + region_bonus))
}

/// Dificuldade no ponto consultado. Sem chunk carregado, a referência
/// não aplica bônus de ocupação nem da lua, mas preserva o tempo do mundo.
pub fn java_regional_difficulty_at(
    difficulty: crate::shell::Difficulty,
    day_ticks: u64,
    inhabited_ticks: Option<u64>,
) -> f32 {
    let moon = if inhabited_ticks.is_some() {
        let phase = (day_ticks / 24_000) % 8;
        phase.abs_diff(4) as f32 * 0.25
    } else {
        0.0
    };
    java_regional_difficulty(difficulty, day_ticks, inhabited_ticks.unwrap_or(0), moon)
        .expect("internal moon brightness is always in 0..=1")
}

/// Resultado proposto de uma tentativa, ainda sem criar entidades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JavaSpawnGroup<T> {
    pub accepted: T,
    pub count: u32,
}

/// Sorteio por jogador após o filtro de dimensionamento, céu e horário.
/// O consumidor fornece dificuldade efetiva e valida o local antes de
/// escolher o tamanho do grupo. Não armazena nem ativa a tentativa no App.
pub fn java_player_lottery<T>(
    rest: &RestClock,
    difficulty: crate::shell::Difficulty,
    effective_difficulty: f32,
    sample_regional: impl FnOnce() -> f32,
    mut next_int: impl FnMut(u32) -> u32,
    accept_position: impl FnOnce(JavaDisplacement) -> Option<T>,
) -> Option<JavaSpawnGroup<T>> {
    use crate::shell::Difficulty;
    let max_group = match difficulty {
        Difficulty::Peaceful => return None,
        Difficulty::Easy => 2,
        Difficulty::Normal => 3,
        Difficulty::Hard => 4,
    };
    if !effective_difficulty.is_finite() || effective_difficulty <= 0.0 {
        return None;
    }
    let regional = sample_regional();
    if !(0.0..1.0).contains(&regional) || effective_difficulty <= regional * 3.0 {
        return None;
    }
    if !java_rest_roll(rest, &mut next_int) {
        return None;
    }
    let position = java_displacement(&mut next_int)?;
    let accepted = accept_position(position)?;
    let count = 1 + draw(&mut next_int, max_group)?;
    Some(JavaSpawnGroup { accepted, count })
}

/// Escurecimento global observado no Overworld do Java 1.21.1.
/// `rain` e `thunder` são intensidades independentes antes da combinação.
/// Não altera luz, tempo nem clima do TechCraft.
pub fn java_overworld_sky_darken(day_ticks: u64, rain: f32, thunder: f32) -> Option<u8> {
    if !(0.0..=1.0).contains(&rain) || !(0.0..=1.0).contains(&thunder) {
        return None;
    }
    let fraction = (day_ticks as f64 / 24_000.0 - 0.25).fract();
    let orbit = if fraction < 0.0 { fraction + 1.0 } else { fraction };
    let eased = (1.0 - (orbit * std::f64::consts::PI).cos()) * 0.5;
    let angle = (2.0 * orbit + eased) as f32 / 3.0 * std::f32::consts::TAU;
    // Reproduz a amostra angular discreta sem uma tabela de 256 KiB.
    let index = (angle * 10_430.378 + 16_384.0) as u32 & 0xffff;
    let sample = ((f64::from(index) * std::f64::consts::TAU / 65_536.0).sin() as f32) as f64;
    let sunlight = 0.5 + 2.0 * sample.clamp(-0.25, 0.25);
    let attenuation = |level: f32| 1.0 - f64::from(level * 5.0) / 16.0;
    Some(((1.0 - sunlight * attenuation(rain) * attenuation(thunder * rain)) * 11.0) as u8)
}

/// Filtro observado do spawner Java: consulta o escurecimento calculado
/// pelo mundo, não apenas o horário nem um booleano de tempestade.
/// Isso não ativa a tentativa em outras dimensões.
pub const fn java_sky_allows_attempt(has_skylight: bool, sky_darken: u8) -> bool {
    !has_skylight || sky_darken >= 5
}

/// Estado por dimensão. Cada chamada é um tick de jogo a 20 Hz;
/// pausa, hostis desativados ou regra de insônia desligada não consomem prazo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JavaAttemptClock {
    remaining: u32,
    started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JavaAttemptTick {
    Frozen,
    Waiting,
    Daylight,
    Due,
    InvalidSample,
}

impl JavaAttemptClock {
    /// Java reagenda antes do filtro de escurecimento. O consumidor
    /// só avalia o jogador em Due, sem criar nada nesta camada.
    pub fn tick(
        &mut self,
        simulation_running: bool,
        hostiles_enabled: bool,
        insomnia_enabled: bool,
        sky_allows_attempt: bool,
        next_int: impl FnMut(u32) -> u32,
    ) -> JavaAttemptTick {
        self.tick_with_sky(simulation_running, hostiles_enabled, insomnia_enabled, || sky_allows_attempt, next_int)
    }

    pub fn tick_with_sky(
        &mut self,
        simulation_running: bool,
        hostiles_enabled: bool,
        insomnia_enabled: bool,
        sky_allows_attempt: impl FnOnce() -> bool,
        next_int: impl FnMut(u32) -> u32,
    ) -> JavaAttemptTick {
        if !simulation_running || !hostiles_enabled || !insomnia_enabled {
            return JavaAttemptTick::Frozen;
        }
        if self.remaining > 1 {
            self.remaining -= 1;
            return JavaAttemptTick::Waiting;
        }
        let Some(delay) = java_interval(!self.started, next_int) else {
            return JavaAttemptTick::InvalidSample;
        };
        self.remaining = delay.get();
        self.started = true;
        if sky_allows_attempt() { JavaAttemptTick::Due } else { JavaAttemptTick::Daylight }
    }

    pub fn remaining(&self) -> u32 {
        self.remaining
    }
}

/// Entrada da bancada Survival: não muda o perfil nem habilita spawn
/// natural por chamar o planejamento de um grupo.
pub fn plan_java_survival_group(
    tick: JavaAttemptTick,
    world: &World,
    rest: &RestClock,
    player: SpawnPlayer,
    difficulty: crate::shell::Difficulty,
    effective_difficulty: f32,
    sample_regional: impl FnOnce() -> f32,
    next_int: impl FnMut(u32) -> u32,
    phase_seed: u64,
) -> Option<JavaSpawnGroup<Flight>> {
    if player.mode != crate::survival::GameMode::Survival {
        return None;
    }
    plan_java_group(tick, world, rest, player, difficulty, effective_difficulty,
        sample_regional, next_int, phase_seed)
}

/// Planeja o grupo, sem instalar entidades. O Java só exclui o modo
/// Espectador (ainda inexistente no TechCraft), não o modo Criativo.
pub fn plan_java_group(
    tick: JavaAttemptTick,
    world: &World,
    rest: &RestClock,
    player: SpawnPlayer,
    difficulty: crate::shell::Difficulty,
    effective_difficulty: f32,
    sample_regional: impl FnOnce() -> f32,
    next_int: impl FnMut(u32) -> u32,
    phase_seed: u64,
) -> Option<JavaSpawnGroup<Flight>> {
    if tick != JavaAttemptTick::Due || !player.eligible_for_java_lottery(world) {
        return None;
    }
    let feet = player.feet.block_pos();
    java_player_lottery(rest, difficulty, effective_difficulty, sample_regional, next_int, |p| {
        let center = Vec3::new(
            (feet.x + p.x) as f32 + 0.5,
            (feet.y + p.y) as f32 + 0.5,
            (feet.z + p.z) as f32 + 0.5,
        );
        player.check_candidate(world, center, phase_seed)
    })
}

/// Prepara todos os voos no ponto comum do sorteio vanilla. A fase
/// visual de cada mob vem do chamador; preparar não instala entidades.
pub fn materialize_java_flock(
    world: &World,
    group: JavaSpawnGroup<Flight>,
    mut flight_seed: impl FnMut(u32) -> u64,
) -> Option<Vec<Flight>> {
    if !(1..=4).contains(&group.count) {
        return None;
    }
    let mut flights = Vec::with_capacity(group.count as usize);
    // Revalida o espaço antes de sortear fases; o chunk pode ter sido
    // descartado ou alterado desde que a tentativa escolheu o ponto.
    Flight::new(world, group.accepted.center, 0)?;
    for index in 0..group.count {
        flights.push(Flight::new(world, group.accepted.center, flight_seed(index))?);
    }
    Some(flights)
}

/// Entradas de um tick do planejador natural. A idade do mundo é
/// persistível; a fase do céu vem do ciclo visível, já que a duração
/// configurada do dia não é necessariamente 20 minutos.
pub struct NaturalPhantomTick<'a> {
    pub running: bool,
    pub visual_ready: bool,
    pub player: SpawnPlayer,
    pub difficulty: crate::shell::Difficulty,
    pub rest: &'a RestClock,
    pub timing: JavaWorldClock,
    pub occupied: &'a JavaChunkOccupation,
    pub visual_day_fraction: f32,
    pub rain: f32,
    pub thunder: f32,
}

#[derive(Debug, PartialEq)]
pub enum NaturalPhantomPlan {
    Frozen,
    Waiting,
    Daylight,
    Rejected,
    Flock(Vec<Flight>),
}

/// Estado puro do planejador; ainda não instala nem salva mobs.
/// Fluxo próprio de sorteio do jogo para que chuva, partículas e
/// animações não alterem o resultado. Não replica a seed global de Java.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NaturalPhantomPlanner {
    clock: JavaAttemptClock,
    draws: u64,
    flights: u64,
}

impl NaturalPhantomPlanner {
    pub fn seeded(world_seed: u64) -> Self {
        Self {
            clock: JavaAttemptClock::default(),
            draws: world_seed ^ 0x7068_616e_746f_6d31,
            flights: world_seed ^ 0x7068_616e_746f_6d32,
        }
    }

    pub fn remaining(&self) -> u32 {
        self.clock.remaining()
    }

    /// Checkpoint de cadência e sorteios; não é um save de encontros.
    pub fn checkpoint(self) -> [u8; 23] {
        let mut out = [0; 23];
        out[..4].copy_from_slice(b"NPS1");
        out[4] = u8::from(self.clock.started);
        out[5..7].copy_from_slice(&(self.clock.remaining as u16).to_le_bytes());
        out[7..15].copy_from_slice(&self.draws.to_le_bytes());
        out[15..].copy_from_slice(&self.flights.to_le_bytes());
        out
    }

    pub fn restore_checkpoint(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 23 || &bytes[..4] != b"NPS1" { return None; }
        let remaining = u16::from_le_bytes(bytes[5..7].try_into().ok()?) as u32;
        let started = match (bytes[4], remaining) {
            (0, 0) => false,
            (1, 1..=2380) => true,
            _ => return None,
        };
        Some(Self {
            clock: JavaAttemptClock { remaining, started },
            draws: u64::from_le_bytes(bytes[7..15].try_into().ok()?),
            flights: u64::from_le_bytes(bytes[15..].try_into().ok()?),
        })
    }

    pub fn tick(&mut self, world: &World, input: NaturalPhantomTick<'_>) -> NaturalPhantomPlan {
        use crate::{dimension::Dimension, shell::Difficulty};
        use NaturalPhantomPlan::{Daylight, Flock, Frozen, Rejected, Waiting};
        if world.dimension != Dimension::Overworld || !input.visual_ready {
            return Frozen;
        }
        let rng = std::cell::Cell::new(self.draws);
        let next_int = |bound| bounded_phantom_draw(&rng, bound);
        let attempt = self.clock.tick_with_sky(
            input.running,
            input.player.hostile_spawns && input.difficulty != Difficulty::Peaceful,
            input.player.insomnia_spawns,
            || {
                if !input.visual_day_fraction.is_finite() { return false; }
                let phase = f64::from(input.visual_day_fraction).rem_euclid(1.0);
                let day = (phase * 24_000.0) as u64;
                java_overworld_sky_darken(day, input.rain, input.thunder)
                    .is_some_and(|light| java_sky_allows_attempt(true, light))
            }, next_int);
        let plan = match attempt {
            JavaAttemptTick::Frozen => Frozen,
            JavaAttemptTick::Waiting => Waiting,
            JavaAttemptTick::Daylight => Daylight,
            JavaAttemptTick::InvalidSample => Rejected,
            JavaAttemptTick::Due => {
                let player = SpawnPlayer { dark: true, ..input.player };
                let pos = player.feet.block_pos();
                let chunk = ChunkPos::from_world(pos.x, pos.z);
                let effective = java_regional_difficulty_at(
                    input.difficulty,
                    input.timing.day_ticks(),
                    input.occupied.at(chunk, world.is_resident(pos)),
                );
                let sample = || (phantom_word(&rng) >> 40) as f32 * (1.0 / 16_777_216.0);
                let flock = plan_java_group(attempt, world, input.rest, player,
                    input.difficulty, effective, sample, next_int, 0)
                    .and_then(|group| {
                        let phases = std::cell::Cell::new(self.flights);
                        let result = materialize_java_flock(world, group, |_| phantom_word(&phases));
                        self.flights = phases.get();
                        result
                    });
                flock.map_or(Rejected, Flock)
            }
        };
        self.draws = rng.get();
        plan
    }
}

fn phantom_word(state: &std::cell::Cell<u64>) -> u64 {
    let next = state.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
    state.set(next);
    let mixed = (next ^ (next >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

fn bounded_phantom_draw(state: &std::cell::Cell<u64>, bound: u32) -> u32 {
    debug_assert!(bound != 0);
    let min = bound.wrapping_neg() % bound;
    loop {
        let sample = (phantom_word(state) >> 32) as u32;
        if sample >= min { return sample % bound; }
    }
}

/// Liga o agendamento ao filtro físico sem criar entidade nem ler o relógio
/// real. O oráculo de cadência/sorteio ainda é responsabilidade do chamador.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Attempt {
    NotDue,
    NoFlight,
    Ready(Flight),
}

/// Entrada para um tick autorizado com jogador conhecido: só sorteia
/// posição quando o prazo vence e o jogador tem a condição de descanso
/// e de céu necessária. Não muda a política de prazo do chamador.
pub fn probe(
    clock: &mut AttemptClock,
    world: &World,
    rest: &RestClock,
    player: SpawnPlayer,
    reschedule: impl FnOnce() -> NonZeroU32,
    sample: impl FnOnce() -> Option<(Vec3, u64)>,
) -> Attempt {
    if !clock.tick(reschedule) {
        return Attempt::NotDue;
    }
    if !player.eligible(world, rest) {
        return Attempt::NoFlight;
    }
    sample()
        .and_then(|(point, seed)| player.check_candidate(world, point, seed))
        .map_or(Attempt::NoFlight, Attempt::Ready)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttemptClock {
    remaining: NonZeroU32,
}

impl AttemptClock {
    pub fn new(initial: NonZeroU32) -> Self {
        Self { remaining: initial }
    }

    pub fn remaining(self) -> NonZeroU32 {
        self.remaining
    }

    /// Consome exatamente um tick de simulação autorizado pelo chamador.
    /// O sorteio do próximo atraso só ocorre ao vencer; ficar em pausa ou
    /// desligado significa não chamar este método.
    #[must_use]
    pub fn tick(&mut self, reschedule: impl FnOnce() -> NonZeroU32) -> bool {
        if let Some(left) = NonZeroU32::new(self.remaining.get() - 1) {
            self.remaining = left;
            return false;
        }
        self.remaining = reschedule();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn ocupacao_usa_centro_raio_estrito_e_ticks_em_simulacao() {
        use crate::chunk::ChunkPos;
        let c = ChunkPos::new(-2, 7); // centro (-24, 120)
        let occupied = |ticks, listed, allowed, players| {
            java_chunk_occupation_delta(ticks, c, listed, allowed, players)
        };
        assert_eq!(occupied(8, true, true, [[103.999, 120.]]), 8);
        assert_eq!(occupied(8, true, true, [[104., 120.]]), 0);
        assert_eq!(occupied(8, true, true, [[-24., 248.]]), 0);
        assert_eq!(occupied(8, true, true, [[-24., 120.]]), 8);
        assert_eq!(occupied(8, false, true, [[-24., 120.]]), 0);
        assert_eq!(occupied(8, true, false, [[-24., 120.]]), 0);
        assert_eq!(occupied(0, true, true, [[-24., 120.]]), 0);
        assert_eq!(occupied(8, true, true, [[f64::NAN, 120.]]), 0);
        assert_eq!(java_chunk_occupation_delta(8, c, true, true,
            [[-24., 120.], [-24., 120.]]), 8);
        assert_eq!(java_chunk_occupation_delta(8, c, true, true, []), 0);
    }

    #[test]
    fn ocupacao_esparsa_sobrevive_ao_descarte_do_chunk_sem_inventar_tempo() {
        let mut tracker = JavaChunkOccupation::default();
        let a = ChunkPos::new(11, -5);
        let b = ChunkPos::new(9, -6);
        let c = ChunkPos::new(8, -6);
        let players = [[184., -72.], [152., -88.]];
        tracker.record(32, a, true, true, players);
        tracker.record(50, a, false, true, players);
        tracker.record(17, b, true, true, players);
        tracker.record(17, c, true, false, players);
        assert_eq!(tracker.at(a, false), None);
        assert_eq!(tracker.at(a, true), Some(32));
        assert_eq!(tracker.at(c, true), Some(0));
        assert_eq!(tracker.records(), vec![(b,17),(a,32)]);
        let clock = JavaWorldClock::from_ticks(48_000, 99);
        let mut reloaded = JavaChunkOccupation::from_records(clock,&tracker.records()).unwrap();
        reloaded.record(2, a, true, true, players);
        assert_eq!(reloaded.at(a,true), Some(34));
        assert_eq!(reloaded.at(b,true), Some(17));
    }

    #[test]
    fn ocupacao_recusa_registro_duplicado_desordenado_ou_maior_que_o_relogio() {
        let a = ChunkPos::new(-2, 3);
        let b = ChunkPos::new(-1, 2);
        let clock = JavaWorldClock::from_ticks(1_200_000, 90);
        for bad in [vec![(a,0)], vec![(a,91)], vec![(b,9),(a,90)], vec![(a,1),(a,90)]] {
            assert!(JavaChunkOccupation::from_records(clock,&bad).is_none(),"{bad:?}");
        }
        assert_eq!(JavaChunkOccupation::from_records(clock,&[(a,90),(b,5)]).unwrap().records(),
            [(a,90),(b,5)]);
        assert_eq!(JavaChunkOccupation::from_records(clock,&[]),Some(JavaChunkOccupation::default()));
    }

    #[test]
    fn payload_de_relogio_e_ocupacao_e_canonico_e_recusa_limites_invalidos() {
        let clock = JavaWorldClock::from_ticks(48_000, 99);
        let a = ChunkPos::new(-11, 7);
        let b = ChunkPos::new(12, -9);
        let state = JavaChunkOccupation::from_records(clock, &[(a, 18), (b, 99)]).unwrap();
        let bytes = encode_java_world_timing(clock, &state).unwrap();
        assert_eq!(bytes.len(), WORLD_TIMING_HEADER + 2 * WORLD_TIMING_ROW);
        assert_eq!(decode_java_world_timing(&bytes), Some((clock, state.clone())));
        assert_eq!(encode_java_world_timing(JavaWorldClock::from_ticks(48_000, 17), &state),None);
        let mut reversed_in_memory = JavaChunkOccupation::default();
        reversed_in_memory.chunks.insert(b, 99);
        reversed_in_memory.chunks.insert(a, 18);
        assert_eq!(encode_java_world_timing(clock,&reversed_in_memory), Some(bytes.clone()));
        for end in 0..bytes.len() {
            assert!(decode_java_world_timing(&bytes[..end]).is_none());
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(decode_java_world_timing(&extra).is_none());
        let mut too_many = bytes.clone();
        too_many[16..20].copy_from_slice(&((WORLD_TIMING_LIMIT + 1) as u32).to_le_bytes());
        assert!(decode_java_world_timing(&too_many).is_none());
        let mut duplicated = bytes.clone();
        duplicated.copy_within(20..28, 36);
        assert!(decode_java_world_timing(&duplicated).is_none());
        let mut time_ahead = bytes.clone();
        time_ahead[44..52].copy_from_slice(&100_u64.to_le_bytes());
        assert!(decode_java_world_timing(&time_ahead).is_none());
    }

    #[test]
    fn relogio_sol_e_simulacao_separam_pausa_e_salto_do_sono() {
        let mut clock = JavaWorldClock::from_ticks(23_995, 100);
        clock.advance(0, true);
        assert_eq!(clock, JavaWorldClock::from_ticks(23_995, 100));
        clock.advance(5, false);
        assert_eq!(clock, JavaWorldClock::from_ticks(23_995, 105));
        clock.skip_to_next_morning(false);
        assert_eq!(clock, JavaWorldClock::from_ticks(23_995, 105));
        clock.skip_to_next_morning(true);
        assert_eq!(clock, JavaWorldClock::from_ticks(24_000, 105));
        clock.advance(24_000, true);
        assert_eq!(clock, JavaWorldClock::from_ticks(48_000, 24_105));
    }

    #[test]
    fn escurecimento_no_limiar_correto_e_reagendamento_antes_do_filtro() {
        assert!(!java_sky_allows_attempt(true, 4));
        assert!(java_sky_allows_attempt(true, 5));
        assert!(java_sky_allows_attempt(false, 0));
        let mut clock = JavaAttemptClock::default();
        assert_eq!(clock.tick(true, true, true, java_sky_allows_attempt(true, 4), |_| 0),
            JavaAttemptTick::Daylight);
        assert_eq!(clock.remaining(), 1199);
        assert_eq!(clock.tick(true, true, true, java_sky_allows_attempt(true, 5),
            |_| panic!("não vence só porque escureceu")), JavaAttemptTick::Waiting);
    }

    #[test]
    fn luz_do_ceu_reproduz_limiares_e_chuva_java_1_21_1() {
        // Observações do ciclo inteiro, resumidas em limites da janela.
        for (rain, thunder, starts, ends) in [
            (0.0, 0.0, 12_705, 23_297),
            (1.0, 0.0, 12_256, 23_746),
            (0.34, 0.34, 12_547, 23_454),
            (0.0, 1.0, 12_705, 23_297),
            (1.0, 1.0, 0, 24_000),
        ] {
            for tick in 0..24_000 {
                let actual = java_overworld_sky_darken(tick, rain, thunder).unwrap();
                assert_eq!(java_sky_allows_attempt(true, actual), (starts..ends).contains(&tick),
                    "hora {tick}, chuva {rain}, trovão {thunder}");
                assert_eq!(java_overworld_sky_darken(tick + 24_000 * 7, rain, thunder), Some(actual));
            }
        }
        assert_eq!(java_overworld_sky_darken(6_000, 0.0, 0.0), Some(0));
        assert_eq!(java_overworld_sky_darken(6_000, 1.0, 1.0), Some(5));
        assert_eq!(java_overworld_sky_darken(18_000, 0.0, 0.0), Some(11));
        assert_eq!(java_overworld_sky_darken(0, f32::NAN, 0.0), None);
        assert_eq!(java_overworld_sky_darken(0, 0.0, 1.01), None);
    }

    #[test]
    fn somente_tentativa_reagendada_consulta_o_ceu() {
        let mut clock = JavaAttemptClock::default();
        assert_eq!(clock.tick_with_sky(false, true, true, || panic!("pausado"),
            |_| panic!("pausado")), JavaAttemptTick::Frozen);
        assert_eq!(clock.tick_with_sky(true, true, true, || panic!("sorteio inválido"),
            |n| n), JavaAttemptTick::InvalidSample);
        assert_eq!(clock.tick_with_sky(true, true, true, || false, |_| 0), JavaAttemptTick::Daylight);
        assert_eq!(clock.remaining(), 1199);
        assert_eq!(clock.tick_with_sky(true, true, true, || panic!("fora do prazo"),
            |_| panic!("fora do prazo")), JavaAttemptTick::Waiting);
    }

    #[test]
    fn dificuldade_regional_reproduz_limites_java_1_21_1() {
        use crate::shell::Difficulty::*;
        // Observações do método público no cliente, sem JAR na suíte.
        for (mode, day, local, moon, bits) in [
            (Peaceful, 1_512_000, 3_600_000, 1.0, 0),
            (Easy, 72_001, 1_234_567, 0.75, 0x3f60ebfe),
            (Normal, 792_000, 1_800_000, 1.0, 0x40300000),
            (Hard, 0, 0, 0.0, 0x40100000),
            (Hard, 1_512_000, 3_600_000, 1.0, 0x40d80000),
        ] {
            assert_eq!(java_regional_difficulty(mode, day, local, moon).unwrap().to_bits(), bits);
        }
        assert_eq!(java_regional_difficulty(Hard, u64::MAX, u64::MAX, 1.0), Some(6.75));
        assert_eq!(java_regional_difficulty(Normal, 0, 0, f32::NAN), None);
        assert_eq!(java_regional_difficulty(Normal, 0, 0, 1.01), None);
    }

    #[test]
    fn lua_usa_tempo_do_mundo_e_chunk_ausente_nao_recebe_bonus() {
        use crate::shell::Difficulty::Normal;
        let day = 64 * 24_000;
        for (index, moon) in [1.0, 0.75, 0.5, 0.25, 0.0, 0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
            let at = day + index as u64 * 24_000;
            assert_eq!(java_regional_difficulty_at(Normal, at, Some(0)),
                java_regional_difficulty(Normal, at, 0, moon).unwrap());
            assert_eq!(java_regional_difficulty_at(Normal, at + 23_999, None), 2.0);
        }
        assert_eq!(java_regional_difficulty_at(Normal, day, Some(3_600_000)), 4.0);
    }

    #[test]
    fn intervalos_java_cobrem_a_primeira_tentativa_e_as_seguintes() {
        for sample in 0..60 {
            let uniform = |bound| { assert_eq!(bound, 60); sample };
            assert_eq!(java_interval(true, uniform).unwrap().get(), 1199 + 20 * sample);
            assert_eq!(java_interval(false, uniform).unwrap().get(), 1200 + 20 * sample);
        }
        assert_eq!(java_interval(false, |bound| bound), None);
    }

    #[test]
    fn primeira_chance_so_no_tick_72001() {
        let mut rest = RestClock::default();
        assert!(!java_rest_roll(&rest, |bound| { assert_eq!(bound, 1); 0 }));
        rest.advance(3600.0);
        assert!(!java_rest_roll(&rest, |bound| { assert_eq!(bound, 72_000); 71_999 }));
        rest.advance(0.05);
        assert!(java_rest_roll(&rest, |bound| { assert_eq!(bound, 72_001); 72_000 }));
        assert!(!java_rest_roll(&rest, |_| 71_999));
        assert!(!java_rest_roll(&rest, |bound| bound));
    }

    #[test]
    fn deslocamento_java_sorteia_altura_e_depois_x_e_z() {
        let mut draws = [(15, 14), (21, 1), (21, 20)].into_iter();
        let pos = java_displacement(|bound| {
            let (expected, value) = draws.next().unwrap();
            assert_eq!(bound, expected);
            value
        });
        assert_eq!(pos, Some(JavaDisplacement { x: -9, y: 34, z: 10 }));
        assert!(draws.next().is_none());
        assert_eq!(java_displacement(|_| 0), Some(JavaDisplacement { x: -10, y: 20, z: -10 }));
        assert_eq!(java_displacement(|bound| bound), None);
    }

    #[test]
    fn loteria_regional_estrita_e_pacifico_nao_consumem_sorteio_de_insonia() {
        use crate::shell::Difficulty;
        let rest = RestClock::default();
        for (difficulty, effective, regional) in [
            (Difficulty::Normal, 1.5, 0.5),
            (Difficulty::Normal, 4.0, 1.0),
            (Difficulty::Normal, 4.0, f32::NAN),
        ] {
            assert!(java_player_lottery(&rest, difficulty, effective, || regional,
                |_| panic!("não sorteia insônia"), |_| Some(())).is_none());
        }
        assert!(java_player_lottery(&rest, Difficulty::Peaceful, 0.0,
            || panic!("não sorteia região"), |_| panic!("não sorteia insônia"),
            |_| Some(())).is_none());
    }

    #[test]
    fn loteria_so_sorteia_grupo_depois_do_local_aceito() {
        use crate::shell::Difficulty;
        let mut rest = RestClock::default();
        rest.advance(3600.0);
        assert!(java_player_lottery(&rest, Difficulty::Hard, 4.0, || 0.99,
            |bound| { assert_eq!(bound, 72_000); bound - 1 },
            |_| -> Option<()> { panic!("insônia ainda não passa") }).is_none());
        rest.advance(0.05);

        let mut sequence = [(72_001, 72_000), (15, 14), (21, 0), (21, 20)].into_iter();
        assert!(java_player_lottery(&rest, Difficulty::Hard, 4.0, || 0.99,
            |bound| {
                let (expected, n) = sequence.next().expect("não sorteia grupo");
                assert_eq!(bound, expected);
                n
            },
            |p| -> Option<()> {
                assert_eq!(p, JavaDisplacement { x: -10, y: 34, z: 10 });
                None
            },
        ).is_none());
        assert!(sequence.next().is_none());
        for (difficulty, max) in [
            (Difficulty::Easy, 2), (Difficulty::Normal, 3), (Difficulty::Hard, 4)
        ] {
            for group_pick in 0..max {
                let mut draws = [(72_001, 72_000), (15, 0), (21, 10), (21, 10), (max, group_pick)].into_iter();
                let group = java_player_lottery(&rest, difficulty, 2.0, || 0.5,
                    |bound| {
                        let (expected, n) = draws.next().unwrap();
                        assert_eq!(bound, expected);
                        n
                    },
                    Some,
                ).unwrap();
                assert_eq!(group, JavaSpawnGroup {
                    accepted: JavaDisplacement { x: 0, y: 20, z: 0 }, count: 1 + group_pick
                });
                assert!(draws.next().is_none());
            }
        }
    }

    #[test]
    fn relogio_java_reagenda_de_dia_e_congela_sem_simulacao_ou_regras() {
        let mut clock = JavaAttemptClock::default();
        for (run, hostiles, insomnia) in [(false,true,true),(true,false,true),(true,true,false)] {
            assert_eq!(clock.tick(run, hostiles, insomnia, true, |_| panic!("congelado")),
                JavaAttemptTick::Frozen);
        }
        assert_eq!(clock.tick(true, true, true, true, |bound| bound), JavaAttemptTick::InvalidSample);
        assert_eq!(clock.remaining(), 0);
        assert_eq!(clock.tick(true, true, true, false, |_| 0), JavaAttemptTick::Daylight);
        assert_eq!(clock.remaining(), 1199);
        for _ in 0..1198 {
            assert_eq!(clock.tick(true, true, true, true, |_| panic!("fora do prazo")),
                JavaAttemptTick::Waiting);
        }
        assert_eq!(clock.remaining(), 1);
        assert_eq!(clock.tick(false, true, true, true, |_| panic!("pausa")), JavaAttemptTick::Frozen);
        assert_eq!(clock.remaining(), 1);
        assert_eq!(clock.tick(true, true, true, true, |_| 59), JavaAttemptTick::Due);
        assert_eq!(clock.remaining(), 2380);
    }

    #[test]
    fn prazo_e_loteria_entregam_voo_em_ar_residente_sem_criar_entidade() {
        use crate::{
            block::{AIR, WATER},
            chunk::{Chunk, ChunkPos},
            geography::SEA_LEVEL,
            shell::Difficulty,
            survival::GameMode,
        };
        let mut world = World::new(7);
        let chunk = ChunkPos::new(0, 0);
        world.insert_chunk(Chunk::new(chunk));
        let feet = Vec3::new(7.125, (SEA_LEVEL + 6) as f32 + 0.125, 7.875);
        let player = SpawnPlayer {
            feet, mode: GameMode::Survival, dark: true,
            hostile_spawns: true, insomnia_spawns: true,
        };
        let mut rest = RestClock::default();
        assert_eq!(plan_java_survival_group(JavaAttemptTick::Waiting, &world, &rest,
            player, Difficulty::Normal, 2.0, || panic!("fora do prazo"),
            |_| panic!("fora do prazo"), 7), None);
        let mut calls = Vec::new();
        assert_eq!(plan_java_survival_group(JavaAttemptTick::Due, &world, &rest,
            player, Difficulty::Normal, 2.0, || 0.5, |bound| {
                calls.push(bound); 0
            }, 7), None);
        assert_eq!(calls, [1], "jogador descansado ainda passa pelo sorteio de insônia");

        rest.advance(3600.0);
        rest.advance(0.05);
        let point = Vec3::new(7.5, (SEA_LEVEL + 26) as f32 + 0.5, 7.5);
        let mut clock = JavaAttemptClock::default();
        let due = clock.tick(true, true, true, true, |_| 0);
        assert_eq!(due, JavaAttemptTick::Due);
        let plan_flight = |world: &World| {
            plan_java_survival_group(due, world, &rest, player, Difficulty::Normal, 2.0,
                || 0.5, |bound| match bound {
                    72_001 => 72_000,
                    15 => 0,
                    21 => 10,
                    3 if world.get_block(point.block_pos()) == AIR => 2,
                    _ => panic!("limite inesperado: {bound}"),
                }, 7)
        };
        let ready = plan_flight(&world).unwrap();
        assert_eq!(ready.count, 3);
        assert_eq!(ready.accepted.center, point);
        assert_eq!(world.get_block(point.block_pos()), AIR);
        let creative = SpawnPlayer { mode: GameMode::Creative, ..player };
        let result = plan_java_group(due, &world, &rest, creative, Difficulty::Normal, 2.0,
            || 0.5, |bound| match bound {
                72_001 => 72_000, 15 => 0, 21 => 10, 3 => 2,
                _ => panic!("limite inesperado: {bound}"),
            }, 7);
        assert_eq!(result, Some(ready), "Criativo também entra no sorteio natural");
        assert_eq!(plan_java_survival_group(due, &world, &rest, creative,
            Difficulty::Normal, 2.0, || panic!("bancada só Survival"),
            |_| panic!("bancada só Survival"), 7), None);
        world.set_block(point.block_pos(), WATER);
        assert_eq!(plan_flight(&world), None);
        assert_eq!(world.get_block(point.block_pos()), WATER);
        assert_eq!(world.chunk_count(), 1);
    }

    #[test]
    fn bando_materializa_a_quantidade_exata_sem_ocupar_o_mundo() {
        use crate::block::{AIR, STONE};
        use crate::chunk::Chunk;
        use crate::dimension::Dimension;
        use crate::geography::SEA_LEVEL;
        let mut world = World::new(7);
        let chunk = ChunkPos::new(-1, 0);
        world.insert_chunk(Chunk::new(chunk));
        let center = Vec3::new(-6.5, (SEA_LEVEL + 26) as f32 + 0.5, 7.5);
        let accepted = Flight::new(&world, center, 0).unwrap();
        for count in 1..=4 {
            let mut seeds = Vec::new();
            let flock = materialize_java_flock(&world, JavaSpawnGroup { accepted, count }, |i| {
                seeds.push(i);
                u64::from(i) * 256
            }).unwrap();
            assert_eq!(seeds, (0..count).collect::<Vec<_>>());
            assert_eq!(flock.len(), count as usize);
            assert!(flock.iter().all(|flight| flight.center == center));
            for (i, flight) in flock.iter().enumerate() {
                assert!(!flock[..i].contains(flight), "cada membro recebe a própria fase");
            }
        }
        for count in [0, 5, u32::MAX] {
            assert!(materialize_java_flock(&world, JavaSpawnGroup { accepted, count },
                |_| panic!("grupo inválido não sorteia fase")).is_none());
        }
        assert_eq!(world.get_block(center.block_pos()), AIR);
        let group = JavaSpawnGroup { accepted, count: 4 };
        let no_draw = |_| panic!("posição inválida não sorteia fase");
        world.set_block(center.block_pos(), STONE);
        assert!(materialize_java_flock(&world, group, no_draw).is_none());
        assert!(materialize_java_flock(&World::new_dimension(7, Dimension::Infernal), group, no_draw).is_none());
        world.remove_chunk(chunk).unwrap();
        assert!(materialize_java_flock(&world, group, no_draw).is_none());
    }

    #[test]
    fn checkpoint_natural_recusa_prazos_impossiveis_sem_zerar_sorteios() {
        let active = NaturalPhantomPlanner::seeded(291);
        let initial = active.checkpoint();
        assert_eq!(NaturalPhantomPlanner::restore_checkpoint(&initial), Some(active));
        for n in 0..initial.len() {
            assert!(NaturalPhantomPlanner::restore_checkpoint(&initial[..n]).is_none());
        }
        for (started, remaining) in [(0, 1_u16), (1, 0), (1, 2381), (2, 0)] {
            let mut invalid = initial;
            invalid[4] = started;
            invalid[5..7].copy_from_slice(&remaining.to_le_bytes());
            assert!(NaturalPhantomPlanner::restore_checkpoint(&invalid).is_none());
        }
        for remaining in 1..=2380 {
            let active = NaturalPhantomPlanner {
                clock: JavaAttemptClock { started: true, remaining },
                draws: 0, flights: u64::MAX - u64::from(remaining),
            };
            assert_eq!(NaturalPhantomPlanner::restore_checkpoint(&active.checkpoint()), Some(active));
        }
    }

    #[test]
    fn natural_reproduz_o_bando_com_seed_sem_depender_da_renderizacao() {
        use crate::{block::AIR, chunk::Chunk, geography::SEA_LEVEL, shell::Difficulty, survival::GameMode};
        let mut world = World::new(29);
        for x in -1..=1 {
            for z in -1..=1 {
                world.insert_chunk(Chunk::new(ChunkPos::new(x, z)));
            }
        }
        let mut rest = RestClock::default();
        rest.advance(2_000_000.0);
        let occupied = JavaChunkOccupation::default();
        let feet = Vec3::new(8.5, (SEA_LEVEL + 7) as f32, 8.5);
        let state = |phase, mode| NaturalPhantomTick {
            running: true, visual_ready: true, rest: &rest,
            player: SpawnPlayer {
                feet, mode, dark: false, hostile_spawns: true, insomnia_spawns: true,
            },
            difficulty: Difficulty::Normal,
            timing: JavaWorldClock::from_ticks(2_000_000, 2_000_000),
            occupied: &occupied, visual_day_fraction: phase, rain: 0.0, thunder: 0.0,
        };
        let mut a = NaturalPhantomPlanner::seeded(world.seed);
        let original = a;
        assert_eq!(a.tick(&world, NaturalPhantomTick { running: false, ..state(0.75, GameMode::Survival) }),
            NaturalPhantomPlan::Frozen);
        assert_eq!(a.tick(&world, NaturalPhantomTick { difficulty: Difficulty::Peaceful,
            ..state(0.75, GameMode::Survival) }), NaturalPhantomPlan::Frozen);
        assert_eq!(a.tick(&world, NaturalPhantomTick { visual_ready: false,
            ..state(0.75, GameMode::Survival) }), NaturalPhantomPlan::Frozen);
        assert_eq!(a, original);
        // O mundo é antigo e o jogador está insone, mas o dia visível
        // ainda veta. Em Creative a próxima janela continua elegível.
        assert_eq!(a.tick(&world, state(0.25, GameMode::Survival)), NaturalPhantomPlan::Daylight);
        let first_delay = a.remaining();
        assert!((1199..=2379).contains(&first_delay));
        let mut b = NaturalPhantomPlanner::restore_checkpoint(&a.checkpoint()).unwrap();
        let mut counts = [0; 4];
        let mut spawns = 0;
        for tick in 1..=75_000 {
            let plan = a.tick(&world, state(0.75, GameMode::Survival));
            assert_eq!(plan, b.tick(&world, state(0.75, GameMode::Creative)));
            if tick < first_delay {
                assert_eq!(plan, NaturalPhantomPlan::Waiting);
            }
            if let NaturalPhantomPlan::Flock(flights) = plan {
                b = NaturalPhantomPlanner::restore_checkpoint(&b.checkpoint()).unwrap();
                counts[flights.len()] += 1;
                spawns += 1;
                for flight in flights {
                    assert_eq!(world.get_block(flight.center.block_pos()), AIR);
                    assert!((20.0..35.0).contains(&(flight.center.y - feet.y)));
                }
            }
        }
        assert!(spawns >= 15, "um candidato válido não pode ficar preso ao caso fixo");
        assert!(counts[1..=3].iter().all(|&n| n > 0));
        assert_eq!(world.chunk_count(), 9);
    }

    #[test]
    fn prazo_exato_reagenda_uma_vez_e_nunca_sorteia_entre_tentativas() {
        let mut clock = AttemptClock::new(NonZeroU32::new(3).unwrap());
        let draws = Cell::new(0);
        let mut ticks = Vec::new();
        for t in 1..=12 {
            if clock.tick(|| {
                draws.set(draws.get() + 1);
                NonZeroU32::new(5).unwrap()
            }) {
                ticks.push(t);
            }
        }
        assert_eq!(ticks, [3, 8]);
        assert_eq!(draws.get(), 2);
        assert_eq!(clock.remaining().get(), 1);
    }

    #[test]
    fn suporta_prazos_limite_sem_underflow() {
        let mut clock = AttemptClock::new(NonZeroU32::MIN);
        assert!(clock.tick(|| NonZeroU32::MAX));
        assert_eq!(clock.remaining(), NonZeroU32::MAX);
        assert!(!clock.tick(|| panic!("não venceu")));
        assert_eq!(clock.remaining().get(), u32::MAX - 1);
        assert_eq!(std::mem::size_of::<AttemptClock>(), 4);
    }
    #[test]
    fn amostra_apenas_no_prazo_e_recusa_sem_repetir_no_tick_seguinte() {
        let world = World::new(7);
        let rest = RestClock::default();
        let mut clock = AttemptClock::new(NonZeroU32::new(2).unwrap());
        let player = SpawnPlayer {
            feet: Vec3::ZERO,
            mode: crate::survival::GameMode::Survival,
            dark: true,
            hostile_spawns: true,
            insomnia_spawns: true,
        };
        assert_eq!(
            probe(
                &mut clock,
                &world,
                &rest,
                player,
                || panic!("atraso"),
                || panic!("candidato")
            ),
            Attempt::NotDue
        );
        assert_eq!(
            probe(
                &mut clock,
                &world,
                &rest,
                player,
                || NonZeroU32::new(4).unwrap(),
                || None
            ),
            Attempt::NoFlight
        );
        assert_eq!(clock.remaining().get(), 4);
        assert_eq!(
            probe(
                &mut clock,
                &world,
                &rest,
                player,
                || panic!("atraso"),
                || panic!("candidato")
            ),
            Attempt::NotDue
        );
        assert_eq!(clock.remaining().get(), 3);
    }

    #[test]
    fn prazo_entrega_voo_residente_sem_modificar_o_mundo() {
        use crate::{
            block::WATER,
            chunk::{Chunk, ChunkPos},
            geography::SEA_LEVEL,
            math::Vec3,
            phantom_rest::MIN_RESTLESS_SECS,
            survival::GameMode,
        };
        let mut world = World::new(7);
        let chunk = ChunkPos::new(0, 0);
        world.insert_chunk(Chunk::new(chunk));
        let feet = Vec3::new(7.5, (SEA_LEVEL + 6) as f32, 7.5);
        let candidate = feet + Vec3::new(0., 20.5, 0.);
        let player = SpawnPlayer {
            feet,
            mode: GameMode::Survival,
            dark: true,
            hostile_spawns: true,
            insomnia_spawns: true,
        };
        let mut rest = RestClock::default();
        let mut clock = AttemptClock::new(NonZeroU32::MIN);
        let delay = || NonZeroU32::MIN;
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || Some((
                candidate, 7
            ))),
            Attempt::NoFlight
        );
        rest.advance(MIN_RESTLESS_SECS as f32);
        let initial = world.get_block(candidate.block_pos());
        let Attempt::Ready(flight) = probe(&mut clock, &world, &rest, player, delay, || {
            Some((candidate, 7))
        }) else {
            panic!("o ponto aberto e carregado deve passar");
        };
        assert_eq!(flight.center, candidate);
        assert_eq!(world.get_block(candidate.block_pos()), initial);
        world.set_block(candidate.block_pos(), WATER);
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || Some((
                candidate, 7
            ))),
            Attempt::NoFlight
        );
        assert_eq!(world.get_block(candidate.block_pos()), WATER);
        rest.slept();
        world.set_block(candidate.block_pos(), initial);
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || Some((
                candidate, 7
            ))),
            Attempt::NoFlight
        );
    }

    #[test]
    fn prazo_nao_sorteia_posicao_de_jogador_descansado_ou_sob_teto() {
        use crate::{
            block::STONE,
            chunk::{Chunk, ChunkPos},
            geography::SEA_LEVEL,
            math::IVec3,
            phantom_rest::MIN_RESTLESS_SECS,
            survival::GameMode,
        };
        let mut world = World::new(7);
        world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        let y = SEA_LEVEL + 6;
        let player = SpawnPlayer {
            feet: Vec3::new(7.5, y as f32, 7.5),
            mode: GameMode::Survival,
            dark: true,
            hostile_spawns: true,
            insomnia_spawns: true,
        };
        let point = player.feet + Vec3::new(0., 20.5, 0.);
        let mut rest = RestClock::default();
        let mut clock = AttemptClock::new(NonZeroU32::MIN);
        let delay = || NonZeroU32::new(2).unwrap();
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || panic!(
                "descansado"
            )),
            Attempt::NoFlight
        );
        rest.advance(MIN_RESTLESS_SECS as f32);
        assert_eq!(
            probe(
                &mut clock,
                &world,
                &rest,
                player,
                || panic!("fora do prazo"),
                || panic!("fora do prazo")
            ),
            Attempt::NotDue
        );
        world.set_block(IVec3::new(7, y + 2, 7), STONE);
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || panic!(
                "sob teto"
            )),
            Attempt::NoFlight
        );
        world.set_block(IVec3::new(7, y + 2, 7), crate::block::AIR);
        assert_eq!(
            probe(
                &mut clock,
                &world,
                &rest,
                player,
                || panic!("fora do prazo"),
                || panic!("fora do prazo")
            ),
            Attempt::NotDue
        );
        let flight = Flight::new(&world, point, 7).unwrap();
        assert_eq!(
            probe(&mut clock, &world, &rest, player, delay, || Some((
                point, 7
            ))),
            Attempt::Ready(flight)
        );
    }
}
