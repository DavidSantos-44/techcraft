use jogo_voxel::{
    block::WATER,
    chunk::{ChunkPos, WORLD_HEIGHT},
    fluid::flow_push,
    generation::{generate_chunk, SEA_LEVEL},
    math::Vec3,
    world::World,
};
fn sonda(seed: u64, x0: i32, z0: i32) {
    let mut w = World::new(seed);
    let root = ChunkPos::from_world(x0, z0);
    let pos = (0..25)
        .map(|i| root.offset(i % 5 - 2, i / 5 - 2))
        .collect::<Vec<_>>();
    w.insert_chunks_batch(pos.iter().map(|&p| generate_chunk(seed, p)).collect());
    let (mut plano, mut parados, mut opostos, mut positivos) = (0, 0, 0, 0);
    for p in pos {
        let c = w.chunk(p).unwrap();
        let (ox, oz) = p.origin();
        for z in 0..16 {
            for x in 0..16 {
                for y in SEA_LEVEL + 1..WORLD_HEIGHT {
                    let code = c.river_surface_current(x, y, z);
                    if code == 0 || c.get(x, y, z) != WATER {
                        continue;
                    }
                    let a = (code - 1) as f32 * std::f32::consts::FRAC_PI_4;
                    let (sin, cos) = a.sin_cos();
                    let impulse = flow_push(
                        &w,
                        Vec3::new((ox + x) as f32 + 0.5, y as f32 + 0.1, (oz + z) as f32 + 0.5),
                    );
                    let dot = impulse.x * cos + impulse.z * sin;
                    plano += 1;
                    if impulse.length() < 1e-5 {
                        parados += 1;
                    } else if dot < -1e-4 {
                        opostos += 1;
                    } else if dot > 1e-4 {
                        positivos += 1;
                    }
                }
            }
        }
    }
    println!("Células naturais de topo sem queda: {plano}; paradas={parados}; força a montante={opostos}; força a jusante={positivos}; forças laterais={}",plano-parados-opostos-positivos);
    println!("seed {seed}, janela {x0}/{z0}");
}

fn main() {
    for (s, x, z) in [
        (10972397103727567392_u64, 352, -216),
        (10972397103727567392, -3592, -753),
        (0, -436, -272),
        (7, -127, 111),
        (10972397103727567392, 379, -231),
    ] {
        sonda(s, x, z);
    }
}
