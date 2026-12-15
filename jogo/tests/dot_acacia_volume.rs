use jogo_voxel::{
    block::{BlockId, ACACIA_LEAVES, ACACIA_LOG, COBBLESTONE},
    chunk::{ChunkPos, SECTION_HEIGHT},
    generation::generate_chunk,
    math::IVec3,
    meshing::{mesh_snapshot_sections, ChunkSnapshot},
    save::{game_from_bytes, game_to_bytes},
    world::World,
};
use std::collections::HashMap;

const SEED: u64 = 10972397103727567392;
const TIPS: [(i32, i32, i32, i32, i32); 5] = [
    (-32, 147, -1435, 1, 0),
    (-306, 139, -1377, -1, 0),
    (-266, 154, -1295, 0, 1),
    (304, 150, -1297, 0, -1),
    (-270, 159, -1286, 0, -1),
];

#[test]
fn ponta_sobe_um_tronco_e_tem_treze_folhas_nas_quatro_costuras() {
    for (n, (x, y, z, dx, dz)) in TIPS.into_iter().enumerate() {
        let tip = ChunkPos::from_world(x, z);
        let root = ChunkPos::from_world(x - 2 * dx, z - 2 * dz);
        if n < 4 {
            assert_ne!(root, tip);
        } else {
            assert_ne!(y / SECTION_HEIGHT, (y + 1) / SECTION_HEIGHT);
        }
        let positions: Vec<_> = (-1..=1)
            .flat_map(|oz| (-1..=1).map(move |ox| tip.offset(ox, oz)))
            .collect();
        let a: HashMap<_, _> = positions
            .iter()
            .map(|&p| (p, generate_chunk(SEED, p)))
            .collect();
        let b: HashMap<_, _> = positions
            .iter()
            .rev()
            .map(|&p| (p, generate_chunk(SEED, p)))
            .collect();
        for p in positions {
            assert_eq!(a[&p].blocks(), b[&p].blocks(), "ordem mudou {p:?}");
        }
        let read = |x: i32, y: i32, z: i32| -> BlockId {
            a[&ChunkPos::from_world(x, z)].get(x.rem_euclid(16), y, z.rem_euclid(16))
        };
        assert_eq!(read(x - 2 * dx, y - 2, z - 2 * dz), ACACIA_LOG);
        assert_eq!(read(x - dx, y - 1, z - dz), ACACIA_LOG);
        assert_eq!(read(x, y, z), ACACIA_LOG);
        assert_eq!(read(x, y + 1, z), ACACIA_LOG);
        assert_eq!(read(x, y + 2, z), ACACIA_LEAVES);
        for oz in -1i32..=1 {
            for ox in -1i32..=1 {
                if ox != 0 || oz != 0 {
                    assert_eq!(
                        read(x + ox, y + 1, z + oz),
                        ACACIA_LEAVES,
                        "{x},{y},{z} offset {ox},{oz}"
                    );
                }
                if ox.abs() + oz.abs() <= 1 {
                    assert_eq!(read(x + ox, y + 2, z + oz), ACACIA_LEAVES);
                }
            }
        }
        if n == 4 {
            let mut world = World::new(SEED);
            world.insert_chunks_batch(a.into_values().collect());
            let snap = ChunkSnapshot::capture_world(world.chunk(tip).unwrap(), &world, Some(SEED));
            let meshes = mesh_snapshot_sections(&snap, &world.registry);
            let visible = |section: usize| {
                meshes[section].vertices.iter().any(|v| {
                    (x as f32 - 1.0..=x as f32 + 2.0).contains(&v.position[0])
                        && (z as f32 - 1.0..=z as f32 + 2.0).contains(&v.position[2])
                        && (y as f32..=y as f32 + 3.0).contains(&v.position[1])
                })
            };
            assert!(visible((y / SECTION_HEIGHT) as usize));
            assert!(visible(((y + 1) / SECTION_HEIGHT) as usize));
        }
    }
}

#[test]
fn chunk_editado_preserva_toda_copa_ao_salvar_e_reabrir() {
    let (x, y, z, _, _) = TIPS[0];
    let p = ChunkPos::from_world(x, z);
    let mut c = generate_chunk(SEED, p);
    c.set(x.rem_euclid(16), y + 1, z.rem_euclid(16), COBBLESTONE);
    c.edited = true;
    let original = c.blocks().to_vec();
    let mut world = World::new(SEED);
    world.insert_chunk(c);
    let old = game_to_bytes(&world, None, &HashMap::new());
    let reopened = game_from_bytes(&old).unwrap();
    assert_eq!(reopened.world.chunk(p).unwrap().blocks(), original);
    assert_eq!(
        reopened.world.get_block(IVec3::new(x, y + 1, z)),
        COBBLESTONE
    );
}
