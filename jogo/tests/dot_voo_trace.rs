#[path = "support/flight_replay_trace.rs"]
mod flight;
use flight::*;
use jogo_voxel::{math::Vec3, perf::GraphicsPreset};

fn settings() -> Settings {
    Settings {
        preset: GraphicsPreset::Bonito,
        radius: 6,
        shadow_resolution: 1280,
        viewport: (1280, 720),
    }
}

#[test]
fn voo_trace_rota_depende_do_tempo_e_cabe_sobre_o_terreno() {
    let start = pose(0);
    let end = pose(TOTAL_MS);
    assert_eq!(end.position - start.position, Vec3::new(352.0, 0.0, 288.0));
    assert_eq!(pose(u32::MAX), end);
    // Check terrain below the route, not only at its two endpoints.
    let mut chunks = std::collections::HashMap::new();
    for t in (0..=TOTAL_MS).step_by(40) {
        let pos = pose(t).position;
        let h = jogo_voxel::generation::terrain_height(
            SEED,
            pos.x.floor() as i32,
            pos.z.floor() as i32,
        );
        assert!(pos.y - h as f32 > 28.0, "terreno alto em {t}ms");
        let (x, z) = (pos.x.floor() as i32, pos.z.floor() as i32);
        let p = jogo_voxel::chunk::ChunkPos::from_world(x, z);
        let c = chunks
            .entry(p)
            .or_insert_with(|| jogo_voxel::generation::generate_chunk(SEED, p));
        let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
        let y = pos.y as i32;
        assert!(
            (y - 3..=y + 3).all(|i| c.get(lx, i, lz).is_air()),
            "voo obstruído em {t}ms"
        );
    }
    for boundary in (LEG_MS..TOTAL_MS).step_by(LEG_MS as usize) {
        assert!((pose(boundary).position - pose(boundary - 1).position).length() < 0.03);
        assert!((pose(boundary + 1).position - pose(boundary).position).length() < 0.03);
    }
}

#[test]
fn voo_trace_rejeita_mundo_qualidade_e_rota_incompleta() {
    assert!(matches!(
        Trace::start(SEED, "mundo pessoal", settings()),
        Err(Invalid::WrongWorld)
    ));
    assert!(matches!(
        Trace::start(SEED + 1, WORLD, settings()),
        Err(Invalid::WrongWorld)
    ));
    let bad = Settings {
        shadow_resolution: 0,
        ..settings()
    };
    assert!(matches!(
        Trace::start(SEED, WORLD, bad),
        Err(Invalid::Settings)
    ));
    let mut t = Trace::start(SEED, WORLD, settings()).unwrap();
    let sample = Sample {
        frame_ms: 5.0,
        stream_ms: 1.5,
    };
    assert!(matches!(t.record(0, bad, sample), Err(Invalid::Settings)));
    assert!(matches!(
        t.record(
            0,
            settings(),
            Sample {
                frame_ms: f32::NAN,
                ..sample
            }
        ),
        Err(Invalid::Cost)
    ));
    t.record(0, settings(), sample).unwrap();
    assert!(matches!(
        t.record(0, settings(), sample),
        Err(Invalid::Progress)
    ));
    t.record(TOTAL_MS, settings(), sample).unwrap();
    assert!(matches!(t.finish(), Err(Invalid::Incomplete)));
}

#[test]
fn voo_trace_calcula_p95_p99_e_quadros_acima_do_alvo() {
    let mut t = Trace::start(SEED, WORLD, settings()).unwrap();
    let mut over = 0;
    let mut n = 0;
    for ms in (0..=TOTAL_MS).step_by(10) {
        n += 1;
        let cost = if n % 100 == 0 {
            9.0
        } else if n % 10 == 0 {
            6.0
        } else {
            5.0
        };
        over += usize::from(cost > 1000.0 / 180.0);
        t.record(
            ms,
            settings(),
            Sample {
                frame_ms: cost,
                stream_ms: 2.0,
            },
        )
        .unwrap();
    }
    let report = t.finish().unwrap();
    assert_eq!(report.samples, n);
    assert_eq!(report.frames_above_180_budget, over);
    assert_eq!(report.frame_p50_p95_p99_max, [5.0, 6.0, 6.0, 9.0]);
    assert_eq!(report.stream_p50_p95_p99_max, [2.0; 4]);
}
