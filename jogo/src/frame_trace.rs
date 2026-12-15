//! Captura opt-in de frame para o QA do Acer. Escreve só ao sair.
use std::{
    fs::OpenOptions,
    io::{self, BufWriter, Write},
    path::Path,
};
pub const TRACE_FRAMES: usize = 7200;
pub const LIMIT_180_MS: f32 = 1000.0 / 180.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStages {
    pub update: f32,
    pub stream: f32,
    pub hud_all: f32,
    pub entities: f32,
    pub viewmodel: f32,
    pub draw: f32,
    pub world_epoch: u64,
    pub preset: u8,
    pub debug: bool,
    pub shadows_redrawn: bool,
    pub pending: u32,
    pub drawn_quads: u32,
    pub hud_vertices: u32,
    pub entity_vertices: u32,
    pub xyz: [f32; 3],
}
#[derive(Clone, Copy, Debug)]
pub struct MeasuredFrame {
    pub frame_ms: f32,
    pub stage: FrameStages,
}
pub struct FrameTrace {
    rows: Vec<MeasuredFrame>,
    previous: Option<FrameStages>,
    cap: usize,
}
impl FrameTrace {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.min(TRACE_FRAMES);
        Self {
            rows: Vec::with_capacity(cap),
            previous: None,
            cap,
        }
    }

    /// O instante atual encerra o frame anterior. None interrompe a
    /// amostra em pausa, janela sem foco, UI e troca de mundo.
    pub fn observe(&mut self, elapsed_ms: f32, current: Option<FrameStages>) {
        if self.is_full() {
            return;
        }
        let previous = std::mem::replace(&mut self.previous, current);
        if let (Some(stage), Some(now)) = (previous, current) {
            if stage.world_epoch == now.world_epoch && elapsed_ms > 0.0 && elapsed_ms.is_finite() {
                self.rows.push(MeasuredFrame {
                    frame_ms: elapsed_ms,
                    stage,
                });
            }
        }
    }

    pub fn rows(&self) -> &[MeasuredFrame] {
        &self.rows
    }
    pub fn is_full(&self) -> bool {
        self.rows.len() == self.cap
    }

    pub fn totals(&self, filter: impl Fn(&MeasuredFrame) -> bool) -> Option<FrameTotals> {
        let mut values: Vec<_> = self
            .rows
            .iter()
            .filter(|r| filter(r))
            .map(|r| r.frame_ms)
            .collect();
        if values.is_empty() {
            return None;
        }
        values.sort_unstable_by(f32::total_cmp);
        let at = |p: usize| values[(p * values.len()).div_ceil(100) - 1];
        let above = values.iter().filter(|&&v| v > LIMIT_180_MS).count();
        Some(FrameTotals {
            count: values.len(),
            p50: at(50),
            p95: at(95),
            p99: at(99),
            max: *values.last().unwrap(),
            above_180_budget: above,
        })
    }

    pub fn write_csv(&self, dir: &Path, epoch_ms: u128) -> io::Result<()> {
        let stem = format!("techcraft-frames-{epoch_ms}");
        let mut w = BufWriter::new(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dir.join(format!("{stem}.csv")))?,
        );
        writeln!(w,"frame_ms,update_ms,stream_ms,hud_total_ms,entities_ms,viewmodel_ms,draw_cpu_ms,f3,shadow_redraw,preset,world_epoch,x,y,z,mesh_pending,quads,hud_vertices,entity_vertices")?;
        for r in &self.rows {
            let f = r.stage;
            writeln!(w,"{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{},{},{:.3},{:.3},{:.3},{},{},{},{}",
                r.frame_ms,f.update,f.stream,f.hud_all,f.entities,f.viewmodel,f.draw,f.debug as u8,f.shadows_redrawn as u8,
                f.preset,f.world_epoch,f.xyz[0],f.xyz[1],f.xyz[2],f.pending,f.drawn_quads,f.hud_vertices,f.entity_vertices)?;
        }
        w.flush()?;
        let mut report = BufWriter::new(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dir.join(format!("{stem}-resumo.txt")))?,
        );
        writeln!(report,"Frame = intervalo entre redraws; draw_cpu não é tempo de GPU. HUD total inclui entidades e viewmodel.")?;
        writeln!(report, "Orçamento 180 FPS: {LIMIT_180_MS:.4} ms.")?;
        for (debug, name) in [(false, "F3 desligado"), (true, "F3 ligado")] {
            for (preset, label) in [(0, "Leve"), (1, "Bonito"), (2, "Ultra")] {
                if let Some(t) = self.totals(|r| r.stage.debug == debug && r.stage.preset == preset)
                {
                    writeln!(report,"{label} {name}: {} amostras; p50 {:.3} ms; p95 {:.3} ms; p99 {:.3} ms; máximo {:.3} ms; acima do orçamento {}/{}",
                        t.count,t.p50,t.p95,t.p99,t.max,t.above_180_budget,t.count)?;
                }
            }
        }
        report.flush()
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTotals {
    pub count: usize,
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub max: f32,
    pub above_180_budget: usize,
}
