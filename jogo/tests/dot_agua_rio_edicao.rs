use jogo_voxel::{
    block::{fluid_info, FluidKind, AIR, STONE},
    chunk::ChunkPos,
    fluid::FluidSystem,
    generation::{generate_chunk, generate_chunk_with_river_flow},
    geography::river_at,
    math::IVec3,
    world::World,
};
use std::{collections::BTreeSet, time::Instant};

#[test]
fn rio_gerado_reage_a_bloqueio_e_reabertura_de_um_bloco() {
    let seed = 15519864123447623592;
    let obstruction = IVec3::new(-359, 131, -337);
    for (mode, generate) in [
        ("base", generate_chunk as fn(u64, ChunkPos) -> _),
        ("candidato", generate_chunk_with_river_flow),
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
            let mut expanded = BTreeSet::new();
            let mut ticks = 0;
            for tick in 1..=400 {
                let t = Instant::now();
                let changes = system.tick(&mut world, 0.05);
                max_ms = max_ms.max(t.elapsed().as_secs_f64() * 1000.0);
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
            println!("{mode} {label} {obstruction:?} ticks={ticks} edições={edits} pico={peak} fora_do_canal={} fila={} pior_tick_ms={max_ms:.3}",expanded.len(),system.pending());
        }
        assert!(matches!(
            fluid_info(world.get_block(obstruction)),
            Some((FluidKind::Water, _, _))
        ));
        assert_eq!(system.pending(), 0);
    }
}
