#![cfg(feature = "qa-oceano")]
use jogo_voxel::{
    biome::{biome_at, Biome},
    block::*,
    chunk::{Chunk, ChunkPos},
    enchant::Enchantment as Enc,
    item::*,
    math::{IVec3 as P, Vec3},
    oceano::*,
    save::*,
    structures::StructureState,
    world::World,
};
use std::{collections::HashMap, time::Instant};
fn cp(p: P) -> ChunkPos {
    ChunkPos::from_world(p.x, p.z)
}
fn recorte(seed: u64, q: P) -> Chunk {
    let mut ch = Chunk::new(cp(q));
    gerar(seed, &mut ch);
    ch
}
fn local(p: Plano) -> World {
    let mut w = World::new(7);
    let chunks = [
        p.centro,
        p.ruina(),
        p.casco(),
        p.tesouro(),
        p.em(-12, 4, 0),
        p.em(12, 4, 0),
        p.em(0, 0, 32),
        p.em(0, 0, 46),
    ]
    .map(cp);
    let mut v = vec![];
    for (i, c) in chunks.into_iter().enumerate() {
        if !chunks[..i].contains(&c) {
            let mut ch = Chunk::new(c);
            gerar(7, &mut ch);
            ch.edited = true;
            v.push(ch)
        }
    }
    w.insert_chunks_batch(v);
    w
}
#[test]
fn determinismo() {
    let mut variantes = [false; 2];
    // A fase da latitude usa seed % 6283. Amostre também o polo oposto.
    for seed in (7..=14).chain(3141..=3144) {
        let p = plano(seed).unwrap();
        variantes[p.quente as usize] = true;
        let r = p.ruina();
        let ch = recorte(seed, r);
        assert_eq!(
            ch.get(r.x.rem_euclid(16), r.y - 1, r.z.rem_euclid(16)),
            if p.quente {
                SANDSTONE
            } else {
                MOSSY_COBBLESTONE
            }
        );
        assert_eq!(biome_at(seed, p.centro.x, p.centro.z), Biome::DeepOcean);
        assert_ne!(p.centro, plano(seed + 1).unwrap().centro);
        let a = recorte(seed, p.centro);
        let b = recorte(seed, p.centro);
        for x in 0..16 {
            for z in 0..16 {
                for y in 105..=126 {
                    assert_eq!(a.get(x, y, z), b.get(x, y, z))
                }
            }
        }
    }
    assert_eq!(variantes, [true, true]);
}
#[test]
fn mapa_baus_anciao_e_tridente_em_voo_reabrem() {
    let p = plano(7).unwrap();
    let mut w = local(p);
    assert_eq!(w.get_block(p.em(0, 1, 0)), GOLD_BLOCK);
    let mut s = StructureState::default();
    let mut c = HashMap::new();
    let r = ItemRegistry::new();
    assert_eq!(abastecer(&w, p, &mut c, &mut s, &r).len(), 5);
    assert_eq!(c[&p.ruina()].slots[0].unwrap().item, MAPA);
    assert_eq!(c[&p.tesouro()].slots[0].unwrap().item, CORACAO);
    c.get_mut(&p.tesouro()).unwrap().slots.fill(None);
    w.oceano.ativar(p);
    let g = w.oceano.ferir(0, 80.).unwrap();
    assert!(g.saque(1).contains(&ItemId(1305)));
    w.oceano.fadiga = 420;
    let mut t = ItemStack::new(&r, TRIDENTE, 1);
    t.enchants.set(Enc::Lealdade, 3);
    t.enchants.set(Enc::Empalacao, 5);
    w.oceano.lancado = Some((
        t,
        Tiro {
            pos: g.pos,
            passo: Vec3::new(0., 0., 1.),
            restante: 3,
        },
    ));
    let extras = SaveExtras {
        chests: &c,
        structures: Some(&s),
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
    let mut j = game_from_bytes(&b).unwrap();
    j.world.oceano.ativar(p);
    assert_eq!(
        j.world
            .oceano
            .habitantes
            .iter()
            .filter(|g| g.tipo == Tipo::Anciao)
            .count(),
        2
    );
    assert_eq!(j.world.oceano.fadiga, 420);
    assert_eq!(j.world.oceano.lancado.unwrap().0, t);
    assert!(abastecer(&j.world, p, &mut j.chests, &mut j.structures, &r).is_empty());
    assert!(j.chests[&p.tesouro()].slots.iter().all(Option::is_none));
    let n = b.len();
    b[n - 10] ^= 1;
    assert!(game_from_bytes(&b).is_err());
}
#[test]
fn esponja_fornalha_e_receita() {
    let mut w = World::new(7);
    let q = P::new(8, 90, 8);
    let mut ch = Chunk::new(cp(q));
    for x in 0..16 {
        for y in 85..95 {
            for z in 0..16 {
                ch.set(x, y, z, WATER)
            }
        }
    }
    w.insert_chunk(ch);
    w.set_block_quiet(q, ESPONJA);
    assert_eq!(absorver(&mut w, q).len(), 65);
    assert_eq!(w.get_block(q), MOLHADA);
    assert_eq!(w.get_block(q + P::new(1, 0, 0)), AIR);
    assert_eq!(w.get_block(q + P::new(7, 0, 0)), WATER);
    assert!(absorver(&mut w, q).is_empty());
    assert_eq!(
        jogo_voxel::furnace::smelt_recipe(ItemId(1305))
            .unwrap()
            .output,
        ItemId(1304)
    );
    let mut grade = [Some(CONCHA); 9];
    grade[4] = Some(CORACAO);
    assert_eq!(
        jogo_voxel::crafting::find_recipe(&jogo_voxel::crafting::recipes(), &grade, 3, 3)
            .unwrap()
            .output,
        ITEM_CONDUIT_BASIC
    );
}
#[test]
fn laser_fadiga_parede_e_afogado() {
    let p = plano(7).unwrap();
    let mut w = local(p);
    let mut e = Estado::default();
    e.ativar(p);
    e.habitantes.truncate(1);
    let o = e.habitantes[0].pos + Vec3::new(3., 0., 0.);
    for _ in 0..15 {
        assert_eq!(e.passo(&w, o, true), 0.)
    }
    assert!(e.fadiga > 0);
    assert_eq!(e.passo(&w, o, true), 8.);
    let g = &mut e.habitantes[0];
    g.tipo = Tipo::Guardiao;
    g.pausa = 0;
    let q = (o - Vec3::new(1., 0., 0.)).block_pos();
    w.set_block_quiet(q, STONE);
    for _ in 0..17 {
        assert_eq!(e.passo(&w, o, true), 0.)
    }
    w.set_block_quiet(q, WATER);
    for _ in 0..15 {
        assert_eq!(e.passo(&w, o, true), 0.)
    }
    assert_eq!(e.passo(&w, o, true), 6.);
    let g = &mut e.habitantes[0];
    g.tipo = Tipo::Afogado(true);
    g.pausa = 0;
    assert!(g.saque(1).contains(&TRIDENTE));
    assert!(!g.saque(2).contains(&TRIDENTE));
    assert_eq!(e.passo(&w, o, true), 0.);
    assert_eq!(e.tiros.len(), 1);
    assert_eq!(e.passo(&w, o, true) + e.passo(&w, o, true), 8.);
}
#[test]
fn atlas() {
    let a = jogo_voxel::texture::generate_atlas();
    let n = jogo_voxel::viewmodel::SpriteAtlas::construir(&a).total_camadas();
    println!("camadas {n}");
    assert!(n <= 2048)
}
#[test]
fn custos() {
    let t = Instant::now();
    let frio = plano(815).unwrap();
    println!("busca seed 815 {:?} {:?}", t.elapsed(), frio);
    let p = plano(7).unwrap();
    let w = local(p);
    let mut e = Estado::default();
    e.ativar(p);
    let o = e.habitantes[0].pos + Vec3::new(3., 0., 0.);
    let mut custos = vec![];
    let mut ia = vec![];
    let mut fora = vec![];
    for _ in 0..11 {
        let mut blocos: Vec<_> = (-2..2)
            .flat_map(|x| (-2..2).map(move |z| Chunk::new(cp(p.centro).offset(x, z))))
            .collect();
        let ini = Instant::now();
        for ch in &mut blocos {
            gerar(7, ch);
        }
        custos.push(ini.elapsed() / 16);
        std::hint::black_box(blocos);
        let mut ch = Chunk::new(ChunkPos::new(300, 200));
        let ini = Instant::now();
        for _ in 0..10000 {
            gerar(7, std::hint::black_box(&mut ch));
        }
        fora.push(ini.elapsed() / 10000);
        let ini = Instant::now();
        for _ in 0..1000 {
            std::hint::black_box(e.passo(&w, o, true));
        }
        ia.push(ini.elapsed() / 1000);
    }
    custos.sort();
    ia.sort();
    fora.sort();
    println!(
        "medianas por chunk {:?} fora {:?} IA {:?}",
        custos[5], fora[5], ia[5]
    );
}
#[test]
fn encantamentos_compativeis_e_bits_antigos() {
    use jogo_voxel::enchant::{can_enchant, EnchantSet};
    let r = ItemRegistry::new();
    for e in [
        Enc::Empalacao,
        Enc::Lealdade,
        Enc::Canalizacao,
        Enc::Correnteza,
    ] {
        assert!(can_enchant(ItemStack::new(&r, TRIDENTE, 1), e, &r));
        assert!(!can_enchant(ItemStack::new(&r, ITEM_IRON_SWORD, 1), e, &r));
    }
    for v in [Enc::Lealdade, Enc::Canalizacao] {
        assert!(Enc::Correnteza.conflicts(v) && v.conflicts(Enc::Correnteza));
    }
    let mut a = EnchantSet::new();
    a.set(Enc::Unbreaking, 3);
    a.set(Enc::Protection, 4);
    assert_eq!(a.pack(), 0x400030);
    for i in 0..=3 {
        for j in 0..=5 {
            for k in 0..=1 {
                for l in 0..=3 {
                    let mut b = a;
                    b.set(Enc::Lealdade, i);
                    b.set(Enc::Empalacao, j);
                    b.set(Enc::Canalizacao, k);
                    b.set(Enc::Correnteza, l);
                    assert_eq!(b.pack() & 0xffffff, a.pack());
                    assert_eq!(EnchantSet::unpack(b.pack()), b);
                }
            }
        }
    }
}
#[test]
fn sem_tridente_em_voo_anciao_nao_volta() {
    let p = plano(7).unwrap();
    let mut w = local(p);
    w.oceano.ativar(p);
    assert_eq!(
        w.oceano
            .habitantes
            .iter()
            .filter(|g| g.tipo == Tipo::Anciao)
            .count(),
        3
    );
    let olho = w.oceano.habitantes[0].pos;
    for i in [9, 2, 1, 0] {
        w.oceano.ferir(i, 100.).unwrap();
    }
    let mut j = game_from_bytes(&game_to_bytes(&w, None, &HashMap::new())).unwrap();
    let mut e = std::mem::take(&mut j.world.oceano);
    e.ativar(p);
    assert_eq!(e.habitantes.len(), 8);
    e.repor_afogado(p, &j.world, olho);
    assert_eq!(e.habitantes.len(), 9);
    assert!(e.habitantes.iter().all(|g| g.tipo != Tipo::Anciao));
    assert!(e.lancado.is_none());
}
#[test]
fn contato_e_orcamento_de_laser() {
    let p = plano(7).unwrap();
    let w = local(p);
    let mut e = Estado::default();
    e.ativar(p);
    let olho = e.habitantes[0].pos + Vec3::new(0.5, 0., 0.);
    for g in &mut e.habitantes {
        g.pos = olho - Vec3::new(3., 0., 0.);
        g.tipo = Tipo::Guardiao;
    }
    e.passo(&w, olho, true);
    assert_eq!(e.habitantes.iter().filter(|g| g.carga > 0).count(), 3);
    e.habitantes.truncate(1);
    e.habitantes[0].pos = olho - Vec3::new(0.6, 0., 0.);
    assert_eq!(e.passo(&w, olho, true), 2.);
    assert_eq!(e.passo(&w, olho, true), 0.);
}

#[test]
fn receitas_da_familia_e_tridente() {
    use jogo_voxel::{
        crafting::{find_recipe, recipes},
        dye_palette::DyeColor,
    };
    let r = ItemRegistry::new();
    let s = ItemStack::new(&r, TRIDENTE, 1);
    assert_eq!(s.durability, Some(250));
    assert_eq!(attack_damage(Some(s), &r), 9.);
    let lista = recipes();
    let f = Some(FRAGMENTO);
    let l = Some(CRISTAL);
    let t = Some(DyeColor::Black.dye());
    for (id, grade, n) in [
        (PRISMA, vec![f; 4], 2),
        (TIJOLO, vec![f; 9], 3),
        (ESCURO, vec![f, f, f, f, t, f, f, f, f], 3),
        (LUZ, vec![f, l, f, l, l, l, f, l, f], 3),
    ] {
        assert_eq!(
            find_recipe(&lista, &grade, n, n).unwrap().output,
            ItemId(id.0)
        );
    }
}

#[test]
fn geracao_real_na_seed_da_previa() {
    let p = plano(7).unwrap();
    let mut w = World::new(7);
    let mut locais = vec![];
    for q in [
        p.centro,
        p.ruina(),
        p.tesouro(),
        p.casco(),
        p.em(0, 0, 32),
        p.em(0, 0, 46),
    ] {
        let c = cp(q);
        if !locais.contains(&c) {
            locais.push(c)
        }
    }
    let chunks = locais
        .into_iter()
        .rev()
        .map(|c| jogo_voxel::generation::generate_chunk(7, c))
        .collect();
    w.insert_chunks_batch(chunks);
    assert_eq!(w.get_block(p.em(0, 1, 0)), GOLD_BLOCK);
    assert_eq!(w.get_block(p.em(0, 13, 0)), WATER);
    assert_eq!(w.get_block(p.em(4, 4, 0)), MOLHADA);
    assert_eq!(w.get_block(p.tesouro() + P::new(0, 1, 0)), SAND);
    let mut c = HashMap::new();
    let mut s = StructureState::default();
    let r = ItemRegistry::new();
    assert_eq!(abastecer(&w, p, &mut c, &mut s, &r).len(), 5);
    assert!(abastecer(&w, p, &mut c, &mut s, &r).is_empty());
    let itens = c
        .values()
        .flat_map(|caixa| caixa.slots.iter().flatten())
        .collect::<Vec<_>>();
    assert_eq!(itens.iter().filter(|t| t.item == MAPA).count(), 2);
    assert_eq!(
        itens
            .iter()
            .filter(|t| t.item == CONCHA)
            .map(|t| t.count as u32)
            .sum::<u32>(),
        8
    );
}
