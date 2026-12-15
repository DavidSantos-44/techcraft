//! Experiência no modelo clássico: orbes dão pontos, pontos sobem o
//! nível pela curva conhecida (2L+7 até 15, 5L−38 até 30, 9L−158 depois).
//! Lógica pura; orbe no mundo mora em `drops`, barra no HUD em `hud`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Experience {
    pub level: u32,
    /// Pontos já dentro do nível atual.
    pub points: u32,
    /// Total acumulado exibido/gravado; o XP da morte depende só do nível.
    pub total: u32,
}

/// Pontos para sair do nível `level` para o próximo.
pub fn xp_to_next(level: u32) -> u32 {
    match level {
        0..=15 => 2 * level + 7,
        16..=30 => 5 * level - 38,
        _ => 9 * level - 158,
    }
}

impl Experience {
    pub fn new() -> Self {
        Self::default()
    }

    /// Soma pontos, subindo quantos níveis couberem. Devolve quantos
    /// níveis subiu (a casca pode comemorar no console/HUD).
    pub fn add(&mut self, amount: u32) -> u32 {
        if amount == 0 {
            return 0;
        }
        self.total = self.total.saturating_add(amount);
        self.points = self.points.saturating_add(amount);
        let mut gained = 0;
        while self.points >= xp_to_next(self.level) {
            self.points -= xp_to_next(self.level);
            self.level += 1;
            gained += 1;
        }
        gained
    }

    /// Gasta níveis (mesa de encantamento/bigorna). O progresso dentro
    /// do nível é mantido proporcionalmente ao que cabe no nível novo,
    /// como no clássico a barra não zera. False se não tem nível.
    pub fn spend_levels(&mut self, levels: u32) -> bool {
        if levels == 0 {
            return true;
        }
        if self.level < levels {
            return false;
        }
        // Total acumulado desce o valor dos níveis gastos.
        let mut cost_points = 0u32;
        for l in (self.level - levels)..self.level {
            cost_points += xp_to_next(l);
        }
        self.total = self.total.saturating_sub(cost_points);
        self.level -= levels;
        self.points = self.points.min(xp_to_next(self.level).saturating_sub(1));
        true
    }

    /// Fração 0..1 da barra do nível atual.
    pub fn fraction(&self) -> f32 {
        self.points as f32 / xp_to_next(self.level) as f32
    }

    /// Morte em Survival: até sete pontos por nível, com teto de
    /// 100. O progresso fracionário não aumenta os orbes e é zerado.
    pub fn die(&mut self) -> u32 {
        let dropped = self.level.saturating_mul(7).min(100);
        *self = Self::default();
        dropped
    }
}
