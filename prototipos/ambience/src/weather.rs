use crate::{
    smoothstep,
    snapshot::{Environment, Terrain},
    Millis,
};

pub const MACRO_BLOCKS: i32 = 2048;
pub const EPOCH_MS: Millis = 1_200_000;
const CANDIDATES: usize = 18;
const D_MAX: f32 = 2.85;
const D_TAPER: f32 = 2.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrontView {
    pub id: u64,
    pub center: [f64; 2],
    pub velocity: [f32; 2],
    pub sigma_major: f32,
    pub sigma_minor: f32,
    pub amplitude: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Front {
    view: FrontView,
    heading: [f32; 2],
    cold: f32,
    moisture: f32,
    precipitation: f32,
    storm: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    seed: u64,
}

/// Instante fixo para muitas consultas. Incompatibilidades de região usam o
/// mesmo caminho canônico, evitando mudar o clima com acertos/erros de cache.
#[derive(Clone, Debug)]
pub struct Prepared {
    field: Field,
    ms: Millis,
    region: [i32; 2],
    fronts: [Front; CANDIDATES],
    len: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Weather {
    pub wind: [f32; 2],
    pub cooling: f32,
    pub moisture: f32,
    pub precip: f32,
    pub cloud: f32,
    pub storm: f32,
}

impl Field {
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }
    pub const fn seed(self) -> u64 {
        self.seed
    }
    pub fn sample(&self, x: i32, z: i32, ms: Millis, terrain: Terrain) -> Environment {
        self.prepare(x, z, ms).sample(x, z, terrain)
    }
    pub fn prepare(&self, x: i32, z: i32, ms: Millis) -> Prepared {
        let region = [x.div_euclid(MACRO_BLOCKS), z.div_euclid(MACRO_BLOCKS)];
        let mut p = Prepared {
            field: *self,
            ms,
            region,
            fronts: [Front::default(); CANDIDATES],
            len: 0,
        };
        let epoch = ms / EPOCH_MS;
        // A soma tem sempre esta ordem, inclusive após recarregar.
        for rz in region[1] - 1..=region[1] + 1 {
            for rx in region[0] - 1..=region[0] + 1 {
                for e in epoch.saturating_sub(1)..=epoch {
                    if let Some(front) = front_at(self.seed, rx, rz, e, ms) {
                        p.fronts[p.len] = front;
                        p.len += 1;
                    }
                }
            }
        }
        p
    }
}
impl Prepared {
    pub const fn millis(&self) -> Millis {
        self.ms
    }
    pub const fn seed(&self) -> u64 {
        self.field.seed
    }
    pub fn fronts(&self) -> impl Iterator<Item = FrontView> + '_ {
        self.fronts[..self.len].iter().map(|f| f.view)
    }
    pub fn sample(&self, x: i32, z: i32, terrain: Terrain) -> Environment {
        if [x.div_euclid(MACRO_BLOCKS), z.div_euclid(MACRO_BLOCKS)] != self.region {
            return self.field.sample(x, z, self.ms, terrain);
        }
        let mut w = Weather::default();
        let mut influence = 0.0;
        for f in &self.fronts[..self.len] {
            let [u, v] = [
                (x as f64 - f.view.center[0]) as f32,
                (z as f64 - f.view.center[1]) as f32,
            ];
            // A borda é zero, com derivada zero; não há degrau regional/temporal.
            let a = (u * f.heading[0] + v * f.heading[1]) / f.view.sigma_major;
            let b = (-u * f.heading[1] + v * f.heading[0]) / f.view.sigma_minor;
            let r2 = a * a + b * b;
            if r2 >= D_MAX * D_MAX {
                continue;
            }
            let taper = 1.0 - smoothstep(D_TAPER * D_TAPER, D_MAX * D_MAX, r2);
            let h = (-0.5 * r2).exp() * taper * f.view.amplitude;
            if h == 0.0 {
                continue;
            }
            influence += h;
            w.cooling += h * f.cold;
            w.moisture += h * f.moisture;
            w.precip += h * f.precipitation;
            w.cloud += h;
            let kernel = (-1.9 * r2).exp() * taper * f.view.amplitude;
            w.storm += kernel * f.storm;
            w.wind[0] += h * f.heading[0] * 6.4;
            w.wind[1] += h * f.heading[1] * 6.4;
        }
        let norm = influence.max(1.0);
        for value in [
            &mut w.cooling,
            &mut w.moisture,
            &mut w.precip,
            &mut w.cloud,
            &mut w.storm,
            &mut w.wind[0],
        ] {
            *value /= norm;
        }
        w.wind[1] /= norm;
        Environment::derive(self.ms, terrain, w)
    }
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn front_at(seed: u64, rx: i32, rz: i32, ep: u64, ms: Millis) -> Option<Front> {
    let id = mix(seed
        ^ mix((rx as u32 as u64).wrapping_add(0x5745_5354))
        ^ mix((rz as u32 as u64).wrapping_add(0x4e4f_5254))
        ^ mix(ep.wrapping_add(0x4550_4f43)));
    let unit = |tag: u64| ((mix(id ^ tag) >> 40) as f32) * (1.0 / 16_777_216.0);
    if unit(0) < 0.24 {
        return None;
    }
    let start = ep
        .saturating_mul(EPOCH_MS)
        .saturating_add((unit(1) * 230_000.0) as u64);
    let elapsed = ms.checked_sub(start)?;
    let lifetime = 1_270_000 + (unit(2) * 490_000.0) as u64;
    if elapsed >= lifetime {
        return None;
    }
    let age = elapsed as f32 * 0.001;
    let total = lifetime as f32 * 0.001;
    let amplitude = smoothstep(0.0, 180.0, age) * (1.0 - smoothstep(total - 230.0, total, age));
    if amplitude == 0.0 {
        return None;
    }
    let (sn, cs) = (unit(3) * std::f32::consts::TAU).sin_cos();
    let speed = 0.50 + 0.40 * unit(4);
    let velocity = [cs * speed, sn * speed];
    let sigma_major = 205.0 + 120.0 * unit(5);
    let sigma_minor = 110.0 + 80.0 * unit(6);
    let mid = MACRO_BLOCKS as f64 * 0.5;
    let center = [
        rx as f64 * MACRO_BLOCKS as f64
            + mid
            + ((unit(7) - 0.5) * 620.0 + velocity[0] * (age - total * 0.5)) as f64,
        rz as f64 * MACRO_BLOCKS as f64
            + mid
            + ((unit(8) - 0.5) * 620.0 + velocity[1] * (age - total * 0.5)) as f64,
    ];
    // Desvio máximo ao centro regional ≤ 310 + .9*1760/2 + 2.85*325
    // = 2028 < 2048. Só vizinhos 3×3 podem contribuir.
    Some(Front {
        view: FrontView {
            id,
            center,
            velocity,
            sigma_major,
            sigma_minor,
            amplitude,
        },
        heading: [cs, sn],
        cold: -1.0 - 4.2 * unit(9),
        moisture: 0.35 + 0.31 * unit(10),
        precipitation: 0.45 + 0.43 * unit(11),
        storm: 0.4 + 0.55 * unit(12),
    })
}
