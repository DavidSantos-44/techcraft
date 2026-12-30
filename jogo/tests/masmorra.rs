#![cfg(feature = "qa-masmorra")]
use jogo_voxel::{
    block::*,
    chunk::{Chunk, ChunkPos},
    enchant::Enchantment,
    item::*,
    masmorra::*,
    math::{IVec3 as P, Vec3},
    mobs::MobKind,
    save::*,
    structures::StructureState,
    survival::{block_drops, block_xp_drop, break_time, GameMode},
    world::World,
};
use std::{collections::HashMap, time::Instant};
fn caverna(c: ChunkPos) -> Chunk {
    let mut ch = Chunk::new(c);
    for x in 0..16 {
        for z in 0..16 {
            for y in 20..116 {
                ch.set(x, y, z, STONE)
            }
        }
    }
    for z in 11..16 {
        for y in 53..56 {
            ch.set(8, y, z, AIR)
        }
    }
    ch
}
fn exemplo(seed: u64) -> (Chunk, Sala) {
    let c = (0..300)
        .map(|x| ChunkPos::new(x, 0))
        .find(|&c| candidata(seed, c))
        .unwrap();
    let mut ch = caverna(c);
    let s = gerar(seed, &mut ch).unwrap();
    (ch, s)
}
fn jogador(p: P) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 2.5)
}
fn mundo() -> (World, Sala) {
    let (mut ch, s) = exemplo(7);
    ch.edited = true;
    let mut w = World::new(7);
    w.insert_chunk(ch);
    (w, s)
}
#[test]
fn seed_variantes_caverna_e_baus() {
    let mut raios = [false; 2];
    let mut portas = [false; 2];
    let mut contagem = [false; 2];
    for seed in 0..24 {
        let (a, s) = exemplo(seed);
        let (b, t) = exemplo(seed);
        assert_eq!(s, t);
        assert_eq!(a.blocks(), b.blocks());
        raios[(s.raio - 3) as usize] = true;
        portas[(s.portas - 1) as usize] = true;
        contagem[usize::from(s.baus[1].is_some())] = true;
        assert_eq!(a.get(8, s.p.y, 8), GERADOR);
        for q in s.baus.into_iter().flatten() {
            assert_eq!(a.get(q.x.rem_euclid(16), q.y, q.z.rem_euclid(16)), CHEST);
        }
        assert!(gerar(seed, &mut Chunk::new(a.pos)).is_none());
    }
    assert!(raios.into_iter().chain(portas).chain(contagem).all(|v| v));
}
#[test]
fn luz_distancia_tipos_limite_e_xp() {
    let (mut w, s) = mundo();
    let p = s.p;
    let j = jogador(p);
    let r = ItemRegistry::new();
    for tipo in TIPOS {
        let mut g = Gerador::novo(tipo);
        let mut mobs = vec![];
        assert!(!g.ativo(&w, p, j + Vec3::new(17., 0., 0.)));
        assert!(g.ativo(&w, p, j));
        g.espera = 0;
        assert!(g.passo(&w, p, j, &mut mobs, 3) > 0);
        assert!(mobs.iter().all(|m| m.kind == tipo));
        assert!(g.espera >= 40);
        for _ in 0..10 {
            g.espera = 0;
            g.passo(&w, p, j, &mut mobs, 3);
        }
        assert!(mobs.len() <= 6);
        if tipo == MobKind::Zombie {
            assert_eq!(mobs.len(), 6);
        }
    }
    let q = p + P::new(1, 0, 0);
    w.set_block(q, TORCH);
    let mut g = Gerador::novo(MobKind::Zombie);
    assert!(!g.ativo(&w, p, j));
    g.espera = 0;
    assert_eq!(g.passo(&w, p, j, &mut vec![], 4), 0);
    w.set_block(q, AIR);
    assert!(g.ativo(&w, p, j));
    let tool = ItemStack::new(&r, ITEM_DIAMOND_PICKAXE, 1);
    assert!((15..=43).contains(&block_xp_drop(w.registry.get(GERADOR), p, Some(tool), &r)));
}
#[test]
fn persistem_tipo_onda_baus_vida_e_peixe() {
    let (mut w, s) = mundo();
    let mut e = Estado::default();
    let mut c = HashMap::new();
    let mut estado = StructureState::default();
    let r = ItemRegistry::new();
    std::mem::swap(&mut e, &mut w.masmorra);
    let j = jogador(s.p);
    assert_eq!(
        e.visitar(&w, j, &mut c, &mut estado, &r).len(),
        s.baus.iter().flatten().count()
    );
    let q = s.baus[0].unwrap();
    assert!(c[&q].slots[0].is_some());
    c.get_mut(&q).unwrap().slots.fill(None);
    assert!(e.configurar(s.p, MobKind::Skeleton));
    let mut mobs = vec![];
    for _ in 0..9 {
        e.ondas(&w, j, &mut mobs);
    }
    assert!(!mobs.is_empty());
    mobs[0].health = 7.;
    e.guardar(&mobs);
    e.liberar(s.p + P::new(1, 0, 0));
    w.masmorra = e;
    let extras = SaveExtras {
        chests: &c,
        structures: Some(&estado),
        furnaces: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let mut b = game_to_bytes_extras(&w, None, &extras);
    let mut a = game_from_bytes(&b).unwrap();
    let mut e = std::mem::take(&mut a.world.masmorra);
    assert_eq!(e.geradores, w.masmorra.geradores);
    assert_eq!(e.peixes, w.masmorra.peixes);
    let mut lidos = vec![];
    e.restaurar(&mut lidos);
    e.restaurar(&mut lidos);
    assert_eq!(lidos.len(), mobs.len());
    assert_eq!(lidos[0].health, 7.);
    assert_eq!(lidos[0].kind, MobKind::Skeleton);
    assert_eq!(lidos[0].id, mobs[0].id);
    assert!(e
        .visitar(&a.world, j, &mut a.chests, &mut a.structures, &r)
        .is_empty());
    assert!(a.chests[&q].slots.iter().all(Option::is_none));
    let n = b.len();
    b[n - 15] ^= 1;
    assert!(game_from_bytes(&b).is_err());
    a.world.masmorra = e;
    a.world.set_block_quiet(s.p, AIR);
    assert!(a.world.masmorra.geradores.is_empty());
}
#[test]
fn chamada_refugio_toque_e_velocidade() {
    let (mut w, s) = mundo();
    let mut e = Estado::default();
    let p = s.p + P::new(1, 0, 0);
    let q = p + P::new(1, 0, 0);
    w.set_block_quiet(q, STONE);
    assert!(e.liberar(p));
    assert_eq!(e.esconder(&mut w, 0), Some(q));
    assert_eq!(w.get_block(q), infestada(0));
    assert!(e.peixes.is_empty());
    e.liberar(p);
    let mudancas = e.ferir(&mut w, 0, 1.);
    assert!(mudancas.contains(&q));
    assert_eq!(w.get_block(q), AIR);
    assert_eq!(e.peixes.len(), mudancas.len() + 1);
    let r = ItemRegistry::new();
    let mut ferramenta = ItemStack::new(&r, ITEM_DIAMOND_PICKAXE, 1);
    ferramenta.enchants.set(Enchantment::SilkTouch, 1);
    for i in 0..6 {
        let id = infestada(i);
        let d = w.registry.get(id);
        assert!(block_drops(id, d, p, None, &r, None, true).is_empty());
        assert_eq!(
            block_drops(id, d, p, Some(ferramenta), &r, None, true)[0].item,
            [ITEM_STONE,ITEM_COBBLESTONE,ITEM_STONE_BRICKS,ITEM_MOSSY_STONE_BRICKS,
                ITEM_CRACKED_STONE_BRICKS,ITEM_CHISELED_STONE_BRICKS][i]
        );
        assert!(
            break_time(d, None, &r, GameMode::Survival)
                < break_time(w.registry.get(STONE), None, &r, GameMode::Survival)
        );
    }
}
#[test]
fn atlas() {
    let a = jogo_voxel::texture::generate_atlas();
    let n = jogo_voxel::viewmodel::SpriteAtlas::construir(&a).total_camadas();
    println!("atlas {n}");
    assert!(n <= 2048);
}
#[test]
fn custos() {
    let (w, s) = mundo();
    let mut e = Estado::default();
    let j = jogador(s.p);
    e.configurar(s.p, MobKind::Zombie);
    let mut mobs = vec![];
    let mut ia = vec![];
    let mut salas = vec![];
    let mut fora = vec![];
    for _ in 0..11 {
        let mut lote: Vec<_> = (0..16)
            .map(|_| caverna(ChunkPos::from_world(s.p.x, s.p.z)))
            .collect();
        let inicio = Instant::now();
        for ch in &mut lote {
            std::hint::black_box(gerar(7, ch));
        }
        salas.push(inicio.elapsed() / 16);
        let mut ch = Chunk::new(
            (0..50)
                .map(|x| ChunkPos::new(x, 0))
                .find(|&c| !candidata(7, c))
                .unwrap(),
        );
        let inicio = Instant::now();
        for _ in 0..10000 {
            std::hint::black_box(gerar(7, std::hint::black_box(&mut ch)));
        }
        fora.push(inicio.elapsed() / 10000);
        let inicio = Instant::now();
        for _ in 0..10000 {
            std::hint::black_box(e.ondas(&w, j, &mut mobs));
        }
        ia.push(inicio.elapsed() / 10000);
    }
    ia.sort();
    salas.sort();
    fora.sort();
    println!(
        "mediana sala {:?}, fora {:?}, passo com {} mobs {:?}",
        salas[5],
        fora[5],
        mobs.len(),
        ia[5]
    );
}

#[test]
fn orcamento_compartilhado_e_consulta_local() {
    let mut w = World::new(9);
    let mut ch = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            ch.set(x, 59, z, STONE);
            ch.set(x, 65, z, STONE);
        }
    }
    w.insert_chunk(ch);
    let p = P::new(4, 60, 8);
    let q = P::new(12, 60, 8);
    w.set_block(p, GERADOR);
    w.set_block(q, GERADOR);
    let mut e = std::mem::take(&mut w.masmorra);
    assert!(e.configurar(q, MobKind::Skeleton));
    assert!(!e.configurar(p, MobKind::Pig));
    for i in 100..1100 {
        e.configurar(P::new(4, 60, i), MobKind::Spider);
    }
    assert_eq!(e.vizinhos(p).count(), 2);
    let mut vivos = vec![];
    let j = Vec3::new(8.5, 60., 8.5);
    for _ in 0..8 {
        assert_eq!(e.ondas(&w, j, &mut vivos), 0);
    }
    assert_eq!(e.ondas(&w, j, &mut vivos), 4);
    assert!(vivos.iter().any(|m| m.kind == MobKind::Skeleton));
    assert!(vivos.iter().any(|m| m.kind == MobKind::Zombie));
}
#[test]
fn teto_de_peixes_preserva_pedra_sem_vaga() {
    let (mut w, s) = mundo();
    let mut e = Estado::default();
    let q = s.p + P::new(1, 0, 0);
    w.set_block_quiet(q, infestada(2));
    for _ in 0..MAX_PEIXES {
        assert!(e.liberar(s.p));
    }
    assert!(e.ferir(&mut w, 0, 1.).is_empty());
    assert_eq!(w.get_block(q), infestada(2));
}

#[test]
fn previa_natural_seed_sete() {
    use jogo_voxel::generation::generate_chunk;
    // Coordenada era da base G25; na G31 o worldgen mudou. Descobre a
    // sala natural da seed 7 (dois baus) em vez de fixar a posicao.
    let (c, p) = (-24..=24)
        .flat_map(|x| (-24..=24).map(move |z| ChunkPos::new(x, z)))
        .filter(|&c| candidata(7, c))
        .find_map(|c| {
            let (x, z) = c.origin();
            let ch = generate_chunk(7, c);
            let y = (24..110).find(|&y| ch.get(8, y, 8) == GERADOR)?;
            let s = Sala::nova(7, P::new(x + 8, y, z + 8));
            s.baus[1].is_some().then_some((c, s.p))
        })
        .expect("sala natural seed 7 na base atual");
    println!("masmorra natural seed7 em {p:?}");
    let mut a = generate_chunk(7, c);
    let b = generate_chunk(7, c);
    assert_eq!(a.blocks(), b.blocks());
    a.edited = true;
    let mut w = World::new(7);
    w.insert_chunk(a);
    let bytes = game_to_bytes(&w, None, &HashMap::new());
    let mut j = game_from_bytes(&bytes).unwrap();
    let mut e = std::mem::take(&mut j.world.masmorra);
    let pos = jogador(p);
    let planned = Sala::nova(7, p).tipo;
    assert!(Gerador::novo(planned).ativo(&j.world, p, pos));
    assert_eq!(
        e.visitar(
            &j.world,
            pos,
            &mut j.chests,
            &mut j.structures,
            &ItemRegistry::new()
        )
        .len(),
        2
    );
    let (_, indexed) = e.vizinhos(p).find(|(at, _)| *at == p).expect("native indexed dungeon generator");
    assert_eq!(indexed.tipo, TipoGerador::Mob(planned));
    assert!(indexed.ativo(&j.world, p, pos));
    assert_eq!(j.world.get_block(p + P::new(0, 0, Sala::nova(7, p).raio + 1)), AIR);
}
