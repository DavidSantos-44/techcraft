use jogo_voxel::{
    block::{GLOWSTONE, GRASS, STONE, WATER},
    chunk::{Chunk, ChunkPos, WORLD_HEIGHT},
    dimension::Dimension,
    meshing::{mask_is_resident, mesh_snapshot_sections, resident_mask, ChunkSnapshot},
    world::World,
};

#[test]
fn halo_completo_com_agua_tint_luz_e_vizinhos_recarregados() {
    let pos = ChunkPos::new(-12, -7);
    for dim in [Dimension::Overworld, Dimension::Infernal, Dimension::Final] {
        for ocean in [false, true] {
            let mut world = World::new_dimension(17, dim);
            let chunks: Vec<_> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| pos.offset(x, z)))
                .map(|cp| {
                    let mut chunk = Chunk::new(cp);
                    for z in 0..16 {
                        for x in 0..16 {
                            chunk.set(x, 95, z, if ocean { STONE } else { GRASS });
                            if ocean {
                                for y in 96..=117 { chunk.set(x, y, z, WATER); }
                            }
                        }
                    }
                    chunk.set(0, 0, 0, STONE);
                    chunk.set(15, WORLD_HEIGHT - 1, 15, GLOWSTONE);
                    chunk
                }).collect();
            world.insert_chunks_batch(chunks);
            let see = |world: &World| {
                let chunk = world.chunk(pos).unwrap();
                let tint = (dim == Dimension::Overworld).then_some(17);
                let mask = resident_mask(pos, |p| world.chunk(p).is_some());
                let a = ChunkSnapshot::capture_tinted_resident(chunk, |p| world.get_block(p),
                    |p| world.get_light(p), tint, |p| mask_is_resident(mask, pos, p));
                let b = ChunkSnapshot::capture_world(chunk, world, tint);
                assert!(a == b, "snapshot diferente em {dim:?}, ocean={ocean}, mask={mask}");
                assert_eq!(mesh_snapshot_sections(&a, &world.registry),
                    mesh_snapshot_sections(&b, &world.registry));
            };
            see(&world);
            let edge = world.remove_chunk(pos.offset(1, 0)).unwrap();
            let corner = world.remove_chunk(pos.offset(-1, 1)).unwrap();
            see(&world);
            world.insert_chunks_batch(vec![edge, corner]);
            see(&world);
        }
    }
}

/// Rode em release com --ignored --nocapture; unitário de captura, não FPS.
#[test]
#[ignore]
fn mede_tempo_de_captura_terra_oceano_e_fronteira() {
    use std::{hint::black_box, time::Instant};
    let pos = ChunkPos::new(-3, -2);
    for ocean in [false, true] {
        let mut world = World::new(17);
        let mut chunks = Vec::new();
        for z in -1..=1 {
            for x in -1..=1 {
                let mut chunk = Chunk::new(pos.offset(x, z));
                for z in 0..16 {
                    for x in 0..16 {
                        chunk.set(x, 96, z, if ocean { STONE } else { GRASS });
                        if ocean {
                            for y in 97..=117 { chunk.set(x, y, z, WATER); }
                        }
                    }
                }
                chunks.push(chunk);
            }
        }
        world.insert_chunks_batch(chunks);
        for missing in [false, true] {
            if missing {
                world.remove_chunk(pos.offset(1, 0));
                world.remove_chunk(pos.offset(1, -1));
            }
            let mut samples = [Vec::new(), Vec::new()];
            for k in 0..400 {
                let chunk = world.chunk(pos).unwrap();
                for side in [k % 2, (k + 1) % 2] {
                    let t = Instant::now();
                    let v = if side == 0 {
                        let mask = resident_mask(pos, |p| world.chunk(p).is_some());
                        ChunkSnapshot::capture_tinted_resident(chunk, |p| world.get_block(p),
                            |p| world.get_light(p), Some(17), |p| mask_is_resident(mask, pos, p))
                    } else {
                        ChunkSnapshot::capture_world(chunk, &world, Some(17))
                    };
                    let ms = t.elapsed().as_secs_f64() * 1000.;
                    black_box(v);
                    if k >= 16 { samples[side].push(ms); }
                }
            }
            for (i, v) in samples.iter_mut().enumerate() {
                v.sort_by(f64::total_cmp);
                let n = v.len();
                println!("ocean={ocean} missing={missing} {} n={n} P50={:.4} P95={:.4} Max={:.4} ms",
                         ["A","B"][i], v[(n-1)/2], v[(n*95).div_ceil(100)-1], v[n-1]);
            }
        }
    }
}
