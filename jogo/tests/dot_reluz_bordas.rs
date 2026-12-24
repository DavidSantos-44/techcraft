use jogo_voxel::{
    block::{AIR, GLASS, GLOWSTONE, STONE, TORCH, WATER},
    chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    dimension::Dimension,
    math::IVec3,
    world::World,
};
use std::collections::{HashMap, HashSet};

fn snapshot_reference(world: &mut World, positions: &[ChunkPos]) {
    let mut seen = HashSet::new();
    let positions: Vec<_> = positions.iter().copied()
        .filter(|p| world.contains_chunk(*p) && seen.insert(*p)).collect();
    let drafts: HashMap<_, _> = positions.iter().map(|&p| {
        (p, world.relight_chunk_phase1(p, &seen).unwrap())
    }).collect();
    for pos in positions {
        world.relight_chunk_phase2(pos, &drafts);
    }
}

fn assert_light(actual: &World, reference: &World) {
    for a in actual.chunks() {
        let b = reference.chunk(a.pos).unwrap();
        for y in 0..WORLD_HEIGHT {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    assert_eq!(a.light(x, y, z), b.light(x, y, z),
                        "chunk {:?}, célula ({x}, {y}, {z})", a.pos);
                }
            }
        }
    }
}

#[test]
fn fases_sincronas_iguais_ao_rascunho_inteiro() {
    let p = ChunkPos::new(-3, -2);
    let group = [p, p.offset(1,0),p.offset(-1,0),p.offset(0,1),p.offset(0,-1)];
    let external = p.offset(1,1);
    let (ox, oz) = p.origin();
    let origin = IVec3::new(ox, 0, oz);
    let edits = [
        (IVec3::new(15,36,3), GLOWSTONE),
        (IVec3::new(0,254,13), TORCH),
        (IVec3::new(12,86,15), GLOWSTONE),
        (IVec3::new(6,1,0), GLOWSTONE),
        (IVec3::new(16,37,3), WATER),
        (IVec3::new(-1,254,14), GLASS),
        (IVec3::new(12,87,16), STONE),
        (IVec3::new(16,34,16), GLOWSTONE),
    ];
    for dim in [Dimension::Overworld, Dimension::Infernal, Dimension::Final] {
        let setup = || {
            let mut w = World::new_dimension(123, dim);
            w.insert_chunks_batch(group.into_iter().chain([external]).map(Chunk::new).collect());
            for (local, block) in edits { w.set_block_quiet(origin + local, block); }
            w.relight_chunk(external);
            w
        };
        let mut actual = setup();
        let mut reference = setup();
        let positions = [group[1], group[3], p, group[4], group[2], group[3], p.offset(-3,-4)];
        actual.relight_positions(&positions);
        snapshot_reference(&mut reference, &positions);
        assert_light(&actual, &reference);
        let adjacent = origin + IVec3::new(16,36,3);
        assert_eq!(actual.get_light(adjacent).1, 14);
        for world in [&mut actual, &mut reference] {
            for (local, _) in edits.into_iter().take(4) { world.set_block_quiet(origin + local, AIR); }
        }
        let mut reverse = positions;
        reverse.reverse();
        actual.relight_positions(&reverse);
        snapshot_reference(&mut reference, &reverse);
        assert_light(&actual, &reference);
        assert_eq!(actual.get_light(adjacent).1, 0);
    }
}

#[test]
fn costura_com_teto_irregular_abertura_e_duas_luzes() {
    let positions = [ChunkPos::new(-1,1),ChunkPos::new(0,1),ChunkPos::new(0,2),ChunkPos::new(-1,2)];
    let setup = || {
        let mut w = World::new(456);
        w.insert_chunks_batch(positions.into_iter().map(Chunk::new).collect());
        for x in -16..16 {
            for z in 16..48 {
                if (x * x + z * 31) % 23 > 1 {
                    w.set_block_quiet(IVec3::new(x, 105 + (z % 3), z), STONE);
                }
                w.set_block_quiet(IVec3::new(x, 96, z), STONE);
                if ((x + z) % 9i32).abs() < 2 {
                    w.set_block_quiet(IVec3::new(x, 102, z), WATER);
                }
            }
        }
        w.set_block_quiet(IVec3::new(-1,104,31), GLOWSTONE);
        w.set_block_quiet(IVec3::new(0,99,32), TORCH);
        w
    };
    let mut actual = setup();
    let mut reference = setup();
    for edit in [
        None,
        Some((IVec3::new(-1,104,31), AIR)),
        Some((IVec3::new(0,106,31), AIR)),
        Some((IVec3::new(0,99,32), STONE)),
    ] {
        if let Some((pos, block)) = edit {
            actual.set_block_quiet(pos, block);
            reference.set_block_quiet(pos, block);
        }
        actual.relight_positions(&positions);
        snapshot_reference(&mut reference, &positions);
        assert_light(&actual, &reference);
    }
}
