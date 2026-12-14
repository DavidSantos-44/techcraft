use jogo_voxel::{
    block::{fluid_info, FluidKind, AIR, STONE},
    chunk::ChunkPos,
    fluid::FluidSystem,
    generation::{generate_chunk, generate_chunk_with_river_flow},
    geography::river_at,
    math::IVec3,
    world::World,
};
use std::collections::BTreeSet;

#[test]
fn rio_gerado_reage_a_bloqueio_e_reabertura_de_um_bloco() {
    let seed = 15519864123447623592;
    let obstruction = IVec3::new(-359, 131, -337);
    for sample in 0..5 {
        for (mode, generate, filter, scoped) in [
            (
                "base",
                generate_chunk as fn(u64, ChunkPos) -> _,
                false,
                false,
            ),
            ("candidato", generate_chunk_with_river_flow, false, false),
            (
                "filtro_conjunto",
                generate_chunk_with_river_flow,
                true,
                false,
            ),
            ("filtro_local", generate_chunk_with_river_flow, true, true),
        ] {
            let mut world = World::new(seed);
            let center = ChunkPos::from_world(obstruction.x, obstruction.z);
            for dz in -2..=2 {
                for dx in -2..=2 {
                    world.insert_chunk(generate(seed, center.offset(dx, dz)));
                }
            }
            assert!(matches!(
                fluid_info(world.get_block(obstruction)),
                Some((FluidKind::Water, _, _))
            ));
            let mut system = FluidSystem::new();
            for (label, replacement) in [("bloqueio", STONE), ("reabertura", AIR)] {
                world.set_block(obstruction, replacement);
                system.notify(obstruction);
                let mut edits = 0;
                let mut peak = 0;
                let mut max_ms: f64 = 0.0;
                let mut max_sim: f64 = 0.0;
                let mut max_light: f64 = 0.0;
                let (mut over_total, mut over_sim, mut over_light) = (0, 0, 0);
                let mut expanded = BTreeSet::new();
                let mut ticks = 0;
                for tick in 1..=400 {
                    let (changes, sim, light, _) =
                        system.tick_profiled_scoped(&mut world, 0.05, filter, scoped);
                    let (sim, light) = (sim.as_secs_f64() * 1000.0, light.as_secs_f64() * 1000.0);
                    let total = sim + light;
                    max_sim = max_sim.max(sim);
                    max_light = max_light.max(light);
                    max_ms = max_ms.max(total);
                    let cutoff = 1000.0 / 180.0;
                    if filter && total > cutoff {
                        println!("passo fora do orçamento: ensaio={sample} {label} tick={tick} posições={changes:?} total_ms={total:.3}");
                    }
                    over_total += usize::from(total > cutoff);
                    over_sim += usize::from(sim > cutoff);
                    over_light += usize::from(light > cutoff);
                    ticks = tick;
                    edits += changes.len();
                    peak = peak.max(changes.len());
                    for p in changes {
                        if matches!(
                            fluid_info(world.get_block(p)),
                            Some((FluidKind::Water, _, _))
                        ) && !river_at(seed, p.x, p.z).is_some_and(|i| i.in_channel())
                        {
                            expanded.insert((p.x, p.y, p.z));
                        }
                    }
                    if system.pending() == 0 {
                        break;
                    }
                }
                println!("ensaio={sample} {mode} {label} {obstruction:?} ticks={ticks} edições={edits} pico={peak} fora_do_canal={} fila={} pior_tick_ms={max_ms:.3} sim_max_ms={max_sim:.3} relight_max_ms={max_light:.3} acima_total_sim_rel={over_total}/{over_sim}/{over_light}",expanded.len(),system.pending());
            }
            assert!(matches!(
                fluid_info(world.get_block(obstruction)),
                Some((FluidKind::Water, _, _))
            ));
            assert_eq!(system.pending(), 0);
        }
    }
}

#[test]
fn mudanca_de_nivel_preserva_luz_e_estados() {
    use jogo_voxel::chunk::WORLD_HEIGHT;
    let seed = 15519864123447623592;
    let edit = IVec3::new(-359, 131, -337);
    let center = ChunkPos::from_world(edit.x, edit.z);
    let mut all = World::new(seed);
    let mut filtered = World::new(seed);
    for dz in -2..=2 {
        for dx in -2..=2 {
            let p = center.offset(dx, dz);
            let chunk = generate_chunk_with_river_flow(seed, p);
            all.insert_chunk(chunk.clone());
            filtered.insert_chunk(chunk);
        }
    }
    let mut reference = FluidSystem::new();
    let mut candidate = FluidSystem::new();
    let mut skips = 0;
    for block in [STONE, AIR] {
        all.set_block(edit, block);
        filtered.set_block(edit, block);
        reference.notify(edit);
        candidate.notify(edit);
        for tick in 0..400 {
            let (old, _, _, _) = reference.tick_profiled(&mut all, 0.05, false);
            let (new, _, _, relit) = candidate.tick_profiled(&mut filtered, 0.05, true);
            assert_eq!(old, new, "ordem das edições no tick {tick}");
            assert_eq!(reference.pending(), candidate.pending());
            if !old.is_empty() {
                skips += usize::from(!relit);
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let p = center.offset(dx, dz);
                        let (a, b) = (all.chunk(p).unwrap(), filtered.chunk(p).unwrap());
                        if block == AIR {
                            assert_eq!(a.blocks(), b.blocks());
                        }
                        for y in 0..WORLD_HEIGHT {
                            for z in 0..16 {
                                for x in 0..16 {
                                    assert_eq!(
                                        a.light(x, y, z),
                                        b.light(x, y, z),
                                        "luz em {p:?}/{x},{y},{z}, tick {tick}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
            if reference.pending() == 0 {
                break;
            }
        }
    }
    for a in all.chunks() {
        let b = filtered.chunk(a.pos).unwrap();
        assert_eq!(a.blocks(), b.blocks());
        for y in 0..WORLD_HEIGHT {
            for z in 0..16 {
                for x in 0..16 {
                    assert_eq!(a.light(x, y, z), b.light(x, y, z));
                }
            }
        }
    }
    println!("transições sem custo de relight relevante={skips}");
    assert!(skips > 0);
}

#[test]
fn atualizacao_de_bloqueio_em_tres_outros_trechos() {
    use jogo_voxel::geography::SEA_LEVEL;
    for (seed, cx, cz) in [(7, 10i32, 9i32), (42, 61, 18), (20261212, -4, -1)] {
        let mut world = World::new(seed);
        let cp = ChunkPos::from_world(cx, cz);
        for dz in -2..=2 {
            for dx in -2..=2 {
                world.insert_chunk(generate_chunk_with_river_flow(seed, cp.offset(dx, dz)));
            }
        }
        let mut choice = None;
        for z in (cz - 12)..=(cz + 12) {
            for x in (cx - 12)..=(cx + 12) {
                let Some(river) =
                    river_at(seed, x, z).filter(|r| r.in_channel() && !r.lake && !r.delta)
                else {
                    continue;
                };
                for y in (SEA_LEVEL + 1)..=(river.level.floor() as i32) {
                    let p = IVec3::new(x, y, z);
                    if matches!(
                        fluid_info(world.get_block(p)),
                        Some((FluidKind::Water, 1..=7, false))
                    ) {
                        let key = ((x - cx).abs() + (z - cz).abs(), z, x, y);
                        if choice.is_none_or(|(old, _)| key < old) {
                            choice = Some((key, p));
                        }
                    }
                }
            }
        }
        let (_, edit) = choice.expect("cena precisa de célula de corrente");
        let mut fluid = FluidSystem::new();
        for block in [STONE, AIR] {
            world.set_block(edit, block);
            fluid.notify(edit);
            let (mut maximum, mut count, mut ticks) = (0.0f64, 0usize, 0);
            for t in 1..=600 {
                ticks = t;
                let (edits, sim, light, _) = fluid.tick_profiled(&mut world, 0.05, true);
                count += edits.len();
                maximum = maximum.max((sim + light).as_secs_f64() * 1000.0);
                if fluid.pending() == 0 {
                    break;
                }
            }
            println!("seed={seed} pos={edit:?} bloco={block:?} ticks={ticks} edicoes={count} fila={} pico_ms={maximum:.3}",fluid.pending());
            assert_eq!(fluid.pending(), 0, "sem estabilizar na seed {seed}");
        }
        assert!(
            matches!(
                fluid_info(world.get_block(edit)),
                Some((FluidKind::Water, _, _))
            ),
            "não voltou na seed {seed}"
        );
    }
}

#[test]
fn fase_com_tocha_e_sombra_nao_pula_reiluminacao_necessaria() {
    use jogo_voxel::block::{TORCH, WATER};
    use jogo_voxel::chunk::Chunk;
    let center = ChunkPos::new(0, 0);
    let mut chunk = Chunk::new(center);
    let p = IVec3::new(6, 132, 6);
    for z in 3..=9 {
        for x in 3..=9 {
            chunk.set(x, 131, z, STONE);
            chunk.set(x, 134, z, STONE);
        }
    }
    chunk.set(7, 132, 6, TORCH);
    chunk.set(p.x, p.y, p.z, WATER);
    let mut all = World::new(7);
    let mut filtered = World::new(7);
    all.insert_chunk(chunk.clone());
    filtered.insert_chunk(chunk);
    assert!(all.get_light(p).0 < 15 && all.get_light(p).1 > 0);
    let mut fs = FluidSystem::new();
    let mut other = FluidSystem::new();
    fs.notify(p);
    other.notify(p);
    let mut necessary = 0;
    for _ in 0..100 {
        let (a, _, _, reference) = fs.tick_profiled(&mut all, 0.05, false);
        let (b, _, _, applied) = other.tick_profiled(&mut filtered, 0.05, true);
        assert_eq!(a, b);
        if reference && applied {
            necessary += 1;
        }
        if fs.pending() == 0 {
            break;
        }
    }
    assert!(necessary > 0);
    assert_eq!(
        all.chunk(center).unwrap().blocks(),
        filtered.chunk(center).unwrap().blocks()
    );
    for y in 130..=135 {
        for z in 0..16 {
            for x in 0..16 {
                let p = IVec3::new(x, y, z);
                assert_eq!(all.get_light(p), filtered.get_light(p));
            }
        }
    }
}
