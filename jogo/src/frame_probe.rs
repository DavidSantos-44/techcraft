//! Diagnóstico opt-in: tempo entre redesenhos + custos de CPU do
//! quadro que acabou de terminar. Não mede execução na GPU.
use std::sync::mpsc::{sync_channel, SyncSender};

const WARMUP: usize = 120;
const FRAMES: usize = 600;
const META_MS: f32 = 1000.0 / 180.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameMode {
    pub preset: &'static str,
    pub hud: bool,
    pub width: u32,
    pub height: u32,
    pub stream_epoch: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageSample {
    pub update: f32,
    pub streaming: f32,
    pub hud: f32,
    pub draw: f32,
}

#[derive(Clone, Copy, Default)]
struct Sample {
    frame: f32,
    cpu: StageSample,
}

struct Batch {
    mode: FrameMode,
    samples: Vec<Sample>,
}

#[derive(Default)]
struct Session {
    mode: Option<FrameMode>,
    warmup: usize,
    samples: Vec<Sample>,
}

impl Session {
    fn reset(&mut self, mode: Option<FrameMode>) {
        self.mode = mode;
        self.warmup = 0;
        self.samples.clear();
    }

    fn record(&mut self, mode: FrameMode, frame: f32, cpu: StageSample) -> Option<Batch> {
        if !frame.is_finite() || frame <= 0.0
            || [cpu.update, cpu.streaming, cpu.hud, cpu.draw]
                .iter().any(|s| !s.is_finite() || *s < 0.0) {
            return None;
        }
        if self.mode != Some(mode) {
            self.reset(Some(mode));
        }
        if self.warmup < WARMUP {
            self.warmup += 1;
            return None;
        }
        self.samples.push(Sample { frame, cpu });
        if self.samples.len() == FRAMES {
            let samples = std::mem::replace(&mut self.samples, Vec::with_capacity(FRAMES));
            Some(Batch { mode, samples })
        } else {
            None
        }
    }
}

/// A coleta é só memória em jogo. Formatação, percentis e disco
/// acontecem no trabalhador; se estiver ocupado, a fila limitada
/// descarta o lote em vez de bloquear o jogo.
pub struct FrameProbe {
    session: Session,
    prior: Option<(FrameMode, StageSample)>,
    tx: SyncSender<Batch>,
}

impl FrameProbe {
    pub fn start() -> Option<Self> {
        let (tx, rx) = sync_channel::<Batch>(1);
        std::thread::Builder::new().name("techcraft-perfil-frame".into()).spawn(move || {
            for batch in rx {
                write_batch(batch);
            }
        }).ok()?;
        Some(Self {
            session: Session {
                samples: Vec::with_capacity(FRAMES),
                ..Session::default()
            },
            prior: None,
            tx,
        })
    }

    /// Este intervalo é o que seguiu as etapas do redesenho anterior.
    /// Não misture pausa, mudança de tamanho/preset ou F3 ligado e desligado.
    pub fn frame(&mut self, mode: Option<FrameMode>, cadence_ms: f32) {
        match (mode, self.prior.take()) {
            (Some(current), Some((previous, stages))) if current == previous => {
                if let Some(batch) = self.session.record(current, cadence_ms, stages) {
                    let _ = self.tx.try_send(batch);
                }
            }
            _ => self.session.reset(mode),
        }
    }

    pub fn complete(&mut self, mode: FrameMode, stages: StageSample) {
        self.prior = Some((mode, stages));
    }
}

#[derive(Debug, PartialEq)]
struct Metric {
    p50: f32,
    p95: f32,
    p99: f32,
    worst: f32,
}

fn metric(mut values: Vec<f32>) -> Metric {
    values.sort_unstable_by(f32::total_cmp);
    let percentile = |p: usize| values[(values.len() * p).div_ceil(100) - 1];
    Metric { p50: percentile(50), p95: percentile(95), p99: percentile(99), worst: values[values.len() - 1] }
}

fn write_batch(batch: Batch) {
    use std::io::Write;
    let mode = batch.mode;
    let n = batch.samples.len();
    let late = batch.samples.iter().filter(|s| s.frame > META_MS).count();
    let mut log = match std::fs::OpenOptions::new().create(true).append(true).open("perf-jogo.txt") {
        Ok(log) => std::io::BufWriter::new(log),
        Err(_) => return,
    };
    let _ = writeln!(log, "\n{} | {}x{} | F3 {} | {n} quadros, após aquecimento de {WARMUP} redesenhos",
        mode.preset, mode.width, mode.height, if mode.hud { "ligado" } else { "desligado" });
    let _ = writeln!(log, "{late}/{n} intervalos acima de {:.3} ms. CPU de desenho não é tempo de GPU.", META_MS);
    let select: [(&str, fn(&Sample) -> f32); 5] = [
        ("Entre redesenhos", |s| s.frame),
        ("CPU simulação", |s| s.cpu.update),
        ("CPU streaming", |s| s.cpu.streaming),
        ("CPU HUD/entidades", |s| s.cpu.hud),
        ("CPU desenho/apresentação", |s| s.cpu.draw),
    ];
    for (name, read) in select {
        let Metric {p50, p95, p99, worst} = metric(batch.samples.iter().map(read).collect());
        let _ = writeln!(log, "{name}: P50 {p50:.3} / P95 {p95:.3} / P99 {p99:.3} / pior {worst:.3} ms");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODE: FrameMode = FrameMode { preset: "Bonito", hud: false, width: 1280, height: 720, stream_epoch: 1 };

    #[test]
    fn aquecimento_separado_por_f3_e_descarta_pausa() {
        let mut run = Session::default();
        for _ in 0..WARMUP + FRAMES - 1 {
            assert!(run.record(MODE, 5.0, StageSample::default()).is_none());
        }
        let a = run.record(MODE, 7.0, StageSample::default()).unwrap();
        assert_eq!(a.samples.len(), 600);
        assert_eq!(a.samples.iter().filter(|x|x.frame > META_MS).count(), 1);
        let with_hud = FrameMode {hud:true,..MODE};
        assert!(run.record(with_hud, 6.0, StageSample::default()).is_none());
        assert!(run.samples.is_empty());
        assert_eq!(run.warmup, 1);
        run.reset(None);
        assert_eq!(run.warmup, 0);
        assert!(run.record(MODE, f32::NAN, StageSample::default()).is_none());
        assert_eq!(run.warmup, 0);
    }

    #[test]
    fn intervalo_usa_etapas_anteriores_e_troca_de_mundo_reseta() {
        let (tx, rx) = sync_channel(1);
        let mut probe = FrameProbe {
            session: Session::default(), prior: None, tx,
        };
        let scene2 = FrameMode {stream_epoch:2,..MODE};
        for _ in 0..WARMUP + FRAMES - 1 {
            probe.complete(MODE, StageSample::default());
            probe.frame(Some(MODE), 5.);
        }
        probe.complete(MODE, StageSample { streaming:3., ..StageSample::default() });
        probe.frame(Some(MODE), 7.);
        let batch = rx.try_recv().unwrap();
        let last = batch.samples.last().unwrap();
        assert_eq!(last.frame, 7.);
        assert_eq!(last.cpu.streaming, 3.);
        probe.complete(MODE, StageSample::default());
        probe.frame(Some(scene2), 7.);
        assert_eq!(probe.session.warmup, 0);
        assert!(probe.session.samples.is_empty());
    }

    #[test]
    fn percentis_preservam_pico_sem_confundir_meta() {
        let v=(1..=600).rev().map(|i|i as f32).collect();
        assert_eq!(metric(v),Metric {p50:300.,p95:570.,p99:594.,worst:600.});
        assert!(5.55 < META_MS && 5.56 > META_MS);
    }
}
