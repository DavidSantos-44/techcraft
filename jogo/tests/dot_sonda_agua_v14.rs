use jogo_voxel::{
    block::{fluid_block, fluid_info, BlockRegistry, FluidKind, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    generation::generate_chunk,
    meshing::mesh_chunk,
    texture::TILE_WATER,
    world::World,
};
#[test]
fn caracteriza_v14() {
    let (x, z) = (-436i32, -272i32);
    let cp = ChunkPos::from_world(x, z);
    let mut world = World::new(0);
    let mut counts = [0usize; 3];
    for dz in -1..=1 {
        for dx in -1..=1 {
            let ch = generate_chunk(0, ChunkPos::new(cp.x + dx, cp.z + dz));
            for lz in 0..16 {
                for lx in 0..16 {
                    for y in 0..255 {
                        if let Some((FluidKind::Water, level, fall)) = fluid_info(ch.get(lx, y, lz))
                        {
                            if ch.get(lx, y + 1, lz) == AIR {
                                counts[if fall {
                                    2
                                } else if level == 0 {
                                    0
                                } else {
                                    1
                                }] += 1;
                            }
                        }
                    }
                }
            }
            world.insert_chunk(ch);
        }
    }
    let mut fluid = FluidSystem::new();
    let mut changes = 0;
    for _ in 0..100 {
        changes += fluid.tick(&mut world, 0.05).len();
    }
    println!("rio seed=0 centro={x},{z}, 9 chunks: superficies fonte/corrente/queda={counts:?} mudancas_5s={changes}");
    assert!(counts[0] > 0);
    let registry = BlockRegistry::new();
    for (name, id) in [
        ("fonte", WATER),
        ("nivel7", fluid_block(FluidKind::Water, 7, false)),
    ] {
        let mut ch = Chunk::new(ChunkPos::new(0, 0));
        ch.set(5, 100, 5, STONE);
        ch.set(5, 101, 5, id);
        let mesh = mesh_chunk(&ch, &registry, |_| AIR, |_| (15, 0));
        let top: Vec<_> = mesh
            .transparent_vertices
            .iter()
            .filter(|v| (v.tile & 65535) == TILE_WATER as u32 && v.normal[1] > 0.9)
            .map(|v| v.position[1])
            .collect();
        assert_eq!(top.len(), 4);
        println!("topo {name} alturas={top:?}");
    }
}

#[test]
fn fronteira_negativa_sem_fenda_e_inclinacao_para_jusante() {
    use jogo_voxel::math::IVec3;
    let water = |level| fluid_block(FluidKind::Water, level, false);
    let a = ChunkPos::new(-1, 0);
    let b = ChunkPos::new(0, 0);
    let mut esquerda = Chunk::new(a);
    let mut direita = Chunk::new(b);
    // O mesmo fluxo pode ser visto pelos dois chunks com halo.
    let get = |p: IVec3| {
        if p.z != 5 {
            return AIR;
        }
        match (p.x, p.y) {
            (-2..=1, 100) => STONE,
            (-2, 101) => WATER,
            (-1, 101) => water(2),
            (0, 101) => water(5),
            (1, 101) => water(7),
            _ => AIR,
        }
    };
    for x in -2i32..=1 {
        for y in 100..=101 {
            let chunk = if x < 0 { &mut esquerda } else { &mut direita };
            chunk.set(x.rem_euclid(16), y, 5, get(IVec3::new(x, y, 5)));
        }
    }
    let reg = BlockRegistry::new();
    let m1 = mesh_chunk(&esquerda, &reg, get, |_| (15, 0));
    let m2 = mesh_chunk(&direita, &reg, get, |_| (15, 0));
    let topo = |m: &jogo_voxel::meshing::Mesh, x: f32| {
        let mut y: Vec<_> = m
            .transparent_vertices
            .iter()
            .filter(|v| (v.tile & 65535) == TILE_WATER as u32 && v.position[0] == x && v.normal[1] > 0.5)
            .map(|v| v.position[1].to_bits())
            .collect();
        y.sort_unstable();
        y.dedup();
        y
    };
    let junction = topo(&m1, 0.0);
    assert_eq!(junction.len(), 1);
    assert_eq!(junction, topo(&m2, 0.0), "costura divergente em X=0");
    assert_eq!(
        topo(&m1, -1.0),
        vec![102.0f32.to_bits()],
        "greedy e água corrente desencontraram"
    );
    assert!(f32::from_bits(junction[0]) < 102.0 && f32::from_bits(junction[0]) > 101.0);
    for mesh in [&m1, &m2] {
        assert!(mesh
            .transparent_vertices
            .iter()
            .any(|v| (v.tile & 65535) == TILE_WATER as u32 && v.normal[1] > 0.5 && v.normal[0] > 0.05));
        assert!(!mesh
            .transparent_vertices
            .iter()
            .any(|v| (v.tile & 65535) == TILE_WATER as u32
                && v.position[0] == 0.0
                && v.normal[0].abs() > 0.99));
    }
    println!(
        "costura x=0: altura={:.6}, sem face lateral interna",
        f32::from_bits(junction[0])
    );
}

#[test]
fn rio_gerado_embute_corrente_sem_acordar_simulacao() {
    use jogo_voxel::chunk::CHUNK_SIZE;
    use jogo_voxel::math::IVec3;
    use jogo_voxel::meshing::mesh_chunk_tinted;
    let cp = ChunkPos::from_world(-436, -272);
    let mut world = World::new(0);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = ChunkPos::new(cp.x + dx, cp.z + dz);
            world.insert_chunk(generate_chunk(0, p));
        }
    }
    let reg = BlockRegistry::new();
    let get = |p: IVec3| world.get_block(p);
    let mut river = 0;
    let mut drops = 0;
    let mut all = 0;
    let mut bytes = 0;
    let mut times = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = ChunkPos::new(cp.x + dx, cp.z + dz);
            let chunk = world.chunk(p).unwrap();
            assert_eq!(CHUNK_SIZE, 16);
            let t = std::time::Instant::now();
            let m = mesh_chunk_tinted(chunk, &reg, get, |_| (15, 0), 0);
            times.push(t.elapsed());
            all += m.quad_count();
            bytes += (m.vertices.len() + m.transparent_vertices.len())
                * std::mem::size_of::<jogo_voxel::meshing::Vertex>()
                + (m.indices.len() + m.transparent_indices.len()) * 4;
            for q in m.transparent_vertices.chunks_exact(4) {
                if q[0].tile & 65535 != TILE_WATER as u32 {
                    continue;
                }
                let dir = q[0].tile >> 16;
                if (1..=8).contains(&dir) && q[0].normal[1] > 0.9 {
                    river += 1;
                }
                if dir == 9 && q[0].normal[1].abs() < 0.1 {
                    drops += 1;
                }
            }
        }
    }
    times.sort_unstable();
    println!("direcao_quads rio={river} queda={drops} total_quads={all} mesh_payload={bytes} meshing_mediana={:?} pior={:?}",times[4],times[8]);
    assert!(river > 0 && drops > 0);
}
