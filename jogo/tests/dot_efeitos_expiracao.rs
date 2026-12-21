use jogo_voxel::{
    alchemy::{EffectKind, EffectSet},
    survival::SurvivalState,
};

#[test]
fn efeitos_periodicos_param_no_instante_de_expiracao() {
    let mut player = SurvivalState::new();
    player.health = 7.0;
    player.hunger = 12.0; // Sem cura natural, apenas regeneração de efeito.
    for (kind, life) in [
        (EffectKind::Poison, 0.5),
        (EffectKind::Wither, 0.5),
        (EffectKind::Regeneration, 3.0),
    ] {
        player.effects.apply(kind, 0, life);
    }
    player.tick(5.0);
    assert_eq!(player.health, 8.0, "só um pulso de cura antes de expirar");
    assert!(player.effects.is_empty());
    player.tick(1.0);
    assert_eq!(player.health, 8.0);
}

#[test]
fn pulso_na_borda_e_resto_restaurado_sao_independentes_do_passo() {
    for kind in [EffectKind::Regeneration, EffectKind::Poison, EffectKind::Wither] {
        let mut uninterrupted = EffectSet::new();
        // Poison II tem intervalo 0.625 s; escolhe uma fase exata para
        // cada efeito para que um pulso ocorra no último instante.
        let interval = jogo_voxel::alchemy::ActiveEffect::new(kind, 1, 1.0)
            .pulse_interval().unwrap();
        uninterrupted.restore(kind, 1, interval * 1.5, interval * 0.5);
        let mut slices = uninterrupted;
        assert_eq!(uninterrupted.tick(16.0), vec![(kind, 2)]);
        assert_eq!(slices.tick(interval * 0.5), vec![(kind, 1)]);
        assert_eq!(slices.tick(interval), vec![(kind, 1)]);
        assert_eq!(uninterrupted, slices);
        assert!(slices.is_empty());
    }
}

#[test]
fn reabrir_preserva_o_resto_mas_nao_age_apos_expirar() {
    use jogo_voxel::{
        math::Vec3,
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        world::World,
    };
    let mut survival = SurvivalState::new();
    survival.effects.restore(EffectKind::Poison, 0, 0.25, 0.5);
    survival.effects.restore(EffectKind::Wither, 0, 0.25, 1.75);
    survival.effects.restore(EffectKind::Regeneration, 0, 0.25, 2.25);
    let world = World::new(7);
    let pos = Vec3::new(0.5, 91.0, 0.5);
    let player = PlayerSave::new(pos, 0.0, 0.0, pos, survival);
    let bytes = game_to_bytes(&world, Some(&player), &Default::default());
    let mut reloaded = game_from_bytes(&bytes).unwrap().player.unwrap().survival.effects;
    assert_eq!(reloaded, player.survival.effects);
    assert_eq!(reloaded.tick(5.0), vec![(EffectKind::Wither, 1), (EffectKind::Regeneration, 1)]);
    assert!(reloaded.is_empty());
    println!("EFFECT_EXPIRY_SAVE_OK poison=0 wither=1 regeneration=1");
}

#[test]
fn entrada_invalida_nao_mancha_relogio_nem_deixa_pulso_preso() {
    let mut effects = EffectSet::new();
    effects.apply(EffectKind::Poison, 0, f32::INFINITY);
    effects.restore(EffectKind::Poison, 0, f32::NAN, 0.0);
    assert!(effects.is_empty());
    effects.restore(EffectKind::Poison, 0, 2.0, f32::INFINITY);
    for invalid in [f32::INFINITY, f32::NAN, -1.0] {
        let before = effects;
        assert!(effects.tick(invalid).is_empty());
        assert_eq!(effects, before);
    }
    assert_eq!(effects.tick(5.0), vec![(EffectKind::Poison, 1)]);
    assert!(effects.is_empty());
}
