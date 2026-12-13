//! Escolha de frequência de IA. Sem posição, colisão ou regras de respawn.

pub const CAP_FULL: usize = 48;
pub const CAP_REDUCED: usize = 80;
pub const CAP_ABSTRACT: usize = 128;

pub const FULL_ENTER: f32 = 28.0;
pub const FULL_EXIT: f32 = 36.0;
pub const REDUCED_ENTER: f32 = 72.0;
pub const REDUCED_EXIT: f32 = 88.0;
const VISIBLE_FULL: f32 = 52.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lod {
    Full,
    Reduced,
    Abstract,
}

#[derive(Clone, Copy, Debug)]
pub struct Interest {
    pub id: u32,
    pub distance: f32,
    pub visible: bool,
    pub combat: bool,
    pub interaction: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub id: u32,
    /// Sem vaga: a entidade permanece no estado autoritativo, sem atualizações
    /// de comportamento deste frame. Isso nunca autoriza remoção ou movimento.
    pub level: Option<Lod>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub full: usize,
    pub reduced: usize,
    pub abstracted: usize,
    pub overflow: usize,
}

#[derive(Clone, Copy, Debug)]
struct Ranked {
    input: Interest,
    current: Option<Lod>,
}

#[derive(Debug, Default)]
pub struct LodManager {
    ranking: Vec<Ranked>,
    decisions: Vec<Decision>,
    counts: Counts,
}

impl LodManager {
    /// Um registro de interesse por ID. Entradas não podem alterar posse,
    /// confinamento, velocidade ou posição de uma entidade.
    pub fn update(&mut self, input: &[Interest]) -> &[Decision] {
        self.ranking.clear();
        for &entry in input {
            let current = self.level(entry.id);
            self.ranking.push(Ranked {
                input: Interest {
                    distance: if entry.distance.is_finite() {
                        entry.distance.max(0.0)
                    } else {
                        f32::INFINITY
                    },
                    ..entry
                },
                current,
            });
        }
        self.ranking.sort_unstable_by(|a, b| {
            let urgency = |entry: Interest| {
                if entry.combat {
                    0
                } else if entry.interaction {
                    1
                } else if entry.visible {
                    2
                } else {
                    3
                }
            };
            let stability = |entry: &Ranked| entry.current.unwrap_or(Lod::Abstract);
            urgency(a.input)
                .cmp(&urgency(b.input))
                .then_with(|| stability(a).cmp(&stability(b)))
                .then_with(|| a.input.distance.total_cmp(&b.input.distance))
                .then_with(|| a.input.id.cmp(&b.input.id))
        });
        self.decisions.clear();
        self.counts = Counts::default();
        for Ranked { input, current } in self.ranking.iter().copied() {
            let urgency = input.combat || input.interaction;
            let previous_full = current == Some(Lod::Full);
            let previous_detailed = matches!(current, Some(Lod::Full | Lod::Reduced));
            let get_full = urgency
                || (input.visible && input.distance <= VISIBLE_FULL)
                || input.distance <= if previous_full { FULL_EXIT } else { FULL_ENTER };
            let get_reduced = urgency
                || input.visible
                || input.distance
                    <= if previous_detailed {
                        REDUCED_EXIT
                    } else {
                        REDUCED_ENTER
                    };
            let level = if get_full && self.counts.full < CAP_FULL {
                self.counts.full += 1;
                Some(Lod::Full)
            } else if get_reduced && self.counts.reduced < CAP_REDUCED {
                self.counts.reduced += 1;
                Some(Lod::Reduced)
            } else if self.counts.abstracted < CAP_ABSTRACT {
                self.counts.abstracted += 1;
                Some(Lod::Abstract)
            } else {
                self.counts.overflow += 1;
                None
            };
            self.decisions.push(Decision {
                id: input.id,
                level,
            });
        }
        self.decisions.sort_unstable_by_key(|d| d.id);
        &self.decisions
    }

    pub fn level(&self, id: u32) -> Option<Lod> {
        self.decisions
            .binary_search_by_key(&id, |d| d.id)
            .ok()
            .and_then(|i| self.decisions[i].level)
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    pub fn reserved_bytes(&self) -> usize {
        self.ranking.capacity() * std::mem::size_of::<Ranked>()
            + self.decisions.capacity() * std::mem::size_of::<Decision>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interest(id: u32, distance: f32) -> Interest {
        Interest {
            id,
            distance,
            combat: false,
            interaction: false,
            visible: false,
        }
    }

    #[test]
    fn lod_respects_budget_and_prioritizes_emergency() {
        let mut m = LodManager::default();
        let mut input = (0..=256)
            .map(|id| interest(id, id as f32 / 16.0))
            .collect::<Vec<_>>();
        input[256].combat = true;
        input[256].distance = 300.0;
        m.update(&input);
        assert_eq!(
            m.counts(),
            Counts {
                full: 48,
                reduced: 80,
                abstracted: 128,
                overflow: 1
            }
        );
        assert_eq!(m.level(256), Some(Lod::Full));
        assert_eq!(m.level(255), None);
        let prior = m.decisions.clone();
        input.reverse();
        assert_eq!(m.update(&input), prior);
    }

    #[test]
    fn lod_hysteresis_and_interaction_do_not_mutate_actor_state() {
        let mut m = LodManager::default();
        let pos = [7.5, 1.0, 7.5];
        let expected = [
            (27.0, Lod::Full),
            (34.0, Lod::Full),
            (37.0, Lod::Reduced),
            (80.0, Lod::Reduced),
            (89.0, Lod::Abstract),
            (80.0, Lod::Abstract),
        ];
        for (distance, level) in expected {
            m.update(&[interest(42, distance)]);
            assert_eq!(m.level(42), Some(level));
            assert_eq!(pos, [7.5, 1.0, 7.5]);
        }
        m.update(&[Interest {
            interaction: true,
            ..interest(42, 200.0)
        }]);
        assert_eq!(m.level(42), Some(Lod::Full));
    }

    #[test]
    fn visibility_promotes_even_outside_normal_full_radius() {
        let mut m = LodManager::default();
        m.update(&[Interest {
            visible: true,
            ..interest(9, 45.0)
        }]);
        assert_eq!(m.level(9), Some(Lod::Full));
    }
}
