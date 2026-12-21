use jogo_voxel::{
    block::{door_block, slab_block, stairs_block, AIR, FURNACE, GLASS, GLOWSTONE, LEAVES, STONE, TORCH, WATER},
    chunk::ChunkPos,
    fluid::FluidSystem,
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    meshing::{mesh_snapshot_sections_with_models, ChunkSnapshot, Mesh, SectionReuseProbe, Vertex},
    world::World,
};
use std::{hint::black_box, path::PathBuf, time::Instant};

fn same_bits(a: &Vertex, b: &Vertex) -> bool {
    a.position.map(f32::to_bits) == b.position.map(f32::to_bits)
        && a.normal.map(f32::to_bits) == b.normal.map(f32::to_bits)
        && a.color.map(f32::to_bits) == b.color.map(f32::to_bits)
        && a.uv.map(f32::to_bits) == b.uv.map(f32::to_bits)
        && a.tile == b.tile
        && a.light.map(f32::to_bits) == b.light.map(f32::to_bits)
}

fn same_meshes(a: &[Mesh], b: &[Mesh]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.indices == b.indices && a.transparent_indices == b.transparent_indices
                && a.vertices.len() == b.vertices.len()
                && a.transparent_vertices.len() == b.transparent_vertices.len()
                && a.vertices.iter().zip(&b.vertices).all(|(x, y)| same_bits(x, y))
                && a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(x, y)| same_bits(x, y))
        })
}

fn synthetic_models() -> jogo_voxel::vanilla_model::ModelBake {
    use jogo_voxel::{block::BlockRegistry, vanilla_data::{parse_json, Json}, vanilla_model::bake_models};
    use std::collections::HashMap;
    fn json(s: &str) -> Json { parse_json(s.as_bytes()).unwrap() }
    let states = HashMap::from([
        ("furnace".into(), json(r#"{"variants":{"":{"model":"block/qa_lower"}}}"#)),
        ("oak_slab".into(), json(r#"{"variants":{"type=bottom":{"model":"block/qa_lower"},"type=top":{"model":"block/qa_upper"}}}"#)),
        ("oak_stairs".into(), json(r#"{"variants":{"facing=north":{"model":"block/qa_panel"},"facing=east":{"model":"block/qa_panel","y":90}}}"#)),
        ("oak_door".into(), json(r#"{"variants":{"open=false":{"model":"block/qa_panel"},"open=true":{"model":"block/qa_panel","y":90}}}"#)),
    ]);
    let mut models = HashMap::new();
    for (name, from, to) in [
        ("qa_lower", "[0,0,0]", "[16,6,16]"),
        ("qa_upper", "[0,10,0]", "[16,16,16]"),
        ("qa_panel", "[0,0,0]", "[3,16,16]"),
    ] {
        let text = format!(r#"{{"elements":[{{"from":{from},"to":{to},"faces":{{"up":{{"texture":"block/oak_planks"}},"north":{{"texture":"block/oak_planks"}},"east":{{"texture":"block/oak_planks"}}}}}}]}}"#);
        models.insert(format!("block/{name}"), json(&text));
    }
    bake_models(&states, &models, BlockRegistry::new().len())
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (models, source) = match args.next() {
        None => (None, "fallback"),
        Some(flag) if flag == "--synthetic-models" => (Some(synthetic_models()), "synthetic"),
        Some(flag) if flag == "--java" => {
            let path = PathBuf::from(args.next().expect("use --java <JAR local>"));
            (Some(jogo_voxel::vanilla_data::load_from_path(&path).expect("catálogo Java local").models), "java_local")
        }
        _ => panic!("use sem argumentos, --synthetic-models ou --java <JAR local>"),
    };
    assert!(args.next().is_none(), "argumentos excedentes");
    let models = models.as_ref();
    if let Some(pack) = models {
        let expected = [
            FURNACE, slab_block(false, 0), slab_block(false, 1),
            stairs_block(false, 0), stairs_block(false, 2),
            door_block(false, false, 0), door_block(true, false, 0),
            door_block(false, true, 0), door_block(true, true, 0),
        ];
        assert!(expected.iter().all(|&block| pack.has_model(block)), "faltou estado de modelo");
        println!("MESH_SECTION_MODELS_OK source={source} converted={} tested_states={}", pack.converted, expected.len());
    }
    let seed = 17;
    let chunks: Vec<_> = (-1..=2).flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x,z))).collect();
    let centers = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    world.insert_chunks_batch(chunks.iter().map(|&p| generate_chunk(seed, p)).collect());
    let mut snapshots = Vec::new();
    let capture = |world: &World, out: &mut Vec<ChunkSnapshot>| {
        out.extend(centers.iter().map(|&p| ChunkSnapshot::capture_world(
            world.chunk(p).unwrap(), world, Some(seed),
        )));
    };
    capture(&world, &mut snapshots);
    let base = (8..=27).flat_map(|x| (4..=8).map(move |z| terrain_height(seed,x,z))).max().unwrap() + 12;
    for x in 8..=27 {
        for z in 4..=8 {
            let y = base - (x - 10i32).div_euclid(2).clamp(0, 8);
            world.set_block_quiet(IVec3::new(x, y, z), STONE);
            for h in y+1..=base+4 {
                let id = if z == 4 || z == 8 { STONE } else { AIR };
                world.set_block_quiet(IVec3::new(x, h, z), id);
            }
        }
    }
    let lamp = IVec3::new(15, base+1, 10);
    for x in 13..=19 {
        let id = [STONE, GLASS, LEAVES][(x as usize) % 3];
        world.set_block_quiet(IVec3::new(x, base, 10), id);
        world.set_block_quiet(IVec3::new(x, base, 11), STONE);
    }
    world.set_block_quiet(lamp, GLOWSTONE);
    world.set_block_quiet(IVec3::new(17, base+1, 11), TORCH);
    let stair = IVec3::new(15, base+1, 12);
    let slab = IVec3::new(16, base+1, 12);
    let door = IVec3::new(15, base+1, 14);
    if models.is_some() {
        for p in [stair, slab, door, IVec3::new(17, base+1, 14)] {
            world.set_block_quiet(p + IVec3::new(0,-1,0), STONE);
        }
        world.set_block_quiet(stair, stairs_block(false, 0));
        world.set_block_quiet(slab, slab_block(false, 0));
        world.set_block_quiet(door, door_block(false, false, 0));
        world.set_block_quiet(door + IVec3::new(0,1,0), door_block(true, false, 0));
        world.set_block_quiet(IVec3::new(17, base+1, 14), FURNACE);
    }
    world.relight_positions(&chunks);
    capture(&world, &mut snapshots);
    let source = IVec3::new(10, base+1, 6);
    world.set_block(source, WATER);
    let mut fluid = FluidSystem::new();
    fluid.notify(source);
    let mut moves = 0;
    for step in 1..=160 {
        if step == 81 {
            world.set_block(lamp, AIR);
            if models.is_some() {
                world.set_block_quiet(stair, stairs_block(false, 2));
                world.set_block_quiet(slab, slab_block(false, 1));
                world.set_block_quiet(door, door_block(false, true, 0));
                world.set_block_quiet(door + IVec3::new(0,1,0), door_block(true, true, 0));
                world.relight_positions(&chunks);
            }
        }
        moves += fluid.tick(&mut world, 0.05).len();
        let _ = fluid.process_light_units(&mut world, Some(centers[0]), 2);
        if [10, 40, 80, 120, 160].contains(&step) { capture(&world, &mut snapshots); }
    }
    assert!(moves > 0);
    // Muda a residência do vizinho diagonal e depois o reinsere.
    let corner = ChunkPos::new(1, 1);
    let neighbor = world.remove_chunk(corner).unwrap();
    capture(&world, &mut snapshots);
    world.insert_chunk(neighbor);
    world.relight_positions(&chunks);
    capture(&world, &mut snapshots);
    let registry = &world.registry;
    let mut probes: [_; 2] = std::array::from_fn(|i| SectionReuseProbe::begin_with_models(&snapshots[i], registry, 1, models));
    let (mut checks, mut reused, mut active, mut reused_active) = (0, 0, 0, 0);
    for (i, snapshot) in snapshots.iter().enumerate() {
        let reference = mesh_snapshot_sections_with_models(snapshot, registry, models);
        let (probe, effective) = &mut probes[i % 2];
        if i >= 2 {
            let replacements = probe.diff(snapshot, 1);
            for (j, replacement) in replacements.into_iter().enumerate() {
                checks += 1;
                let present = !reference[j].is_empty() || !effective[j].is_empty();
                active += usize::from(present);
                if let Some(mesh) = replacement {
                    effective[j] = mesh;
                } else {
                    reused += 1;
                    reused_active += usize::from(present);
                }
            }
        }
        assert!(same_meshes(&reference, effective), "mudou malha em snapshot {i}");
    }
    assert!(reused_active > 0 && reused < checks);
    println!("MESH_SECTION_EQUAL_OK snapshots={} checks={checks} reused={reused} active={active} reused_active={reused_active} fluid_edits={moves}", snapshots.len());

    if models.is_some() {
        let mut switched_geometry = 0;
        for (i, (probe, java_meshes)) in probes.iter_mut().enumerate() {
            let last = &snapshots[snapshots.len() - 2 + i];
            let fallback = mesh_snapshot_sections_with_models(last, registry, None);
            assert!(!same_meshes(java_meshes, &fallback), "modelo não afetou o chunk {i}");
            let replaced = probe.diff_with_models(last, 1, None)
                .into_iter().map(Option::unwrap).collect::<Vec<_>>();
            assert!(same_meshes(&replaced, &fallback));
            let back = probe.diff_with_models(last, 1, models)
                .into_iter().map(Option::unwrap).collect::<Vec<_>>();
            assert!(same_meshes(&back, java_meshes));
            switched_geometry += 1;
        }
        println!("MESH_SECTION_SCENE_SWITCH_OK changed_chunks={switched_geometry} restored=2");
    }
    fn timed(f: impl FnOnce()) -> u128 {
        let t = Instant::now();
        f();
        t.elapsed().as_micros()
    }
    let old = || {
        for chunk in &snapshots[2..] {
            black_box(mesh_snapshot_sections_with_models(black_box(chunk), registry, models));
        }
    };
    let baseline = || timed(old);
    let candidate = || {
        // Ambos os lados começam após uma primeira malha. Captura,
        // frio inicial e consumo/transferência para a GPU estão fora.
        let mut warm: [_; 2] = std::array::from_fn(|i| {
            black_box(SectionReuseProbe::begin_with_models(&snapshots[i], registry, 1, models)).0
        });
        timed(|| {
            for (i, chunk) in snapshots[2..].iter().enumerate() {
                black_box(warm[i % 2].diff(black_box(chunk), 1));
            }
        })
    };
    let (mut a, mut b) = (Vec::new(), Vec::new());
    baseline();
    candidate();
    for round in 0..24 {
        let (old, new) = if round % 2 == 0 {
            let x = baseline();
            (x, candidate())
        } else {
            let y = candidate();
            (baseline(), y)
        };
        a.push(old);
        b.push(new);
    }
    a.sort_unstable();
    b.sort_unstable();
    println!("MESH_SECTION_CPU batches=24 old_p50_us={} new_p50_us={} old_p95_us={} new_p95_us={}",
        a[11], b[11], a[22], b[22]);
}
