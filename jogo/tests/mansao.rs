#![cfg(feature = "qa-mansao")]
use jogo_voxel::{
    alchemy::EffectKind,
    biome::{biome_at, Biome},
    block::*,
    chunk::{Chunk, ChunkPos},
    item::*,
    mansao::{Tipo::*, *},
    math::{IVec3, Vec3},
    merchant::MerchantSession,
    mobs::{Mob, MobKind},
    save::{world_from_bytes, world_to_bytes},
    shell::Difficulty,
    survival::{GameMode, SurvivalState},
    village::{village_center, Profession, VillagerData},
    world::World,
};
fn centro() -> IVec3 {
    village_center(1000, (0, 0)).unwrap()
}
fn p(x: i32) -> Vec3 {
    meio(centro() + IVec3::new(x, 1, 0))
}
fn pista() -> World {
    let mut w = World::new(1000);
    let c = centro();
    let cp = ChunkPos::from_world(c.x, c.z);
    let mut chunks = vec![];
    for x in -1..=1 {
        for z in -1..=1 {
            let mut ch = Chunk::new(cp.offset(x, z));
            for a in 0..16 {
                for b in 0..16 {
                    ch.set(a, c.y, b, STONE);
                }
            }
            ch.edited = true;
            chunks.push(ch)
        }
    }
    w.insert_chunks_batch(chunks);
    w
}
fn aldeao() -> Mob {
    let c = centro();
    let mut m = Mob::new(MobKind::Villager, p(1), 781);
    m.villager = Some(VillagerData::new(Some(Profession::Farmer), c, c, c, c));
    m
}
fn capitao() -> Estado {
    let mut e = Estado::default();
    let mut g = Guarda::novo(Besteiro, p(2));
    g.capitao = true;
    e.guardas.push(g);
    e.ferir(0, 30., true);
    assert!(e.pressagio > 0);
    e
}
fn estado(t: Tipo) -> Estado {
    let mut e = Estado::default();
    let mut g = Guarda::novo(t, p(0));
    g.recarga = 0;
    e.guardas.push(g);
    e
}
#[test]
fn planta_e_torre_deterministicas() {
    for s in [1000, 7] {
        let pl = plano(s);
        let c = pl.casa.unwrap();
        assert_eq!(biome_at(s, c.x, c.z), Biome::DarkForest);
        for q in [c, pl.posto] {
            let cp = ChunkPos::from_world(q.x, q.z);
            let mut baus = 0;
            for x in -2..=2 {
                for z in -2..=2 {
                    let pos = cp.offset(x, z);
                    let mut a = Chunk::new(pos);
                    let mut b = Chunk::new(pos);
                    gerar(s, &mut a);
                    gerar(s, &mut b);
                    assert_eq!(a.blocks(), b.blocks());
                    baus += a.blocks().iter().filter(|&&id| id == CHEST).count();
                }
            }
            assert_eq!(baus, if q == c { pl.andares as usize } else { 1 });
        }
    }
    assert_ne!(plano(1000), plano(7));
}
#[test]
fn besta_alarme_e_machado() {
    let w = pista();
    let mut e = estado(Besteiro);
    e.tocar(p(3));
    assert_eq!(e.guardas[0].brilho, 60);
    assert_eq!(e.passo(&w, p(8), true, &mut []).flechas.len(), 1);
    assert!(e.passo(&w, p(8), true, &mut []).flechas.is_empty());
    let mut v = estado(Vingador);
    assert_eq!(v.passo(&w, p(1), true, &mut []).dano, 12.);
    v.guardas[0].recarga = 0;
    let mut m = vec![aldeao()];
    v.alvos.push((0, m[0].id, m[0].pos));
    let vida = m[0].health;
    v.passo(&w, p(7), true, &mut m);
    assert!(m[0].health < vida);
}
#[test]
fn invocacao_e_espirito_atravessa_parede() {
    let mut w = pista();
    let mut e = estado(Invocador);
    assert!(presas(p(0), p(2))
        .iter()
        .all(|&q| ((q - p(0)).length() - 2.).abs() < 0.01));
    assert!(presas(p(0), p(9)).iter().all(|q| q.z == p(0).z));
    e.passo(&w, p(8), true, &mut []);
    assert_eq!(e.guardas.len(), 3);
    assert_eq!(e.presas.len(), 12);
    assert_eq!(e.ferir(0, 100., true).unwrap().1, TOTEM);
    for y in 1..=3 {
        w.set_block_quiet(centro() + IVec3::new(3, y, 0), STONE);
    }
    for _ in 0..20 {
        e.passo(&w, p(8), true, &mut []);
    }
    assert!(e.guardas.iter().all(|g| g.pos.x > p(3).x));
    for _ in 0..230 {
        e.passo(&w, p(8), true, &mut []);
    }
    assert!(e.guardas.is_empty());
}
#[test]
fn devastador_investida_area_e_cavaleiro() {
    let mut w = pista();
    let mut e = estado(Devastador);
    let q = centro() + IVec3::new(0, 1, 1);
    w.set_block_quiet(q, WHEAT_3);
    let r = e.passo(&w, p(2), true, &mut []);
    assert!(r.dano > 0. && r.impulso.y > 0. && r.quebrar.contains(&q));
    assert!(e.guardas[0].pos.x > p(0).x);
    e.guardas[0].onda = true;
    assert_eq!(e.ferir(0, 100., true).unwrap().1, ITEM_SADDLE);
    assert_eq!(e.guardas[0].tipo, Besteiro);
}
#[test]
fn totem_nas_duas_maos() {
    let reg = ItemRegistry::new();
    let t = ItemStack::new(&reg, TOTEM, 1);
    for auxiliar in [false, true] {
        let mut s = SurvivalState::new();
        s.mode = GameMode::Survival;
        if auxiliar {
            s.set_offhand(Some(t), &reg).unwrap()
        } else {
            s.inventory.slots[s.inventory.selected] = Some(t)
        }
        assert!(!s.damage(100.));
        assert_eq!(s.health, 1.);
        assert!(s.offhand().is_none() && s.inventory.held().is_none());
        assert!(s.absorption() > 0.);
        assert!(s.effects.amplifier(EffectKind::FireResistance).is_some());
        assert_eq!(s.effects.amplifier(EffectKind::Regeneration), Some(1));
        assert!(s.damage(100.));
    }
}
#[test]
fn invasao_completa_e_desconto_cobrado() {
    let w = pista();
    for (d, total) in [
        (Difficulty::Easy, 3),
        (Difficulty::Normal, 5),
        (Difficulty::Hard, 7),
    ] {
        let mut e = capitao();
        let mut mobs = vec![aldeao()];
        e.vila(&w, p(42), d, &mut mobs);
        assert!(e.invasao.is_none());
        let mut max = 0;
        for _ in 0..40 {
            e.vila(&w, p(0), d, &mut mobs);
            if e.heroi > 0 {
                break;
            }
            let r = e.invasao.as_ref().unwrap();
            max = max.max(r.onda);
            assert!(e.restantes() <= ORCAMENTO);
            if e.restantes() > 0 && r.onda >= 2 {
                assert!(mobs.iter().any(|m| m.kind == MobKind::Witch))
            }
            while !e.guardas.is_empty() {
                e.ferir(0, 150., true);
            }
            mobs.retain(|m| m.kind == MobKind::Villager);
        }
        assert_eq!(max, total);
        assert!(e.heroi > 0 && !e.derrota && e.invasao.is_none());
        let mut data = mobs[0].villager.unwrap();
        let reg = ItemRegistry::new();
        let mut sessao = MerchantSession::default();
        sessao.heroi = e.heroi > 0;
        sessao.inputs[0] = Some(ItemStack::new(&reg, ITEM_WHEAT, 20));
        let mut inv = Inventory::new();
        let r = sessao.take_inventory(&mut data, &mut inv, &reg).unwrap();
        assert_eq!(r.cost_count, 14);
        assert_eq!(sessao.inputs[0].unwrap().count, 6);
    }
}
#[test]
fn derrota_e_pacifico() {
    let w = pista();
    let mut e = capitao();
    let mut m = vec![aldeao()];
    e.vila(&w, p(0), Difficulty::Peaceful, &mut m);
    assert!(e.invasao.is_none());
    e.vila(&w, p(0), Difficulty::Normal, &mut m);
    assert!(e.invasao.is_some());
    m[0].health = 0.;
    e.vila(&w, p(0), Difficulty::Normal, &mut m);
    assert!(e.derrota && e.heroi == 0 && e.invasao.is_none());
}
#[test]
fn save_antes_e_durante_onda() {
    let mut w = pista();
    w.mansao = capitao();
    let mut e = world_from_bytes(&world_to_bytes(&w)).unwrap().mansao;
    assert_eq!(e.pressagio, 60000);
    e.vila(&w, p(0), Difficulty::Normal, &mut [aldeao()].to_vec());
    w.mansao = e;
    let mut bytes = world_to_bytes(&w);
    let l = world_from_bytes(&bytes).unwrap();
    assert_eq!(l.mansao.guardas, w.mansao.guardas);
    assert_eq!(l.mansao.invasao, w.mansao.invasao);
    bytes[14] ^= 1;
    assert!(world_from_bytes(&bytes).is_err());
}
#[test]
fn residente_morto_nao_reaparece() {
    let mut w = World::new(1000);
    let c = plano(w.seed).casa.unwrap();
    let q = c + IVec3::new(0, 1, 13);
    let mut ch = Chunk::new(ChunkPos::from_world(q.x, q.z));
    gerar(w.seed, &mut ch);
    ch.edited = true;
    w.insert_chunk(ch);
    let mut e = Estado::default();
    e.povoar(&w, &mut vec![], meio(q));
    let i = e.guardas.iter().position(|g| g.capitao).unwrap();
    e.ferir(i, 90., true);
    w.mansao = e;
    let l = world_from_bytes(&world_to_bytes(&w)).unwrap();
    let mut e = l.mansao.clone();
    e.povoar(&l, &mut vec![], meio(q));
    assert!(!e.guardas.iter().any(|g| g.capitao));
    assert_eq!(e.residentes, w.mansao.residentes);
}
#[test]
fn custo_medido() {
    use std::{hint::black_box, time::Instant};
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
    let c = plano(1000).casa.unwrap();
    let cp = ChunkPos::from_world(c.x, c.z);
    for (nome, pos) in [("centro", cp), ("fora", cp.offset(20, 0))] {
        let mut chunks: Vec<_> = (0..176).map(|_| Chunk::new(pos)).collect();
        let mut it = chunks.iter_mut();
        medir(nome, 16, || {
            gerar(black_box(1000), black_box(it.next().unwrap()))
        });
    }
    let w = pista();
    let mut e = Estado::default();
    let alvo = p(4);
    medir("vazio", 10000, || {
        black_box(e.passo(&w, alvo, true, &mut []));
    });
    e.guardas = vec![Guarda::novo(Besteiro, p(0)); 8];
    medir("oito", 1000, || {
        black_box(e.passo(&w, alvo, true, &mut []));
    });
}

#[test]
fn posto_com_jaula_capitao_e_saque_unico() {
    let mut w = World::new(1000);
    let c = plano(w.seed).posto;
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
    assert_eq!(w.get_block(c + IVec3::new(7, 1, 0)), OAK_FENCE);
    let mut e = Estado::default();
    let mut mobs = vec![];
    for _ in 0..2 {
        e.povoar(&w, &mut mobs, meio(c))
    }
    assert_eq!(mobs.len(), 1);
    assert_eq!(mobs[0].kind, MobKind::Golem);
    assert_eq!(e.guardas.len(), 3);
    assert_eq!(e.guardas.iter().filter(|g| g.capitao).count(), 1);
    let mut estado = jogo_voxel::structures::StructureState::default();
    let reg = ItemRegistry::new();
    let mut caixas = std::collections::HashMap::new();
    assert_eq!(tesouros(&w, &mut estado, &mut caixas, &reg).len(), 1);
    assert!(tesouros(&w, &mut estado, &mut caixas, &reg).is_empty());
}

#[test]
fn limite_e_atlas() {
    use jogo_voxel::{texture, viewmodel::SpriteAtlas};
    let atlas = texture::generate_atlas();
    let total = SpriteAtlas::construir(&atlas).total_camadas();
    eprintln!("atlas {total} camadas");
    assert!(total <= 2048);
    let w = pista();
    let mut e = estado(Invocador);
    e.guardas[0].onda = true;
    e.guardas = vec![e.guardas[0].clone(); 8];
    for _ in 0..100 {
        e.passo(&w, p(8), true, &mut []);
        assert!(e.guardas.len() <= ORCAMENTO && e.presas.len() <= 48);
    }
}

#[test]
fn ativacao_sem_plano_nao_inicia_busca() {
    let w = World::new(7474);
    let mut e = Estado::default();
    e.povoar(&w, &mut vec![], Vec3::ZERO);
    assert!(disponivel(w.seed).is_none());
    let mut resultados = vec![];
    for _ in 0..4 {
        resultados.push(std::thread::spawn(|| plano(7474)));
    }
    for tarefa in resultados {
        assert_eq!(Some(tarefa.join().unwrap()), disponivel(w.seed));
    }
}

#[test]
fn busca_inicial() {
    for s in [1000, 7, 1, 2, 3, 4, 5, 6, 8, 9, 10, 42] {
        let t = std::time::Instant::now();
        let destino = plano(s);
        eprintln!("busca {s}: {} us", t.elapsed().as_micros());
        assert!(destino.casa.is_some());
    }
}
