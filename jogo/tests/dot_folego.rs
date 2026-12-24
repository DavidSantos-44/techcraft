use jogo_voxel::{
    block::{STONE, WATER},
    chunk::{Chunk, ChunkPos},
    item::ItemRegistry,
    math::{IVec3, Vec3},
    physics::Player,
    survival::SurvivalState,
    world::World,
};

fn pool() -> World {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for x in 3..=12 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
            for y in 81..=if x < 9 { 84 } else { 81 } {
                w.set_block_quiet(IVec3::new(x, y, z), WATER);
            }
        }
    }
    w
}

fn advance(
    w: &World,
    p: &mut Player,
    s: &mut SurvivalState,
    r: &ItemRegistry,
    wish: Vec3,
    dt: f32,
) -> f32 {
    p.update(w, wish, false, false, dt);
    s.tick_environment(dt, p.in_water, p.head_in_water, p.in_lava, r)
}

#[test]
fn tanque_fundo_da_primeira_pancada_em_16s_e_nova_em_17s() {
    let world = pool();
    let reg = ItemRegistry::new();
    for hz in [20u32, 60, 165, 180] {
        let dt = 1. / hz as f32;
        let mut p = Player::new(Vec3::new(7.5, 81.0, 8.5));
        let mut s = SurvivalState::new();
        let mut hits = Vec::new();
        for frame in 1..=hz * 18 {
            let damage = advance(&world, &mut p, &mut s, &reg, Vec3::ZERO, dt);
            assert!(p.head_in_water);
            if damage > 0. {
                assert_eq!(damage, 2.);
                hits.push(frame);
            }
        }
        eprintln!("{hz} Hz -> dano nos frames {hits:?}, ar {:.4}", s.air_timer);
        assert_eq!(hits, [16 * hz, 17 * hz, 18 * hz]);
    }
}

#[test]
fn sair_so_com_os_olhos_e_voltar_nao_enche_de_uma_vez() {
    let w = pool();
    let r = ItemRegistry::new();
    let dt = 1. / 60.;
    let mut p = Player::new(Vec3::new(7.5, 81., 8.5));
    let mut s = SurvivalState::new();
    for _ in 0..6 * 60 {
        advance(&w, &mut p, &mut s, &r, Vec3::ZERO, dt);
    }
    let air_drowned = s.air_timer;
    // Começa no interior parado, não na beira que o Java puxa
    // para o patamar inferior. O passo até a superfície é maior.
    let mut emerged = false;
    for _ in 0..45 {
        let before = s.air_timer;
        advance(&w, &mut p, &mut s, &r, Vec3::new(1., 0., 0.), dt);
        if !p.head_in_water {
            eprintln!(
                "ao emergir: corpo={} olhos={} ar {:.4} -> {:.4}",
                p.in_water, p.head_in_water, before, s.air_timer
            );
            assert!(p.in_water && before <= air_drowned);
            assert!((s.air_timer - before - dt * 4.0).abs() < 0.001);
            emerged = true;
            break;
        }
    }
    assert!(emerged);
    for _ in 0..30 {
        advance(&w, &mut p, &mut s, &r, Vec3::ZERO, dt);
    }
    assert!(s.air_timer < 12.);
    let mut dived = false;
    for _ in 0..30 {
        let before = s.air_timer;
        advance(&w, &mut p, &mut s, &r, Vec3::new(-1., 0., 0.), dt);
        if p.head_in_water {
            assert!((before - s.air_timer - dt).abs() < 0.001);
            assert!(s.air_timer < 12.);
            dived = true;
            break;
        }
    }
    assert!(dived);
    assert_eq!(s.health, 20.);
}

#[test]
fn ar_zerado_nao_reaparece_a_cada_dano_e_fase_survive_ao_save() {
    use jogo_voxel::save::{game_from_bytes, game_to_bytes, PlayerSave};
    use std::collections::HashMap;

    let w = pool();
    let r = ItemRegistry::new();
    let pos = Vec3::new(7.5, 81., 8.5);
    let mut p = Player::new(pos);
    let mut s = SurvivalState::new();
    s.air_timer = 0.25;
    let mut original = s.clone();
    for _ in 0..16 {
        assert_eq!(advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05), 0.);
    }
    assert!((-0.551..=-0.549).contains(&s.air_timer));
    let snapshot = |state| {
        game_to_bytes(
            &w,
            Some(&PlayerSave::new(pos, 0., 0., pos, state)),
            &HashMap::new(),
        )
    };
    let saved = snapshot(s.clone());
    assert_eq!(saved.len(), snapshot(original.clone()).len());
    let restored = game_from_bytes(&saved).unwrap();
    assert_eq!(
        restored.versao,
        game_from_bytes(&snapshot(original.clone())).unwrap().versao
    );
    let mut back = restored.player.unwrap().survival;
    assert_eq!(back.air_timer.to_bits(), s.air_timer.to_bits());
    for _ in 0..8 {
        assert_eq!(
            advance(&restored.world, &mut p, &mut back, &r, Vec3::ZERO, 0.05),
            0.
        );
    }
    assert_eq!(
        advance(&restored.world, &mut p, &mut back, &r, Vec3::ZERO, 0.05),
        2.
    );
    assert!(back.air_timer <= 0.0);
    assert_eq!(back.health, 18.);
    // O caminho de respawn mantém o contrato de máximo ar.
    original.air_timer = 3.0;
    original.die_and_respawn();
    assert_eq!(original.air_timer, 15.);
}

#[test]
fn respirar_na_superficie_enche_em_3_75s_e_pocao_nao_recarrega_no_fundo() {
    use jogo_voxel::alchemy::EffectKind;

    let w = pool();
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    s.air_timer = 0.;
    let mut p = Player::new(Vec3::new(10.5, 81., 8.5));
    for _ in 0..74 {
        assert_eq!(advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05), 0.);
        assert!(!p.head_in_water);
    }
    assert!((s.air_timer - 14.8).abs() < 0.001);
    advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05);
    assert!((s.air_timer - 15.).abs() < 0.001);
    advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05);
    assert_eq!(s.air_timer, 15.);
    s.air_timer = 4.;
    p.pos = Vec3::new(7.5, 81., 8.5);
    s.effects.apply(EffectKind::WaterBreathing, 0, 30.);
    for _ in 0..100 {
        assert_eq!(advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05), 0.);
        assert!(p.head_in_water);
    }
    assert_eq!(s.air_timer, 4.);
    s.effects.clear();
    advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05);
    assert_eq!(s.air_timer, 3.95);
}

#[test]
fn emergir_sem_ar_quita_a_fase_negativa_antes_da_primeira_bolha() {
    let w = pool();
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    s.air_timer = -0.8;
    let mut p = Player::new(Vec3::new(10.5, 81., 8.5));
    for expected in [-0.6, -0.4, -0.2, 0.0, 0.2] {
        assert_eq!(advance(&w, &mut p, &mut s, &r, Vec3::ZERO, 0.05), 0.);
        assert!(p.in_water && !p.head_in_water);
        assert!((s.air_timer - expected).abs() < 0.0001);
        let bubbles_points = (s.air_timer / 15.0 * 20.0).clamp(0.0, 20.0);
        if expected <= 0.0 {
            assert!(bubbles_points < 0.0001);
        } else {
            assert!(bubbles_points > 0.);
        }
    }
    assert_eq!(s.health, 20.);
}
