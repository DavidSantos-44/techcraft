//! One-shot, opt-in replay. Only the fixture authenticated by the package
//! marker is loaded; no benchmark request may overwrite that save.
use super::*;
use crate::perf::flight_trace::{
    self as trace, pose, Report, Sample, Settings as TraceSettings, Trace,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(super) const MODE: &str = "TECHCRAFT_QA_VOO";
pub(super) const SLUG: &str = "qa-voo-bonito";
const MARKER: &str = "qa-voo.sha256";
const WARM_MS: u128 = 1500;
const TIMEOUT_MS: u128 = 90_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Variant {
    A,
    B,
}
impl Variant {
    pub(super) fn parse(v: &str) -> Option<Self> {
        match v {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            _ => None,
        }
    }
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::A => "TechCraft voo A (referência)",
            Self::B => "TechCraft voo B (tabela de cubos)",
        }
    }
}

pub(super) struct Bound {
    root: PathBuf,
    pub(super) entry: WorldEntry,
    hash: String,
}

fn exact(root: &Path, file: &Path) -> Option<PathBuf> {
    let wanted = root.join(file);
    (wanted.canonicalize().ok()? == wanted).then_some(wanted)
}

pub(super) fn bind(root: &Path) -> Result<Bound, String> {
    let root = root
        .canonicalize()
        .map_err(|_| "Pasta de QA inacessível".to_owned())?;
    let marker =
        exact(&root, Path::new(MARKER)).ok_or("Selo do pacote de voo ausente ou fora da pasta.")?;
    if !marker
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 66)
    {
        return Err("Selo do pacote de voo inválido.".into());
    }
    let hash =
        std::fs::read_to_string(marker).map_err(|_| "Não foi possível ler o selo do pacote.")?;
    let hash = hash.trim_end_matches(['\r', '\n']).to_owned();
    if hash.len() != 64
        || !hash
            .as_bytes()
            .iter()
            .all(|&b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Selo do pacote de voo inválido.".into());
    }
    let path = exact(
        &root,
        &Path::new("mundos")
            .join(SLUG)
            .join(crate::shell::WORLD_SAVE_FILE),
    )
    .ok_or("Mundo de voo descartável ausente ou fora do pacote.")?;
    let size = path.metadata().map_err(|_| "Mundo de voo inacessível.")?;
    if !size.is_file() || size.len() > 2 * 1024 * 1024 {
        return Err("Tamanho inesperado do mundo de voo.".into());
    }
    let bytes = std::fs::read(&path).map_err(|_| "Não foi possível ler o mundo de voo.")?;
    if crate::updater::sha256_hex(&bytes) != hash {
        return Err("O mundo de voo mudou.".into());
    }
    let saved = crate::save::game_from_bytes(&bytes).map_err(|_| "Mundo de voo inválido.")?;
    if saved.base_seed != trace::SEED
        || saved.world.dimension != Dimension::Overworld
        || !saved
            .player
            .as_ref()
            .is_some_and(|p| p.survival.mode.is_creative() && p.pos == pose(0).position)
    {
        return Err("Posição, seed ou modo do mundo de voo não conferem.".into());
    }
    let entry = WorldEntry {
        name: trace::WORLD.to_owned(),
        slug: SLUG.to_owned(),
        seed: Some(trace::SEED),
        mode: Some(GameMode::Creative.name().to_owned()),
        dir: path.parent().unwrap().to_path_buf(),
        save_path: path,
        size_bytes: size.len(),
        modified_unix: None,
    };
    Ok(Bound { root, entry, hash })
}

pub(super) struct Probe {
    pub(super) bound: Bound,
    pub(super) variant: Variant,
    pub(super) focused: bool,
    opened: Instant,
    stable: Option<Instant>,
    started: Option<Instant>,
    trace: Option<Trace>,
    pub(super) done: bool,
    renderer: String,
}

impl Probe {
    pub(super) fn new(bound: Bound, variant: Variant, now: Instant) -> Self {
        Self {
            bound,
            variant,
            focused: false,
            opened: now,
            stable: None,
            started: None,
            trace: None,
            done: false,
            renderer: String::new(),
        }
    }
    pub(super) fn renderer(&mut self, value: String) {
        self.renderer = value;
    }
    pub(super) fn measuring(&self) -> bool {
        self.started.is_some() && !self.done
    }
    pub(super) fn prepare(&self, now: Instant) -> trace::Pose {
        let ms = self.started.map_or(0, |start| {
            now.saturating_duration_since(start)
                .as_millis()
                .min(trace::TOTAL_MS as u128) as u32
        });
        pose(ms)
    }
    pub(super) fn velocity(&self, now: Instant) -> Vec3 {
        let Some(start) = self.started else {
            return Vec3::ZERO;
        };
        let ms = now
            .saturating_duration_since(start)
            .as_millis()
            .min(trace::TOTAL_MS as u128) as u32;
        (pose(ms.saturating_add(100)).position - pose(ms).position) * 10.0
    }
    pub(super) fn stage(
        &mut self,
        now: Instant,
        ready: bool,
        settings: TraceSettings,
        sample: Sample,
    ) -> Result<Option<Report>, String> {
        if self.done {
            return Ok(None);
        }
        if now.saturating_duration_since(self.opened).as_millis() > TIMEOUT_MS {
            return Err("A bancada não estabilizou ou não terminou a rota em 90 segundos.".into());
        }
        if let Some(start) = self.started {
            if !self.focused {
                return Err("A janela perdeu o foco durante o voo.".into());
            }
            let ms = now
                .saturating_duration_since(start)
                .as_millis()
                .min(trace::TOTAL_MS as u128) as u32;
            let trace = self.trace.as_mut().ok_or("Voo sem medidor.")?;
            trace
                .record(ms, settings, sample)
                .map_err(|reason| format!("Medida inválida: {reason:?}"))?;
            if ms == crate::perf::flight_trace::TOTAL_MS {
                self.done = true;
                return self
                    .trace
                    .take()
                    .unwrap()
                    .finish()
                    .map(Some)
                    .map_err(|reason| format!("Rota incompleta: {reason:?}"));
            }
        } else if !ready || !self.focused {
            self.stable = None;
        } else if now
            .saturating_duration_since(*self.stable.get_or_insert(now))
            .as_millis()
            >= WARM_MS
        {
            self.trace = Some(
                Trace::start(trace::SEED, trace::WORLD, settings)
                    .map_err(|reason| format!("Configuração inválida: {reason:?}"))?,
            );
            self.started = Some(now);
        }
        Ok(None)
    }
    pub(super) fn write(&self, report: Report) -> Result<(), String> {
        let path = self.bound.root.join(match self.variant {
            Variant::A => "voo-A.txt",
            Variant::B => "voo-B.txt",
        });
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|err| format!("Não foi possível criar {path:?}: {err}"))?;
        let [a, b, c, d] = report.frame_p50_p95_p99_max;
        let [e, f, g, h] = report.stream_p50_p95_p99_max;
        write!(out,
            "TechCraft voo {:?} | 28 s | seed {} | fixture SHA256 {}\n{} | {}x{} | Bonito raio 6, sombra 1280\n{} quadros, {} acima de 5,556 ms\nFrame total P50/P95/P99/pior: {:.3}/{:.3}/{:.3}/{:.3} ms\nStreaming CPU P50/P95/P99/pior: {:.3}/{:.3}/{:.3}/{:.3} ms (não é tempo de GPU)\n",
            self.variant, trace::SEED, self.bound.hash, self.renderer,
            report.dimensions.0, report.dimensions.1, report.samples, report.frames_above_180_budget,
            a,b,c,d,e,f,g,h).and_then(|_| out.sync_all())
            .map_err(|err| format!("Não foi possível gravar a medição: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture() -> Temp {
        let root = std::env::temp_dir().join(format!(
            "tc-voo-qa-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let entry = crate::shell::create_world_entry(
            &root.join("mundos"),
            trace::WORLD,
            trace::SEED,
            GameMode::Creative.name(),
        )
        .unwrap();
        let mut s = SurvivalState::new();
        s.mode = GameMode::Creative;
        let p = pose(0);
        let saved = crate::save::PlayerSave::new(p.position, p.yaw, p.pitch, p.position, s);
        crate::save::save_game(
            &World::new(trace::SEED),
            &saved,
            &std::collections::HashMap::new(),
            &entry.save_path,
        )
        .unwrap();
        let hash = crate::updater::sha256_hex(&std::fs::read(&entry.save_path).unwrap());
        std::fs::write(root.join(MARKER), hash).unwrap();
        Temp(root)
    }

    fn rig() -> TraceSettings {
        TraceSettings {
            preset: GraphicsPreset::Bonito,
            radius: 6,
            shadow_resolution: 1280,
            viewport: (1280, 720),
        }
    }

    #[test]
    fn voo_acer_guardas_recusam_save_alterado_e_raiz_errada() {
        let temp = fixture();
        let good = bind(&temp.0).unwrap();
        assert!(bind(&temp.0.join("mundos")).is_err());
        std::fs::write(&good.entry.save_path, "não é a bancada").unwrap();
        assert!(bind(&temp.0).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn voo_acer_recusa_link_de_mundo_para_fora_do_pacote() {
        let temp = fixture();
        let other = fixture();
        let dir = temp.0.join("mundos").join(SLUG);
        std::fs::remove_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink(other.0.join("mundos").join(SLUG), dir).unwrap();
        assert!(bind(&temp.0).is_err());
    }

    #[test]
    fn voo_acer_aquece_aborta_transicoes_e_grava_uma_vez() {
        let temp = fixture();
        let t0 = Instant::now();
        let mut p = Probe::new(bind(&temp.0).unwrap(), Variant::B, t0);
        let t = |ms| t0 + Duration::from_millis(ms);
        let sample = Sample {
            frame_ms: 6.8,
            stream_ms: 1.0,
        };
        assert!(p.stage(t(0), true, rig(), sample).unwrap().is_none());
        p.focused = true;
        p.stage(t(100), true, rig(), sample).unwrap();
        p.stage(t(1550), false, rig(), sample).unwrap(); // quebra o aquecimento
        p.stage(t(1600), true, rig(), sample).unwrap();
        assert!(!p.measuring());
        p.stage(t(3100), true, rig(), sample).unwrap();
        assert!(p.measuring());
        assert_eq!(p.prepare(t(3100)), pose(0));
        assert_eq!(p.prepare(t(6100)), pose(3000));
        let wrong = TraceSettings {
            viewport: (1920, 1080),
            ..rig()
        };
        assert!(p.stage(t(3110), false, wrong, sample).is_err());
        p.focused = false;
        assert!(p.stage(t(3110), false, rig(), sample).is_err());
        p.focused = true;
        let mut report = None;
        for ms in (10..=trace::TOTAL_MS).step_by(10) {
            report = p
                .stage(t(3100 + u64::from(ms)), false, rig(), sample)
                .unwrap();
        }
        let report = report.unwrap();
        assert_eq!(report.samples, 2800);
        assert_eq!(report.frames_above_180_budget, 2800);
        p.write(report).unwrap();
        assert!(p
            .write(Report {
                dimensions: (1280, 720),
                samples: 1,
                frames_above_180_budget: 0,
                frame_p50_p95_p99_max: [1.0; 4],
                stream_p50_p95_p99_max: [0.0; 4],
            })
            .is_err());
        assert!(std::fs::read_to_string(temp.0.join("voo-B.txt"))
            .unwrap()
            .contains("2800 quadros"));
    }
}
