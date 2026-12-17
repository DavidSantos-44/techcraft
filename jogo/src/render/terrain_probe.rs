//! Bancada de terreno opt-in. Sem trabalho quando o launcher está desligado.
use super::{App, DrawStats};
use crate::math::Vec3;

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
        match self { Self::Procedural => "A - terreno procedural", Self::Original => "B - terreno Minecraft Java" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stamp {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub size: (u32, u32),
    pub chunks: usize,
    pub sections: usize,
    pub quads: usize,
}
impl Stamp {
    pub(super) fn capture(app: &App, draw: &DrawStats, size: (u32,u32)) -> Self {
        Self { pos: app.player.pos, yaw: app.player.yaw, pitch: app.player.pitch, size,
            chunks: draw.chunks_drawn, sections: draw.sections_drawn, quads: draw.quads_drawn }
    }
}

pub(super) struct Probe {
    mode: Mode,
    stamp: Option<Stamp>,
    stable: usize,
    len: usize,
    done: bool,
    frame: [f32; N],
    draw_cpu: [f32; N],
}
impl Probe {
    pub(super) fn new(mode: Mode) -> Self {
        Self {mode,stamp:None,stable:0,len:0,done:false,frame:[0.;N],draw_cpu:[0.;N]}
    }

    pub(super) fn pending(&self) -> bool { !self.done }
    pub(super) fn reset(&mut self) { self.stable=0;self.len=0;self.stamp=None; }

    pub(super) fn record(&mut self, stamp: Stamp, ready: bool, ms: f32, draw_ms: f32) -> Option<String> {
        if self.done { return None; }
        if !ready || !ms.is_finite() || ms <= 0. || !draw_ms.is_finite() || draw_ms < 0. {
            self.reset();
            return None;
        }
        if self.stamp != Some(stamp) {
            self.reset();
            self.stamp=Some(stamp);
            return None;
        }
        self.stable += 1;
        if self.stable <= WARMUP { return None; }
        self.frame[self.len]=ms;
        self.draw_cpu[self.len]=draw_ms;
        self.len+=1;
        if self.len != N { return None; }
        self.done=true;
        self.frame.sort_unstable_by(f32::total_cmp);
        self.draw_cpu.sort_unstable_by(f32::total_cmp);
        let percentile = |p:usize| self.frame[(N*p).div_ceil(100)-1];
        let over=self.frame.iter().filter(|&&m|m>1000./180.).count();
        Some(format!(
            "{} | {} x {} | Bonito r6/sombra 1280 | camera {:?} yaw {:.4} pitch {:.4} | chunks {} secoes {} quads {}\n{N} quadros depois do aquecimento | P50 {:.3} ms | P95 {:.3} ms | P99 {:.3} ms | pior {:.3} ms | acima do alvo {:.3} ms: {over}/{N}\nCPU no envio do desenho P50 {:.3} ms / P95 {:.3} ms (nao e tempo de GPU)\n",
            self.mode.label(),stamp.size.0,stamp.size.1,stamp.pos,stamp.yaw,stamp.pitch,
            stamp.chunks,stamp.sections,stamp.quads,percentile(50),percentile(95),percentile(99),
            percentile(100),1000./180.,self.draw_cpu[299],self.draw_cpu[569]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terreno_ab_so_grava_600_quadros_estaveis_e_reinicia_na_mudanca() {
        let mut p=Probe::new(Mode::Original);
        let mut stamp=Stamp {pos:Vec3::new(0.5,100.,0.5),yaw:0.,pitch:-0.25,
            size:(1280,720),chunks:24,sections:80,quads:1201};
        for _ in 0..WARMUP+21 { assert!(p.record(stamp,true,5.,0.7).is_none()); }
        stamp.quads+=1;
        assert!(p.record(stamp,true,5.,0.7).is_none());
        for _ in 0..WARMUP { assert!(p.record(stamp,true,5.,0.7).is_none()); }
        for i in 0..N-1 { assert!(p.record(stamp,true,if i<50 {6.} else {5.},0.7).is_none()); }
        let report=p.record(stamp,true,5.,0.7).unwrap();
        assert!(report.contains("quads 1202") && report.contains("50/600"));
        assert!(!p.pending());
        assert!(p.record(stamp,true,5.,0.7).is_none());
    }
}
