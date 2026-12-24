//! A/B de CPU da geometria F3, sem formatação, upload ou GPU no cronômetro.
use jogo_voxel::hud::{append_debug_overlay, DebugOverlayCache, HudVertex};
use jogo_voxel::perf::{DebugInfo, GraphicsPreset};
use std::{hint::black_box, time::Instant};

fn measure(frames: &[Vec<String>], cached: bool) -> f64 {
    let mut vertices: Vec<HudVertex> = Vec::with_capacity(65_536);
    let mut cache = DebugOverlayCache::default();
    if cached {
        cache.append(&mut vertices, 16.0 / 9.0, &frames[0]);
    }
    let start = Instant::now();
    for lines in frames {
        vertices.clear();
        if cached {
            cache.append(&mut vertices, 16.0 / 9.0, black_box(lines));
        } else {
            append_debug_overlay(&mut vertices, 16.0 / 9.0, black_box(lines));
        }
        black_box(&vertices);
    }
    start.elapsed().as_secs_f64() * 1e6 / frames.len() as f64
}

fn main() {
    let inputs: Vec<_> = (0..240).map(|i| DebugInfo {
        fps: 158.0 + ((i / 4) % 20) as f32,
        frame_ms: 6.3 - (i % 8) as f32 * 0.05,
        worst_frame_ms: 10.3,
        chunks_loaded: 169,
        chunks_drawn: 66 + (i / 60) % 3,
        sections_drawn: 391,
        sections_total: 2704,
        shadow_sections: if i % 7 == 0 { 326 } else { 0 },
        shadow_quads: if i % 7 == 0 { 96109 } else { 0 },
        quads_drawn: 166309,
        cpu_update_ms: 0.08 + (i % 3) as f32 * 0.02,
        cpu_hud_ms: 1.72 + (i % 3) as f32 * 0.03,
        cpu_draw_ms: 2.85 - (i % 7) as f32 * 0.01,
        position: [336.6 + i as f32 * 0.027, 142.4, -247.6],
        chunk: [21, -16],
        biome: "TAIGA NEVADA T0.27 U0.31".into(),
        seed: 10972397103727567392,
        preset: GraphicsPreset::Bonito,
        radius: 6,
        shadow_resolution: 1280,
        time_of_day: 0.19 + i as f32 / 10000.0,
        village: "VILA X 560 Z -686 DIST 492".into(),
        endgame: "FORTALEZA NORDESTE DIST 549 X 843 Z -460 Y -18".into(),
        weather: "CLIMA LIMPO 3C VENTO 3.0 NEBLINA 0.00".into(),
        structure: "NAVIO NAUFRAGADO X 553 Z -64 DIST 218".into(),
        ecossistema: "ECO OFF (TECHCRAFT_ECOSSISTEMA=1 LIGA)".into(),
        entity_vertices: 2952,
        hud_vertices: 54006,
        ..DebugInfo::default()
    }.lines()).collect();

    let mut cache = DebugOverlayCache::default();
    let mut a = Vec::new();
    let mut b = Vec::new();
    for lines in &inputs {
        a.clear();
        b.clear();
        append_debug_overlay(&mut a, 16.0 / 9.0, lines);
        cache.append(&mut b, 16.0 / 9.0, lines);
        assert_eq!(a, b);
    }

    let mut times = [Vec::new(), Vec::new()];
    for r in 0..13 {
        for j in [r % 2, 1 - r % 2] {
            times[j].push(measure(&inputs, j == 1));
        }
    }
    for t in &mut times {
        t.sort_by(f64::total_cmp);
    }
    println!("{} frames conferidos, {} vértices no último; mediana de 13 blocos: {:.2} -> {:.2} us/frame",
        inputs.len(), a.len(), times[0][6], times[1][6]);
}
