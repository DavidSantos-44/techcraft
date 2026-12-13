use crate::{alpha, Environment, Field, Millis, Prepared, Smoothed, Terrain};
use std::collections::BTreeMap;

pub const CELL_SIDE: usize = 4;
pub const CELLS: usize = CELL_SIDE * CELL_SIDE;
pub(crate) const MAX_RECORDS: usize = 65_536;
pub const MAX_STEP_MS: Millis = 60_000;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ChunkKey {
    pub x: i32,
    pub z: i32,
}
impl ChunkKey {
    pub fn center(self, index: usize) -> Option<[i32; 2]> {
        if index >= CELLS {
            return None;
        }
        let off = |i| i as i32 * 4 + 2;
        Some([
            self.x.checked_mul(16)?.checked_add(off(index % 4))?,
            self.z.checked_mul(16)?.checked_add(off(index / 4))?,
        ])
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub wet: f32,
    pub snow: f32,
}
impl Cell {
    fn advance(&mut self, env: Environment, secs: f32) {
        let sun = env.solar * env.exposure.sky;
        let rain = env.local_rain();
        let snow = env.local_snow();
        let wind = env.local_wind();
        let warm = env.temperature_c.max(0.0);
        let melt = 1.0 - (-secs * (0.0017 * warm + 0.016 * sun + 0.012 * rain)).exp();
        let melted = self.snow * melt;
        self.snow -= melted;
        let acc = 0.014 * snow;
        self.snow += (1.0 - self.snow) * alpha(secs, 1.0 / acc);
        let source = 0.082 * rain;
        let dry = (1.0 - env.humidity) * (0.0011 + 0.016 * sun + 0.0028 * wind + 0.00085 * warm);
        let sum = source + dry;
        if sum > 0.0 {
            let target = source / sum;
            self.wet += (target - self.wet) * alpha(secs, 1.0 / sum);
        }
        self.wet = (self.wet + 0.72 * melted * (1.0 - self.wet)).clamp(0.0, 1.0);
        self.snow = self.snow.clamp(0.0, 1.0);
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub cells: [Cell; CELLS],
    pub last: Millis,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub(crate) seed: u64,
    pub(crate) ms: Millis,
    pub(crate) listener: Smoothed,
    pub(crate) surfaces: BTreeMap<ChunkKey, Surface>,
}
impl Session {
    pub fn new(seed: u64, ms: Millis) -> Self {
        Self {
            seed,
            ms,
            listener: Smoothed::default(),
            surfaces: BTreeMap::new(),
        }
    }
    pub const fn millis(&self) -> Millis {
        self.ms
    }
    pub const fn field(&self) -> Field {
        Field::new(self.seed)
    }
    pub fn listener(&self) -> Option<(Millis, Environment)> {
        self.listener.current()
    }
    pub fn sample_listener(
        &mut self,
        p: &Prepared,
        x: i32,
        z: i32,
        t: Terrain,
    ) -> Option<Environment> {
        if p.millis() != self.ms || p.seed() != self.seed {
            return None;
        }
        self.listener.update(self.ms, p.sample(x, z, t))
    }
    pub fn surfaces(&self) -> &BTreeMap<ChunkKey, Surface> {
        &self.surfaces
    }
    pub fn advance_to(&mut self, ms: Millis) -> bool {
        if ms < self.ms {
            return false;
        }
        self.ms = ms;
        true
    }
    /// O agendador fornece o passo efetivamente ativo; sem dívida de chunks
    /// descarregados. Retém o estado até descarte/extração pelo integrador.
    pub fn update_surface(
        &mut self,
        p: &Prepared,
        k: ChunkKey,
        terrain: &[Terrain; CELLS],
        dt_ms: Millis,
    ) -> bool {
        let Some(_) = k.center(CELLS - 1) else {
            return false;
        };
        if p.millis() != self.ms
            || p.seed() != self.seed
            || dt_ms == 0
            || dt_ms > MAX_STEP_MS
            || dt_ms > self.ms
        {
            return false;
        }
        if self
            .surfaces
            .get(&k)
            .is_some_and(|s| self.ms - dt_ms < s.last)
        {
            return false;
        }
        if self.surfaces.len() == MAX_RECORDS && !self.surfaces.contains_key(&k) {
            return false;
        }
        let s = self.surfaces.entry(k).or_default();
        for (i, (cell, t)) in s.cells.iter_mut().zip(terrain.iter()).enumerate() {
            let [x, z] = k.center(i).expect("chunk checked");
            cell.advance(p.sample(x, z, *t), dt_ms as f32 * 0.001);
        }
        s.last = self.ms;
        true
    }
    pub fn restore_surface(&mut self, k: ChunkKey, s: Surface) -> bool {
        if k.center(CELLS - 1).is_none()
            || s.last > self.ms
            || self.surfaces.len() >= MAX_RECORDS
            || self.surfaces.contains_key(&k)
            || s.cells
                .iter()
                .any(|c| !(0.0..=1.0).contains(&c.wet) || !(0.0..=1.0).contains(&c.snow))
        {
            return false;
        }
        self.surfaces.insert(k, s);
        true
    }
    pub fn take_surface(&mut self, k: ChunkKey) -> Option<Surface> {
        self.surfaces.remove(&k)
    }
}
