use crate::{alpha, smoothstep, weather::Weather, Millis, DAY_MS, YEAR_MS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Biome {
    #[default]
    Temperate,
    Boreal,
    Desert,
    Wetland,
}
impl Biome {
    const fn normals(self) -> [f32; 3] {
        match self {
            Self::Temperate => [15.0, 10.5, 0.53],
            Self::Boreal => [7.0, 14.0, 0.61],
            Self::Desert => [26.0, 8.0, 0.26],
            Self::Wetland => [17.0, 8.0, 0.76],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    pub sky: f32,
    pub rain: f32,
    pub wind: f32,
}
impl Default for Exposure {
    fn default() -> Self {
        Self {
            sky: 1.0,
            rain: 1.0,
            wind: 1.0,
        }
    }
}
impl Exposure {
    fn sanitized(self) -> Self {
        Self {
            sky: unit(self.sky),
            rain: unit(self.rain),
            wind: unit(self.wind),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Terrain {
    /// Altitude absoluta em blocos. Altitude-base do modelo: 64.
    pub altitude: f32,
    pub biome: Biome,
    /// Derivada de altitude por bloco +X/+Z com kernel macro (~64 a 128 blocos).
    pub slope: [f32; 2],
    /// Altura positiva da crista acima da sonda, na ordem -X,+X,-Z,+Z.
    pub ridges: [f32; 4],
    /// Cobertura vegetal, proximidade de água e confinamento topográfico: 0..1.
    pub canopy: f32,
    pub water: f32,
    pub valley: f32,
    pub exposure: Exposure,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Environment {
    pub temperature_c: f32,
    pub humidity: f32,
    /// Vento atmosférico em blocos/s. Multiplicar por exposure.wind para uso local.
    pub wind: [f32; 2],
    /// Intensidade local 0..1; chuva+neve = precipitação antes do abrigo.
    pub precipitation: f32,
    pub snow_fraction: f32,
    pub rain: f32,
    pub snow: f32,
    pub cloud: f32,
    pub storm: f32,
    pub fog: f32,
    /// Insolação disponível normalizada, exclui abrigo da sonda.
    pub solar: f32,
    pub exposure: Exposure,
}
fn bounded(f: f32, lo: f32, hi: f32) -> f32 {
    if f.is_finite() {
        f.clamp(lo, hi)
    } else {
        0.0_f32.clamp(lo, hi)
    }
}
fn unit(f: f32) -> f32 {
    bounded(f, 0.0, 1.0)
}
impl Environment {
    pub fn local_wind(self) -> f32 {
        self.wind[0].hypot(self.wind[1]) * self.exposure.wind
    }
    pub fn local_rain(self) -> f32 {
        self.rain * self.exposure.rain
    }
    pub fn local_snow(self) -> f32 {
        self.snow * self.exposure.rain
    }
    pub(crate) fn derive(ms: Millis, t: Terrain, w: Weather) -> Self {
        let tau = std::f32::consts::TAU;
        let day = (ms % DAY_MS) as f32 / (DAY_MS as f32);
        let year = (ms % YEAR_MS) as f32 / (YEAR_MS as f32);
        let daily = ((day - 0.54) * tau).cos();
        let seasonal = ((year - 0.25) * tau).cos();
        let clear_sun = ((day - 0.5) * tau).cos().max(0.0);
        let [base, season_span, base_humidity] = t.biome.normals();
        let canopy = unit(t.canopy);
        let water = unit(t.water);
        let valley = unit(t.valley);
        let exposed = t.exposure.sanitized();
        let wind = [2.9 + w.wind[0], 0.7 + w.wind[1]];
        let wind_norm = wind[0].hypot(wind[1]);
        let dir = if wind_norm > 1e-5 {
            [wind[0] / wind_norm, wind[1] / wind_norm]
        } else {
            [0.0, 0.0]
        };
        let [dx, dz] = dir;
        let ascent = (dx * bounded(t.slope[0], -1.0, 1.0) + dz * bounded(t.slope[1], -1.0, 1.0))
            .clamp(-1.0, 1.0);
        let ridge_x = bounded(t.ridges[usize::from(dx < 0.0)], 0.0, 200.0);
        let ridge_z = bounded(t.ridges[2 + usize::from(dz < 0.0)], 0.0, 200.0);
        let ridge = (ridge_x * dx.abs() + ridge_z * dz.abs()) / (dx.abs() + dz.abs()).max(1e-5);
        let windward = 1.0 + 1.9 * ascent.max(0.0) * (wind_norm * 0.23).min(1.0);
        let leeward =
            (1.0 - 0.55 * smoothstep(10.0, 90.0, ridge)) * (1.0 - 0.45 * (-ascent).max(0.0));
        let precip = unit(w.precip * windward * leeward);
        let cloud = unit(w.cloud * 1.02 + precip * 0.18);
        let solar = clear_sun * (1.0 - cloud * 0.68);
        let temperature_c =
            base + seasonal * season_span + daily * (4.2 - 2.0 * cloud) * (1.0 - 0.45 * canopy)
                - 0.083 * (bounded(t.altitude, -1024.0, 4096.0) - 64.0)
                + w.cooling
                - 1.2 * water
                - 2.2 * valley * (1.0 - clear_sun) * (1.0 - cloud * 0.55);
        let humidity = unit(
            base_humidity + w.moisture * 0.57 + 0.11 * water + 0.055 * canopy
                - 0.15 * solar
                - 0.11 * (1.0 - leeward),
        );
        let snow_fraction = 1.0 - smoothstep(-1.25, 1.25, temperature_c);
        let fog = unit(
            smoothstep(0.66, 0.96, humidity)
                * (1.0 - 0.66 * solar)
                * (0.20 + 0.70 * valley + 0.10 * water)
                / (1.0 + 0.12 * wind_norm),
        );
        let snow = precip * snow_fraction;
        Self {
            temperature_c,
            humidity,
            wind,
            precipitation: precip,
            snow_fraction,
            rain: precip - snow,
            snow,
            cloud,
            storm: unit(w.storm),
            fog,
            solar,
            exposure: exposed,
        }
    }
    pub(crate) fn floats(self) -> [f32; 15] {
        [
            self.temperature_c,
            self.humidity,
            self.wind[0],
            self.wind[1],
            self.precipitation,
            self.snow_fraction,
            self.rain,
            self.snow,
            self.cloud,
            self.storm,
            self.fog,
            self.solar,
            self.exposure.sky,
            self.exposure.rain,
            self.exposure.wind,
        ]
    }
    pub(crate) fn from_floats(a: [f32; 15]) -> Option<Self> {
        if a.iter().any(|f| !f.is_finite())
            || a.iter()
                .enumerate()
                .any(|(i, f)| !matches!(i, 0 | 2 | 3) && !(0.0..=1.0).contains(f))
        {
            return None;
        }
        Some(Self {
            temperature_c: a[0],
            humidity: a[1],
            wind: [a[2], a[3]],
            precipitation: a[4],
            snow_fraction: a[5],
            rain: a[6],
            snow: a[7],
            cloud: a[8],
            storm: a[9],
            fog: a[10],
            solar: a[11],
            exposure: Exposure {
                sky: a[12],
                rain: a[13],
                wind: a[14],
            },
        })
    }
}

/// Filtro explícito por consumidor, nunca gravado no campo puro.
/// Voltar o relógio deve reidratar/reinicializar o filtro.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Smoothed {
    pub(crate) current: Option<(Millis, Environment)>,
}
impl Smoothed {
    pub fn current(&self) -> Option<(Millis, Environment)> {
        self.current
    }
    pub fn update(&mut self, ms: Millis, target: Environment) -> Option<Environment> {
        let Some((last, prev)) = self.current else {
            Environment::from_floats(target.floats())?;
            self.current = Some((ms, target));
            return Some(target);
        };
        let dt = (ms.checked_sub(last)? as f32) * 0.001;
        if dt == 0.0 {
            return Some(prev);
        }
        let rate = [
            22.0, 32.0, 3.0, 3.0, 7.0, 10.0, 7.0, 7.0, 18.0, 5.0, 24.0, 4.0, 0.5, 0.25, 0.6,
        ];
        let a = prev.floats();
        let b = target.floats();
        let mut v = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * alpha(dt, rate[i]));
        v[7] = v[4] * v[5];
        v[6] = v[4] - v[7];
        let value = Environment::from_floats(v)?;
        self.current = Some((ms, value));
        Some(value)
    }
}
