use jogo_voxel::biome::climate_at_height;
use jogo_voxel::block::{is_water, AIR, STONE, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos, WORLD_HEIGHT};
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::geography::{river_at, SEA_LEVEL};

#[test]
fn corrente_vem_do_canal_e_nao_e_transferida_ao_balde() {
    let (mut marked, mut cold_marked) = (0, 0);
    let mut examples = Vec::new();
    for (seed, bx, bz) in [(0, -436, -272), (10972397103727567392_u64, -3592, -753)] {
        let base = ChunkPos::from_world(bx, bz);
        for dz in -2..=2 {
            for dx in -2..=2 {
                let mut chunk = generate_chunk(seed, base.offset(dx, dz));
                let (ox, oz) = chunk.pos.origin();
                for z in 0..16 {
                    for x in 0..16 {
                        for y in SEA_LEVEL + 1..WORLD_HEIGHT {
                            let dir = chunk.river_surface_current(x, y, z);
                            if dir == 0 {
                                continue;
                            }
                            assert!((1..=8).contains(&dir) && is_water(chunk.get(x, y, z)));
                            assert!(river_at(seed, ox + x, oz + z)
                                .unwrap()
                                .current_direction()
                                .is_some());
                            assert_eq!(chunk.river_surface_current(x, y - 1, z), 0);
                            marked += 1;
                            if climate_at_height(seed, ox + x, oz + z, y).temperature < 0.28 {
                                cold_marked += 1;
                                if examples.len() < 3 {
                                    examples.push((seed, ox + x, y, oz + z));
                                }
                            }
                            let side_y = WORLD_HEIGHT - 1;
                            let old = chunk.get(x, side_y, z);
                            chunk.set(x, side_y, z, STONE);
                            assert_eq!(chunk.river_surface_current(x, y, z), dir);
                            chunk.set(x, side_y, z, old);
                            chunk.set(x, y, z, AIR);
                            chunk.set(x, y, z, WATER);
                            assert_eq!(chunk.river_surface_current(x, y, z), 0);
                        }
                    }
                }
            }
        }
    }
    eprintln!("{marked} colunas marcadas; {cold_marked} frias; exemplos {examples:?}");
    assert!(marked > 0 && cold_marked > 0);
}

#[test]
fn agua_parada_sem_marca() {
    let mut c = Chunk::new(ChunkPos::from_world(0, 0));
    c.set(0, SEA_LEVEL, 0, WATER);
    assert_eq!(c.river_surface_current(0, SEA_LEVEL, 0), 0);
}

#[test]
fn rio_frio_emite_corrente_na_malha_do_streaming() {
    use jogo_voxel::meshing::{mesh_snapshot_sections, ChunkSnapshot};
    use jogo_voxel::world::World;
    let seed = 10972397103727567392;
    let pos = ChunkPos::from_world(-3592, -753);
    let positions = (0..9)
        .map(|i| pos.offset(i % 3 - 1, i / 3 - 1))
        .collect::<Vec<_>>();
    let mut world = World::new(seed);
    world.insert_chunks_batch(
        positions
            .into_iter()
            .map(|pos| generate_chunk(seed, pos))
            .collect(),
    );
    let chunk = world.chunk(pos).unwrap();
    let snap = ChunkSnapshot::capture_tinted(
        chunk,
        |p| world.get_block(p),
        |p| world.get_light(p),
        Some(seed),
    );
    let fast = ChunkSnapshot::capture_world(chunk, &world, Some(seed));
    assert!(
        snap == fast,
        "captura rápida e legada divergem nos metadados"
    );
    let meshes = mesh_snapshot_sections(&snap, &world.registry);
    assert_eq!(meshes, mesh_snapshot_sections(&fast, &world.registry));
    let mut moving = 0;
    for mesh in &meshes {
        for face in mesh.transparent_vertices.chunks_exact(4) {
            let code = (face[0].tile >> 16) & 15;
            if code == 0 {
                continue;
            }
            assert_eq!(face[0].tile & 65535, 11);
            assert!(face.iter().all(|v| ((v.tile >> 16) & 15) == code));
            if code <= 8 {
                moving += 1;
            }
        }
        assert!(mesh.vertices.iter().all(|v| (v.tile >> 16) == 0));
    }
    eprintln!("rio frio: {moving} quads de superfície com corrente");
    assert!(moving > 0);
}

#[test]
fn metadado_de_rio_sobrevive_a_save_e_balde_na_mesma_celula_nao_herda() {
    use jogo_voxel::{
        math::IVec3,
        save::{world_from_bytes, world_to_bytes},
        world::World,
    };
    let pos = ChunkPos::from_world(-3592, -753);
    let mut world = World::new(10972397103727567392);
    let chunk = generate_chunk(world.seed, pos);
    let mut samples = Vec::new();
    for z in 0..16 {
        for x in 0..16 {
            for y in SEA_LEVEL + 1..WORLD_HEIGHT {
                let d = chunk.river_surface_current(x, y, z);
                if d != 0 {
                    samples.push((x, y, z, d));
                }
            }
        }
    }
    assert!(samples.len() > 1);
    let (ox, oz) = pos.origin();
    world.insert_chunk(chunk);
    let (x, y, z, _) = samples.remove(0);
    let p = IVec3::new(ox + x, y, oz + z);
    world.set_block(p, AIR);
    world.set_block(p, WATER);
    let data = world_to_bytes(&world);
    assert_eq!(data, world_to_bytes(&world), "save não determinístico");
    let again = world_from_bytes(&data).unwrap();
    let restored = again.chunk(pos).unwrap();
    assert_eq!(restored.river_surface_current(x, y, z), 0);
    for (x, y, z, code) in samples {
        assert_eq!(restored.river_surface_current(x, y, z), code);
    }
    assert_eq!(restored.blocks(), world.chunk(pos).unwrap().blocks());
}

#[test]
fn mesma_seed_mesmos_blocos_dois_historicos_save_e_backup_distintos() {
    use jogo_voxel::{
        cod::CodRecord,
        math::{IVec3, Vec3},
        save::{load_game, save_game, save_version_of, version_backup_path, PlayerSave},
        survival::SurvivalState,
        world::World,
    };
    use std::{
        collections::HashMap,
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let seed = 10972397103727567392;
    let cp = ChunkPos::from_world(-3592, -753);
    let c = generate_chunk(seed, cp);
    let (ox, oz) = cp.origin();
    let [x, y, z, d] = (0..16)
        .flat_map(|x| (0..16).map(move |z| (x, z)))
        .find_map(|(x, z)| {
            (SEA_LEVEL + 1..WORLD_HEIGHT).find_map(|y| {
                let d = c.river_surface_current(x, y, z);
                (d != 0 && c.get(x, y, z) == WATER).then_some([x, y, z, i32::from(d)])
            })
        })
        .unwrap();
    let mut a = World::new(seed);
    let mut b = World::new(seed);
    a.insert_chunk(c.clone());
    b.insert_chunk(c);
    for w in [&mut a, &mut b] {
        w.set_block_quiet(IVec3::new(ox, 254, oz), STONE);
    }
    let cell = IVec3::new(ox + x, y, oz + z);
    b.set_block_quiet(cell, AIR);
    b.set_block_quiet(cell, WATER);
    assert_eq!(a.chunk(cp).unwrap().blocks(), b.chunk(cp).unwrap().blocks());
    assert_eq!(a.chunk(cp).unwrap().river_surface_current(x, y, z), d as u8);
    assert_eq!(b.chunk(cp).unwrap().river_surface_current(x, y, z), 0);
    let player_pos = Vec3::new(0.5, 80., 0.5);
    let player = PlayerSave::new(player_pos, 0., 0., player_pos, SurvivalState::new());
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("techcraft-riv1-{}-{id}.sav", std::process::id()));
    let mut old = World::new(seed);
    assert!(old.set_cod_records(&[CodRecord {species:jogo_voxel::cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,
        id: 1,
        pos: player_pos,
        yaw: 0.,
        health: 3,name:None
    }]));
    save_game(&old, &player, &HashMap::new(), &path).unwrap();
    let v21 = fs::read(&path).unwrap();
    assert_eq!(save_version_of(&v21), Some(21));
    assert!(a.set_cod_records(old.cod_records()));
    save_game(&a, &player, &HashMap::new(), &path).unwrap();
    // O chunk gerado também inclui proveniência de borda de aquífero.
    let river_snapshot_version = jogo_voxel::save::SAVE_VERSION_AQUIFER_PERIMETER;
    assert_eq!(save_version_of(&fs::read(&path).unwrap()), Some(river_snapshot_version));
    assert_eq!(fs::read(version_backup_path(&path, 21)).unwrap(), v21);
    let recovered = load_game(&path).unwrap();
    assert_eq!(recovered.world.cod_records(), old.cod_records());
    assert_eq!(
        recovered
            .world
            .chunk(cp)
            .unwrap()
            .river_surface_current(x, y, z),
        d as u8
    );
    let river_snapshot = fs::read(&path).unwrap();
    save_game(&a, &player, &HashMap::new(), &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), river_snapshot);
    assert!(!version_backup_path(&path, river_snapshot_version).exists());
    save_game(&old, &player, &HashMap::new(), &path).unwrap();
    assert_eq!(fs::read(version_backup_path(&path, river_snapshot_version)).unwrap(), river_snapshot);
    assert_eq!(fs::read(&path).unwrap(), v21);
    fs::remove_file(version_backup_path(&path, river_snapshot_version)).unwrap();
    fs::remove_file(version_backup_path(&path, 21)).unwrap();
    fs::remove_file(path).unwrap();
}

#[test]
fn shader_da_corrente_valida_e_fontes_oceanicas_nao_ganham_codigo() {
    let src = jogo_voxel::shaders::world_shader();
    let shader = naga::front::wgsl::parse_str(src).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&shader)
    .unwrap();
    use jogo_voxel::{
        meshing::{mesh_snapshot_sections, ChunkSnapshot},
        world::World,
    };
    for (seed, cp) in [
        (0, ChunkPos::new(-64, -64)),
        (10972397103727567392, ChunkPos::new(-20, -24)),
    ] {
        let mut w = World::new(seed);
        w.insert_chunks_batch(
            (-1..=1)
                .flat_map(|z| (-1..=1).map(move |x| generate_chunk(seed, cp.offset(x, z))))
                .collect(),
        );
        let snap = ChunkSnapshot::capture_tinted(
            w.chunk(cp).unwrap(),
            |p| w.get_block(p),
            |p| w.get_light(p),
            Some(seed),
        );
        let meshes = mesh_snapshot_sections(&snap, &w.registry);
        assert!(meshes
            .iter()
            .flat_map(|m| m.transparent_vertices.iter())
            .all(|v| (v.tile >> 16) & 15 == 0));
        assert!(
            meshes
                .iter()
                .map(|m| m.transparent_vertices.len())
                .sum::<usize>()
                > 0
        );
    }
}

#[test]
fn mede_rumos_em_duas_janelas_de_ladeira() {
    use std::collections::HashMap;
    for (seed, cx, cz) in [(10972397103727567392, 379, -231), (7, -127, 111)] {
        let cp = ChunkPos::from_world(cx, cz);
        let map = (-1..=1)
            .flat_map(|z| (-1..=1).map(move |x| cp.offset(x, z)))
            .map(|c| (c, generate_chunk(seed, c)))
            .collect::<HashMap<_, _>>();
        let top = |x: i32, z: i32| {
            let c = map.get(&ChunkPos::from_world(x, z))?;
            (SEA_LEVEL + 1..WORLD_HEIGHT)
                .rev()
                .find(|&y| c.river_surface_current(x.rem_euclid(16), y, z.rem_euclid(16)) != 0)
        };
        let mut counts = [0; 3];
        let mut example = None;
        for x in cx - 10..=cx + 10 {
            for z in cz - 10..=cz + 10 {
                let Some(info) = river_at(seed, x, z)
                    .filter(|i| i.distance <= 1. && i.in_channel() && !i.lake && !i.delta)
                else {
                    continue;
                };
                let (Some(y), Some([dx, dz])) = (top(x, z), info.current_direction()) else {
                    continue;
                };
                let (nx, nz) = if dx.abs() >= dz.abs() {
                    (x + dx.signum() as i32, z)
                } else {
                    (x, z + dz.signum() as i32)
                };
                let Some(next) = top(nx, nz) else {
                    continue;
                };
                counts[if next < y {
                    0
                } else if next == y {
                    1
                } else {
                    2
                }] += 1;
                if next > y {
                    example = Some((x, y, z, nx, next, nz));
                }
            }
        }
        eprintln!("seed {seed}: eixo vizinho dominante descida/plano/subida={counts:?} exemplo={example:?}");
        assert!(counts.iter().sum::<usize>() > 0);
    }
}
