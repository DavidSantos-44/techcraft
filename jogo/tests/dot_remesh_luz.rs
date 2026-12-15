use jogo_voxel::{
    block::{LAVA, OBSIDIAN, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    math::IVec3,
    world::World,
};
use std::collections::HashSet;
const NS: [(i32, i32); 5] = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
#[test]
fn agua_lava_canto_mantem_aviso_apos_cancelar_lote() {
    let mut w = World::new(17);
    let mut f = FluidSystem::new();
    let cps = [
        ChunkPos::new(0, 0),
        ChunkPos::new(1, 0),
        ChunkPos::new(0, 1),
        ChunkPos::new(1, 1),
    ];
    let lava = IVec3::new(15, 41, 15);
    let water = IVec3::new(14, 41, 15);
    let diagonal = IVec3::new(16, 41, 16);
    let mut batch = vec![];
    for p in cps {
        let mut c = Chunk::new(p);
        for x in 0..16 {
            for z in 0..16 {
                c.set(x, 40, z, STONE);
            }
        }
        if p == cps[0] {
            c.set(15, 41, 15, LAVA);
        }
        batch.push(c);
    }
    w.insert_chunks_batch(batch);
    w.set_block(water, WATER);
    w.relight_positions(&cps);
    w.relight_chunk(cps[3]);
    assert_eq!(w.get_light(diagonal).1, 13);
    let mut seen = HashSet::new();
    let mut interrupted = false;
    f.notify(water);
    f.notify(lava);
    for tick in 0..120 {
        let _ = f.tick(&mut w, 0.05);
        if f.light_backlog() == 0 {
            continue;
        }
        let before = w.get_light(diagonal).1;
        seen.extend(f.process_light_units_for_mesh(&mut w, Some(cps[0]), 1));
        if !interrupted
            && tick > 0
            && before > 0
            && w.get_light(diagonal).1 == 0
            && f.light_backlog() > 0
        {
            w.set_block(IVec3::new(10, 48, 10), STONE);
            interrupted = true;
        }
    }
    assert_eq!(w.get_block(lava), OBSIDIAN);
    assert_eq!(w.get_light(diagonal).1, 0);
    assert_eq!(f.light_backlog(), 0);
    assert!(interrupted);
    assert!(seen
        .into_iter()
        .flat_map(|p| NS.map(move |(x, z)| p.offset(x, z)))
        .any(|p| p == cps[3]));
    println!("canto água/lava cancelado após publicar 13→0: notificação diagonal preservada");
}
