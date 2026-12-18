//! Shared, offline-only checks for aquifer QA fixtures.
use jogo_voxel::{
    block::{is_water, AIR},
    chunk::Chunk,
    fluid::FluidSystem,
    math::IVec3,
    world::World,
};
use std::collections::HashSet;

pub fn stream(seed: u64, mut chunks: Vec<Chunk>, reverse: bool) -> (World, FluidSystem) {
    if reverse {
        chunks.reverse();
    }
    let mut w = World::new(seed);
    let mut fluids = FluidSystem::new();
    for c in chunks {
        let pos = c.pos;
        w.insert_chunks_batch(vec![c]);
        fluids.notify_chunk_border(&w, pos);
        for _ in 0..3 {
            fluids.tick(&mut w, 0.05);
        }
    }
    for _ in 0..300 {
        fluids.tick(&mut w, 0.05);
    }
    (w, fluids)
}

pub fn snapshot(w: &World, chunks: &[Chunk]) -> Vec<jogo_voxel::block::BlockId> {
    chunks
        .iter()
        .flat_map(|c| w.chunk(c.pos).unwrap().blocks().iter().copied())
        .collect()
}

pub fn delta_allowed(
    w: &World,
    chunks: &[Chunk],
    before: &[jogo_voxel::block::BlockId],
    pocket: &HashSet<IVec3>,
) -> bool {
    let mut offset = 0;
    for c in chunks {
        let (x, z) = c.pos.origin();
        let Some(after) = w.chunk(c.pos) else {
            return false;
        };
        for (i, &b) in after.blocks().iter().enumerate() {
            let a = before[offset + i];
            if a == b {
                continue;
            }
            let p = IVec3::new(
                x + (i % 16) as i32,
                (i / 256) as i32,
                z + (i / 16 % 16) as i32,
            );
            if a != AIR || !is_water(b) || !pocket.contains(&p) {
                return false;
            }
        }
        offset += after.blocks().len();
    }
    true
}

pub fn wet_budget_box(survey: &World, shaft: IVec3) -> HashSet<IVec3> {
    let mut pocket = HashSet::new();
    for y in shaft.y - 6..=shaft.y {
        for x in shaft.x - 2..=shaft.x + 2 {
            for z in shaft.z - 2..=shaft.z + 2 {
                let p = IVec3::new(x, y, z);
                if (10..48).contains(&y) && survey.is_resident(p) && survey.get_block(p) == AIR {
                    pocket.insert(p);
                }
            }
        }
    }
    pocket
}
