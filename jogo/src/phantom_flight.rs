//! Controlador de voo de QA. Não gera entidades nem aplica dano.
//! Círculo, investida, recuo de gato e exposição ao sol são observáveis
//! na referência Mojang. Tempos/medidas aqui são do protótipo Rust,
//! não uma afirmação de equivalência tick a tick com Java 1.21.1.
use crate::chunk::WORLD_HEIGHT;
use crate::dimension::Dimension;
use crate::endgame::ray_hit_aabb;
use crate::math::{Aabb, IVec3, Vec3};
use crate::world::World;
use std::f32::consts::TAU;
use std::time::Duration;

const STEP_NS: u64 = 50_000_000;
const DT: f32 = 0.05;
const HALF: Vec3 = Vec3::new(0.44, 0.24, 0.44);
const RADIUS: f32 = 4.8;
const HEIGHT: f32 = 5.5;
const TRACK_RANGE: f32 = 64.0;
const COORD_LIMIT: f32 = 30_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Orbit,
    Swoop,
    Recover,
    AvoidCat,
}

#[derive(Clone, Copy, Debug)]
pub struct Perception {
    /// Caixa do alvo antes do passo, se vivo e alvo elegível.
    pub target: Option<Aabb>,
    /// Gato que o chamador já confirmou próximo; não faz busca global.
    pub cat: Option<Vec3>,
    /// Com a luz do dia e exposto. Quem consome decide sobre fogo/dano.
    pub sun_exposed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FlightEvents {
    pub impacts: u8,
    pub blocked_steps: u8,
    pub sunny_steps: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub center: Vec3,
    pub velocity: Vec3,
    pub phase: Phase,
    anchor: Vec3,
    angle: f32,
    phase_ticks: u16,
    turn: f32,
    remainder_ns: u64,
}

impl Flight {
    pub fn new(world: &World, position: Vec3, seed: u64) -> Option<Self> {
        if world.dimension != Dimension::Overworld || !clear(world, position, position) {
            return None;
        }
        let angle = (seed & 1023) as f32 * (TAU / 1024.0);
        let turn = if seed & 1024 == 0 { 1.0 } else { -1.0 };
        let anchor = position - Vec3::new(angle.cos() * RADIUS, HEIGHT, angle.sin() * RADIUS);
        Some(Self {
            center: position,
            velocity: Vec3::ZERO,
            phase: Phase::Orbit,
            anchor,
            angle,
            turn,
            phase_ticks: 0,
            remainder_ns: 0,
        })
    }

    pub fn bounds(&self) -> Aabb {
        Aabb {
            min: self.center - HALF,
            max: self.center + HALF,
        }
    }

    pub fn advance(
        &mut self,
        world: &World,
        percept: Perception,
        elapsed: Duration,
    ) -> FlightEvents {
        let mut out = FlightEvents::default();
        if world.dimension != Dimension::Overworld {
            return out;
        }
        self.remainder_ns += elapsed.as_nanos().min(u128::from(STEP_NS * 5)) as u64;
        while self.remainder_ns >= STEP_NS {
            self.remainder_ns -= STEP_NS;
            self.step(world, percept, &mut out);
        }
        out
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_ticks = 0;
    }

    fn step(&mut self, world: &World, percept: Perception, out: &mut FlightEvents) {
        out.sunny_steps += u8::from(percept.sun_exposed);
        let prey = percept
            .target
            .filter(|b| {
                valid(b.min)
                    && valid(b.max)
                    && b.min.x <= b.max.x
                    && b.min.y <= b.max.y
                    && b.min.z <= b.max.z
            })
            .and_then(|box_| {
                let p = (box_.min + box_.max) * 0.5;
                ((p - self.center).length() <= TRACK_RANGE && world.is_resident(p.block_pos()))
                    .then_some((box_, p))
            });
        let cat = percept.cat.filter(|&p| valid(p));
        if cat.is_some() {
            if self.phase != Phase::AvoidCat {
                self.enter(Phase::AvoidCat);
            }
        } else if self.phase == Phase::AvoidCat
            || self.phase == Phase::Swoop && (prey.is_none() || percept.sun_exposed)
        {
            self.enter(Phase::Recover);
        } else if self.phase == Phase::Orbit
            && self.phase_ticks >= 85
            && !percept.sun_exposed
            && prey.is_some()
        {
            self.enter(Phase::Swoop);
        } else if self.phase == Phase::Swoop && self.phase_ticks >= 35 {
            self.enter(Phase::Recover);
        } else if self.phase == Phase::Recover && self.phase_ticks >= 26 {
            self.enter(Phase::Orbit);
        }
        self.phase_ticks = self.phase_ticks.saturating_add(1);
        if let Some((_, p)) = prey {
            // Não teleporta a trajetória com o alvo: anda no máximo
            // 0,45 por passo e sem elevar o centro acima do mundo.
            let correction = p - self.anchor;
            self.anchor = self.anchor + correction.normalized() * correction.length().min(0.45);
        }
        let up = Vec3::new(0., 1., 0.);
        let (goal, speed) = match self.phase {
            Phase::Orbit => {
                self.angle = (self.angle + 0.066 * self.turn).rem_euclid(TAU);
                (
                    self.anchor
                        + Vec3::new(self.angle.cos() * RADIUS, HEIGHT, self.angle.sin() * RADIUS),
                    8.,
                )
            }
            Phase::Swoop => (prey.unwrap().1, 15.),
            Phase::Recover => {
                let away = self.center - self.anchor;
                let outward = Vec3::new(away.x, 0., away.z).normalized();
                (self.center + outward * 2. + up * 3., 8.)
            }
            Phase::AvoidCat => {
                let away = self.center - cat.unwrap();
                let away = Vec3::new(away.x, 0., away.z).normalized();
                (self.center + away * 4. + up * 1.5, 11.)
            }
        };
        let goal = Vec3::new(goal.x, goal.y.clamp(1., WORLD_HEIGHT as f32 - 1.), goal.z);
        let delta = goal - self.center;
        let desired = delta.normalized() * (delta.length() * 6.).min(speed);
        // Suaviza guinada/mergulho. Recuo no contato não atravessa alvo.
        self.velocity = self.velocity + (desired - self.velocity) * 0.35;
        let next = self.center + self.velocity * DT;
        if !clear(world, self.center, next) {
            self.velocity = Vec3::ZERO;
            out.blocked_steps += 1;
            if self.phase != Phase::AvoidCat {
                self.enter(Phase::Recover);
            }
            return;
        }
        if self.phase == Phase::Swoop {
            if let Some((target, _)) = prey {
                if swept_hit(target, self.center, next) {
                    out.impacts += 1;
                    self.velocity = self.velocity * 0.2;
                    self.enter(Phase::Recover);
                    return;
                }
            }
        }
        self.center = next;
    }
}

/// Filtro de uma tentativa já agendada e sorteada. Não chama RNG,
/// não carrega chunks e ainda não participa do spawn de mundos comuns.
#[derive(Clone, Copy, Debug)]
pub struct SpawnCheck {
    pub player_feet: Vec3,
    pub candidate: Vec3,
    pub mode: crate::survival::GameMode,
    pub dark: bool,
    pub hostile_spawns: bool,
    pub insomnia_spawns: bool,
}

impl SpawnCheck {
    pub(crate) fn player(self) -> SpawnPlayer {
        SpawnPlayer { feet: self.player_feet, mode: self.mode, dark: self.dark,
            hostile_spawns: self.hostile_spawns, insomnia_spawns: self.insomnia_spawns }
    }
}

/// Estado barato do jogador, antes do sorteio da posição.
#[derive(Clone, Copy, Debug)]
pub struct SpawnPlayer {
    pub feet: Vec3,
    pub mode: crate::survival::GameMode,
    pub dark: bool,
    pub hostile_spawns: bool,
    pub insomnia_spawns: bool,
}

impl SpawnPlayer {
    pub(crate) fn eligible(self, world: &World, rest: &crate::phantom_rest::RestClock) -> bool {
        if !valid(self.feet) || !self.insomnia_spawns
            || !rest.eligible_for_attempt(world.dimension, self.mode, self.dark, true, self.hostile_spawns)
        {
            return false;
        }
        self.open_sky_site(world)
    }

    // A loteria Java consulta dificuldade antes do sorteio de insônia,
    // inclusive quando o jogador descansou. Não antecipe o filtro de sono.
    pub(crate) fn eligible_for_java_lottery(self, world: &World) -> bool {
        valid(self.feet)
            && world.dimension == crate::dimension::Dimension::Overworld
            && self.mode == crate::survival::GameMode::Survival
            && self.dark
            && self.hostile_spawns
            && self.insomnia_spawns
            && self.open_sky_site(world)
    }

    fn open_sky_site(self, world: &World) -> bool {
        let at = self.feet.block_pos();
        at.y >= crate::geography::SEA_LEVEL && world.is_resident(at)
            && crate::weather::exposed_to_sky(world, at)
    }

    pub(crate) fn check_candidate(self, world: &World, candidate: Vec3, seed: u64) -> Option<Flight> {
        if !valid(candidate) || candidate.y - HALF.y <= self.feet.y + crate::physics::PLAYER_HEIGHT {
            return None;
        }
        flight_at_spawn(world, candidate, seed)
    }
}

pub fn flight_for_spawn_attempt(
    world: &World,
    rest: &crate::phantom_rest::RestClock,
    check: SpawnCheck,
    seed: u64,
) -> Option<Flight> {
    let player = check.player();
    player.eligible(world, rest).then_some(())?;
    player.check_candidate(world, check.candidate, seed)
}

fn flight_at_spawn(world: &World, candidate: Vec3, seed: u64) -> Option<Flight> {
    // O controlador reaproveita a mesma checagem física do movimento.
    // Fluidos não colidem com a caixa, mas não são local de surgimento.
    let flight = Flight::new(world, candidate, seed)?;
    let bounds = flight.bounds();
    let min = bounds.min.block_pos();
    let max = bounds.max.block_pos();
    for y in min.y..=max.y {
        for z in min.z..=max.z {
            for x in min.x..=max.x {
                if crate::block::is_fluid(world.get_block(IVec3::new(x, y, z))) {
                    return None;
                }
            }
        }
    }
    Some(flight)
}

fn valid(p: Vec3) -> bool {
    p.x.is_finite()
        && p.y.is_finite()
        && p.z.is_finite()
        && p.x.abs() <= COORD_LIMIT
        && p.z.abs() <= COORD_LIMIT
        && (0.0..WORLD_HEIGHT as f32).contains(&p.y)
}

fn swept_hit(shape: Aabb, start: Vec3, end: Vec3) -> bool {
    let envelope = Aabb {
        min: shape.min - HALF,
        max: shape.max + HALF,
    };
    let move_by = end - start;
    let len = move_by.length();
    if len < 1.0e-6 {
        return Aabb {
            min: start - HALF,
            max: start + HALF,
        }
        .intersects(shape);
    }
    ray_hit_aabb(envelope, start, move_by * (1. / len), len).is_some()
}

fn clear(world: &World, start: Vec3, end: Vec3) -> bool {
    if !valid(start) || !valid(end) {
        return false;
    }
    let low =
        (Vec3::new(start.x.min(end.x), start.y.min(end.y), start.z.min(end.z)) - HALF).block_pos();
    let high =
        (Vec3::new(start.x.max(end.x), start.y.max(end.y), start.z.max(end.z)) + HALF).block_pos();
    // Os deslocamentos normais são <1 bloco. Não aceite consultas
    // sem teto quando um chamador pede posição fora do contrato.
    if high.x - low.x > 3 || high.y - low.y > 3 || high.z - low.z > 3 {
        return false;
    }
    for z in low.z..=high.z {
        for x in low.x..=high.x {
            for y in low.y..=high.y {
                let p = IVec3::new(x, y, z);
                if !world.is_resident(p)
                    || world
                        .collision_boxes(p)
                        .into_iter()
                        .any(|shape| swept_hit(shape, start, end))
                {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::STONE,
        chunk::{Chunk, ChunkPos},
    };

    const STEP: Duration = Duration::from_millis(50);

    fn scene(chunks: &[(i32, i32)]) -> World {
        let mut world = World::new(16);
        for &(x, z) in chunks {
            world.insert_chunk(Chunk::new(ChunkPos::new(x, z)));
        }
        world
    }
    fn target(center: Vec3) -> Aabb {
        Aabb {
            min: center - Vec3::new(0.3, 0.9, 0.3),
            max: center + Vec3::new(0.3, 0.9, 0.3),
        }
    }
    fn see(p: Vec3) -> Perception {
        Perception {
            target: Some(target(p)),
            cat: None,
            sun_exposed: false,
        }
    }

    #[test]
    fn tentativa_de_spawn_recusa_dia_teto_fluidos_e_chunk_ausente() {
        use crate::{block::{LAVA, WATER}, phantom_rest::{RestClock, MIN_RESTLESS_SECS}, survival::GameMode};
        let mut world = scene(&[(0, 0)]);
        let y = crate::geography::SEA_LEVEL + 6;
        let feet = Vec3::new(7.5, y as f32, 7.5);
        let candidate = feet + Vec3::new(0., 20.5, 0.);
        let mut rest = RestClock::default();
        let check = SpawnCheck {
            player_feet: feet,
            candidate,
            mode: GameMode::Survival,
            dark: true,
            hostile_spawns: true,
            insomnia_spawns: true,
        };
        assert!(flight_for_spawn_attempt(&world, &rest, check, 7).is_none());
        rest.advance(MIN_RESTLESS_SECS as f32);
        let flight = flight_for_spawn_attempt(&world, &rest, check, 7).unwrap();
        assert_eq!(flight.center, candidate);
        assert_eq!(Some(flight), flight_for_spawn_attempt(&world, &rest, check, 7));
        for denied in [
            SpawnCheck { dark: false, ..check },
            SpawnCheck { hostile_spawns: false, ..check },
            SpawnCheck { insomnia_spawns: false, ..check },
            SpawnCheck { candidate: feet + Vec3::new(0., 1.5, 0.), ..check },
            SpawnCheck { mode: GameMode::Creative, ..check },
            SpawnCheck { player_feet: feet - Vec3::new(0., 8., 0.), ..check },
            SpawnCheck { candidate: Vec3::new(16., candidate.y, candidate.z), ..check },
            SpawnCheck { candidate: Vec3::new(candidate.x, f32::NAN, candidate.z), ..check },
        ] {
            assert!(flight_for_spawn_attempt(&world, &rest, denied, 7).is_none());
        }
        for block in [STONE, WATER, LAVA] {
            world.set_block(candidate.block_pos(), block);
            assert!(flight_for_spawn_attempt(&world, &rest, check, 7).is_none());
        }
        world.set_block(candidate.block_pos(), crate::block::AIR);
        let roof = feet.block_pos() + IVec3::new(0, 2, 0);
        world.set_block(roof, STONE);
        world.relight_area(ChunkPos::new(0, 0));
        assert!(flight_for_spawn_attempt(&world, &rest, check, 7).is_none());
        world.set_block(roof, crate::block::AIR);
        world.relight_area(ChunkPos::new(0, 0));
        assert!(flight_for_spawn_attempt(&world, &rest, check, 7).is_some());
    }

    #[test]
    fn orbita_em_quatro_quadrantes_mergulha_e_recua_sem_repetir_golpe() {
        let world = scene(&[(0, 0), (-1, 0), (0, -1), (-1, -1)]);
        let prey = Vec3::new(0.5, 101., 0.5);
        let mut a = Flight::new(&world, prey + Vec3::new(RADIUS, HEIGHT, 0.), 0).unwrap();
        let mut b = a;
        let mut seen = [false; 4];
        let mut hit_at = None;
        for i in 0..180 {
            let events = a.advance(&world, see(prey), STEP);
            assert_eq!(events, b.advance(&world, see(prey), STEP));
            assert_eq!(a, b);
            if a.phase == Phase::Orbit {
                let p = a.center - prey;
                seen[usize::from(p.x > 0.) + 2 * usize::from(p.z > 0.)] = true;
            }
            if events.impacts != 0 {
                assert!(hit_at.is_none(), "um mergulho não pode atingir duas vezes");
                hit_at = Some(i);
                assert_eq!(a.phase, Phase::Recover);
            }
            if hit_at.is_some_and(|j| i == j + 13) {
                break;
            }
        }
        assert_eq!(seen, [true; 4]);
        assert!(hit_at.is_some());
        assert!(a.center.y > prey.y + 1.);
    }

    #[test]
    fn volume_nao_atravessa_parede_nem_cruza_borda_sem_chunk() {
        let mut world = scene(&[(0, 0)]);
        let a = Vec3::new(8.4, 100.5, 8.5);
        // A ponta lateral, não o centro, toca a coluna de pedra.
        world.set_block_quiet(IVec3::new(8, 100, 9), STONE);
        let offset = Vec3::new(0., 0., 0.15);
        assert!(!clear(&world, a, a + offset));
        let prey = Vec3::new(13., 100., 8.5);
        let wall_x = 10;
        for y in 97..=106 {
            for z in 6..=10 {
                world.set_block_quiet(IVec3::new(wall_x, y, z), STONE);
            }
        }
        let mut q = Flight::new(&world, Vec3::new(9.4, 100., 8.5), 0).unwrap();
        q.enter(Phase::Swoop);
        let mut blocked = 0;
        for _ in 0..16 {
            let e = q.advance(&world, see(prey), STEP);
            assert_eq!(e.impacts, 0);
            blocked += e.blocked_steps;
            assert!(q.bounds().max.x <= 10.);
        }
        assert!(blocked > 0);
        let mut seam = Flight::new(&world, Vec3::new(15.48, 106., 8.), 0).unwrap();
        seam.enter(Phase::AvoidCat);
        let fear = Perception {
            cat: Some(Vec3::new(11., 105., 8.)),
            ..see(prey)
        };
        let held = seam.advance(&world, fear, STEP);
        assert!(held.blocked_steps > 0);
        assert!(seam.bounds().max.x < 16.);
        assert_eq!(world.chunk_count(), 1);
        world.insert_chunk(Chunk::new(ChunkPos::new(1, 0)));
        for _ in 0..12 {
            seam.advance(&world, fear, STEP);
        }
        assert!(seam.center.x >= 16.);
    }

    #[test]
    fn gato_interrompe_mergulho_sol_sinaliza_e_atualizacoes_fracionadas_concordam() {
        let world = scene(&[(0, 0)]);
        let location = Vec3::new(7., 100., 7.);
        let cat = Vec3::new(5., 99., 7.);
        let mut a = Flight::new(&world, location, 0).unwrap();
        a.enter(Phase::Swoop);
        let mut b = a;
        let view = Perception {
            cat: Some(cat),
            sun_exposed: true,
            ..see(location)
        };
        let step1 = a.advance(&world, view, Duration::from_millis(100));
        let first = b.advance(&world, view, Duration::from_millis(25));
        assert_eq!(first, FlightEvents::default());
        let step2 = b.advance(&world, view, Duration::from_millis(75));
        assert_eq!(a, b);
        assert_eq!(step1, step2);
        assert_eq!(step1.sunny_steps, 2);
        assert_eq!(step1.impacts, 0);
        assert_eq!(a.phase, Phase::AvoidCat);
        assert!((a.center - cat).length() > (location - cat).length());
        let day = Perception { cat: None, ..view };
        assert_eq!(
            a.advance(&world, day, Duration::from_secs(10)).sunny_steps,
            5
        );
        assert_eq!(a.phase, Phase::Recover);
    }
}
