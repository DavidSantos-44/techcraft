use jogo_voxel::{
    block::STONE,
    chunk::{Chunk, ChunkPos},
    math::{IVec3, Vec3},
    physics::Player,
    survival::SurvivalState,
    world::World,
};

fn track() -> World {
    let mut w = World::new(17);
    for x in 0..33 {
        w.insert_chunk(Chunk::new(ChunkPos::new(x, 0)));
    }
    for x in 3..520 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    w
}

fn start(w: &World) -> (Player, SurvivalState) {
    let mut p = Player::new(Vec3::new(8.5, 81., 8.5));
    p.update(w, Vec3::ZERO, false, false, 1. / 60.);
    assert!(p.on_ground);
    let mut s = SurvivalState::new();
    s.saturation = 0.;
    (p, s)
}

fn advance(w: &World, p: &mut Player, s: &mut SurvivalState, wish: Vec3, jump: bool, dt: f32) {
    let before = p.pos;
    let launched = p.update_with_jump_event(w, wish, jump, p.sneaking, dt);
    let moved = p.pos - before;
    let horizontal = (moved.x * moved.x + moved.z * moved.z).sqrt();
    s.record_land_movement(horizontal, p.sprinting, p.on_ground, launched);
    s.tick(dt);
}

#[test]
fn caminhar_quatrocentos_blocos_nao_gasta_fome_nem_saturacao() {
    let w = track();
    let (mut p, mut s) = start(&w);
    for _ in 0..6000 {
        advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), false, 1. / 60.);
    }
    eprintln!(
        "caminhada: {:.2}m fome {} armaz {:.3}",
        p.pos.x - 8.5,
        s.hunger,
        s.exhaustion
    );
    assert!((429.0..431.0).contains(&(p.pos.x - 8.5)));
    assert_eq!((s.hunger, s.exhaustion), (20., 0.));
}

#[test]
fn pulo_correndo_custa_020_no_impulso_e_o_ar_nao_cobra_corrida() {
    let w = track();
    let (mut p, mut s) = start(&w);
    p.sprinting = true;
    advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), true, 1. / 60.);
    let launch = s.exhaustion;
    assert!(!p.on_ground);
    for _ in 0..15 {
        advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), true, 1. / 60.);
        assert!(!p.on_ground);
    }
    eprintln!(
        "pulo correndo: após impulso {:.3}, após 15 passos em voo {:.3}",
        launch, s.exhaustion
    );
    assert!((launch - 0.2).abs() < 0.0001);
    assert_eq!(s.exhaustion, launch);
}

#[test]
fn parado_sem_regeneracao_nao_gasta() {
    let w = track();
    let (mut p, mut s) = start(&w);
    s.hunger = 7.;
    s.exhaustion = 3.2;
    for _ in 0..240 {
        advance(&w, &mut p, &mut s, Vec3::ZERO, false, 1. / 60.);
    }
    assert_eq!((s.hunger, s.exhaustion), (7., 3.2));
}

#[test]
fn agachar_na_pista_preserva_saturacao_e_pulo_normal_gasta_005() {
    let w = track();
    let (mut p, mut s) = start(&w);
    s.saturation = 2.5;
    s.exhaustion = 3.9;
    p.sneaking = true;
    for _ in 0..1200 {
        advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), false, 1. / 60.);
    }
    assert!((25.9..26.1).contains(&(p.pos.x - 8.5)));
    assert_eq!((s.hunger, s.saturation, s.exhaustion), (20., 2.5, 3.9));
    p.sneaking = false;
    advance(&w, &mut p, &mut s, Vec3::ZERO, true, 1. / 60.);
    assert!((s.exhaustion - 3.95).abs() < 0.0001);
}

#[test]
fn corrida_gasta_na_saturacao_por_distancia_e_parar_conserva_restante() {
    let w = track();
    for hz in [20u32, 60, 165, 180] {
        let (mut p, mut s) = start(&w);
        let dt = 1. / hz as f32;
        s.saturation = 2.;
        p.sprinting = true;
        for _ in 0..hz * 8 {
            advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), false, dt);
        }
        let meters = p.pos.x - 8.5;
        eprintln!(
            "{hz} Hz chão: {meters:.4}m, fome {}, saturação {}, exaustão {:.4}",
            s.hunger, s.saturation, s.exhaustion
        );
        assert!((44.7..44.9).contains(&meters));
        assert_eq!((s.hunger, s.saturation), (20., 1.));
        assert!((s.exhaustion - (meters * 0.1 - 4.0)).abs() < 0.0001);
        let snapshot = (p.pos, s.hunger, s.saturation, s.exhaustion);
        p.sprinting = false;
        for _ in 0..hz * 5 {
            advance(&w, &mut p, &mut s, Vec3::ZERO, false, dt);
        }
        assert_eq!((p.pos, s.hunger, s.saturation, s.exhaustion), snapshot);
    }
}

#[test]
fn sprint_bloqueado_por_parede_nao_cobra_com_w_e_shift() {
    let mut w = track();
    for y in 81..=84 {
        w.set_block_quiet(IVec3::new(9, y, 8), STONE);
    }
    let (mut p, mut s) = start(&w);
    p.sprinting = true;
    for _ in 0..60 {
        advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), false, 1. / 60.);
    }
    let snapshot = (p.pos, s.hunger, s.saturation, s.exhaustion);
    for _ in 0..120 {
        advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), false, 1. / 60.);
    }
    assert_eq!((p.pos, s.hunger, s.saturation, s.exhaustion), snapshot);
}

#[test]
fn trajetos_ate_limiar_de_fome_preservam_controle_existente() {
    let w = track();
    for jump in [false, true] {
        let (mut p, mut s) = start(&w);
        s.hunger = 7.;
        for _ in 0..1500 {
            p.sprinting = s.can_sprint();
            advance(&w, &mut p, &mut s, Vec3::new(1., 0., 0.), jump, 1. / 60.);
            if !s.can_sprint() {
                break;
            }
        }
        let meters = p.pos.x - 8.5;
        assert_eq!(s.hunger, 6.);
        eprintln!("Chegou a 6 de fome: jump={jump}, distância {meters:.3}m");
        if jump {
            assert!((45.0..65.0).contains(&meters));
        } else {
            assert!((39.9..40.2).contains(&meters));
        }
    }
}
