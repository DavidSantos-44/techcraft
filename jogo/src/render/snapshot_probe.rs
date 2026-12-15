//! Medição opt-in na prévia: tempos de captura, não FPS.
const N: usize = 240;
const FRAMES: usize = 600;
pub(super) struct Probe {
    samples: [f32; N],
    len: usize,
    round: u32,
    frames: [f32; FRAMES],
    frame_len: usize,
    light_legacy: Option<bool>,
    submissions: usize,
    light_notifications: usize,
}
impl Probe {
    pub(super) fn new(light_legacy: Option<bool>) -> Self {
        Self {samples:[0.;N],len:0,round:0,frames:[0.;FRAMES],frame_len:0,
            light_legacy, submissions:0, light_notifications:0 }
    }

    pub(super) fn records_relight(&mut self, count:usize) {
        self.light_notifications += count;
    }
    fn mode(&self, snapshot_legacy:bool) -> &'static str {
        match self.light_legacy {
            Some(true) => "A avisos de luz anteriores",
            Some(false) => "B avisos de luz seletivos",
            None if snapshot_legacy => "A anterior",
            None => "B otimizado",
        }
    }
    pub(super) fn record(&mut self,ms:f32,legacy:bool) {
        self.submissions += 1;
        self.samples[self.len]=ms;
        self.len+=1;
        if self.len!=N {return;}
        self.samples.sort_unstable_by(f32::total_cmp);
        self.round+=1;
        let mode=self.mode(legacy);
        let p95=self.samples[(N*95).div_ceil(100)-1];
        let summary = format!("Captura de seções CPU, {mode}, lote {}, {N} amostras: P50 {:.3} ms / P95 {:.3} ms / pior {:.3} ms",
            self.round,self.samples[(N-1)/2],p95,self.samples[N-1]);
        log_line(&summary);
        self.len=0;
    }

    pub(super) fn frame(&mut self,ms:f32,legacy:bool) {
        if !ms.is_finite() || ms<=0.0 {return;}
        self.frames[self.frame_len]=ms;
        self.frame_len+=1;
        if self.frame_len!=FRAMES {return;}
        self.frames.sort_unstable_by(f32::total_cmp);
        let mode=self.mode(legacy);
        let above = self.frames.iter().filter(|&&v|v>1000.0/180.0).count();
        log_line(&format!("Frame total, {mode}, {FRAMES} quadros: P50 {:.3} ms / P95 {:.3} ms / P99 {:.3} ms / pior {:.3} ms / acima de 5,56 ms {above}/{FRAMES}",
            self.frames[(FRAMES-1)/2],self.frames[(FRAMES*95).div_ceil(100)-1],
            self.frames[(FRAMES*99).div_ceil(100)-1],self.frames[FRAMES-1]));
        if self.light_legacy.is_some() {
            log_line(&format!("Malhas enviadas: {} / avisos de luz: {}", self.submissions,self.light_notifications));
        }
        self.submissions=0;
        self.light_notifications=0;
        self.frame_len=0;
    }
}
fn log_line(summary:&str) {
    println!("{summary}");
    // Só no launcher de QA. A conclusão do lote é local, sem rede.
    if let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open("medicao-snapshot.txt") {
        use std::io::Write;
        let _=writeln!(log,"{summary}");
    }
}
