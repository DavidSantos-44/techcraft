use jogo_voxel::{
    block::{AIR, GLOWSTONE, STONE},
    chunk::ChunkPos,
    dimension::Dimension,
    light::face_brightness,
    math::IVec3,
    meshing::{mesh_snapshot_sections, ChunkSnapshot},
    world::World,
};
use std::collections::{HashMap, HashSet};

#[test]
fn descartar_rascunho_preserva_luz_e_meshing_noturnos() {
    for dimension in [Dimension::Overworld, Dimension::Infernal] {
        let mut w = World::new_dimension(17, dimension);
        for x in 0..32 {
            for z in 0..16 {
                w.set_block_quiet(IVec3::new(x, 40, z), STONE);
            }
        }
        let lamp = IVec3::new(15, 41, 8);
        let adjacent = lamp + IVec3::new(1, 0, 0);
        w.set_block(lamp, GLOWSTONE);
        let positions = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
        let group = HashSet::from(positions);
        let snapshot = |w: &World, p| ChunkSnapshot::capture_world(w.chunk(p).unwrap(), w, None);
        let before = positions.map(|p| (snapshot(&w, p), w.chunk(p).unwrap().dirty));
        let mut draft = HashMap::new();
        for p in positions {
            draft.insert(p, w.relight_chunk_phase1(p, &group).unwrap());
        }
        assert!(w
            .relight_chunk_phase1(ChunkPos::new(2, 0), &group)
            .is_none());
        assert_eq!(w.get_light(adjacent).1, 14);
        let (sky, block) = w.get_light(adjacent);
        assert!(face_brightness(sky, block, 0.0)[0] > 0.5);
        for ((old, dirty), p) in before.into_iter().zip(positions) {
            let new = snapshot(&w, p);
            assert!(old == new);
            assert_eq!(
                mesh_snapshot_sections(&old, &w.registry),
                mesh_snapshot_sections(&new, &w.registry)
            );
            assert_eq!(w.chunk(p).unwrap().dirty, dirty);
        }
        drop(draft);
        w.set_block(lamp, AIR);
        assert_eq!(w.get_light(adjacent).1, 0);
        let (sky, block) = w.get_light(adjacent);
        assert!(face_brightness(sky, block, 0.0)[0] < 0.1);
    }
}
