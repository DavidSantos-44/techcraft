use jogo_voxel::perf::{CpuStages, DebugInfo};

#[test]
fn tempos_de_hud_entidades_e_cena_nao_se_misturam() {
    let mut stages = CpuStages::default();
    let sample = CpuStages {
        update_ms: 1.0,
        stream_ms: 2.0,
        hud_ms: 3.0,
        entities_ms: 4.0,
        scene_ms: 5.0,
        draw_ms: 6.0,
    };
    stages.record(sample);
    for (measured, expected) in [
        (stages.update_ms, 0.08),
        (stages.stream_ms, 0.16),
        (stages.hud_ms, 0.24),
        (stages.entities_ms, 0.32),
        (stages.scene_ms, 0.40),
        (stages.draw_ms, 0.48),
        (stages.total_ms(), 1.68),
    ] {
        assert!((measured - expected).abs() < 0.0001);
    }
    stages.record(CpuStages {
        update_ms: f32::NAN,
        stream_ms: f32::INFINITY,
        hud_ms: -1.0,
        entities_ms: f32::NAN,
        scene_ms: f32::INFINITY,
        draw_ms: -1.0,
    });
    assert!((stages.total_ms() - 1.68).abs() < 0.0001);
}

#[test]
fn leitura_f3_separa_hud_de_entidades_e_cena() {
    let info = DebugInfo {
        cpu_hud_ms: 0.24,
        cpu_entities_ms: 0.32,
        cpu_scene_ms: 0.40,
        ..Default::default()
    };
    let lines = info.lines();
    assert!(lines.iter().any(|line| line.contains("HUD 0.24 DRW")));
    assert!(lines.iter().any(|line| line == "CPU ENT 0.32 CENA 0.40 MS"));
}
