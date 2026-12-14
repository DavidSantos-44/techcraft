use jogo_voxel::{
    block::{fluid_block, fluid_info, BlockRegistry, FluidKind, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos, WORLD_MIN_Y},
    math::IVec3,
    meshing::{mesh_chunk, mesh_chunk_tinted},
    texture::TILE_WATER,
    world::World,
};
use std::collections::BTreeMap;
#[test]
fn sonda_cena_15519864123447623592() {
    let seed = 15519864123447623592;
    let mut w = World::new(seed);
    w.generate_area(ChunkPos::new(-23, -21), 1);
    let center = (-359, -333);
    let mut grid = BTreeMap::new();
    let mut types = [0usize; 3];
    let mut yspan = (i32::MAX, i32::MIN);
    for x in center.0 - 12..=center.0 + 12 {
        for z in center.1 - 12..=center.1 + 12 {
            let mut top = None;
            for y in (120..=185).rev() {
                let p = IVec3::new(x, y, z);
                if let Some((FluidKind::Water, l, fall)) = fluid_info(w.get_block(p)) {
                    top = Some((y, l, fall));
                    types[if fall { 2 } else { usize::from(l > 0) }] += 1;
                    yspan.0 = yspan.0.min(y);
                    yspan.1 = yspan.1.max(y);
                    break;
                }
            }
            grid.insert((x, z), top);
        }
    }
    let mut jumps = [0usize; 4];
    let mut air = 0;
    let mut sides_all = [0usize; 10];
    let mut tops_all = [0usize; 10];
    let mut sides_scene = [0usize; 10];
    let mut tops_scene = [0usize; 10];
    let mut slopes = 0;
    for (&(x, z), &cell) in &grid {
        if let Some((y, _, _)) = cell {
            for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                if let Some(other) = grid.get(&(x + dx, z + dz)) {
                    if let Some((ny, _, _)) = other {
                        if y > *ny {
                            jumps[((y - *ny).min(3)) as usize] += 1;
                        }
                    } else if w.get_block(IVec3::new(x + dx, y, z + dz)) == AIR {
                        air += 1;
                    }
                }
            }
        }
    }
    let reg = BlockRegistry::new();
    let mut bytes = 0usize;
    let mut quads = 0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            let cp = ChunkPos::new(-23 + dx, -21 + dz);
            let m = mesh_chunk_tinted(
                w.chunk(cp).unwrap(),
                &reg,
                |p| w.get_block(p),
                |p| w.get_light(p),
                seed,
            );
            quads += m.quad_count();
            bytes += (m.vertices.len() + m.transparent_vertices.len())
                * std::mem::size_of::<jogo_voxel::meshing::Vertex>()
                + 4 * (m.indices.len() + m.transparent_indices.len());
            for q in m.transparent_vertices.chunks_exact(4) {
                if q[0].tile & 65535 != TILE_WATER as u32 {
                    continue;
                }
                let d = (q[0].tile >> 16) as usize;
                let x = q.iter().map(|v| v.position[0]).sum::<f32>() * 0.25;
                let z = q.iter().map(|v| v.position[2]).sum::<f32>() * 0.25;
                let scene =
                    (x - center.0 as f32).abs() <= 12.5 && (z - center.1 as f32).abs() <= 12.5;
                if q[0].normal[1] > 0.05 {
                    tops_all[d] += 1;
                    if scene {
                        tops_scene[d] += 1;
                        if q.iter().any(|v| v.position[1] != q[0].position[1]) {
                            slopes += 1;
                        }
                    }
                } else if q[0].normal[1].abs() < 0.05 {
                    sides_all[d] += 1;
                    if scene {
                        sides_scene[d] += 1;
                    }
                }
            }
        }
    }
    println!("CENA fonte/corrente/queda={types:?} y_display={:?} saltos_por_dx={jumps:?} vizinho_seco_ar={air} top={tops_scene:?} side={sides_scene:?} inclinados={slopes} top_all={tops_all:?} side_all={sides_all:?} quads={quads} bytes={bytes}",[yspan.0+WORLD_MIN_Y,yspan.1+WORLD_MIN_Y]);
    assert_eq!(
        types,
        [194, 0, 99],
        "esse teste da geometria não pode aprovar mudando os voxels"
    );
    assert!(
        sides_scene.iter().sum::<usize>() <= 80,
        "voltaram os painéis no recorte"
    );
    assert!(slopes >= 100);
    assert!(
        sides_scene[9] >= 60,
        "faces conectadas da cascata precisam escorrer"
    );
    assert!(
        (1..=3).contains(&sides_scene[0]),
        "conservar lados secos parados sem repetir os painéis parados da cascata"
    );
}
#[test]
fn sonda_leque_de_niveis() {
    let mut c = Chunk::new(ChunkPos::new(0, 0));
    for z in 1..15 {
        for x in 1..15 {
            c.set(x, 100, z, STONE);
        }
    }
    c.set(7, 101, 7, WATER);
    for z in 1i32..15 {
        for x in 1i32..15 {
            let d = (x - 7).abs() + (z - 7).abs();
            if d > 0 && d <= 7 {
                c.set(x, 101, z, fluid_block(FluidKind::Water, d as u8, false));
            }
        }
    }
    let reg = BlockRegistry::new();
    let m = mesh_chunk(&c, &reg, |_| AIR, |_| (15, 0));
    let mut dirs = [0usize; 10];
    let mut slopes = 0;
    let mut ys = vec![];
    for q in m.transparent_vertices.chunks_exact(4) {
        if q[0].tile & 65535 != TILE_WATER as u32 || q[0].normal[1] <= 0.05 {
            continue;
        }
        let dir = (q[0].tile >> 16) as usize;
        dirs[dir] += 1;
        if (1..=8).contains(&dir) {
            let (dx, dz) = [
                (1., 0.),
                (1., 1.),
                (0., 1.),
                (-1., 1.),
                (-1., 0.),
                (-1., -1.),
                (0., -1.),
                (1., -1.),
            ][dir - 1];
            let x = q.iter().map(|v| v.position[0]).sum::<f32>() * 0.25 - 7.5;
            let z = q.iter().map(|v| v.position[2]).sum::<f32>() * 0.25 - 7.5;
            assert!(
                x * dx + z * dz > 0.,
                "a água recua em ({x}, {z}) sentido {dir}"
            );
        }
        slopes += usize::from(q.iter().any(|v| v.position[1] != q[0].position[1]));
        ys.extend(q.iter().map(|v| v.position[1]));
    }
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    println!("LEQUE dirs={dirs:?} inclinações={slopes} alturas={ys:?}");
    assert!(slopes > 0);
    for dir in 1..=8 {
        assert!(dirs[dir] > 0, "sentido {dir} ausente do leque");
    }
    assert_eq!(
        [dirs[0], dirs[9]],
        [1, 0],
        "só a fonte central do leque fica sem direção"
    );
}
#[test]
fn descida_unitaria_casa_na_fronteira_e_preserva_queda_alta() {
    use jogo_voxel::meshing::{mesh_snapshot, ChunkSnapshot};
    let r = BlockRegistry::new();
    let make = |hi: i32| {
        let at = move |p: IVec3| {
            let y = if p.x < 0 { hi } else { 101 };
            if !(-2..=1).contains(&p.x) || !(4..=8).contains(&p.z) {
                return AIR;
            }
            if p.y == y {
                WATER
            } else if p.y == y - 1 {
                STONE
            } else {
                AIR
            }
        };
        let mesh = |cx| {
            let mut c = Chunk::new(ChunkPos::new(cx, 0));
            for lx in 0..16 {
                for z in 4..=8 {
                    for y in 100..=hi {
                        c.set(lx, y, z, at(IVec3::new(cx * 16 + lx, y, z)));
                    }
                }
            }
            mesh_snapshot(&ChunkSnapshot::capture(&c, at, |_| (15, 0)), &r)
        };
        (mesh(-1), mesh(0))
    };
    let (a, b) = make(102);
    let tops_at = |m: &jogo_voxel::meshing::Mesh| {
        let mut t: Vec<_> = m
            .transparent_vertices
            .iter()
            .filter(|v| {
                v.tile & 65535 == TILE_WATER as u32
                    && v.normal[1] > 0.05
                    && v.position[0] == 0.0
                    && v.position[2] >= 4.0
                    && v.position[2] <= 9.0
            })
            .map(|v| v.position[1].to_bits())
            .collect();
        t.sort_unstable();
        t.dedup();
        t
    };
    assert_eq!(tops_at(&a), vec![102f32.to_bits()]);
    assert_eq!(tops_at(&a), tops_at(&b));
    let riser = |m: &jogo_voxel::meshing::Mesh| {
        m.transparent_vertices.chunks_exact(4).any(|q| {
            q[0].tile & 65535 == TILE_WATER as u32
                && q[0].normal[0] > 0.99
                && q.iter().all(|v| v.position[0] == 0.0)
        })
    };
    assert!(
        !riser(&a),
        "sobrou parede na descida unitária entre superfícies molhadas"
    );
    let (c, _) = make(105);
    assert!(
        riser(&c),
        "uma queda real de quatro blocos não deve virar rampa"
    );
}

#[test]
fn vertical_anima_queda_ligada_mas_nao_margem_ou_agua_atras_de_pedra() {
    let reg = BlockRegistry::new();
    let side_codes = |level: i32, blocked: bool| {
        let mut ch = Chunk::new(ChunkPos::new(0, 0));
        ch.set(4, 105, 5, WATER);
        ch.set(4, 104, 5, STONE);
        if level != 0 {
            ch.set(5, level, 5, WATER);
        }
        if blocked {
            ch.set(5, 104, 5, STONE);
        }
        let m = mesh_chunk(&ch, &reg, |_| AIR, |_| (15, 0));
        m.transparent_vertices
            .chunks_exact(4)
            .filter(|q| {
                q[0].tile & 65535 == TILE_WATER as u32
                    && q[0].normal[0] > 0.99
                    && q.iter()
                        .all(|p| p.position[0] == 5.0 && p.position[1] >= 105.0)
            })
            .map(|q| q[0].tile >> 16)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        side_codes(0, false),
        vec![0],
        "margem seca de lago não deve escorrer"
    );
    assert_eq!(
        side_codes(102, false),
        vec![9],
        "água realmente conectada abaixo"
    );
    assert_eq!(
        side_codes(102, true),
        vec![0],
        "pedra corta a trajetória de descida"
    );
}
