use jogo_voxel::{
    block::{fluid_block, is_water, FluidKind, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    math::IVec3,
    save::{world_from_bytes, world_to_bytes},
    world::World,
};

const CP: ChunkPos = ChunkPos { x: 0, z: 0 };
fn make(y: i32, remove: bool) -> World {
    let mut w = World::new(17);
    let mut c = Chunk::new(CP);
    for x in 0..16 {
        for z in 7..=9 {
            c.set(x, y - 1, z, STONE);
            if z != 8 || x == 0 || x == 15 {
                c.set(x, y, z, STONE);
            }
        }
    }
    w.insert_chunk(c);
    let src = IVec3::new(3, y, 8);
    let mut f = FluidSystem::new();
    w.set_block(src, WATER);
    f.notify(src);
    for _ in 0..70 {
        f.tick(&mut w, 0.05);
    }
    if remove {
        w.set_block(src, AIR);
        f.notify(src);
    }
    world_from_bytes(&world_to_bytes(&w)).unwrap()
}

fn levels(w: &World, y: i32) -> Vec<jogo_voxel::block::BlockId> {
    (1..15).map(|x| w.get_block(IVec3::new(x, y, 8))).collect()
}

#[test]
fn primeira_ativacao_seca_derivado_interior_sem_fonte() {
    let mut w = make(81, true);
    let before = levels(&w, 81);
    assert_eq!(before.iter().filter(|&&id| is_water(id)).count(), 9);
    let mut f = FluidSystem::new();
    f.notify_primed_chunk_border(&w, CP);
    assert_eq!(f.pending(), 0, "este trecho não está na borda");
    assert!(f.notify_reopened_chunk_interior(&w, CP));
    assert!(
        !f.notify_reopened_chunk_interior(&w, CP),
        "ativação idempotente"
    );
    for _ in 0..160 {
        f.tick(&mut w, 0.05);
    }
    assert!(!levels(&w, 81).into_iter().any(is_water));
    assert_eq!(f.pending(), 0);
    assert!(
        !f.notify_reopened_chunk_interior(&w, CP),
        "lido uma única vez"
    );
}

#[test]
fn fonte_e_niveis_alimentados_ficam_intactos_ao_reabrir() {
    let mut w = make(81, false);
    let bytes = world_to_bytes(&w);
    let before = levels(&w, 81);
    assert!(before.contains(&WATER));
    assert!(before.contains(&fluid_block(FluidKind::Water, 7, false)));
    let mut f = FluidSystem::new();
    assert!(f.notify_reopened_chunk_interior(&w, CP));
    for _ in 0..160 {
        assert!(f.tick(&mut w, 0.05).is_empty());
        assert_eq!(f.pending(), 0, "fluxo apoiado não é órfão");
    }
    assert_eq!(before, levels(&w, 81));
    assert_eq!(
        bytes,
        world_to_bytes(&w),
        "estado volátil não entra no save"
    );
}

#[test]
fn descarregar_interrompe_varredura_e_reentrada_retoma_a_fatia() {
    let mut w = make(79, true);
    let before = levels(&w, 79);
    let mut f = FluidSystem::new();
    assert!(f.notify_reopened_chunk_interior(&w, CP));
    f.tick(&mut w, 0.05); // primeiras quatro camadas são Y64..67
    f.cancel_reopened_chunk_interior(CP);
    for _ in 0..120 {
        f.tick(&mut w, 0.05);
    }
    assert_eq!(levels(&w, 79), before, "chunk distante não foi escaneado");
    assert!(f.notify_reopened_chunk_interior(&w, CP));
    for _ in 0..160 {
        f.tick(&mut w, 0.05);
    }
    assert!(!levels(&w, 79).into_iter().any(is_water));
}

#[test]
fn oceano_editado_so_com_fontes_nao_enfileira_reabertura() {
    let mut c = Chunk::new(CP);
    for z in 0..16 {
        for x in 0..16 {
            c.set(x, 79, z, STONE);
            for y in 80..=85 {
                c.set(x, y, z, WATER);
            }
        }
    }
    c.edited = true;
    let mut w = World::new(17);
    w.insert_chunk(c);
    let mut w = world_from_bytes(&world_to_bytes(&w)).unwrap();
    let before = w.chunk(CP).unwrap().blocks().to_vec();
    let mut f = FluidSystem::new();
    assert!(!f.notify_reopened_chunk_interior(&w, CP));
    for _ in 0..80 {
        assert!(f.tick(&mut w, 0.05).is_empty());
    }
    assert_eq!(f.pending(), 0);
    assert_eq!(before, w.chunk(CP).unwrap().blocks());
}

#[test]
fn cancelar_fila_cheia_nao_consome_fatia_no_tick_seguinte() {
    let derived = fluid_block(FluidKind::Water, 7, false);
    let mut chunks = Vec::new();
    let mut coords = Vec::new();
    for x in 0..24 {
        let p = ChunkPos::new(x, -3);
        coords.push(p);
        let mut c = Chunk::new(p);
        c.set(5, 80, 5, derived);
        chunks.push(Chunk::from_blocks(p, c.blocks().to_vec()).unwrap());
    }
    let mut w = World::new(17);
    w.insert_chunks_batch(chunks);
    let mut f = FluidSystem::new();
    for p in &coords {
        assert!(f.notify_reopened_chunk_interior(&w, *p));
    }
    let survivor = coords.pop().unwrap();
    for p in &coords {
        f.cancel_reopened_chunk_interior(*p);
    }
    let pos = |p: ChunkPos| {
        let (x, z) = p.origin();
        IVec3::new(x + 5, 80, z + 5)
    };
    assert_eq!(f.tick(&mut w, 0.05), vec![pos(survivor)]);
    assert!(coords.into_iter().all(|p| w.get_block(pos(p)) == derived));
}
