//! Promoção QA->normal das Câmaras de Desafio (#153) e da Cidade
//! Ancestral (#154): geração comum determinística (sem preparo QA
//! explícito), entrada, raridade, loot ponderado e persistência.
//! A regressão da cena QA/T continua nos testes `camaras` e
//! `cidade_ancestral`.
#![cfg(all(feature = "qa-camaras", feature = "qa-cidade-ancestral"))]
use jogo_voxel::{
    block::{AIR, CHEST},
    camara_desafio::{self as cd, Ciclo},
    chunk::ChunkPos,
    cidade_ancestral::{self as ca, Retorno},
    generation::generate_chunk,
    item::*,
    math::{IVec3, Vec3},
    save::{world_from_bytes, world_to_bytes},
    structures::{activate_structures, StructureState},
    world::World,
};
use std::collections::HashMap;

#[test]
fn camara_gera_na_geracao_comum_com_entrada() {
    for seed in [0u64, 7, 42, u64::MAX] {
        let (p, y, _) = cd::plano(seed, 0, 0);
        // Raridade: uma candidata por região de 16x16 chunks,
        // deslocada 2..=13, cota profunda plausível.
        assert!((2..=13).contains(&p.x) && (2..=13).contains(&p.z));
        assert!((32..60).contains(&y));
        let a = generate_chunk(seed, p);
        let b = generate_chunk(seed, p);
        assert_eq!(a.blocks(), b.blocks(), "geração não determinística");
        for id in [cd::MATRIZ, cd::COFRE, cd::ECLIPSE] {
            assert_eq!(a.blocks().iter().filter(|&&x| x == id).count(), 1);
        }
        assert!(!a.edited, "geração comum não é edição do jogador");
        // Porta sul da galeria + corredor no chunk vizinho.
        assert_eq!(a.get(7, y + 3, 15), AIR);
        assert_eq!(a.get(8, y + 4, 15), AIR);
        let corredor = generate_chunk(seed, p.offset(0, 1));
        for lz in 0..8 {
            assert_eq!(corredor.get(7, y + 3, lz), AIR);
            assert_eq!(corredor.get(8, y + 4, lz), AIR);
            assert_ne!(corredor.get(7, y + 2, lz), AIR, "piso do corredor");
            assert_ne!(corredor.get(6, y + 3, lz), AIR, "parede do corredor");
        }
        // Chunk fora do plano/corredor não ganha matriz.
        let longe = generate_chunk(seed, p.offset(3, 3));
        assert!(!longe.blocks().contains(&cd::MATRIZ));
    }
    println!("PROMOCAO_CAMARA_GERACAO_OK seeds=4 entrada=1 raridade=1x16x16chunks");
}

#[test]
fn cidade_gera_na_geracao_comum_com_saque() {
    let seed = 7;
    let c = ca::ruinas::centro(seed, 0, 0);
    // Raridade: um centro por distrito de 40x40 chunks, fundo.
    assert!((104..=520).contains(&c.x) && (104..=520).contains(&c.z));
    assert!((22..34).contains(&c.y));
    let natural = c + IVec3::new(3, 1, 9);
    let cp = ChunkPos::from_world(natural.x, natural.z);
    let a = generate_chunk(seed, cp);
    assert_eq!(a.blocks(), generate_chunk(seed, cp).blocks());
    assert!(!a.edited);
    let mut w = World::new(seed);
    w.insert_chunk(a);
    assert_eq!(w.get_block(natural), ca::GRITADOR);
    assert!(w.gritador_natural(natural), "gritador gerado pode invocar");
    // Baús da torre existem na geração comum e entregam saque uma vez.
    let bau = ca::ruinas::baus(c)[0];
    let mut w2 = World::new(seed);
    w2.insert_chunk(generate_chunk(seed, ChunkPos::from_world(bau.x, bau.z)));
    assert_eq!(w2.get_block(bau), CHEST);
    let items = ItemRegistry::new();
    let mut state = StructureState::default();
    let mut chests = HashMap::new();
    let n = activate_structures(seed, &w2, &mut chests, &mut state, &items, bau.x as f32, bau.z as f32);
    assert_eq!(n, 1);
    let pilhas: Vec<_> = chests[&bau].slots.iter().flatten().collect();
    assert!(pilhas.iter().any(|s| s.item == ITEM_IRON_BOOTS
        && s.enchants.level(jogo_voxel::enchant::Enchantment::PassoVelado) > 0));
    assert!(pilhas.iter().any(|s| s.item == ca::FRAGMENTO));
    let n2 = activate_structures(seed, &w2, &mut chests, &mut state, &items, bau.x as f32, bau.z as f32);
    assert_eq!(n2, 0, "saque não duplica");
    println!("PROMOCAO_CIDADE_GERACAO_OK raridade=1x40x40chunks bau=1 saque_unico=1");
}

#[test]
fn persistencia_normal_camara_e_cidade() {
    // Câmara: sala ativa + cofre aberto sobrevivem ao save/load a
    // partir de chunk da geração comum (sem preparo QA).
    let (p, _y, _) = cd::plano(7, 0, 0);
    let mut w = World::new(7);
    w.insert_chunk(generate_chunk(7, p));
    let ciclo = w.camaras.salas.entry((p.x, p.z)).or_default();
    ciclo.entrar(1, false);
    assert!(ciclo.onda());
    assert!(ciclo.abrir_sorteado(1, false, cd::CHAVE, 12345).is_some());
    let got = world_from_bytes(&world_to_bytes(&w)).unwrap();
    let ciclo = &got.camaras.salas[&(p.x, p.z)];
    assert_eq!(ciclo.restantes + ciclo.vivos, 6);
    assert!(ciclo.abertos.contains(&(false, 1)));

    // Cidade: 4 avisos invocam o guardião; avisos e guardião
    // persistem (CTS1) a partir do chunk comum.
    let c = ca::ruinas::centro(7, 0, 0);
    let natural = c + IVec3::new(3, 1, 9);
    let mut w = World::new(7);
    w.insert_chunk(generate_chunk(7, ChunkPos::from_world(natural.x, natural.z)));
    for aviso in 1..=4 {
        ca::gritar(&mut w, natural, ca::meio(natural), &mut Retorno::default());
        assert_eq!(w.cidade.avisos, aviso);
        for _ in 0..200 {
            ca::avancar(&mut w, Some(ca::meio(natural)), 0.05);
        }
    }
    assert!(w.cidade.guardiao.is_some(), "4º aviso invoca o guardião");
    let got = world_from_bytes(&world_to_bytes(&w)).unwrap();
    assert_eq!(got.cidade.avisos, 4);
    assert!(got.cidade.guardiao.is_some());
    assert!(got.gritador_natural(natural));
    println!("PROMOCAO_PERSISTENCIA_OK camara_sala=1 cofre=1 avisos=4 guardiao=1");
}

#[test]
fn loot_ponderado_deterministico_e_raro() {
    // Cofre comum nunca dá núcleo/molde; eclipse dá núcleo raro.
    let (mut nucleo, mut molde, mut pressagio) = (0, 0, 0);
    for sorteio in 0..2000u64 {
        let mut comum = Ciclo::default();
        let saque = comum.abrir_sorteado(1, false, cd::CHAVE, sorteio).unwrap();
        assert!(!saque.iter().any(|(i, _)| *i == cd::NUCLEO));
        pressagio += saque.iter().any(|(i, _)| *i == cd::PRESSAGIO) as u32;
        // Determinístico: mesmo sorteio, mesmo saque.
        let mut de_novo = Ciclo::default();
        assert_eq!(de_novo.abrir_sorteado(1, false, cd::CHAVE, sorteio).unwrap(), saque);
        let mut eclipse = Ciclo::default();
        let saque = eclipse.abrir_sorteado(1, true, cd::SOMBRIA, sorteio).unwrap();
        nucleo += saque.iter().any(|(i, _)| *i == cd::NUCLEO) as u32;
        molde += saque
            .iter()
            .any(|(i, _)| matches!(*i, ITEM_TRIM_BOLT | ITEM_TRIM_FLOW)) as u32;
    }
    assert!(nucleo > 0 && nucleo < 600, "núcleo raro mas possível: {nucleo}/2000");
    assert!(molde > 0 && pressagio > 0);
    // Chave errada não consome a abertura.
    let mut ciclo = Ciclo::default();
    assert!(ciclo.abrir_sorteado(1, true, cd::CHAVE, 1).is_none());
    assert!(ciclo.abrir_sorteado(1, true, cd::SOMBRIA, 1).is_some());
    assert!(ciclo.abrir_sorteado(1, true, cd::SOMBRIA, 2).is_none());

    // Cidade: molde silêncio raro, botas sempre com Passo velado.
    let items = ItemRegistry::new();
    let mut silencio = 0;
    for i in 0..500 {
        let saque = ca::ruinas::saque(7, IVec3::new(i * 37, 23, i * 91), &items);
        assert!(saque.iter().any(|s| s.item == ITEM_IRON_BOOTS
            && s.enchants.level(jogo_voxel::enchant::Enchantment::PassoVelado) > 0));
        silencio += saque.iter().any(|s| s.item == ITEM_TRIM_SILENCE) as u32;
    }
    assert!(silencio > 0 && silencio < 125, "silêncio raro: {silencio}/500");
    println!("PROMOCAO_LOOT_OK nucleo={nucleo}/2000 molde={molde}/2000 pressagio={pressagio}/2000 silencio={silencio}/500");
}

#[test]
fn combate_da_sala_no_mundo_comum() {
    // A matriz gerada ativa a onda pelo tick de combate (breeze
    // provisório + bogged de MobKind próprio) sem cena QA.
    let (p, y, _) = cd::plano(7, 0, 0);
    let mut w = World::new(7);
    w.insert_chunk(generate_chunk(7, p));
    let mut player = jogo_voxel::physics::Player::new(Vec3::new(
        (p.x * 16 + 8) as f32 + 0.5,
        (y + 3) as f32,
        (p.z * 16 + 13) as f32 + 0.5,
    ));
    let mut survival = jogo_voxel::survival::SurvivalState::new();
    let mut mobs = vec![];
    let mut redstone = jogo_voxel::redstone::Redstone::default();
    for _ in 0..40 {
        cd::combate::tick(&mut w, &mut player, &mut survival, &mut mobs, &mut redstone, 0.05);
    }
    assert!(!mobs.is_empty(), "onda da matriz comum não nasceu");
    println!("PROMOCAO_COMBATE_OK mobs={}", mobs.len());
}
