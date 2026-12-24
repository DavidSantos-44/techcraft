//! Bancada de terreno opt-in. Sem trabalho quando o launcher está desligado.
use super::{App, DrawStats};
use crate::{math::Vec3, perf::CpuStages};
use wgpu::PresentMode;

pub(super) const WORLD: &str = "QA Atlas do terreno";
pub(super) const SEED: u64 = 20261217;
const N: usize = 600;
const WARMUP: usize = 180;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode { Procedural, Original }
impl Mode {
    pub(super) fn from_env() -> Option<Self> {
        match std::env::var("TECHCRAFT_QA_TERRENO").as_deref() {
            Ok("procedural") => Some(Self::Procedural),
            Ok("original") => Some(Self::Original),
            _ => None,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self { Self::Procedural => "A - terreno procedural", Self::Original => "B - terreno Java local" }
    }
}

/// Só a bancada pode pedir apresentação imediata. Dizer qual modo de
/// fato foi escolhido evita atribuir o limite da tela à GPU.
pub(super) fn present_mode(available: &[PresentMode], terrain_qa: bool) -> PresentMode {
    if terrain_qa && available.contains(&PresentMode::Immediate) {
        PresentMode::Immediate
    } else if available.contains(&PresentMode::AutoVsync) {
        PresentMode::AutoVsync
    } else if available.contains(&PresentMode::Fifo) {
        PresentMode::Fifo
    } else {
        available.first().copied().unwrap_or(PresentMode::AutoVsync)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stamp {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub size: (u32, u32),
    pub present: PresentMode,
    scene_valid: bool,
    slot: usize,
    pub chunks: usize,
    pub sections: usize,
    pub quads: usize,
}
impl Stamp {
    pub(super) fn capture(app: &App, draw: &DrawStats, size: (u32,u32), present: PresentMode) -> Self {
        let scene_valid = app.base_seed == SEED
            && app.world.dimension == crate::dimension::Dimension::Overworld
            && app.current_world.as_ref().is_some_and(|entry| entry.name == WORLD);
        Self { pos: app.player.pos, yaw: app.player.yaw, pitch: app.player.pitch, size, present,
            scene_valid, slot: app.survival.inventory.selected,
            chunks: draw.chunks_drawn, sections: draw.sections_drawn, quads: draw.quads_drawn }
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    frame_ms: f32,
    cpu: CpuStages,
}

const STAGES: [(&str, fn(CpuStages) -> f32); 6] = [
    ("Simulacao", |s| s.update_ms),
    ("Streaming", |s| s.stream_ms),
    ("HUD", |s| s.hud_ms),
    ("Entidades", |s| s.entities_ms),
    ("Preparacao da cena", |s| s.scene_ms),
    ("Chamada de desenho", |s| s.draw_ms),
];

pub(super) struct Probe {
    mode: Mode,
    stamp: Option<Stamp>,
    stable: usize,
    len: usize,
    done: bool,
    previous: Option<CpuStages>,
    samples: Box<[Sample]>,
}

impl Probe {
    pub(super) fn new(mode: Mode) -> Self {
        Self {mode,stamp:None,stable:0,len:0,done:false,previous:None,
            samples:vec![Sample::default(); N].into_boxed_slice()}
    }

    pub(super) fn pending(&self) -> bool { !self.done }

    fn reset(&mut self) {
        self.stable=0;
        self.len=0;
        self.stamp=None;
        self.previous=None;
    }

    pub(super) fn record(
        &mut self, stamp: Stamp, ready: bool, ms: f32, cpu: CpuStages,
    ) -> Option<String> {
        if self.done { return None; }
        if !ready || !stamp.scene_valid || !ms.is_finite() || ms <= 0. || !cpu.total_ms().is_finite()
            || STAGES.iter().any(|(_, read)| read(cpu) < 0.)
        {
            self.reset();
            return None;
        }
        if self.stamp != Some(stamp) {
            self.reset();
            self.stamp=Some(stamp);
        }
        // O intervalo entre dois RedrawRequested termina antes de a
        // CPU trabalhar no quadro atual. Combine-o com o custo anterior.
        let previous = self.previous.replace(cpu)?;
        self.stable += 1;
        if self.stable <= WARMUP { return None; }
        self.samples[self.len] = Sample { frame_ms:ms, cpu:previous };
        self.len+=1;
        if self.len != N { return None; }
        self.done=true;
        Some(self.report(stamp))
    }

    fn report(&mut self, stamp: Stamp) -> String {
        use std::fmt::Write;
        let percentile = |p:usize| (N*p).div_ceil(100)-1;
        self.samples.sort_unstable_by(|a,b| a.frame_ms.total_cmp(&b.frame_ms));
        let frame = |p| self.samples[percentile(p)].frame_ms;
        let over = self.samples.iter().filter(|s| s.frame_ms > 1000./180.).count();
        let mut out = format!(
            "{} | {} x {} | Bonito r6/sombra 1280 | camera {:?} yaw {:.4} pitch {:.4} | chunks {} secoes {} quads {}\n\
             Apresentacao: {:?}{}\n\
             {N} quadros depois do aquecimento | P50 {:.3} ms | P95 {:.3} ms | P99 {:.3} ms | pior {:.3} ms | acima do alvo {:.3} ms: {over}/{N}\n",
            self.mode.label(),stamp.size.0,stamp.size.1,stamp.pos,stamp.yaw,stamp.pitch,
            stamp.chunks,stamp.sections,stamp.quads,stamp.present,
            if stamp.present == PresentMode::Immediate { " (sem sincronizacao vertical solicitada pelo jogo)" }
            else { " (a apresentacao pode limitar a taxa; nao conclua que a GPU chegou ao limite)" },
            frame(50),frame(95),frame(99),frame(100),1000./180.);
        let mut costs = [0.; N];
        let mut write_cost = |label,read:fn(CpuStages)->f32| {
            for (value, sample) in costs.iter_mut().zip(self.samples.iter()) {
                *value = read(sample.cpu);
            }
            costs.sort_unstable_by(f32::total_cmp);
            let _ = writeln!(out, "{label}: P50 {:.3} ms | P95 {:.3} ms | P99 {:.3} ms",
                costs[percentile(50)], costs[percentile(95)], costs[percentile(99)]);
        };
        write_cost("CPU antes do desenho", |s| s.update_ms+s.stream_ms+s.hud_ms+s.entities_ms+s.scene_ms);
        write_cost("Total das etapas medidas", |s| s.total_ms());
        for (label, read) in STAGES { write_cost(label, read); }
        let mut draws = 0;
        let slow = N / 20;
        for sample in &self.samples[N-slow..] {
            let c = sample.cpu;
            let prep = c.update_ms+c.stream_ms+c.hud_ms+c.entities_ms+c.scene_ms;
            if c.draw_ms > prep { draws += 1; }
        }
        let _ = writeln!(out,
            "Nos {slow} maiores intervalos, a chamada de desenho custou mais que todo o preparo em {draws}/{slow}.\n\
             A chamada inclui espera, envio e apresentacao; nao mede tempo de GPU. Percentis por etapa nao devem ser somados.");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp() -> Stamp {
        Stamp {pos:Vec3::new(0.5,100.,0.5),yaw:0.,pitch:-0.25,size:(1280,720),
            present:PresentMode::Fifo,scene_valid:true,slot:0,chunks:24,sections:80,quads:1201}
    }

    #[test]
    fn terreno_ab_so_grava_600_quadros_estaveis_e_reinicia_na_mudanca() {
        let mut p=Probe::new(Mode::Original);
        let mut stamp=stamp();
        let cpu=CpuStages { draw_ms:0.7, ..CpuStages::default() };
        for _ in 0..WARMUP+21 { assert!(p.record(stamp,true,5.,cpu).is_none()); }
        stamp.quads+=1;
        assert!(p.record(stamp,true,5.,cpu).is_none());
        for _ in 0..WARMUP { assert!(p.record(stamp,true,5.,cpu).is_none()); }
        for i in 0..N-1 { assert!(p.record(stamp,true,if i<50 {6.} else {5.},cpu).is_none()); }
        let report=p.record(stamp,true,5.,cpu).unwrap();
        assert!(report.contains("quads 1202") && report.contains("50/600"));
        assert!(report.contains("Apresentacao: Fifo") && report.contains("nao mede tempo de GPU"));
        assert!(!p.pending());
        assert!(p.record(stamp,true,5.,cpu).is_none());
    }

    #[test]
    fn terreno_ab_alinha_picos_com_o_custo_do_quadro_anterior() {
        let mut p=Probe::new(Mode::Original);
        let stamp=stamp();
        let quiet=CpuStages { update_ms:0.5, hud_ms:0.5, draw_ms:0.7, ..CpuStages::default() };
        let heavy=CpuStages { draw_ms:6.5, ..quiet };
        for _ in 0..=WARMUP { assert!(p.record(stamp,true,2.,quiet).is_none()); }
        let mut result=None;
        for i in 0..N {
            // Cada quadro pesado só aparece no intervalo seguinte.
            let ms=if i%10==1 {8.} else {2.};
            result=p.record(stamp,true,ms,if i%10==0 {heavy} else {quiet});
        }
        let report=result.unwrap();
        assert!(report.contains("HUD: P50 0.500 ms | P95 0.500 ms"));
        assert!(report.contains("CPU antes do desenho: P50 1.000 ms"));
        assert!(report.contains("Chamada de desenho: P50 0.700 ms | P95 6.500 ms"));
        assert!(report.contains("em 30/30"));
    }

    #[test]
    fn terreno_ab_descarta_estagios_invalidos_e_limpa_amostra_pendente() {
        let mut p=Probe::new(Mode::Original);
        let stamp=stamp();
        let quiet=CpuStages::default();
        for _ in 0..=WARMUP+5 { p.record(stamp,true,2.,quiet); }
        assert_eq!(p.len,5);
        p.record(stamp,true,2.,CpuStages {hud_ms:f32::NAN,..quiet});
        assert_eq!(p.len,0);
        assert!(p.previous.is_none());
        p.record(stamp,true,2.,quiet);
        assert_eq!(p.stable,0);
        let other_world=Stamp {scene_valid:false,..stamp};
        for _ in 0..WARMUP+N { assert!(p.record(other_world,true,2.,quiet).is_none()); }
        assert!(p.previous.is_none());
    }

    #[test]
    fn terreno_ab_apresentacao_imediata_so_na_bancada_e_quando_suportada() {
        let modes=[PresentMode::Fifo,PresentMode::Immediate];
        assert_eq!(present_mode(&modes,false),PresentMode::Fifo);
        assert_eq!(present_mode(&modes,true),PresentMode::Immediate);
        assert_eq!(present_mode(&[PresentMode::Fifo],true),PresentMode::Fifo);
        assert_eq!(present_mode(&[],false),PresentMode::AutoVsync);
    }
}
