use jogo_voxel::{
    block::{BlockId, AIR, GLASS, STONE, STONE_SLAB_BOTTOM, TORCH, WATER},
    chunk::{Chunk, ChunkPos, WORLD_HEIGHT},
    dimension::Dimension,
    generation::generate_chunk,
    math::IVec3,
    world::World,
};

fn reference(world: &World, x: i32, z: i32) -> i32 {
    for y in (0..WORLD_HEIGHT).rev() {
        if world.is_solid(IVec3::new(x, y, z)) {
            return y;
        }
    }
    -1
}

fn populated() -> World {
    let mut world = World::new(61);
    let chunks = (-2..=1)
        .flat_map(|z| (-1..=2).map(move |x| generate_chunk(61, ChunkPos::new(x, z))))
        .collect();
    world.insert_chunks_batch(chunks);
    world
}

#[test]
fn altura_igual_ao_acesso_antigo_em_terreno_real_e_chunks_ausentes() {
    let world = populated();
    for z in -34..34 {
        for x in -18..50 {
            assert_eq!(
                world.surface_height(x, z),
                reference(&world, x, z),
                "{x},{z}"
            );
        }
    }
}

#[test]
fn altura_distingue_solido_de_opaco_e_nao_fica_velha_em_edicao() {
    for dimension in Dimension::ALL {
        let mut world = World::new_dimension(7, dimension);
        let p = |y| IVec3::new(-16, y, -1);
        assert_eq!(world.surface_height(-16, -1), -1);
        world.insert_chunk(Chunk::new(ChunkPos::from_world(-16, -1)));
        assert_eq!(world.surface_height(-16, -1), -1);
        for (y, block) in [
            (0, STONE),
            (31, GLASS),
            (32, STONE_SLAB_BOTTOM),
            (191, TORCH),
            (224, WATER),
            (253, BlockId(u16::MAX)),
            (255, GLASS),
            (255, AIR),
            (32, AIR),
            (31, AIR),
            (0, AIR),
        ] {
            world.set_block_quiet(p(y), block);
            assert_eq!(world.surface_height(-16, -1), reference(&world, -16, -1));
            assert_eq!(world.surface_height(-15, -1), -1);
        }
        let key = ChunkPos::from_world(-16, -1);
        world.set_block_quiet(p(255), STONE);
        let chunk = world.remove_chunk(key).unwrap();
        assert_eq!(world.surface_height(-16, -1), -1);
        world.insert_chunk(chunk);
        assert_eq!(world.surface_height(-16, -1), 255);
    }
}

#[test]
#[ignore = "benchmark local da consulta CPU; não mede FPS"]
fn mede_altura_superficie_mesmas_colunas() {
    use std::{hint::black_box, time::Instant};
    let world = populated();
    // Batches mix resident and missing columns near actual chunk boundaries.
    let cols: Vec<_> = (-34..34)
        .flat_map(|z| (-18..50).map(move |x| (x, z)))
        .collect();
    let mut old_ns = Vec::new();
    let mut new_ns = Vec::new();
    let run = |read: fn(&World, i32, i32) -> i32| {
        let started = Instant::now();
        let mut sum = 0;
        for &(x, z) in black_box(&cols) {
            sum += black_box(read(black_box(&world), x, z));
        }
        (started.elapsed().as_nanos(), sum)
    };
    let (_, warm) = run(reference);
    assert_eq!(run(World::surface_height).1, warm);
    for i in 0..24 {
        let (a, b) = if i % 2 == 0 {
            (run(reference), run(World::surface_height))
        } else {
            let b = run(World::surface_height);
            (run(reference), b)
        };
        assert_eq!(a.1, b.1);
        old_ns.push(a.0);
        new_ns.push(b.0);
    }
    old_ns.sort_unstable();
    new_ns.sort_unstable();
    println!(
        "{} lotes com {} colunas, P50 antigo {} ns, novo {} ns; P95 antigo {} ns, novo {} ns",
        old_ns.len(),
        cols.len(),
        old_ns[12],
        new_ns[12],
        old_ns[22],
        new_ns[22]
    );
}
