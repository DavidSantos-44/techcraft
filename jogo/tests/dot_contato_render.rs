use jogo_voxel::{
    block::{BlockRegistry, AIR, LANTERN, LANTERN_HANGING},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::IVec3,
    meshing::{mesh_chunk_with_models, Mesh},
    texture::{generate_atlas, tile_mip, TILE_IRON_BLOCK, TILE_LANTERN},
    village::village_plan,
};

fn alpha(m: &Mesh, atlas: &[u8], p: IVec3, vy: f32, lod: u32) -> u8 {
    m.vertices
        .chunks_exact(4)
        .filter(|quad| {
            let a = quad[0];
            (a.tile == u32::from(TILE_LANTERN) || a.tile == u32::from(TILE_IRON_BLOCK))
                && a.normal[2] > 0.9
                && quad.iter().all(|q| {
                    q.position[0] > p.x as f32
                        && q.position[0] < p.x as f32 + 1.0
                        && q.position[2] > p.z as f32
                        && q.position[2] < p.z as f32 + 1.0
                        && q.position[1] >= p.y as f32
                        && q.position[1] <= p.y as f32 + 1.0
                })
        })
        .map(|quad| {
            let (lo, hi) = quad
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), q| {
                    (lo.min(q.position[1]), hi.max(q.position[1]))
                });
            if !(lo..=hi).contains(&vy) || hi == lo {
                return 0;
            }
            let (u0, u1) = quad
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), q| {
                    (lo.min(q.uv[0]), hi.max(q.uv[0]))
                });
            let at_y = |y| quad.iter().find(|q| q.position[1] == y).unwrap().uv[1];
            let uv = [
                (u0 + u1) * 0.5,
                at_y(lo) + (vy - lo) / (hi - lo) * (at_y(hi) - at_y(lo)),
            ];
            let (side, pixels) = tile_mip(atlas, quad[0].tile as u16, lod);
            let ix = ((uv[0] * side as f32) as u32).min(side - 1);
            let iy = ((uv[1] * side as f32) as u32).min(side - 1);
            pixels[(4 * (iy * side + ix) + 3) as usize]
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn praca_lanternas_e_poco_encostam_com_alpha_visivel() {
    let seed = 20261212;
    let center = village_plan(seed, (0, 0)).unwrap().center;
    assert_eq!(center, IVec3::new(53, 146, 75));
    let atlas = generate_atlas();
    let registry = BlockRegistry::new();
    let mut checked = 0;
    for (x, z, kind) in [
        (48, 70, LANTERN),
        (48, 80, LANTERN),
        (58, 70, LANTERN),
        (58, 80, LANTERN),
        (53, 75, LANTERN_HANGING),
    ] {
        let cp = ChunkPos::from_world(x, z);
        let c = generate_chunk(seed, cp);
        let y = (center.y + 2..=center.y + 5)
            .find(|&y| c.get(x.rem_euclid(16), y, z.rem_euclid(16)) == kind)
            .unwrap();
        let mesh = mesh_chunk_with_models(&c, &registry, |_| AIR, |_| (15, 0), None);
        let point = IVec3::new(x, y, z);
        let mounting = if kind == LANTERN {
            y as f32 + 0.06
        } else {
            y as f32 + 0.94
        };
        let contact: Vec<_> = (0..=3)
            .map(|mip| alpha(&mesh, &atlas, point, mounting, mip))
            .collect();
        eprintln!("{point:?} alpha mips 0..3: {contact:?}");
        checked += 1;
        assert!(contact.iter().all(|&a| a >= 128), "{point:?}: {contact:?}");
    }
    assert_eq!(checked, 5);
}

#[test]
fn quina_de_escadas_iguais_nao_some_na_face_desnivelada() {
    use jogo_voxel::{
        block::{facing_offset, stairs_block},
        chunk::Chunk,
    };
    let registry = BlockRegistry::new();
    for facing in 0..4 {
        let mut c = Chunk::new(ChunkPos::new(0, 0));
        let (dx, dz) = facing_offset(facing);
        let id = stairs_block(false, facing);
        c.set(8, 30, 8, id);
        c.set(8 + dx, 30, 8 + dz, id);
        let mesh = mesh_chunk_with_models(&c, &registry, |_| AIR, |_| (15, 0), None);
        let (axis, plane) = if dx != 0 {
            (0, 8.0 + (dx > 0) as u8 as f32)
        } else {
            (2, 8.0 + (dz > 0) as u8 as f32)
        };
        let visible = mesh
            .vertices
            .chunks_exact(4)
            .filter(|q| {
                q[0].normal == [dx as f32, 0., dz as f32]
                    && q.iter()
                        .all(|v| v.position[axis] == plane && (30.5..=31.).contains(&v.position[1]))
            })
            .count();
        eprintln!("facing={facing}; face_alta={visible}");
        assert_eq!(visible, 1);
    }
}

#[test]
fn lanterna_bakeada_nao_recebe_colar_de_fallback() {
    use jogo_voxel::{chunk::Chunk, vanilla_data::parse_json, vanilla_model::bake_models};
    let registry = BlockRegistry::new();
    // Cubo original da fixture, apenas uma face; não contém asset real.
    let states = std::collections::HashMap::from([(
        "lantern".into(),
        parse_json(br#"{"variants":{"hanging=false":{"model":"block/mock_lamp"}}}"#).unwrap(),
    )]);
    let defs=std::collections::HashMap::from([("block/mock_lamp".into(),
        parse_json(br##"{"textures":{"a":"block/lantern"},"elements":[{"from":[5,0,5],"to":[11,9,11],"faces":{"south":{"texture":"#a"}}}]}"##).unwrap())]);
    let model = bake_models(&states, &defs, 1024);
    assert!(model.has_model(LANTERN), "{:?}", model.fallback_reasons);
    let mut c = Chunk::new(ChunkPos::new(0, 0));
    c.set(5, 8, 5, LANTERN);
    let mesh = mesh_chunk_with_models(&c, &registry, |_| AIR, |_| (15, 0), Some(&model));
    assert_eq!(mesh.quad_count(), 1);
    assert!(mesh
        .vertices
        .iter()
        .all(|v| v.tile == u32::from(TILE_LANTERN)));
    assert!(mesh.vertices.iter().any(|v| v.position[1] == 8.0));
}
