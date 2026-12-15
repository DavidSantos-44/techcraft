use jogo_voxel::frame_trace::{FrameStages, FrameTrace, MeasuredFrame, LIMIT_180_MS, TRACE_FRAMES};

#[test]
fn atribui_intervalo_ao_frame_que_gerou_os_custos() {
    let mut t = FrameTrace::new(9);
    let a = FrameStages {
        stream: 2.3,
        debug: false,
        world_epoch: 8,
        ..Default::default()
    };
    let b = FrameStages {
        stream: 0.1,
        debug: true,
        ..a
    };
    t.observe(15., Some(a));
    t.observe(6.2, Some(b));
    t.observe(4.1, Some(b));
    t.observe(325., None);
    t.observe(
        123.,
        Some(FrameStages {
            world_epoch: 9,
            ..b
        }),
    );
    t.observe(248., Some(a));
    assert_eq!(t.rows().len(), 2);
    assert_eq!(t.rows()[0].frame_ms, 6.2);
    assert_eq!(t.rows()[0].stage.stream, 2.3);
    assert!(!t.rows()[0].stage.debug);
    assert_eq!(t.rows()[1].frame_ms, 4.1);
    assert!(t.rows()[1].stage.debug);
}

#[test]
fn percentis_e_contagem_preservam_picos_reais() {
    let mut t = FrameTrace::new(100);
    let f = Some(FrameStages::default());
    t.observe(0., f);
    t.observe(f32::NAN, f);
    for i in 1..=100 {
        t.observe(i as f32, f);
    }
    t.observe(8000., f);
    assert!(t.is_full());
    let x = t.totals(|_| true).unwrap();
    assert_eq!(
        (x.count, x.p50, x.p95, x.p99, x.max, x.above_180_budget),
        (100, 50., 95., 99., 100., 95)
    );
    assert!(t.totals(|_| false).is_none());
    let mut exact = FrameTrace::new(2);
    exact.observe(0., f);
    exact.observe(LIMIT_180_MS, f);
    exact.observe(1200., f);
    let x = exact.totals(|_| true).unwrap();
    assert_eq!(x.max, 1200.);
    assert_eq!(x.above_180_budget, 1);
    assert!(TRACE_FRAMES * std::mem::size_of::<MeasuredFrame>() <= 600_000);
}

#[test]
fn gravacao_tem_cabecalho_e_nao_sobrescreve_coleta() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let dir = std::env::temp_dir().join(format!(
        "techcraft-frames-test-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut t = FrameTrace::new(10);
    let f = Some(FrameStages {
        preset: 1,
        debug: true,
        world_epoch: 4,
        ..Default::default()
    });
    t.observe(0., f);
    t.observe(5.2, f);
    t.write_csv(&dir, stamp).unwrap();
    let csv = std::fs::read_to_string(dir.join(format!("techcraft-frames-{stamp}.csv"))).unwrap();
    let txt =
        std::fs::read_to_string(dir.join(format!("techcraft-frames-{stamp}-resumo.txt"))).unwrap();
    assert!(csv.starts_with("frame_ms,update_ms,stream_ms"));
    assert_eq!(csv.lines().count(), 2);
    assert!(txt.contains("Bonito F3 ligado: 1 amostras"));
    assert_eq!(
        t.write_csv(&dir, stamp).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cache_da_camera_preserva_coluna_e_seed() {
    let mut c=jogo_voxel::perf::ViewBiomeCache::default();
    for seed in [0,10972397103727567392] {
        for x in -23..=23 {let z=-231+x%5;
            let want=jogo_voxel::biome::biome_at(seed,x,z);
            for _ in 0..6 {
                assert_eq!(c.query(seed,x,z),want);
            }
        }
    }
    for seed in [1,2,1] {
        assert_eq!(c.query(seed,-1,-1),jogo_voxel::biome::biome_at(seed,-1,-1));
    }
}
