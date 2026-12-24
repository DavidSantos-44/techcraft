//! Parte verificada da insônia de phantoms, independente do spawn.
//! A referência da Mojang descreve uma hora jogada (três dias de 20 min).
//! Não converte salto de relógio, tempo offline ou alteração da duração do dia.
use crate::{dimension::Dimension, survival::GameMode};
use std::time::Duration;

pub const MIN_RESTLESS_SECS: u64 = 60 * 60;
const NS_PER_SECOND: u64 = 1_000_000_000;
const MAX_NS: u64 = (i32::MAX as u64) * 50_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestClock {
    elapsed_ns: u64,
}

impl RestClock {
    pub fn advance(&mut self, simulated_secs: f32) {
        let Ok(delta) = Duration::try_from_secs_f32(simulated_secs) else {
            return;
        };
        let delta = delta.as_nanos().min(u128::from(MAX_NS)) as u64;
        self.elapsed_ns = self.elapsed_ns.saturating_add(delta).min(MAX_NS);
    }

    pub fn slept(&mut self) {
        self.elapsed_ns = 0;
    }

    pub fn elapsed(&self) -> Duration {
        Duration::from_nanos(self.elapsed_ns)
    }

    /// Condições mínimas para considerar uma tentativa: não é o sorteio
    /// de spawn, nem avalia altura local, tempestade ou entidades.
    pub fn eligible_for_attempt(
        &self,
        dimension: Dimension,
        mode: GameMode,
        night: bool,
        open_sky: bool,
        hostile_spawns: bool,
    ) -> bool {
        self.elapsed_ns >= MIN_RESTLESS_SECS * NS_PER_SECOND
            && dimension == Dimension::Overworld
            && mode == GameMode::Survival
            && night
            && open_sky
            && hostile_spawns
    }

    pub(crate) fn persisted(self) -> u64 {
        self.elapsed_ns
    }

    pub(crate) fn from_persisted(ns: u64) -> Option<Self> {
        (ns <= MAX_NS).then_some(Self { elapsed_ns: ns })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uma_hora_de_simulacao_sem_chance_inventada() {
        let mut clock = RestClock::default();
        clock.advance(3599.5);
        assert!(!clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Survival,
            true,
            true,
            true
        ));
        clock.advance(0.5);
        assert!(clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Survival,
            true,
            true,
            true
        ));
        assert!(!clock.eligible_for_attempt(
            Dimension::Final,
            GameMode::Survival,
            true,
            true,
            true
        ));
        assert!(!clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Creative,
            true,
            true,
            true
        ));
        assert!(!clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Survival,
            false,
            true,
            true
        ));
        assert!(!clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Survival,
            true,
            false,
            true
        ));
        assert!(!clock.eligible_for_attempt(
            Dimension::Overworld,
            GameMode::Survival,
            true,
            true,
            false
        ));
        clock.slept();
        assert_eq!(clock.elapsed(), Duration::ZERO);
    }

    #[test]
    fn delta_fracionario_independe_do_frame_e_estado_invalido_nao_avanca() {
        let mut a = RestClock::default();
        let mut b = a;
        for _ in 0..7200 {
            a.advance(0.5);
        }
        for _ in 0..14400 {
            b.advance(0.25);
        }
        assert_eq!(a, b);
        assert_eq!(a.elapsed(), Duration::from_secs(3600));
        for dt in [f32::NAN, f32::INFINITY, -1.0] {
            a.advance(dt);
        }
        assert_eq!(a, b);
        assert_eq!(RestClock::from_persisted(MAX_NS + 1), None);
    }
}
