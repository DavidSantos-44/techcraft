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
    snapshot_rows: bool,
    submissions: usize,
    light_notifications: usize,
}
impl Probe {
    pub(super) fn new(light_legacy: Option<bool>, snapshot_rows: bool) -> Self {
        Self {samples:[0.;N],len:0,round:0,frames:[0.;FRAMES],frame_len:0,
            light_legacy, snapshot_rows, submissions:0, light_notifications:0 }
    }

    pub(super) fn records_relight(&mut self, count:usize) {
        self.light_notifications += count;
    }
    fn mode(&self, snapshot_legacy:bool) -> &'static str {
        match self.light_legacy {
            Some(true) => "A avisos de luz anteriores",
            Some(false) => "B avisos de luz seletivos",
            None if snapshot_legacy => "A anterior",
            None if self.snapshot_rows => "C linhas do halo em lote",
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

#[cfg(all(test, feature = "qa-snapshot-rows"))]
mod app_rows_tests {
    use super::Probe;
    use crate::{
        block::{GLOWSTONE, STONE, WATER_FALLING, WATER_FLOWING},
        chunk::{Chunk, ChunkPos},
        jobs::MeshJobResult,
        math::{IVec3, Vec3},
        render::{App, AudioEngine, ChunkStreamer, FrameBudget, StreamConfig},
        streaming::STREAM_EST_FLOOR_MS,
        world::World,
    };
    use std::{thread, time::{Duration, Instant}};

    const CENTER: ChunkPos = ChunkPos { x: -8, z: 6 };

    fn make_app(rows: bool) -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.config.load_budget = 0;
        app.streamer = ChunkStreamer::new(StreamConfig { radius: 1, unload_margin: 1, load_budget: 0 });
        app.world = World::new(7);
        app.base_seed = 7;
        app.mesh_queue.clear();
        app.mesh_queued.clear();
        app.mesh_version.clear();
        app.mesh_ready.clear();
        app.snapshot_legacy = false;
        app.snapshot_rows = rows;
        app.snapshot_probe = Some(Box::new(Probe::new(None, rows)));
        assert_eq!(app.snapshot_probe.as_ref().unwrap().mode(false),
            if rows { "C linhas do halo em lote" } else { "B otimizado" });
        assert_eq!(app.snapshot_probe.as_ref().unwrap().mode(true), "A anterior");
        app
    }

    fn occupy(app: &mut App, second: bool) {
        let (x,z) = CENTER.origin();
        app.player.pos = Vec3::new(x as f32 + 8.5, 81.0, z as f32 + 8.5);
        let mut chunks = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let mut c = Chunk::new(CENTER.offset(dx, dz));
                for z in [0, 15] {
                    for x in 4..12 {
                        c.set(x, 79, z, STONE);
                        c.set(x, 80, z, if x == 6 { GLOWSTONE } else { WATER_FLOWING });
                        if x == 9 { c.set(x, 81, z, WATER_FALLING); }
                    }
                }
                if second && dx == 0 && dz == -1 { c.set(9, 81, 15, GLOWSTONE); }
                chunks.push(c);
            }
        }
        app.world.insert_chunks_batch(chunks);
        let primed = app.streamer.prime(&mut app.world, CENTER, 1);
        assert_eq!(primed.len(), 9);
        for chunk in primed { app.queue_mesh(chunk); }
    }

    fn submit(app: &mut App) -> usize {
        app.submit_snapshots(&mut FrameBudget::new([false, false, true], STREAM_EST_FLOOR_MS))
    }

    fn collect(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.meshing.in_flight() > 0 {
            assert!(Instant::now() < deadline, "a fila de malhas não voltou");
            app.collect_mesh_results();
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn route(rows: bool) -> (Vec<MeshJobResult>, Vec<MeshJobResult>, usize) {
        let mut app = make_app(rows);
        occupy(&mut app, false);
        let initial = flush(&mut app);
        app.queue_mesh(CENTER);
        assert_eq!(submit(&mut app), 1);
        app.player.pos.x += 1024.0;
        app.plan_streaming();
        assert!(!app.streamer.is_active(CENTER));
        assert!(!app.world.contains_chunk(CENTER));
        occupy(&mut app, true);
        collect(&mut app);
        assert!(app.mesh_ready.is_empty(), "a fila antiga não foi descartada");
        let refreshed = flush(&mut app);

        // Edição real depois da volta. A luz deve viajar do bloco
        // alterado na borda sul para o chunk central sem mudar o teste A/B.
        let (x,z) = CENTER.origin();
        app.world.set_block(IVec3::new(x + 5, 80, z + 16), GLOWSTONE);
        app.queue_affected(IVec3::new(x + 5, 80, z + 16));
        let edited = flush(&mut app);
        let top = |records: &[MeshJobResult]| records.iter().find(|m| m.pos == CENTER).unwrap().quad_count;
        assert!(top(&initial) > 0);
        assert!(refreshed.iter().any(|n| initial.iter().any(|o| n.pos == o.pos && n.sections != o.sections)));
        assert!(edited.iter().any(|n| refreshed.iter().any(|o| n.pos == o.pos && n.sections != o.sections)));

        let mut combined = refreshed;
        combined.extend(edited);
        let count = app.snapshot_probe.as_ref().unwrap().submissions;
        (initial, combined, count)
    }

    fn flush(app: &mut App) -> Vec<MeshJobResult> {
        let total = app.mesh_queued.len();
        let mut submitted = 0;
        for _ in 0..total {
            if submitted == total { break; }
            let count = submit(app);
            assert!(count > 0, "a fila ativa parou");
            submitted += count;
            collect(app);
        }
        assert_eq!(submitted, total);
        let mut out: Vec<_> = app.mesh_ready.drain(..).collect();
        assert_eq!(out.len(), total);
        out.sort_by_key(|m| (m.pos.x, m.pos.z));
        out
    }

    fn generated_river_route(rows: bool) -> (Vec<MeshJobResult>, usize) {
        use crate::{dimension::Dimension, generation::generate_chunk_for};
        let center = ChunkPos::from_world(-127, 111);
        let (x, z) = center.origin();
        let mut app = make_app(rows);
        app.player.pos = Vec3::new(x as f32 + 8.5, 90.0, z as f32 + 8.5);
        let chunks = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| {
            generate_chunk_for(Dimension::Overworld, 7, center.offset(dx, dz))
        })).collect();
        app.world.insert_chunks_batch(chunks);
        let primed = app.streamer.prime(&mut app.world, center, 1);
        assert_eq!(primed.len(), 9);
        for pos in primed { app.queue_mesh(pos); }
        let mut result = flush(&mut app);
        let marked = result.iter().flat_map(|m| &m.sections)
            .flat_map(|m| &m.transparent_vertices)
            .filter(|v| (v.tile >> 16) & 15 != 0).count();
        assert!(marked > 0, "a rota perdeu as marcas de correnteza");
        let boundary = IVec3::new(x + 16, 160, z + 8);
        assert_ne!(app.world.get_block(boundary), GLOWSTONE);
        app.world.set_block(boundary, GLOWSTONE);
        app.queue_affected(boundary);
        let edited = flush(&mut app);
        assert!(edited.len() >= 2);
        assert!(edited.iter().any(|after| result.iter().any(|before|
            before.pos == after.pos && before.sections != after.sections)));
        result.extend(edited);
        (result, marked)
    }

    #[test]
    fn snapshot_rows_app_streaming_rio_gerado_e_edicao_na_costura() {
        let (reference, marked) = generated_river_route(false);
        let (candidate, candidate_marked) = generated_river_route(true);
        assert_eq!(marked, candidate_marked);
        assert_eq!(reference.len(), candidate.len());
        assert!(reference.iter().zip(&candidate).all(|(a,b)| a.pos == b.pos
            && a.epoch == b.epoch && a.seq == b.seq && a.quad_count == b.quad_count
            && a.connectivity == b.connectivity && a.sections == b.sections));
        println!("SNAPSHOT_ROWS_GENERATED_APP_OK accepted={} marked={marked}", candidate.len());
    }

    #[test]
    fn snapshot_rows_app_streaming_mesma_malha_e_descarta_trabalho_velho() {
        let (before_a, after_a, count_a) = route(false);
        let (before_b, after_b, count_b) = route(true);
        assert_eq!(count_a, count_b);
        assert_eq!(before_a.len(), 9);
        assert_eq!(before_a.len(), before_b.len());
        assert_eq!(after_a.len(), after_b.len());
        for (a,b) in before_a.iter().chain(&after_a).zip(before_b.iter().chain(&after_b)) {
            assert!(a.pos == b.pos && a.epoch == b.epoch && a.seq == b.seq
                && a.connectivity == b.connectivity && a.sections == b.sections
                && a.quad_count == b.quad_count, "diferença no worker {:?}", a.pos);
        }
        println!("SNAPSHOT_ROWS_APP_OK accepted={} obsolete=1 submitted={count_b}",
            before_b.len() + after_b.len());
    }
}
