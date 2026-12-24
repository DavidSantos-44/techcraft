//! Clima dinâmico da dimensão principal (lógica pura, sem GPU/áudio).
//!
//! Céu limpo, chuva e tempestade alternam com durações sorteadas por
//! um RNG próprio semeado da seed do mundo — determinístico para a
//! mesma sequência de ticks e persistido no save (estado + RNG), para
//! salvar no meio da chuva e voltar chovendo. A intensidade sobe e
//! desce suave (o céu escurece aos poucos, sem corte seco) e o raio
//! da tempestade é um clarão visual com temporizador próprio.
//!
//! Sem infraestrutura de áudio no jogo ainda: trovão é só o clarão
//! nesta etapa (documentado, nada de som inventado).

use crate::biome::Biome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Rain,
    Thunder,
}

impl WeatherKind {
    pub fn id(self) -> u8 {
        match self {
            WeatherKind::Clear => 0,
            WeatherKind::Rain => 1,
            WeatherKind::Thunder => 2,
        }
    }
    pub fn from_id(id: u8) -> Self {
        match id {
            1 => WeatherKind::Rain,
            2 => WeatherKind::Thunder,
            _ => WeatherKind::Clear,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            WeatherKind::Clear => "LIMPO",
            WeatherKind::Rain => "CHUVA",
            WeatherKind::Thunder => "TEMPESTADE",
        }
    }
    pub fn is_precipitating(self) -> bool {
        self != WeatherKind::Clear
    }
}

/// O que cai do céu num bioma durante chuva/tempestade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precipitation {
    None,
    Rain,
    Snow,
}

pub fn precipitation_at(kind: WeatherKind, biome: Biome) -> Precipitation {
    if !kind.is_precipitating() || biome.dry() {
        Precipitation::None
    } else if biome.snows() {
        Precipitation::Snow
    } else {
        Precipitation::Rain
    }
}

/// Eventos de um tick de clima, para a casca anunciar/reagir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherEvents {
    /// O tipo mudou neste tick (começou/parou chuva ou tempestade).
    pub changed: bool,
    /// Um raio caiu neste tick (clarão visual; sem dano nesta etapa).
    pub lightning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub kind: WeatherKind,
    /// Segundos restantes do estado atual.
    pub remaining: f32,
    /// Intensidade visual 0..1 (sobe/desce suave ao trocar de estado).
    pub intensity: f32,
    /// Clarão do raio 0..1, decai rápido.
    pub flash: f32,
    rng: u64,
    lightning_timer: f32,
}

impl Weather {
    /// Clima inicial: céu limpo por um tempo curto o bastante para o
    /// jogador ver a primeira chuva sem esperar um dia inteiro.
    pub fn new(seed: u64) -> Self {
        let mut weather = Self {
            kind: WeatherKind::Clear,
            remaining: 0.0,
            intensity: 0.0,
            flash: 0.0,
            rng: seed ^ 0xC11A_A7E5_2026_1212,
            lightning_timer: 0.0,
        };
        weather.remaining = weather.range(150.0, 360.0);
        weather
    }

    /// Reconstrói do save (estado, tempo restante e RNG).
    pub fn from_save(kind: WeatherKind, remaining: f32, rng: u64) -> Self {
        Self {
            kind,
            remaining: remaining.max(1.0),
            intensity: if kind.is_precipitating() { 1.0 } else { 0.0 },
            flash: 0.0,
            rng: if rng == 0 { 0xC11A_A7E5_2026_1212 } else { rng },
            lightning_timer: 3.0,
        }
    }

    pub fn rng_state(&self) -> u64 {
        self.rng
    }

    fn next_u64(&mut self) -> u64 {
        // SplitMix64: rápido, sem dependência, estado de 8 bytes no save.
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        let t = (self.next_u64() % 10_000) as f32 / 10_000.0;
        min + (max - min) * t
    }

    fn roll_next(&mut self) {
        self.kind = match self.kind {
            WeatherKind::Clear => {
                // 1 em 4 chuvas vira tempestade com raio.
                if self.next_u64() % 4 == 0 {
                    WeatherKind::Thunder
                } else {
                    WeatherKind::Rain
                }
            }
            WeatherKind::Rain | WeatherKind::Thunder => WeatherKind::Clear,
        };
        self.remaining = match self.kind {
            // Limpo dura mais que a chuva: chover é evento, não padrão.
            WeatherKind::Clear => self.range(240.0, 600.0),
            WeatherKind::Rain => self.range(90.0, 240.0),
            WeatherKind::Thunder => self.range(60.0, 150.0),
        };
        if self.kind == WeatherKind::Thunder {
            self.lightning_timer = self.range(1.0, 5.0);
        }
    }

    /// Avança o clima. `dt` já vem limitado pela casca.
    pub fn tick(&mut self, dt: f32) -> WeatherEvents {
        let mut events = WeatherEvents::default();
        if dt <= 0.0 {
            return events;
        }
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            self.roll_next();
            events.changed = true;
        }
        // Intensidade persegue o alvo em ~6 s (céu fecha/abre suave).
        let target = if self.kind.is_precipitating() { 1.0 } else { 0.0 };
        let step = dt / 6.0;
        self.intensity = if self.intensity < target {
            (self.intensity + step).min(target)
        } else {
            (self.intensity - step).max(target)
        };
        // Raio: clarão curto a cada poucos segundos na tempestade.
        self.flash = (self.flash - dt * 3.5).max(0.0);
        if self.kind == WeatherKind::Thunder {
            self.lightning_timer -= dt;
            if self.lightning_timer <= 0.0 {
                self.lightning_timer = self.range(3.0, 11.0);
                self.flash = 1.0;
                events.lightning = true;
            }
        }
        events
    }

    /// Quanto o clima escurece o céu (0 = limpo, ~0,65 = tempestade).
    pub fn darkness(&self) -> f32 {
        let base = match self.kind {
            WeatherKind::Clear => 0.0,
            WeatherKind::Rain => 0.45,
            WeatherKind::Thunder => 0.65,
        };
        base * self.intensity
    }

    /// Está chovendo de verdade neste bioma (para apagar fogo, encher
    /// caldeirão e hostil não queimar de dia)?
    pub fn raining_at(&self, biome: Biome) -> bool {
        self.intensity > 0.35 && precipitation_at(self.kind, biome) == Precipitation::Rain
    }

    pub fn snowing_at(&self, biome: Biome) -> bool {
        self.intensity > 0.35 && precipitation_at(self.kind, biome) == Precipitation::Snow
    }
}

impl Default for Weather {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Posição exposta ao céu (luz do céu cheia na célula)? É o teste
/// barato de "está tomando chuva" para jogador/calderão/hostil, sem
/// varrer a coluna inteira por frame.
pub fn exposed_to_sky(world: &crate::world::World, pos: crate::math::IVec3) -> bool {
    world.get_light(pos).0 >= 15
}

/// Cada evento de chuva sobe um nível em caldeirão exposto.
pub fn rain_fill_cauldron(
    world: &mut crate::world::World,
    pos: crate::math::IVec3,
    raining: bool,
) -> bool {
    if !raining || world.dimension != crate::dimension::Dimension::Overworld {
        return false;
    }
    let Some(next) = crate::block::cauldron_level(world.get_block(pos))
        .and_then(|level| crate::block::cauldron_block(level + 1))
    else {
        return false;
    };
    let above = crate::math::IVec3::new(pos.x, pos.y + 1, pos.z);
    if !exposed_to_sky(world, above) {
        return false;
    }
    world.set_block(pos, next);
    true
}
