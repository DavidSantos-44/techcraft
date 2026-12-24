#![cfg(feature = "qa-cidade-ancestral")]
use jogo_voxel::{
    block::{AIR, CHEST, OBSIDIAN, STONE, WOOL},
    chunk::{Chunk, ChunkPos},
    cidade_ancestral::{
        guardiao::{Ataque, Guardiao},
        ruinas::*,
        *,
    },
    item::*,
    math::{IVec3, Vec3},
    redstone::power_at,
    save::{world_from_bytes, world_to_bytes},
    structures::{activate_structures, StructureState},
    world::World,
};
use std::collections::HashMap;
fn ponto(x: i32, z: i32) -> IVec3 {
    IVec3::new(x, 31, z)
}
fn pista() -> World {
    let mut w = World::new(7);
    let mut blocos = vec![];
    for x in 0..2 {
        let mut c = Chunk::new(ChunkPos::new(x, 0));
        for dx in 0..16 {
            for z in 0..16 {
                c.set(dx, 30, z, STONE);
            }
        }
        c.edited = true;
        blocos.push(c);
    }
    w.insert_chunks_batch(blocos);
    w.set_block_quiet(ponto(17, 5), SENSOR);
    w.set_block_quiet(ponto(20, 5), GRITADOR);
    w.set_block_quiet(ponto(11, 8), CATALISADOR);
    w
}
fn passar(w: &mut World, n: u32) {
    for _ in 0..n {
        avancar(w, None, 0.05);
    }
}
#[test]
fn planta_deterministica_sem_costura() {
    for s in [0, 7, u64::MAX] {
        let c = centro(s, -1, 2);
        let cp = ChunkPos::from_world(c.x, c.z);
        let mut cofres = 0;
        for x in -2..=2 {
            for z in -2..=2 {
                let pos = cp.offset(x, z);
                let mut a = Chunk::new(pos);
                let mut b = Chunk::new(pos);
                gerar(s, &mut a);
                gerar(s, &mut b);
                assert_eq!(a.blocks(), b.blocks());
                cofres += a.blocks().iter().filter(|&&id| id == CHEST).count();
                if x == 0 && z == 0 {
                    assert_eq!(a.get(8, c.y + 15, 8), OBSIDIAN);
                    assert_eq!(a.get(9, c.y, 8), WOOL);
                }
                if z == 0 && x.abs() < 2 {
                    assert_eq!(a.get(15, c.y, 9), WOOL);
                    assert_eq!(a.get(0, c.y, 9), WOOL);
                }
            }
        }
        assert_eq!(cofres, 4);
        assert!(trevas_profundas(s, c));
        assert!(!trevas_profundas(s, c + IVec3::new(0, 100, 0)));
    }
    assert_ne!(centro(7, 0, 0), centro(8, 0, 0));
}
#[test]
fn sensor_limiar_e_abafamento() {
    let mut w = pista();
    let p = ponto(11, 5);
    let q = ponto(17, 5);
    let v = meio(p);
    assert!(publicar(&mut w, p, Evento::Passo, v, true, 0)
        .mudou
        .is_empty());
    assert!(publicar(&mut w, p, Evento::Passo, v, false, 3)
        .mudou
        .is_empty());
    w.set_block_quiet(ponto(15, 5), WOOL);
    assert!(publicar(&mut w, p, Evento::Quebra, v, false, 0)
        .mudou
        .is_empty());
    w.set_block_quiet(ponto(15, 5), AIR);
    w.set_block_quiet(ponto(11, 5) + IVec3::new(0, -1, 0), WOOL);
    assert!(publicar(&mut w, p, Evento::Corrida, v, false, 0)
        .mudou
        .is_empty());
    assert!(publicar(&mut w, ponto(8, 5), Evento::Coloca, v, false, 0)
        .mudou
        .is_empty());
    let r = publicar(&mut w, p, Evento::Bau, v, true, 0);
    assert_eq!(r.mudou, vec![q]);
    assert!(r.grito.is_some());
    let fraco = power_at(&w, ponto(18, 5));
    assert_eq!(fraco, 4);
    assert_eq!(w.cidade.pulsos[0].frequencia, Evento::Bau as u8);
    passar(&mut w, 30);
    assert_eq!(power_at(&w, ponto(18, 5)), 0);
    assert!(publicar(&mut w, p, Evento::Dano, v, false, 0)
        .mudou
        .is_empty());
    passar(&mut w, 10);
    publicar(&mut w, ponto(16, 5), Evento::Impacto, v, false, 0);
    assert!(w.cidade.sinal(q) > fraco);
    w.set_block_quiet(q, AIR);
    passar(&mut w, 40);
    assert!(publicar(&mut w, p, Evento::Bau, v, false, 0)
        .mudou
        .is_empty());
}
#[test]
fn quatro_avisos_sem_dupla_contagem() {
    let mut w = pista();
    let p = ponto(14, 5);
    for n in 1..=4 {
        let r = publicar(&mut w, p, Evento::Passo, meio(p), false, 0);
        assert_eq!(w.cidade.avisos, n);
        assert_eq!(r.surgir, n == 4);
        gritar(&mut w, ponto(20, 5), meio(p), &mut Retorno::default());
        assert_eq!(w.cidade.avisos, n);
        if n < 4 {
            passar(&mut w, 200)
        }
    }
    assert!(w.cidade.guardiao.is_some());
    assert!(w.cidade.nevoa(1.) > 0.);
    assert_eq!(w.cidade.nevoa(0.), 0.);
    passar(&mut w, 12000);
    assert_eq!(w.cidade.avisos, 3);
    assert_eq!(w.cidade.trevas, 0);
    assert!(w.cidade.guardiao.is_none());
}
#[test]
fn espalha_apenas_xp_consumido() {
    let mut w = pista();
    assert!(espalhar(&mut w, ponto(29, 8), 4).is_empty());
    assert!(espalhar(&mut w, ponto(12, 9), 0).is_empty());
    let v = espalhar(&mut w, ponto(12, 9), 7);
    assert_eq!(v.len(), 7);
    assert!(v
        .iter()
        .all(|&p| matches!(w.get_block(p), VEIA | GRITADOR | SENSOR)));
    assert!(v.iter().any(|&p| w.get_block(p) == VEIA));
    assert!(espalhar(&mut w, ponto(12, 9), 1000).len() <= 32);
}
#[test]
fn chefe_cego_olfato_ira_e_onda_atraves_da_parede() {
    let mut w = pista();
    let mut g = Guardiao::nascer(&w, ponto(20, 5)).unwrap();
    let alvo = g.pos - Vec3::new(9., 0., 0.);
    for _ in 0..100 {
        assert_eq!(g.tick(&w, Some(alvo)), None)
    }
    assert!(g.alvos.is_empty());
    g.ouvir(alvo, Evento::Impacto);
    assert_eq!(g.alvos[0].id, 0);
    g.ouvir(alvo, Evento::Corrida);
    g.ouvir(alvo, Evento::Corrida);
    assert_eq!(g.alvos.len(), 2);
    w.set_block_quiet(g.pos.block_pos() + IVec3::new(-1, 1, 0), STONE);
    assert_eq!(g.tick(&w, Some(alvo)), Some(Ataque::Sonico));
    let mut g = Guardiao::nascer(&w, ponto(20, 5)).unwrap();
    let perto = g.pos + Vec3::new(0., 0., 1.);
    assert!((0..300).any(|_| g.tick(&w, Some(perto)) == Some(Ataque::Golpe)));
    let antes = g.pos;
    assert!(!g.ferir(10., perto));
    assert_eq!(g.pos, antes);
    assert_eq!(g.vida, 490.);
    for _ in 0..1260 {
        g.tick(&w, None);
    }
    assert!(g.sumiu());
}
#[test]
fn reabertura_reconstroi_indice_e_conserva_chefe() {
    let mut w = pista();
    let p = ponto(14, 5);
    for _ in 0..4 {
        publicar(&mut w, p, Evento::Corrida, meio(p), false, 0);
        passar(&mut w, 200);
    }
    publicar(&mut w, p, Evento::Quebra, meio(p), false, 0);
    let veias = espalhar(&mut w, ponto(12, 9), 6);
    assert!(!w.cidade.guardiao.as_ref().unwrap().alvos.is_empty());
    let mut b = world_to_bytes(&w);
    let mut v = world_from_bytes(&b).unwrap();
    assert_eq!(v.cidade.avisos, 4);
    assert_eq!(v.cidade.pulsos, w.cidade.pulsos);
    assert_eq!(v.cidade.guardiao, w.cidade.guardiao);
    assert_eq!(v.cidade.trevas, w.cidade.trevas);
    for p in veias {
        assert_eq!(w.get_block(p), v.get_block(p));
    }
    passar(&mut v, 40);
    assert!(!publicar(&mut v, p, Evento::Bau, meio(p), false, 0)
        .mudou
        .is_empty());
    b[10] ^= 1;
    assert!(world_from_bytes(&b).is_err());
    assert!(world_from_bytes(&b[..10]).is_err());
}
#[test]
fn tesouro_e_atlas() {
    let c = centro(7, 0, 0);
    let mut w = World::new(7);
    let mut caixas = HashMap::new();
    let mut s = StructureState::default();
    let items = ItemRegistry::new();
    for pos in baus(c) {
        let mut chunk = Chunk::new(ChunkPos::from_world(pos.x, pos.z));
        gerar(7, &mut chunk);
        w.insert_chunk(chunk);
    }
    for n in [4, 0] {
        assert_eq!(
            activate_structures(7, &w, &mut caixas, &mut s, &items, c.x as f32, c.z as f32),
            n
        );
    }
    for pos in baus(c) {
        let slots = &caixas[&pos].slots;
        assert!(
            slots[0]
                .unwrap()
                .enchants
                .level(jogo_voxel::enchant::Enchantment::PassoVelado)
                > 0
        );
        assert_eq!(slots[1].unwrap().item, FRAGMENTO);
    }
    let mut ids = std::collections::HashSet::new();
    assert!(items.ids().all(|i| ids.insert(i)));
    let a = jogo_voxel::texture::generate_atlas();
    assert_eq!(
        a.len(),
        jogo_voxel::texture::atlas_layers() as usize * 64 * 64 * 4
    );
    // Merge PR #154: blocos 3100..=3104, itens 3100..=3105,
    // tiles 1251..=1258 e atlas final 1259.
    assert_eq!([VEIA.0, SENSOR.0, GRITADOR.0, CATALISADOR.0, VELA.0],
               [3100, 3101, 3102, 3103, 3104]);
    assert_eq!(ITENS.map(|i| i.0), [3100, 3101, 3102, 3103, 3104, 3105]);
    assert_eq!((tile(0), tile(7)), (1251, 1258));
    // Atlas cresceu depois do merge (raposa/urso/panda/fauna/cerco): 1296.
    assert_eq!(jogo_voxel::texture::atlas_layers(), 1296);
    // Passo velado sobrevive ao pack do save sem ligar o Toque
    // Suave nem tocar nos bits 24..32 (enfeite/Camaras QA).
    use jogo_voxel::enchant::{EnchantSet, Enchantment};
    let mut set = EnchantSet::new();
    set.set(Enchantment::PassoVelado, 3);
    set.set(Enchantment::Protection, 4);
    let packed = set.pack();
    assert_eq!(packed >> 24, 0);
    let back = EnchantSet::unpack(packed);
    assert_eq!(back.level(Enchantment::PassoVelado), 3);
    assert_eq!(back.level(Enchantment::Protection), 4);
    assert_eq!(back.level(Enchantment::SilkTouch), 0);
    assert!(jogo_voxel::mob_model::sentinela(0., 0).len() > 10);
}

#[test]
fn custo_local() {
    use std::{hint::black_box, time::Instant};
    let c = centro(7, 0, 0);
    let cp = ChunkPos::from_world(c.x, c.z);
    let mut w = pista();
    let p = ponto(11, 5);
    let medir = |nome: &str, n: u128, f: &mut dyn FnMut()| {
        let mut amostras = [0; 15];
        for t in &mut amostras {
            let inicio = Instant::now();
            for _ in 0..n {
                f();
            }
            *t = inicio.elapsed().as_nanos() / n;
        }
        amostras.sort();
        eprintln!("{nome}: {} ns/op", amostras[7]);
    };
    for (nome, pos) in [("centro", cp), ("fora", cp.offset(8, 0))] {
        let mut chunks: Vec<_> = (0..240).map(|_| Chunk::new(pos)).collect();
        let mut iter = chunks.iter_mut();
        medir(nome, 16, &mut || {
            gerar(black_box(7), black_box(iter.next().unwrap()))
        });
    }
    medir("tick ocioso", 10000, &mut || {
        black_box(avancar(&mut w, None, 0.05));
    });
    medir("evento", 10000, &mut || {
        w.cidade = Default::default();
        black_box(publicar(&mut w, p, Evento::Bau, meio(p), false, 0));
    });
    assert_eq!(w.cidade.avisos, 1);
}

#[test]
fn gritador_de_catalisador_nao_invoca_guardiao() {
    // Acha um gritador nascido de catalisador via espalhar.
    let mut achado = None;
    'busca: for x in 4..19 {
        for z in 0..16 {
            let mut w = pista();
            let mudou = espalhar(&mut w, ponto(x, z), 32);
            if let Some(&g) = mudou.iter().find(|&&p| w.get_block(p) == GRITADOR) {
                achado = Some((w, g));
                break 'busca;
            }
        }
    }
    let (mut w, g) = achado.expect("espalhar gera gritador em alguma posicao");
    w.cidade.avisos = 3;
    let mut r = Retorno::default();
    gritar(&mut w, g, meio(g), &mut r);
    assert_eq!(w.cidade.avisos, 4);
    assert!(r.grito.is_some());
    assert!(!r.surgir);
    assert!(w.cidade.guardiao.is_none());
    // A marca persiste no envelope CTS1.
    let mut v = world_from_bytes(&world_to_bytes(&w)).unwrap();
    passar(&mut v, 200);
    gritar(&mut v, g, meio(g), &mut Retorno::default());
    assert!(v.cidade.guardiao.is_none());
    // O gritador natural da pista continua invocando.
    passar(&mut v, 200);
    let natural = ponto(20, 5);
    gritar(&mut v, natural, meio(natural), &mut Retorno::default());
    assert!(v.cidade.guardiao.is_some());
}
