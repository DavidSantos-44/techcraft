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

#[cfg(all(test, feature = "qa-mesh-sections"))]
mod mesh_boundary_tests {
    use super::super::*;
    use crate::block::{AIR, GLOWSTONE, STONE, WATER};
    use crate::chunk::Chunk;
    use crate::meshing::{Mesh, OwnedSectionBase};
    use crate::streaming::STREAM_EST_FLOOR_MS;
    use std::{sync::Arc, time::Duration};

    const MID: ChunkPos = ChunkPos { x: 0, z: 0 };
    const EAST: ChunkPos = ChunkPos { x: 1, z: 0 };
    const EDGE: IVec3 = IVec3::new(15, 80, 8);
    const HALO: IVec3 = IVec3::new(16, 80, 8);

    fn add(app: &mut App, pos: ChunkPos) {
        let mut chunk = Chunk::new(pos);
        for x in 0..16 {
            for z in 0..16 { chunk.set(x, 79, z, STONE); }
        }
        app.world.insert_chunk(chunk);
        assert_eq!(app.streamer.prime(&mut app.world, pos, 0), vec![pos]);
        app.queue_chunk_and_neighbors(pos);
    }

    fn submit_all(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !app.mesh_queue.is_empty() || app.meshing.in_flight() > 0 {
            assert!(Instant::now() < deadline, "fila de malha não avançou");
            app.submit_snapshots(&mut FrameBudget::new([false, false, true], STREAM_EST_FLOOR_MS));
            app.collect_mesh_results();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn complete(
        app: &mut App, registry: &Arc<crate::block::BlockRegistry>,
        bases: &mut HashMap<ChunkPos, (OwnedSectionBase, Vec<Mesh>)>,
    ) -> usize {
        let mut count = 0;
        while let Some(r) = app.mesh_ready.pop_front() {
            assert_eq!(r.epoch, app.stream_epoch);
            assert_eq!(r.seq, app.mesh_version[&r.pos]);
            let view = Arc::new(ChunkSnapshot::capture_world(
                app.world.chunk(r.pos).unwrap(), &app.world, Some(app.base_seed),
            ));
            let previous = bases.remove(&r.pos);
            let (base, edits) = OwnedSectionBase::build(
                view, Arc::clone(registry), None, app.stream_epoch,
                previous.as_ref().map(|(b, _)| b),
            );
            let effective = if let Some((_, mut old)) = previous {
                for (slot, edit) in old.iter_mut().zip(edits) {
                    if let Some(mesh) = edit { *slot = mesh; }
                }
                old
            } else {
                edits.into_iter().map(Option::unwrap).collect()
            };
            assert_eq!(effective, r.sections);
            assert_eq!(base.total_quads(), r.quad_count);
            assert!(bases.insert(r.pos, (base, effective)).is_none());
            count += 1;
        }
        count
    }

    #[test]
    fn mesh_boundary_app_coalesces_light_and_disallows_old_residency() {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.snapshot_legacy = false;
        app.config.load_budget = 0;
        app.streamer = ChunkStreamer::new(StreamConfig { radius: 1, unload_margin: 1, load_budget: 0 });
        app.world = World::new(7);
        app.base_seed = 7;
        app.player.pos = Vec3::new(8.0, 81.0, 8.0);
        app.mesh_queue.clear();
        app.mesh_queued.clear();
        app.mesh_version.clear();
        app.mesh_ready.clear();
        let registry = Arc::new(app.world.registry.clone());
        let mut bases = HashMap::new();
        add(&mut app, MID);
        add(&mut app, EAST);
        submit_all(&mut app);
        assert_eq!(complete(&mut app, &registry, &mut bases), 2);

        app.world.set_block(EDGE, GLOWSTONE);
        app.queue_affected(EDGE);
        assert!(app.world.get_light(HALO).1 > 0);
        app.world.set_block(EDGE, AIR);
        app.queue_affected(EDGE);
        assert_eq!(app.world.get_light(HALO).1, 0);
        app.world.set_block(EDGE, WATER);
        app.queue_affected(EDGE);
        assert_eq!(app.mesh_queue.len(), 2, "três edições: um pedido por chunk");
        assert_eq!(app.mesh_queued, HashSet::from([MID, EAST]));
        submit_all(&mut app);
        assert_eq!(complete(&mut app, &registry, &mut bases), 2);

        app.world.set_block(EDGE, STONE);
        app.queue_affected(EDGE);
        submit_all(&mut app);
        assert_eq!(app.mesh_ready.len(), 2);
        let old_seq = app.mesh_version[&MID];
        let epoch = app.stream_epoch;
        app.player.pos.x += 1024.0;
        app.plan_streaming();
        assert!(!app.streamer.is_active(MID) && !app.streamer.is_active(EAST));
        assert!(!app.mesh_version.contains_key(&MID) && !app.mesh_version.contains_key(&EAST));
        bases.clear();

        app.player.pos = Vec3::new(8.0, 81.0, 8.0);
        add(&mut app, MID);
        assert_eq!(app.stream_epoch, epoch);
        assert!(app.mesh_version[&MID] > old_seq);
        let uploaded = app.upload_ready(&mut FrameBudget::new([false, true, false], STREAM_EST_FLOOR_MS));
        assert_eq!(uploaded, 0, "resultado da residência anterior não pode sair");
        assert!(app.mesh_ready.is_empty());
        submit_all(&mut app);
        assert_eq!(complete(&mut app, &registry, &mut bases), 1);
        println!("MESH_BOUNDARY_APP_OK initial=2 edits=3 coalesced=2 light_restored=1 stale_rejected=2 returned=1");
    }
}
