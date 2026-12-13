//! Teclas modificadoras e tela cheia (pedido do David, 2026-12-12):
//! Shift = correr, Control = agachar/modificador de mundo,
//! shift-clique de tela e Shift+Q continuam Shift; F11/linha
//! TELA CHEIA alternam e persistem nas configurações.

use jogo_voxel::keys::{
    drop_stack_pressed, sneak_pressed, sprint_pressed, ui_shift_pressed, ModKey,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::physics::{Player, SNEAK_SPEED, SPRINT_SPEED, WALK_SPEED};
use jogo_voxel::shell::{SettingId, Settings};
use jogo_voxel::world::World;
use jogo_voxel::block::STONE;

#[test]
fn shift_corre_e_control_agacha() {
    // Shift (qualquer lado) corre; Control não corre.
    assert!(sprint_pressed([ModKey::ShiftLeft]));
    assert!(sprint_pressed([ModKey::ShiftRight]));
    assert!(!sprint_pressed([ModKey::ControlLeft]));
    assert!(!sprint_pressed([ModKey::ControlRight]));
    assert!(!sprint_pressed([]));

    // Control (qualquer lado) agacha/modifica o mundo; Shift não.
    assert!(sneak_pressed([ModKey::ControlLeft]));
    assert!(sneak_pressed([ModKey::ControlRight]));
    assert!(!sneak_pressed([ModKey::ShiftLeft]));
    assert!(!sneak_pressed([ModKey::ShiftRight]));
    assert!(!sneak_pressed([]));

    // Os dois apertados: cada função enxerga a sua tecla (a casca
    // faz o agachar ganhar do correr).
    let both = [ModKey::ShiftLeft, ModKey::ControlRight];
    assert!(sprint_pressed(both));
    assert!(sneak_pressed(both));
}

#[test]
fn shift_clique_de_tela_e_shift_q_continuam_shift() {
    assert!(ui_shift_pressed([ModKey::ShiftLeft]));
    assert!(ui_shift_pressed([ModKey::ShiftRight]));
    assert!(!ui_shift_pressed([ModKey::ControlLeft]));
    assert!(!ui_shift_pressed([ModKey::ControlRight]));

    assert!(drop_stack_pressed([ModKey::ShiftLeft]));
    assert!(drop_stack_pressed([ModKey::ShiftRight]));
    assert!(!drop_stack_pressed([ModKey::ControlLeft]));
    assert!(!drop_stack_pressed([]));
}

/// Mundo plano de pedra em y=39 (pés do jogador em y=40).
fn flat_world() -> World {
    let mut world = World::new(1);
    for x in -8..=8 {
        for z in -8..=8 {
            world.set_block(IVec3::new(x, 39, z), STONE);
        }
    }
    world
}

fn walk_distance(sprinting: bool, sneaking: bool) -> f32 {
    let world = flat_world();
    let mut player = Player::new(Vec3::new(0.5, 40.0, 0.5));
    player.sprinting = sprinting;
    player.sneaking = sneaking;
    // Assenta no chão primeiro (on_ground do frame anterior manda
    // no sneak), depois mede 1 s andando para +X.
    for _ in 0..30 {
        player.update(&world, Vec3::ZERO, false, sneaking, 1.0 / 60.0);
    }
    assert!(player.on_ground);
    let start_x = player.pos.x;
    for _ in 0..60 {
        player.update(&world, Vec3::new(1.0, 0.0, 0.0), false, sneaking, 1.0 / 60.0);
    }
    player.pos.x - start_x
}

#[test]
fn agachar_no_chao_anda_devagar_e_ganha_do_correr() {
    let andando = walk_distance(false, false);
    assert!((andando - WALK_SPEED).abs() < 0.05, "andando {andando}");

    let correndo = walk_distance(true, false);
    assert!((correndo - SPRINT_SPEED).abs() < 0.05, "correndo {correndo}");

    let agachado = walk_distance(false, true);
    assert!((agachado - SNEAK_SPEED).abs() < 0.05, "agachado {agachado}");
    assert!(agachado < andando);

    // Shift+Control juntos: agachar ganha (não corre agachado).
    let os_dois = walk_distance(true, true);
    assert!((os_dois - SNEAK_SPEED).abs() < 0.05, "os dois {os_dois}");
}

#[test]
fn tela_cheia_alterna_e_persiste() {
    // Nasce desligada; F11 (toggle) liga/desliga devolvendo o estado.
    let mut s = Settings::default();
    assert!(!s.fullscreen);
    assert!(s.toggle_fullscreen());
    assert!(s.fullscreen);
    assert!(!s.toggle_fullscreen());
    assert!(!s.fullscreen);

    // Linha das configurações: rótulo, valor e ajuste nos dois
    // sentidos (booleano alterna, igual ao F11).
    assert_eq!(SettingId::Fullscreen.label(), "TELA CHEIA");
    assert!(SettingId::ALL.contains(&SettingId::Fullscreen));
    assert_eq!(s.value_text(SettingId::Fullscreen), "NÃO");
    s.adjust(SettingId::Fullscreen, 1);
    assert!(s.fullscreen);
    assert_eq!(s.value_text(SettingId::Fullscreen), "SIM");
    s.adjust(SettingId::Fullscreen, -1);
    assert!(!s.fullscreen);
    s.adjust(SettingId::Fullscreen, 0);
    assert!(!s.fullscreen, "dir 0 não mexe");

    // Persistência: round-trip pelo texto chave=valor.
    s.fullscreen = true;
    let text = s.to_text();
    assert!(text.contains("fullscreen=true"), "{text}");
    assert_eq!(Settings::from_text(&text), s);
    s.fullscreen = false;
    assert!(s.to_text().contains("fullscreen=false"));
    assert_eq!(Settings::from_text(&s.to_text()), s);

    // Apelido pt-BR e valores tolerantes; lixo mantém o padrão.
    assert!(Settings::from_text("tela_cheia=sim\n").fullscreen);
    assert!(Settings::from_text("fullscreen=1\n").fullscreen);
    assert!(!Settings::from_text("fullscreen=talvez\n").fullscreen);
    assert!(!Settings::from_text("").fullscreen);
}
