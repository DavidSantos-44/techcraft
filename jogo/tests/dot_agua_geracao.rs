use jogo_voxel::{
    block::{fluid_info, FluidKind},
    chunk::{ChunkPos, WORLD_HEIGHT},
    generation::{generate_chunk, generate_chunk_with_river_flow},
    geography::{river_at, rivers_near, SEA_LEVEL},
};
use std::time::Instant;

#[test]
fn compara_rio_gerado_sem_alterar_agua_fixa() {
    let mut scenes = vec![(15519864123447623592, -359i32, -333i32)];
    for seed in [7, 42, 20261212] {
        let all = rivers_near(seed, 0, 0);
        let p = all
            .iter()
            .flat_map(|r| &r.points)
            .filter(|p| (SEA_LEVEL as f32 + 4.0..=175.0).contains(&p.level))
            .min_by(|a, b| (a.x * a.x + a.z * a.z).total_cmp(&(b.x * b.x + b.z * b.z)))
            .unwrap();
        scenes.push((seed, p.x.floor() as i32, p.z.floor() as i32));
    }
    let mut worst: f64 = 0.0;
    let mut failures = vec![];
    for (seed, cx, cz) in scenes {
        let (mut axis, mut kept, mut lateral, mut falls, mut lost, mut protected, mut changed) =
            (0, 0, 0, 0, 0, 0, 0);
        let mut times = vec![];
        for iz in (cz - 12).div_euclid(16)..=(cz + 12).div_euclid(16) {
            for ix in (cx - 12).div_euclid(16)..=(cx + 12).div_euclid(16) {
                let p = ChunkPos::new(ix, iz);
                let t = Instant::now();
                let old = generate_chunk(seed, p);
                let baseline = t.elapsed().as_secs_f64() * 1000.0;
                let t = Instant::now();
                let new = generate_chunk_with_river_flow(seed, p);
                let elapsed = t.elapsed().as_secs_f64() * 1000.0;
                times.push((baseline, elapsed));
                worst = worst.max(elapsed - baseline);
                for z in 0..16 {
                    for x in 0..16 {
                        let (wx, wz) = (ix * 16 + x, iz * 16 + z);
                        let info = river_at(seed, wx, wz);
                        let is_channel =
                            info.is_some_and(|r| r.in_channel() && !r.lake && !r.delta);
                        let mut before = None;
                        let mut after = None;
                        for y in 0..WORLD_HEIGHT {
                            let (a, b) = (old.get(x, y, z), new.get(x, y, z));
                            let water =
                                |id| fluid_info(id).filter(|(k, _, _)| *k == FluidKind::Water);
                            if !is_channel || y <= SEA_LEVEL {
                                protected += usize::from(water(a).is_some());
                                changed += usize::from(water(a) != water(b));
                            } else if let Some((_, _, true)) = water(b) {
                                falls += 1;
                            }
                            if let Some(w) = water(a) {
                                before = Some((y, w));
                            }
                            if let Some(w) = water(b) {
                                after = Some((y, w));
                            }
                        }
                        if !is_channel || (wx - cx).abs() > 12 || (wz - cz).abs() > 12 {
                            continue;
                        }
                        if info.unwrap().distance <= 1.0 && before.is_some() {
                            axis += 1;
                            kept += usize::from(after.is_some());
                        }
                        lost += usize::from(before.is_some() && after.is_none());
                        lateral += usize::from(
                            after.is_some_and(|(y, (_, l, f))| y > SEA_LEVEL && l > 0 && !f),
                        );
                    }
                }
            }
        }
        println!("seed={seed} centro=({cx},{cz}) eixo={kept}/{axis} lateral={lateral} quedas={falls} colunas_perdidas={lost} agua_protegida={protected} alterada={changed} ms_base/candidato={times:?}");
        if axis == 0 || kept != axis || changed != 0 || lateral == 0 {
            failures.push(seed);
        }
    }
    println!("maior delta pareado, VM, ms={worst:.3}");
    assert!(
        failures.is_empty(),
        "candidato não aprovado nas seeds {failures:?}"
    );
}

#[test]
fn encadeamento_da_agua_depois_do_teto_do_gerador() {
    use std::collections::BTreeMap;
    for (seed, cx, cz) in [
        (15519864123447623592, -359i32, -333i32),
        (7, 10, 9),
        (42, 61, 18),
        (20261212, -4, -1),
    ] {
        let mut chunks = BTreeMap::new();
        for iz in (cz - 13).div_euclid(16)..=(cz + 13).div_euclid(16) {
            for ix in (cx - 13).div_euclid(16)..=(cx + 13).div_euclid(16) {
                chunks.insert(
                    (ix, iz),
                    generate_chunk_with_river_flow(seed, ChunkPos::new(ix, iz)),
                );
            }
        }
        let fluid = |x: i32, y, z: i32| {
            let c = chunks.get(&(x.div_euclid(16), z.div_euclid(16)))?;
            fluid_info(c.get(x.rem_euclid(16), y, z.rem_euclid(16)))
                .filter(|(kind, _, _)| *kind == FluidKind::Water)
        };
        let mut fed = 0;
        let mut orphans = Vec::new();
        for z in cz - 12..=cz + 12 {
            for x in cx - 12..=cx + 12 {
                if !river_at(seed, x, z)
                    .is_some_and(|info| info.in_channel() && !info.lake && !info.delta)
                {
                    continue;
                }
                for y in SEA_LEVEL + 1..WORLD_HEIGHT - 1 {
                    let Some((_, level, falling)) = fluid(x, y, z) else {
                        continue;
                    };
                    if level == 0 {
                        continue;
                    }
                    let has_input = if falling {
                        fluid(x, y + 1, z).is_some()
                    } else {
                        [(-1, 0), (1, 0), (0, -1), (0, 1)]
                            .into_iter()
                            .any(|(dx, dz)| {
                                fluid(x + dx, y, z + dz).is_some_and(|(_, n, f)| {
                                    if f {
                                        level == 1
                                    } else {
                                        n + 1 <= level
                                    }
                                })
                            })
                    };
                    if has_input {
                        fed += 1;
                    } else {
                        orphans.push((x, y, z, level, falling));
                    }
                }
            }
        }
        println!(
            "seed={seed} alimentados={fed} órfãos={} amostra={:?}",
            orphans.len(),
            &orphans[..orphans.len().min(8)]
        );
        assert!(fed > 0, "ensaio sem corrente na seed {seed}");
        assert!(
            orphans.is_empty(),
            "corrente sem alimentação na seed {seed}"
        );
    }
}
