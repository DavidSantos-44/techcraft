use super::*;
use std::{hint::black_box, time::Instant};

fn debug_frames() -> Vec<Vec<String>> {
    (0..420)
        .map(|i| {
            vec![
                format!(
                    "FPS {} FRAME {:.2}MS PIOR {:.1}MS",
                    175 + i % 11,
                    5.5 + i as f32 / 3200.,
                    9. + (i % 12) as f32 / 10.
                ),
                format!(
                    "CHUNKS 169 CARREGADOS {} PENDENTES {} DESENHADOS",
                    i % 9,
                    26 + i % 51
                ),
                format!("SEÇÕES 391/2704 QUADS {}", 166309 + i * 2),
                format!("MESH FILA {} EM VOO {} LUZ FLUIDO FILA 0", i % 17, i % 3),
                format!(
                    "CPU UPD 0.08 STR {:.2} HUD 2.96 DRW 2.85 MS",
                    (i % 25) as f32 / 20.
                ),
                format!(
                    "POS X {:.1} Y 78.4 Z -247.6 CHUNK 21 -16",
                    336.6 + i as f32 / 9.
                ),
                "BIOMA TAIGA NEVADA T0.27 U0.31 SEED 10972397103727567392".into(),
                "PRESET BONITO RAIO 6 SOMBRA 1280 HORA 0.19".into(),
                "VILA X 560 Z -686 DIST 492".into(),
                "CLIMA LIMPO 3C VENTO 3.0 NEBLINA 0.00".into(),
            ]
        })
        .collect()
}

#[test]
fn f3_runs_preserva_todos_os_vertices_e_sombras() {
    let mut frames = debug_frames();
    frames.insert(
        0,
        vec![
            (' '..='~').collect(),
            "áàâãéêíóôõúç Ç Á È . ! Δ 🧊".into(),
            "".into(),
        ],
    );
    frames.push(Vec::new());
    let mut old_cache = DebugOverlayCache::default();
    let mut new_cache = DebugOverlayCache::default();
    let mut old = Vec::new();
    let mut new = Vec::new();
    for (i, lines) in frames.iter().chain(frames.iter()).enumerate() {
        let aspect = [16. / 9., 4. / 3., 0.08, 2.5][i / 23 % 4];
        old.clear();
        new.clear();
        old_cache.append_inner::<false>(&mut old, aspect, lines);
        new_cache.append(&mut new, aspect, lines);
        assert_eq!(old.len(), new.len(), "quadro {i}");
        for (j, (a, b)) in old.iter().zip(&new).enumerate() {
            assert_eq!(
                a.position.map(f32::to_bits),
                b.position.map(f32::to_bits),
                "quadro {i}, posição {j}"
            );
            assert_eq!(
                a.color.map(f32::to_bits),
                b.color.map(f32::to_bits),
                "quadro {i}, cor {j}"
            );
        }
        if i % 41 == 0 {
            old_cache.clear();
            new_cache.clear();
        }
    }
}

#[test]
#[ignore = "mede só CPU de geometria no F3; não representa FPS"]
fn f3_runs_ab_cache_linhas_mutaveis() {
    let frames = debug_frames();
    let mut a = DebugOverlayCache::default();
    let mut b = DebugOverlayCache::default();
    let mut before = Vec::new();
    let mut after = Vec::new();
    for line in &frames[..60] {
        before.clear();
        after.clear();
        a.append_inner::<false>(&mut before, 16. / 9., line);
        b.append(&mut after, 16. / 9., line);
    }
    let mut old_ns = Vec::new();
    let mut new_ns = Vec::new();
    for round in 0..15 {
        for (i, line) in frames.iter().enumerate() {
            before.clear();
            after.clear();
            let mut old = || {
                let start = Instant::now();
                a.append_inner::<false>(&mut before, 16. / 9., black_box(line));
                black_box(&before);
                old_ns.push(start.elapsed().as_nanos());
            };
            let mut new = || {
                let start = Instant::now();
                b.append(&mut after, 16. / 9., black_box(line));
                black_box(&after);
                new_ns.push(start.elapsed().as_nanos());
            };
            if (round + i) % 2 == 0 {
                old();
                new();
            } else {
                new();
                old();
            }
        }
    }
    old_ns.sort_unstable();
    new_ns.sort_unstable();
    let n = old_ns.len();
    println!(
        "F3 CPU A/B {n}/{n}: P50 {} → {} ns; P95 {} → {} ns; {} vértices",
        old_ns[n / 2],
        new_ns[n / 2],
        old_ns[n * 95 / 100],
        new_ns[n * 95 / 100],
        after.len()
    );
}
