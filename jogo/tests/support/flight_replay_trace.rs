//! QA-only, deterministic route and statistics for a future Acer run.
//! Does not control the player or place it on a normal save.
use jogo_voxel::{math::Vec3, perf::GraphicsPreset};

pub const SEED: u64 = 61;
pub const WORLD: &str = "QA Voo Bonito";
pub const LEG_MS: u32 = 4_000;
pub const TOTAL_MS: u32 = 7 * LEG_MS;
const START: Vec3 = Vec3::new(-31.5, 225.0, 48.5);
const STEPS: [(i16, i16); 8] = [
    (0, 0),
    (96, 0),
    (192, 0),
    (256, 64),
    (320, 128),
    (416, 128),
    (416, 224),
    (352, 288),
];
const MAX_FRAMES: usize = 24_000;
const MIN_PER_LEG: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

pub fn pose(ms: u32) -> Pose {
    let ms = ms.min(TOTAL_MS);
    let idx = ((ms / LEG_MS) as usize).min(STEPS.len() - 2);
    let fraction = (ms - idx as u32 * LEG_MS) as f32 / LEG_MS as f32;
    let (x0, z0) = STEPS[idx];
    let (x1, z1) = STEPS[idx + 1];
    let dx = f32::from(x1 - x0);
    let dz = f32::from(z1 - z0);
    Pose {
        position: START
            + Vec3::new(
                f32::from(x0) + dx * fraction,
                0.0,
                f32::from(z0) + dz * fraction,
            ),
        yaw: (-dx).atan2(-dz),
        pitch: -0.44,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub preset: GraphicsPreset,
    pub radius: i32,
    pub shadow_resolution: u32,
    pub viewport: (u32, u32),
}

#[derive(Clone, Copy)]
pub struct Sample {
    pub frame_ms: f32,
    pub stream_ms: f32,
}

#[derive(Debug, PartialEq)]
pub enum Invalid {
    WrongWorld,
    Settings,
    Progress,
    Cost,
    Capacity,
    Incomplete,
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub dimensions: (u32, u32),
    pub samples: usize,
    pub frame_p50_p95_p99_max: [f32; 4],
    pub stream_p50_p95_p99_max: [f32; 4],
    pub frames_above_180_budget: usize,
}

pub struct Trace {
    settings: Settings,
    last: Option<u32>,
    leg_hits: [usize; 7],
    frame: Vec<f32>,
    stream: Vec<f32>,
}

impl Trace {
    pub fn start(seed: u64, world: &str, settings: Settings) -> Result<Self, Invalid> {
        if seed != SEED || world != WORLD {
            return Err(Invalid::WrongWorld);
        }
        if settings.preset != GraphicsPreset::Bonito
            || settings.radius != 6
            || settings.shadow_resolution != 1280
            || settings.viewport.0 == 0
            || settings.viewport.1 == 0
        {
            return Err(Invalid::Settings);
        }
        Ok(Self {
            settings,
            last: None,
            leg_hits: [0; 7],
            frame: Vec::with_capacity(MAX_FRAMES),
            stream: Vec::with_capacity(MAX_FRAMES),
        })
    }

    pub fn record(&mut self, ms: u32, now: Settings, sample: Sample) -> Result<(), Invalid> {
        if now != self.settings {
            return Err(Invalid::Settings);
        }
        if ms > TOTAL_MS || self.last.is_some_and(|last| ms <= last) {
            return Err(Invalid::Progress);
        }
        if !sample.frame_ms.is_finite()
            || sample.frame_ms <= 0.0
            || !sample.stream_ms.is_finite()
            || sample.stream_ms < 0.0
        {
            return Err(Invalid::Cost);
        }
        if self.frame.len() == MAX_FRAMES {
            return Err(Invalid::Capacity);
        }
        self.last = Some(ms);
        self.leg_hits[((ms / LEG_MS) as usize).min(6)] += 1;
        self.frame.push(sample.frame_ms);
        self.stream.push(sample.stream_ms);
        Ok(())
    }

    pub fn finish(mut self) -> Result<Report, Invalid> {
        if self.last != Some(TOTAL_MS) || self.leg_hits.iter().any(|n| *n < MIN_PER_LEG) {
            return Err(Invalid::Incomplete);
        }
        let samples = self.frame.len();
        let over = self.frame.iter().filter(|&&f| f > 1000.0 / 180.0).count();
        self.frame.sort_unstable_by(f32::total_cmp);
        self.stream.sort_unstable_by(f32::total_cmp);
        let percentiles = |v: &[f32]| [50, 95, 99, 100].map(|p| v[(samples * p).div_ceil(100) - 1]);
        Ok(Report {
            dimensions: self.settings.viewport,
            samples,
            frame_p50_p95_p99_max: percentiles(&self.frame),
            stream_p50_p95_p99_max: percentiles(&self.stream),
            frames_above_180_budget: over,
        })
    }
}
