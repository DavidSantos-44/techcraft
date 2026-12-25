#![cfg(feature = "qa-camaras")]
use jogo_voxel::{
    alchemy::EffectKind,
    camara_desafio::{combate::*, *},
    chunk::Chunk,
    item::*,
    math::Vec3,
    physics::Player,
    redstone::Redstone,
    save::{world_from_bytes, world_to_bytes},
    survival::SurvivalState,
    world::World,
};
fn mundo() -> (World, Player) {
    let (p, y, _) = plano(7, 0, 0);
    let mut w = World::new(7);
    let mut chunk = Chunk::new(p);
    gerar(7, &mut chunk);
    chunk.edited = true;
    w.insert_chunk(chunk);
    (
        w,
        Player::new(Vec3::new(
            (p.x * 16 + 8) as f32 + 0.5,
            (y + 3) as f32,
            (p.z * 16 + 13) as f32 + 0.5,
        )),
    )
}
#[test]
fn geracao() {
    for seed in [0, 7, u64::MAX] {
        let (p, _, _) = plano(seed, -1, 2);
        let (mut a, mut b) = (Chunk::new(p), Chunk::new(p));
        gerar(seed, &mut a);
        gerar(seed, &mut b);
        assert_eq!(a.blocks(), b.blocks());
        for id in [MATRIZ, COFRE, ECLIPSE] {
            assert_eq!(a.blocks().iter().filter(|&&b| b == id).count(), 1);
        }
        let mut outro = Chunk::new(p.offset(1, 0));
        gerar(seed, &mut outro);
        assert!(!outro.blocks().contains(&MATRIZ));
    }
    assert_ne!(plano(7, 0, 0), plano(8, 0, 0));
}
#[test]
fn ondas() {
    for escuro in [false, true] {
        let mut c = Ciclo::default();
        c.entrar(1, escuro);
        c.entrar(1, escuro);
        c.entrar(2, false);
        assert_eq!(c.restantes, if escuro { 10 } else { 8 });
        for _ in 0..200 {
            c.onda();
        }
        assert_eq!(c.vivos, 3);
        let mut loot = vec![];
        for _ in 0..500 {
            c.onda();
            if let Some(l) = c.baixa() {
                loot.push(l);
                break;
            }
        }
        assert_eq!(
            loot,
            vec![[(if escuro { SOMBRIA } else { CHAVE }, 2), (ITEM_BREAD, 2)]]
        );
        assert_eq!(c.espera, 36000);
        assert!(c.baixa().is_none());
        for _ in 0..RECARGA {
            c.entrar(1, false);
            assert!(!c.onda());
        }
        c.entrar(1, false);
        assert!(c.onda());
    }
}
#[test]
fn cofre() {
    let mut c = Ciclo::default();
    assert!(c.abrir(1, true, CHAVE).is_none());
    assert!(c.abrir(1, false, CHAVE).is_some());
    assert!(c.abrir(1, false, CHAVE).is_none());
    assert!(c.abrir(2, false, CHAVE).is_some());
    assert_eq!(c.abrir(1, true, SOMBRIA).unwrap()[0], (NUCLEO, 1));
}
#[test]
fn reabrir() {
    let (mut w, p) = mundo();
    let (cp, _) = local(&w, p.pos).unwrap();
    let k = (cp.x, cp.z);
    let c = w.camaras.salas.entry(k).or_default();
    c.entrar(1, true);
    assert!(c.onda());
    c.abrir(1, false, CHAVE).unwrap();
    let mut bytes = world_to_bytes(&w);
    let mut w = world_from_bytes(&bytes).unwrap();
    let c = w.camaras.salas.get_mut(&k).unwrap();
    assert!(c.sombrio);
    assert_eq!((c.restantes, c.vivos), (8, 0));
    assert!(c.abrir(1, false, CHAVE).is_none());
    while c.espera == 0 {
        c.onda();
        c.baixa();
    }
    assert_eq!(
        world_from_bytes(&world_to_bytes(&w)).unwrap().camaras.salas[&k].espera,
        RECARGA
    );
    bytes[20] ^= 1;
    assert!(world_from_bytes(&bytes).is_err());
}
#[test]
fn arena() {
    let (mut w, mut p) = mundo();
    let mut s = SurvivalState::new();
    let mut m = vec![];
    let mut r = Redstone::new();
    w.camaras.pressagio = true;
    for _ in 0..60 {
        tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    }
    assert_eq!(w.camaras.agouro, 18_000 - 59);
    assert!(!w.camaras.pressagio);
    assert_eq!(m.len(), 2);
    assert!(m[0].vel.y > 0.);
    assert_eq!(w.camaras.morte(m[0].id), vec![(ITEM_BREEZE_ROD, 1)]);
    assert_eq!(m[1].kind, jogo_voxel::mobs::MobKind::Bogged);
    assert_eq!(m[1].health, jogo_voxel::mobs_novos::BOGGED_HEALTH);
    assert!(w.camaras.perfil(m[1].id).is_none(), "modelo nativo, sem reskin");
    assert!(w.camaras.morte(m[1].id).is_empty(), "sem loot artificial duplicado");
    assert!(w.camaras.morte(m[1].id).is_empty(), "sem crédito repetido");
    assert!(w.camaras.morte(m[0].id).is_empty());
    aplicar(Disparo::Vento, &mut p, &mut s, Vec3::new(1., 0., 0.));
    assert!(p.knockback.x > 0.);
    assert!(!s.effects.has(EffectKind::Poison), "sem esporo artificial");
}
#[test]
fn cobre_e_maca() {
    let b = jogo_voxel::block::BlockId(BASE + 24);
    let ligado = usar(b, false).unwrap();
    assert_eq!(usar(ligado, false), Some(b));
    let cera = usar(b, true).unwrap();
    assert_eq!(oxidar(cera), cera);
    assert_ne!(oxidar(b), b);
    let r = ItemRegistry::new();
    for i in r.ids() {
        assert_eq!(r.ids().filter(|&j| j == i).count(), 1);
    }
    assert!(r.get(MACA).is_some());
    assert_eq!(impacto(0., 0), 6.);
    assert_eq!(impacto(9., 0), 29.);
    assert!(impacto(9., 3) > impacto(9., 0));
}
#[test]
fn custo_local() {
    use std::time::Instant;
    for candidato in [false, true] {
        let mut v = vec![];
        for lote in 0..21 {
            let mut blocos: Vec<_> = (0..128)
                .map(|i| {
                    let seed = i + 128 * lote;
                    let (cp, _, _) = plano(seed, -3, 2);
                    (
                        seed,
                        Chunk::new(if candidato { cp } else { cp.offset(1, 0) }),
                    )
                })
                .collect();
            let inicio = Instant::now();
            for (seed, chunk) in &mut blocos {
                gerar(*seed, chunk)
            }
            v.push(inicio.elapsed().as_nanos() / 128);
            assert!(blocos
                .iter()
                .all(|(_, c)| c.blocks().contains(&MATRIZ) == candidato));
        }
        v.sort();
        println!(
            "candidato {candidato} ns/chunk mediana {} p95 {}",
            v[10], v[19]
        );
    }
}
#[test]
fn encantamentos_e_modelos() {
    use jogo_voxel::{
        enchant::{can_enchant, EnchantSet, Enchantment::*},
        mob_model::{camara::partes, model_bounds, MobModelParams},
        mobs::{Mob, MobKind},
    };
    let r = ItemRegistry::new();
    let mut maca = ItemStack::new(&r, MACA, 1);
    for enc in [Densidade, Ruptura, Ventania] {
        assert!(can_enchant(maca, enc, &r));
        assert!(!can_enchant(
            ItemStack::new(&r, ITEM_IRON_SWORD, 1),
            enc,
            &r
        ));
        maca.enchants.set(enc, enc.def().max_level);
    }
    assert!(Densidade.conflicts(Ruptura));
    assert_eq!(EnchantSet::unpack(maca.enchants.pack()), maca.enchants);
    maca.enchants.set(Ruptura, 0);
    let mut mob = Mob::new(MobKind::Zombie, Vec3::ZERO, 11);
    let mut p = Player::new(Vec3::ZERO);
    p.vel.y = -5.;
    p.flying = false;
    p.on_ground = false;
    let mut pico = 6.;
    assert!(golpe(
        &mut mob,
        Vec3::new(1., 0., 0.),
        maca,
        &mut p,
        &mut pico,
        0.
    ));
    assert!(p.vel.y > 0.);
    assert_eq!(pico, 0.);
    {
        let pose = MobModelParams::idle();
        let base = partes(Disparo::Vento, &pose, 0., false);
        let escuro = partes(Disparo::Vento, &pose, 0., true);
        assert!(base.len() < escuro.len());
        let (min, max) = model_bounds(&base);
        assert!(min.y >= -0.05 && max.y <= 2.);
    }
}
#[test]
fn recarga_distante_e_retorno() {
    let (mut w, mut p) = mundo();
    let (cp, _) = local(&w, p.pos).unwrap();
    let k = (cp.x, cp.z);
    let mut s = SurvivalState::new();
    let mut m = vec![];
    let mut r = Redstone::new();
    let origem = p.pos;
    tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    assert_eq!(m.len(), 1);
    p.pos = Vec3::ZERO;
    tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    assert!(m.is_empty());
    assert_eq!(w.camaras.salas[&k].restantes, 6);
    let c = w.camaras.salas.get_mut(&k).unwrap();
    c.restantes = 0;
    c.vivos = 1;
    c.baixa().unwrap();
    for _ in 0..RECARGA {
        tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    }
    p.pos = origem;
    tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    assert_eq!(m.len(), 1);
}
#[test]
fn sinal_e_encerado() {
    use jogo_voxel::{
        block::{BlockId, LEVER_OFF, LEVER_ON},
        math::IVec3,
    };
    let (mut w, p) = mundo();
    let pos = p.pos.block_pos();
    let fonte = pos + IVec3::new(1, 0, 0);
    let mut r = Redstone::new();
    let off = BlockId(BASE + 24 + 4);
    w.set_block_quiet(pos, off);
    for (b, luz) in [
        (LEVER_ON, 15),
        (LEVER_OFF, 15),
        (LEVER_ON, 0),
        (LEVER_OFF, 0),
    ] {
        w.set_block_quiet(fonte, b);
        r.notify(fonte);
        r.tick(&mut w, 0.05);
        let id = w.get_block(pos);
        assert_eq!(w.registry.get(id).emission, luz);
        assert_eq!(oxidar(id), id);
    }
    assert_eq!(w.get_block(pos), off);
    let porta = BlockId(BASE + 16);
    let aberta = sinal(porta, true).unwrap();
    assert!(!w.registry.get(aberta).solid);
    assert_eq!(sinal(aberta, false), Some(porta));
}
#[test]
fn arte_e_receitas() {
    use jogo_voxel::{
        crafting::{find_recipe, recipes},
        texture::{atlas_layers, generate_atlas, TILE_SIZE},
    };
    let a = generate_atlas();
    assert_eq!(
        a.len(),
        (atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize
    );
    assert_eq!(pixel(8, 7, 7)[3], 0);
    let rs = recipes();
    for r in rs
        .iter()
        .filter(|r| r.output.0 >= BASE && r.output.0 <= PRESSAGIO.0)
    {
        let (cells, w, h) = if r.pattern.is_empty() {
            (
                r.ingredients.iter().copied().map(Some).collect::<Vec<_>>(),
                2,
                1,
            )
        } else {
            (r.pattern.clone(), r.width, r.height)
        };
        assert_eq!(find_recipe(&rs, &cells, w, h).unwrap().output, r.output);
    }
}
#[test]
fn custo_tick() {
    let (mut w, mut p) = mundo();
    let (cp, _) = local(&w, p.pos).unwrap();
    let k = (cp.x, cp.z);
    let mut s = SurvivalState::new();
    let mut m = vec![];
    let mut r = Redstone::new();
    let origem = p.pos;
    for (nome, pos) in [("fora", Vec3::ZERO), ("arena", origem)] {
        p.pos = pos;
        let mut amostras = Vec::new();
        for _ in 0..9 {
            let inicio = std::time::Instant::now();
            for _ in 0..10000 {
                std::hint::black_box(tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05));
            }
            amostras.push(inicio.elapsed().as_nanos() / 10000);
        }
        amostras.sort();
        println!("{nome} mediana ns/tick={}", amostras[4]);
    }
    assert_eq!(w.camaras.salas[&k].vivos, 2);
}
#[test]
fn recarga_com_jogador_na_sala_desconta_um_por_tick() {
    // Revisão Muse do PR #153: suspeita de desconto em dobro entre
    // recarga_em() e onda() no tick com jogador dentro. Este teste trava
    // a contabilidade: 1 tick de espera por tick de jogo, nem 0 nem 2.
    let (mut w, mut p) = mundo();
    let (cp, _) = local(&w, p.pos).unwrap();
    let k = (cp.x, cp.z);
    let mut s = SurvivalState::new();
    let mut m = vec![];
    let mut r = Redstone::new();
    tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
    let c = w.camaras.salas.get_mut(&k).unwrap();
    c.restantes = 0;
    c.vivos = 0;
    c.espera = 10;
    for esperado in (0..10).rev() {
        tick(&mut w, &mut p, &mut s, &mut m, &mut r, 0.05);
        assert_eq!(w.camaras.salas[&k].espera, esperado);
    }
}

#[test]
fn qa_geracao_e_save_nao_contaminam_mundo_comum() {
    // Promoção #153: a geração comum agora carimba a câmara no
    // chunk do plano; chunk fora do plano continua limpo e o save
    // sem claim continua sem envelope CAM1.
    let (p, _, _) = plano(7, 0, 0);
    let promovido = jogo_voxel::generation::generate_chunk(7, p);
    assert!(promovido.blocks().contains(&MATRIZ));
    assert!(!promovido.edited);
    let mut chunk = jogo_voxel::generation::generate_chunk(7, p.offset(3, 3));
    assert!(!chunk.blocks().iter().any(|b| (1000..=1133).contains(&b.0)));
    chunk.edited = true;
    let mut comum = World::new(7);
    comum.insert_chunk(chunk);
    let bytes = world_to_bytes(&comum);
    assert_ne!(&bytes[4..8], b"CAM1");
    assert_eq!(world_to_bytes(&world_from_bytes(&bytes).unwrap()), bytes);
    if let Some(path) = std::env::var_os("TECHCRAFT_CAMARA_QA_TEST_FIXTURE") {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(
            std::path::Path::new(&path).with_extension("plain.dvxl")
        ).unwrap();
        std::io::Write::write_all(&mut file, &bytes).unwrap();
    }
    let (qa, _) = mundo();
    let bytes = world_to_bytes(&qa);
    assert_eq!(&bytes[4..8], b"CAM1");
    if let Some(path) = std::env::var_os("TECHCRAFT_CAMARA_QA_TEST_FIXTURE") {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
        std::io::Write::write_all(&mut file, &bytes).unwrap();
    }
    let n = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
    assert!(world_from_bytes(&bytes[16..16+n]).is_err(), "claim sem envelope");
    assert_eq!(world_to_bytes(&world_from_bytes(&bytes).unwrap()), bytes);
    println!("CAMARA_QA_ISOLATION_OK plain_version={:?} prepared=CAM1 bare_rejected=1 reopened=2",
        jogo_voxel::save::save_version_of(&world_to_bytes(&comum)));
}

#[test]
fn agouro_novo_e_legado_reabrem_sem_ajustar_tempo() {
    let (mut w, ..) = mundo();
    for restante in [12_000, 18_000, 17_999, 1] {
        w.camaras.agouro = restante;
        let bytes = world_to_bytes(&w);
        let restored = world_from_bytes(&bytes).unwrap();
        assert_eq!(restored.camaras.agouro, restante);
        assert_eq!(world_to_bytes(&restored), bytes);
    }
}

#[test]
fn qa_envelope_conservador_para_portadores_e_pilhas() {
    use jogo_voxel::save::{game_to_bytes, PlayerSave};
    let w = World::new(7);
    let items = ItemRegistry::new();
    let pos = Vec3::new(0.5, 80.0, 0.5);
    // Both optional scopes conservatively claim an unresolved carrier.
    // The city envelope is outside CAM1; assert the actual inner header
    // rather than discarding a scope or accepting arbitrary version.
    let assert_carrier_envelopes = |bytes:&[u8], opaque:bool| {
        if cfg!(feature="qa-cidade-ancestral") && opaque {
            assert_eq!(&bytes[4..8], b"CTS1");
            let end=bytes.len()-8;
            let n=u32::from_le_bytes(bytes[end..end+4].try_into().unwrap()) as usize;
            assert!(n>=4 && n<=end-8);
            assert_eq!(&bytes[end-n..end-n+4],b"CAM1");
        } else {assert_eq!(&bytes[4..8], b"CAM1");}
    };
    for id in [PRESSAGIO, ITEM_SHULKER_BOX] {
        let mut s = SurvivalState::new();
        s.inventory.slots[0] = Some(ItemStack::new(&items, id, 1));
        let p = PlayerSave::new(pos, 0., 0., pos, s);
        let bytes = game_to_bytes(&w, Some(&p), &Default::default());
        assert_carrier_envelopes(&bytes,id==ITEM_SHULKER_BOX);
        // The packed shulker archive is separate; do not certify its contents.
        if id == PRESSAGIO {
            let g = jogo_voxel::save::game_from_bytes(&bytes).unwrap();
            assert_eq!(g.player.unwrap().survival.inventory.slots[0].unwrap().item, id);
        }
    }
    let mut w = World::new(7);
    let mut c = Chunk::new(plano(7, 0, 0).0);
    c.set(2, 80, 2, jogo_voxel::block::SHULKER_BOX_QA);
    c.edited = true;
    w.insert_chunk(c);
    assert_carrier_envelopes(&world_to_bytes(&w),true);
}

#[test]
fn camara_bogged_uses_native_arrow_and_no_reskin_in_both_modes() {
    use jogo_voxel::{mobs::{MobKind, update_mobs}, mobs_novos::{BOGGED_HEALTH, BOGGED_POISON_TICKS}};
    for ominous in [false,true] {
        let (mut w,mut p)=mundo();let mut survival=SurvivalState::new();let mut mobs=vec![];let mut r=Redstone::new();
        w.camaras.pressagio=ominous;
        for _ in 0..60 { tick(&mut w,&mut p,&mut survival,&mut mobs,&mut r,0.05); }
        assert_eq!(mobs.len(),2);
        let index=mobs.iter().position(|m|m.kind==MobKind::Bogged).unwrap();
        let native=mobs.swap_remove(index);assert_eq!(native.health,BOGGED_HEALTH);
        assert!(w.camaras.perfil(native.id).is_none());
        let id=native.id;let (cp,y)=local(&w,p.pos).unwrap();
        let player=Vec3::new((cp.x*16+5) as f32+0.5,(y+1) as f32,(cp.z*16+4) as f32+0.5);
        let mut native=vec![native];let mut effect=None;
        for _ in 0..200 {
            for proj in update_mobs(&mut native,&w,player,true,-0.5,0.05).projectiles {
                if proj.arrow_effect.is_some() {effect=proj.arrow_effect;break;}
            }
            if effect.is_some(){break;}
        }
        let effect=effect.expect("Bogged da câmara não disparou sua flecha nativa");
        assert_eq!(effect.kind,EffectKind::Poison);assert_eq!(effect.ticks,BOGGED_POISON_TICKS);
        let before=w.camaras.salas[&(cp.x,cp.z)].vivos;
        assert!(w.camaras.morte(id).is_empty());
        let after=w.camaras.salas[&(cp.x,cp.z)].vivos;assert_eq!(before,after+1);
        assert!(w.camaras.morte(id).is_empty());assert_eq!(w.camaras.salas[&(cp.x,cp.z)].vivos,after);
    }
    println!("CHAMBER_BOGGED_NATIVE_OK normal=1 ominous=1 health16=2 arrows80=2 extra_loot=0 reskin=0 duplicate_credit=0");
}
