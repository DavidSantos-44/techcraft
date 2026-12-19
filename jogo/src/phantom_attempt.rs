//! Relógio de tentativas isolado. Não sabe quais ticks vanilla avançam
//! este relógio, nem o intervalo do Java; o chamador fornece ambos.
//! Não cria mob, não toca o relógio de insônia e não roda no jogo normal.
use crate::{
    math::Vec3,
    phantom_flight::{Flight, SpawnPlayer},
    phantom_rest::RestClock,
    world::World,
};
use std::num::NonZeroU32;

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
