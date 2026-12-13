//! Campo climático analítico + estado local amostrado. Somente std.
mod save;
mod snapshot;
mod surfaces;
mod weather;

pub use save::SaveError;
pub use snapshot::{Biome, Environment, Exposure, Smoothed, Terrain};
pub use surfaces::{Cell, ChunkKey, Session, Surface, CELLS, CELL_SIDE};
pub use weather::{Field, FrontView, Prepared, EPOCH_MS, MACRO_BLOCKS};

/// Relógio de simulação. Não avançar enquanto a simulação do mundo estiver pausada.
pub type Millis = u64;
pub const DAY_MS: Millis = 1_200_000;
pub const YEAR_DAYS: Millis = 48;
pub const YEAR_MS: Millis = DAY_MS * YEAR_DAYS;

pub(crate) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub(crate) fn alpha(secs: f32, tau: f32) -> f32 {
    -(-secs / tau).exp_m1()
}
