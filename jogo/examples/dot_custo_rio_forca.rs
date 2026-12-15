use jogo_voxel::{
    block::WATER,
    chunk::{ChunkPos, WORLD_HEIGHT},
    fluid::flow_push,
    generation::{generate_chunk, SEA_LEVEL},
    math::Vec3,
    world::World,
};
use std::{hint::black_box, time::Instant};
fn main() {
    let seed = 10972397103727567392;
    let cp = ChunkPos::from_world(-3592, -753);
    let mut world = World::new(seed);
    let ps = (0..25)
        .map(|i| cp.offset(i % 5 - 2, i / 5 - 2))
        .collect::<Vec<_>>();
    world.insert_chunks_batch(ps.iter().map(|&p| generate_chunk(seed, p)).collect());
    let mut wet = Vec::new();
    for p in ps {
        let c = world.chunk(p).unwrap();
        let (ox, oz) = p.origin();
        for z in 0..16 {
            for x in 0..16 {
                for y in SEA_LEVEL + 1..WORLD_HEIGHT {
                    if c.river_surface_current(x, y, z) > 0 && c.get(x, y, z) == WATER {
                        wet.push(Vec3::new(
                            (ox + x) as f32 + 0.5,
                            y as f32 + 0.1,
                            (oz + z) as f32 + 0.5,
                        ));
                    }
                }
            }
        }
    }
    let air = wet
        .iter()
        .map(|p| Vec3::new(p.x, 245.1, p.z))
        .collect::<Vec<_>>();
    for (tag, sites) in [("ar", air), ("rio", wet)] {
        let mut times = Vec::new();
        for i in 0..64 {
            let now = Instant::now();
            for j in 0..8192 {
                black_box(flow_push(
                    black_box(&world),
                    black_box(sites[(i + j) % sites.len()]),
                ));
            }
            if i >= 4 {
                times.push(now.elapsed().as_nanos() as f64 / 8192.0);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{tag}: {} pontos, {} chamadas, P50 {:.2} ns, P95 {:.2} ns",
            sites.len(),
            60 * 8192,
            times[29],
            times[56]
        );
    }
}
