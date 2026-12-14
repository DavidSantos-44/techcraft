use jogo_voxel::{
    block::{fluid_block, fluid_info, FluidKind, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    generation::generate_chunk_with_river_flow,
    math::IVec3,
    world::World,
};

fn water(level: u8) -> jogo_voxel::block::BlockId {
    fluid_block(FluidKind::Water, level, false)
}

#[test]
fn descarga_da_fonte_nao_deve_apagar_corrente_na_costura() {
    let mut w = World::new(7);
    let left = ChunkPos::new(-1, -1);
    let right = ChunkPos::new(0, -1);
    for cp in [left, right] {
        let mut c = Chunk::new(cp);
        for x in 0..16 {
            c.set(x, 100, 6, STONE);
            for z in [5, 7] {
                c.set(x, 101, z, STONE);
            }
        }
        w.insert_chunk(c);
    }
    let a = IVec3::new(-1, 101, -10);
    let b = IVec3::new(0, 101, -10);
    w.set_block(a, WATER);
    let mut fs = FluidSystem::new();
    fs.notify(a);
    for _ in 0..80 {
        fs.tick(&mut w, 0.05);
    }
    assert_eq!(w.get_block(b), water(1));
    let mut original = w.remove_chunk(left).unwrap();
    fs.notify(b);
    for _ in 0..80 {
        fs.tick(&mut w, 0.05);
    }
    let after_unload = w.get_block(b);
    assert!(!w.contains_chunk(left));

    w.insert_chunk(original.clone());
    for _ in 0..80 {
        fs.tick(&mut w, 0.05);
    }
    let after_reload = w.get_block(b);
    // Em outro ciclo, a fonte realmente foi removida. Quando o chunk
    // volta e informa ar, a água que não tem sustento deve secar.
    original = w.remove_chunk(left).unwrap();
    fs.notify(b);
    for _ in 0..20 {
        fs.tick(&mut w, 0.05);
    }
    original.set(15, 101, 6, AIR);
    w.insert_chunk(original);
    for _ in 0..100 {
        fs.tick(&mut w, 0.05);
    }
    let after_removal = w.get_block(b);

    println!("antes={:?} ausente={after_unload:?} volta={after_reload:?} fonte_removida={after_removal:?} fila={}",water(1),fs.pending());
    assert_eq!(
        after_unload,
        water(1),
        "ausência de dado não é remoção de fonte"
    );
    assert_eq!(
        after_reload,
        water(1),
        "a fronteira deve retomar sem notificação manual"
    );
    assert_eq!(
        after_removal, AIR,
        "ao confirmar ausência, a corrente sem fonte deve secar"
    );
    assert_eq!(fs.pending(), 0);
}

#[test]
fn rios_na_costura_com_duas_edicoes_e_descarregamento() {
    let seed = 15519864123447623592;
    let mut w = World::new(seed);
    let a = IVec3::new(-359, 131, -337);
    let b = IVec3::new(-352, 130, -335);
    let center = ChunkPos::from_world(a.x, a.z);
    let crossing = ChunkPos::from_world(b.x, b.z);
    for dz in -2..=2 {
        for dx in -2..=2 {
            let cp = center.offset(dx, dz);
            w.insert_chunk(generate_chunk_with_river_flow(seed, cp));
        }
    }
    assert!(matches!(
        fluid_info(w.get_block(a)),
        Some((FluidKind::Water, _, _))
    ));
    let mut fs = FluidSystem::new();
    w.set_block(a, STONE);
    w.set_block(b, STONE);
    fs.notify(a);
    fs.notify(b);
    for _ in 0..80 {
        fs.tick_profiled(&mut w, 0.05, true);
    }
    w.set_block(b, AIR);
    let saved = w.remove_chunk(crossing).unwrap();
    w.set_block(a, AIR);
    fs.notify(a);
    let mut edits = [0, 0];
    let mut maxima = [0.0f64; 2];
    for state in 0..2 {
        for _ in 0..200 {
            let (changes, sim, light, _) = fs.tick_profiled(&mut w, 0.05, true);
            if state == 0 {
                assert!(!w.contains_chunk(crossing));
                assert!(changes
                    .iter()
                    .all(|p| ChunkPos::from_world(p.x, p.z) != crossing));
            }
            edits[state] += changes.len();
            maxima[state] = maxima[state].max((sim + light).as_secs_f64() * 1000.0);
        }
        if state == 0 {
            w.insert_chunk(saved.clone());
        }
    }
    let after_a = fluid_info(w.get_block(a));
    let after_b = fluid_info(w.get_block(b));
    println!("duas edições/fronteira real A={after_a:?} B={after_b:?} edições={edits:?} ms={maxima:?} fila={}",fs.pending());
    assert!(matches!(after_a, Some((FluidKind::Water, _, _))));
    assert!(matches!(after_b, Some((FluidKind::Water, _, _))));
    assert_eq!(fs.pending(), 0);
}
