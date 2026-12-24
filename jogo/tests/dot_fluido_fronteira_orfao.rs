use jogo_voxel::{
    block::{fluid_info, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    math::IVec3,
    world::World,
};
const SOURCE: IVec3 = IVec3::new(13, 99, 6);
const END: IVec3 = IVec3::new(47, 91, 6);
const EAST: ChunkPos = ChunkPos { x: 3, z: 0 };
fn terrain(c: ChunkPos) -> Chunk {
    let mut chunk = Chunk::new(c);
    for z in 0..16 {
        for x in 0..16 {
            let wx = c.x * 16 + x;
            let wz = c.z * 16 + z;
            let y = 98 - (wx - 12).div_euclid(4).clamp(0, 16);
            for gy in 0..=y {
                chunk.set(x, gy, z, STONE);
            }
            if wz == 4 || wz == 8 {
                for gy in y + 1..=101 {
                    chunk.set(x, gy, z, STONE);
                }
            }
        }
    }
    chunk
}
fn setup(include_east: bool) -> (World, FluidSystem) {
    let mut w = World::new(17);
    let max = if include_east { 6 } else { 2 };
    w.insert_chunks_batch(
        (-1..=max)
            .flat_map(|x| (-1..=1).map(move |z| terrain(ChunkPos::new(x, z))))
            .collect(),
    );
    let mut f = FluidSystem::new();
    w.set_block(SOURCE, WATER);
    f.notify(SOURCE);
    for _ in 0..60 {
        f.tick(&mut w, 0.05);
    }
    w.set_block(SOURCE, AIR);
    f.notify(SOURCE);
    (w, f)
}
fn settle(w: &mut World, f: &mut FluidSystem, n: usize) -> (usize, usize) {
    let mut edits = 0;
    let mut max = 0;
    for _ in 0..n {
        let count = f.tick(w, 0.05).len();
        edits += count;
        max = max.max(count);
        f.process_light_units(w, Some(ChunkPos::new(2, 0)), 18);
    }
    (edits, max)
}
fn wet(w: &World) -> usize {
    w.chunks()
        .map(|c| {
            c.blocks()
                .iter()
                .filter(|&&b| fluid_info(b).is_some())
                .count()
        })
        .sum()
}
#[test]
fn seco_com_corredor_residente_e_reabre_com_fronteira_seca() {
    let (mut w, mut f) = setup(false);
    assert!(!w.is_resident(END + IVec3::new(1, 0, 0)));
    let (_, peak) = settle(&mut w, &mut f, 600);
    assert_eq!(w.get_block(END).0, 122);
    assert_eq!(wet(&w), 1);
    assert_eq!(f.pending(), 0);
    w.insert_chunk(terrain(EAST));
    f.notify_chunk_border(&w, EAST);
    assert!(f.pending() > 0);
    let (edits, reopen_peak) = settle(&mut w, &mut f, 30);
    assert_eq!(edits, 1);
    assert_eq!(wet(&w), 0);
    assert_eq!(f.pending(), 0);
    eprintln!("fim congelado id 122; reentrada {edits} edição; picos {peak}/{reopen_peak}");
    let (mut full, mut wf) = setup(true);
    assert!(full.is_resident(END + IVec3::new(1, 0, 0)));
    settle(&mut full, &mut wf, 1200);
    assert_eq!(wet(&full), 0);
    assert_eq!(wf.pending(), 0);
}

#[test]
fn reentra_com_fonte_natural_sem_secar_a_fonte() {
    let (mut w, mut f) = setup(false);
    settle(&mut w, &mut f, 600);
    let mut east = terrain(EAST);
    east.set(0, 91, 6, WATER);
    w.insert_chunk(east);
    f.notify_primed_chunk_border(&w, EAST);
    assert_eq!(f.pending(), 1);
    settle(&mut w, &mut f, 300);
    assert_eq!(w.get_block(END + IVec3::new(1, 0, 0)), WATER);
    assert_eq!(fluid_info(w.get_block(END)).unwrap().1, 1);
}

#[test]
fn prime_depois_de_reabrir_acorda_so_a_fronteira_derivada() {
    use jogo_voxel::{
        block::{fluid_block, FluidKind},
        save::{world_from_bytes, world_to_bytes},
        streaming::{ChunkStreamer, StreamConfig},
    };
    let frozen = IVec3::new(47, 245, 6);
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(2, 0)));
    w.set_block(IVec3::new(47, 244, 6), STONE);
    let level = fluid_block(FluidKind::Water, 7, false);
    w.set_block(frozen, level);
    assert!(!w.is_resident(frozen + IVec3::new(1, 0, 0)));
    let raw = world_to_bytes(&w);
    let mut opened = world_from_bytes(&raw).unwrap();
    let mut stream = ChunkStreamer::new(StreamConfig {
        radius: 2,
        unload_margin: 1,
        load_budget: 1,
    });
    let primed = stream.prime(&mut opened, EAST, 0);
    assert_eq!(primed, vec![EAST]);
    assert!(opened.is_resident(frozen + IVec3::new(1, 0, 0)));
    assert_eq!(opened.get_block(frozen + IVec3::new(1, 0, 0)), AIR);
    let mut fluid = FluidSystem::new();
    assert_eq!(settle(&mut opened, &mut fluid, 20).0, 0);
    assert_eq!(
        opened.get_block(frozen),
        level,
        "controle: prime sem notificação não reconstitui a fila"
    );
    let t = std::time::Instant::now();
    for _ in 0..1000 {
        fluid.notify_primed_chunk_border(&opened, EAST);
    }
    eprintln!(
        "prime 1000 × uma borda derivada: {:.3} ms total (VM)",
        t.elapsed().as_secs_f64() * 1000.
    );
    assert_eq!(fluid.pending(), 1);
    let (edits, peak) = settle(&mut opened, &mut fluid, 20);
    assert_eq!((edits, peak), (1, 1));
    assert_eq!(opened.get_block(frozen), AIR);
}

#[test]
fn prime_sem_derivados_nao_acorda_fontes_do_mar() {
    let mut w = World::new(17);
    let mut a = Chunk::new(ChunkPos::new(0, 0));
    let mut b = Chunk::new(ChunkPos::new(1, 0));
    for z in 0..16 {
        for x in 0..16 {
            a.set(x, 80, z, STONE);
            b.set(x, 80, z, STONE);
            for y in 81..85 {
                a.set(x, y, z, WATER);
                b.set(x, y, z, WATER);
            }
        }
    }
    a.edited = true;
    b.edited = true;
    w.insert_chunks_batch(vec![a, b]);
    let mut f = FluidSystem::new();
    let t = std::time::Instant::now();
    for _ in 0..1000 {
        f.notify_primed_chunk_border(&w, ChunkPos::new(0, 0));
    }
    eprintln!(
        "prime 1000 × fonte sem derivados: {:.3} ms total (VM)",
        t.elapsed().as_secs_f64() * 1000.
    );
    assert_eq!(f.pending(), 0);
    assert_eq!(settle(&mut w, &mut f, 20).0, 0);
    assert_eq!(wet(&w), 2048);
}
