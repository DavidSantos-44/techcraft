#![cfg(feature = "qa-bastiao")]
use jogo_voxel::{
    bastiao::*,
    block::{CHEST, GOLD_BLOCK, LAVA, STONE},
    chunk::{Chunk, ChunkPos},
    dimension::Dimension,
    item::*,
    math::{IVec3, Vec3},
    mobs::MobKind,
    save::{world_from_bytes, world_to_bytes},
    structures::StructureState,
    world::World,
};
use std::collections::HashMap;
fn arena(d: Dimension) -> World {
    let mut w = World::new_dimension(7, d);
    let mut ch = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            ch.set(x, 30, z, if x >= 12 { LAVA } else { STONE });
        }
    }
    ch.edited = true;
    w.insert_chunk(ch);
    w
}
fn p(x: i32) -> Vec3 {
    meio(IVec3::new(x, 31, 8))
}
#[test]
fn quatro_plantas_por_seed() {
    for seed in [0, 7, u64::MAX] {
        let mut totais = vec![];
        for t in TIPOS {
            let c = centro(seed, t);
            let cp = ChunkPos::from_world(c.x, c.z);
            let mut contagem = [0; 5];
            for x in -2..=2 {
                for z in -2..=2 {
                    let pos = cp.offset(x, z);
                    let mut a = Chunk::new(pos);
                    let mut b = Chunk::new(pos);
                    gerar(seed, &mut a);
                    gerar(seed, &mut b);
                    assert_eq!(a.blocks(), b.blocks());
                    for &id in a.blocks() {
                        if let Some(i) = [CHEST, GERADOR, GOLD_BLOCK, LAVA, POLIDO]
                            .iter()
                            .position(|v| *v == id)
                        {
                            contagem[i] += 1;
                        }
                    }
                }
            }
            assert_eq!(contagem[0], 2);
            assert_eq!(contagem[1], i32::from(t == Variante::Tesouro));
            assert!(contagem[2] >= 2);
            assert!(!totais.contains(&contagem));
            totais.push(contagem);
        }
    }
    assert_ne!(centro(7, Variante::Pontes), centro(8, Variante::Pontes));
}
#[test]
fn bruto_ignora_ouro_comum_respeita_armadura_e_alarme() {
    let mut e = Estado::default();
    let mut a = Animal::novo(Tipo::Bruto, p(5));
    assert!(!a.receber() && a.hostil(true));
    let b = Animal::novo(Tipo::Comum, p(6));
    assert!(!b.hostil(true) && b.hostil(false));
    e.animais = vec![a, b];
    e.alarme(p(6));
    assert!(e.animais.iter_mut().all(|a| a.hostil(true) && !a.receber()));
    let w = arena(Dimension::Infernal);
    let r = e.passo(&w, p(5), true, true, &mut []);
    assert!(r.golpes.contains(&(13., Vec3::ZERO)));
}
#[test]
fn sorteio_ponderado() {
    let mut m = HashMap::new();
    for n in 0..100 {
        let (item, q) = premio(n);
        assert!(q > 0);
        *m.entry(item).or_insert(0) += 1;
    }
    assert_eq!(m.len(), 8);
    assert_eq!(m[&ITEM_ENDER_PEARL], 8);
    assert_eq!(m[&ITEM_LEATHER], 20);
    assert_eq!(m[&ESPECTRAL], 15);
    assert!(jogo_voxel::tipped_arrow::is_ammo(ESPECTRAL));
}
#[test]
fn troca_persiste_sem_duplicar() {
    let mut w = arena(Dimension::Overworld);
    let mut a = Animal::novo(Tipo::Comum, p(5));
    assert!(a.receber());
    assert!(!a.receber());
    w.bastiao.animais.push(a);
    w.bastiao.alarme(p(6));
    w.bastiao.visitados = 15;
    w.bastiao.animais[0].troca = 3;
    let mut bytes = world_to_bytes(&w);
    let l = world_from_bytes(&bytes).unwrap();
    assert_eq!(l.bastiao.animais, w.bastiao.animais);
    assert_eq!(l.bastiao.visitados, 15);
    let mut e = l.bastiao.clone();
    let mut n = 0;
    for _ in 0..20 {
        n += e.passo(&l, p(9), true, false, &mut []).itens.len()
    }
    assert_eq!(n, 1);
    bytes[12] ^= 1;
    assert!(world_from_bytes(&bytes).is_err());
}
#[test]
fn conversao_e_fuga() {
    let w = arena(Dimension::Overworld);
    let mut e = Estado::default();
    for t in [Tipo::Comum, Tipo::Javali] {
        e.animais.push(Animal::novo(t, p(6)))
    }
    for _ in 0..149 {
        assert!(e.passo(&w, p(10), true, false, &mut []).novos.is_empty())
    }
    let r = e.passo(&w, p(10), true, false, &mut []);
    assert_eq!(r.novos[0].kind, MobKind::PigZombie);
    assert_eq!(e.animais[0].tipo, Tipo::Zumbi);
    e.animais.push(Animal::novo(Tipo::Comum, p(8)));
    e.passo(&w, p(10), true, false, &mut []);
    assert!(e.animais[1].pos.x > p(8).x);
}
#[test]
fn lava_exige_sela_e_vara() {
    let w = arena(Dimension::Infernal);
    let mut a = Animal::novo(Tipo::Montaria, p(13));
    let d = Vec3::new(1., 0., 0.);
    a.guiar(&w, d, true, 0.1);
    assert_eq!(a.pos, p(13));
    assert!(a.selar());
    assert!(!a.selar());
    a.guiar(&w, d, false, 0.1);
    assert_eq!(a.pos, p(13));
    a.guiar(&w, d, true, 0.1);
    assert!(a.pos.x > p(13).x && sobre_lava(&w, a.pos));
}
#[test]
fn cubo_baus_e_guarda_uma_vez() {
    let mut w = World::new_dimension(7, Dimension::Infernal);
    let t = Variante::Tesouro;
    let c = centro(w.seed, t);
    let cp = ChunkPos::from_world(c.x, c.z);
    let mut chunks = vec![];
    for x in -1..=1 {
        for z in -1..=1 {
            let mut ch = Chunk::new(cp.offset(x, z));
            gerar(w.seed, &mut ch);
            ch.edited = true;
            chunks.push(ch)
        }
    }
    w.insert_chunks_batch(chunks);
    let mut e = Estado::default();
    e.povoar(&w, t);
    e.povoar(&w, t);
    assert_eq!(e.animais.len(), 4);
    let pos = meio(c + IVec3::new(0, 1, 6));
    assert_eq!(
        e.passo(&w, pos, false, true, &mut []).novos[0].kind,
        MobKind::MagmaCube
    );
    assert!(e.passo(&w, pos, false, true, &mut []).novos.is_empty());
    let mut estado = StructureState::default();
    let mut caixas = HashMap::new();
    let reg = ItemRegistry::new();
    assert_eq!(baus(&w, t, &mut estado, &mut caixas, &reg).len(), 2);
    assert!(baus(&w, t, &mut estado, &mut caixas, &reg).is_empty());
}
#[test]
fn javali_filhote_e_fogo() {
    let mut w = arena(Dimension::Infernal);
    let mut e = Estado::default();
    w.set_block_quiet(IVec3::new(3, 31, 8), FOGO);
    for t in [Tipo::Javali, Tipo::Filhote, Tipo::Comum] {
        e.animais.push(Animal::novo(t, p(6)))
    }
    e.passo(&w, p(9), false, true, &mut []);
    assert!(e.animais[0].pos.x > p(6).x && e.animais[1].pos.x < p(6).x && e.animais[2].medo > 0);
    assert!(e.passo(&w, p(7), false, true, &mut []).golpes[0].1.y > 0.);
}
#[test]
fn custo_local() {
    use std::{hint::black_box, time::Instant};
    let w = arena(Dimension::Infernal);
    let c = centro(w.seed, Variante::Tesouro);
    let cp = ChunkPos::from_world(c.x, c.z);
    fn medir(nome: &str, n: u128, mut f: impl FnMut()) {
        let mut a = [0; 11];
        for t in &mut a {
            let ini = Instant::now();
            for _ in 0..n {
                f()
            }
            *t = ini.elapsed().as_nanos() / n
        }
        a.sort();
        eprintln!("{nome} {} ns/op", a[5]);
    }
    for (nome, pos) in [("centro", cp), ("fora", cp.offset(12, 0))] {
        let mut chunks: Vec<_> = (0..176).map(|_| Chunk::new(pos)).collect();
        let mut it = chunks.iter_mut();
        medir(nome, 16, || {
            gerar(black_box(w.seed), black_box(it.next().unwrap()))
        });
    }
    let mut e = Estado::default();
    medir("vazio", 10000, || {
        black_box(e.passo(&w, p(6), true, true, &mut []));
    });
    for tipo in [Tipo::Comum, Tipo::Bruto, Tipo::Bruto, Tipo::Montaria] {
        e.animais.push(Animal::novo(tipo, p(6)))
    }
    medir("quatro", 1000, || {
        black_box(e.passo(&w, p(7), true, true, &mut []));
    });
}

#[test]
fn atlas_e_registro() {
    use jogo_voxel::{texpack, texture, viewmodel::SpriteAtlas};
    let atlas = texture::generate_atlas();
    let reg = ItemRegistry::new();
    assert_eq!(
        atlas.len(),
        (texture::atlas_layers() * texture::TILE_SIZE.pow(2) * 4) as usize
    );
    for (i, path) in CAMINHOS.iter().enumerate() {
        let id = ItemId(TIJOLO.0 + i as u16);
        assert_eq!(reg.get(id).unwrap().name, NOMES[i]);
        assert_eq!(texpack::tile_for_texture_path(path), Some(tile(i as u16)));
    }
    let total = SpriteAtlas::construir(&atlas).total_camadas();
    eprintln!("atlas {total} camadas");
    assert!(total <= 2048);
}

#[test]
fn povoamento_das_quatro_variantes() {
    for t in TIPOS {
        let mut w = World::new_dimension(7, Dimension::Infernal);
        let c = centro(w.seed, t);
        let cp = ChunkPos::from_world(c.x, c.z);
        let mut chunks = vec![];
        for x in -1..=1 {
            for z in -1..=1 {
                let mut ch = Chunk::new(cp.offset(x, z));
                gerar(w.seed, &mut ch);
                chunks.push(ch);
            }
        }
        w.insert_chunks_batch(chunks);
        let mut e = Estado::default();
        e.povoar(&w, t);
        assert_eq!(
            e.animais.len(),
            if t == Variante::Estabulos { 7 } else { 4 },
            "{t:?}"
        );
        for a in &e.animais {
            let q = a.pos.block_pos();
            assert!(w.get_block(q + IVec3::new(0, 1, 0)).is_air(), "{t:?} {a:?}");
            if a.tipo == Tipo::Montaria {
                assert!(sobre_lava(&w, a.pos))
            } else {
                assert!(w.is_solid(q + IVec3::new(0, -1, 0)), "{t:?} {a:?}")
            }
        }
    }
}
#[test]
fn flecha_mantem_identidade() {
    use jogo_voxel::{bow::BowDraw, survival::GameMode};
    let reg = ItemRegistry::new();
    let mut inv = Inventory::new();
    inv.slots[0] = Some(ItemStack::new(&reg, ITEM_BOW, 1));
    inv.slots[1] = Some(ItemStack::new(&reg, ESPECTRAL, 2));
    let mut arco = BowDraw::default();
    let modo = GameMode::Survival;
    assert!(arco.begin(&inv, modo));
    arco.advance(1., &inv, modo);
    let f = arco
        .release(&mut inv, modo, p(3), Vec3::new(1., 0., 0.))
        .unwrap();
    assert_eq!(f.item, Some(ESPECTRAL));
    assert_eq!(inv.slots[1].unwrap().count, 1);
}
