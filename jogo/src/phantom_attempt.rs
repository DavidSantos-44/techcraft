//! Relógio de tentativas isolado. Não sabe quais ticks vanilla avançam
//! este relógio, nem o intervalo do Java; o chamador fornece ambos.
//! Não cria mob, não toca o relógio de insônia e não roda no jogo normal.
use std::num::NonZeroU32;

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
}
