//! Testes da animação procedural pura (`anim.rs`): viewmodel, rachadura,
//! partículas, gait de mob, drop e vento. Sem GPU — tudo determinístico.

use jogo_voxel::anim::*;
use jogo_voxel::math::{IVec3, Vec3};

const DT: f32 = 1.0 / 60.0;

fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

// ---------------------------------------------------------------- viewmodel

#[test]
fn swing_comeca_termina_e_volta_a_pose_base() {
    let mut vm = ViewmodelAnim::new();
    assert!(!vm.is_swinging());
    assert_eq!(vm.swing_progress(), None);

    vm.trigger_swing();
    assert!(vm.is_swinging());
    // No instante inicial o envelope é 0: ainda na pose base (só idle).
    let (off0, rot0) = vm.transform();
    assert!(off0[1].abs() < 0.01, "offset inicial {off0:?}");
    assert!(rot0[0].abs() < 0.01, "pitch inicial {rot0:?}");

    // Meio do swing: item bem abaixado e inclinado.
    let mut t = 0.0;
    while t < SWING_DURATION / 2.0 {
        vm.update(DT, 0.0, true);
        t += DT;
    }
    let (off_mid, rot_mid) = vm.transform();
    assert!(off_mid[1] < -0.12, "meio do swing devia abaixar: {off_mid:?}");
    assert!(off_mid[0] < -0.05, "meio do swing devia ir p/ esquerda: {off_mid:?}");
    assert!(rot_mid[0] < -0.5, "pitch do golpe: {rot_mid:?}");

    // Passada a duração, acabou e voltou à pose base (só idle sway).
    while vm.is_swinging() {
        vm.update(DT, 0.0, true);
    }
    assert_eq!(vm.swing_progress(), None);
    let (off_end, rot_end) = vm.transform();
    assert!(off_end[0].abs() < 0.01 && off_end[1].abs() < 0.01, "{off_end:?}");
    assert!(rot_end[0].abs() < 0.02, "{rot_end:?}");
}

#[test]
fn swing_reinicia_no_meio() {
    let mut vm = ViewmodelAnim::new();
    vm.trigger_swing();
    for _ in 0..10 {
        vm.update(DT, 0.0, true);
    }
    let before = vm.swing_progress().unwrap();
    assert!(before > 0.3);
    vm.trigger_swing();
    assert!(approx(vm.swing_progress().unwrap(), 0.0, 1e-6));
}

#[test]
fn bob_proporcional_a_velocidade_e_zero_parado() {
    // Parado: amplitude zero, transform é só idle (milímetros).
    let mut parado = ViewmodelAnim::new();
    for _ in 0..120 {
        parado.update(DT, 0.0, true);
    }
    assert_eq!(parado.bob_amount(), 0.0);
    let (off, _) = parado.transform();
    assert!(off[0].abs() < 0.01 && off[1].abs() < 0.01, "{off:?}");

    // Metade da velocidade de referência -> ~metade da amplitude.
    let mut lento = ViewmodelAnim::new();
    let mut rapido = ViewmodelAnim::new();
    for _ in 0..180 {
        lento.update(DT, BOB_FULL_SPEED / 2.0, true);
        rapido.update(DT, BOB_FULL_SPEED, true);
    }
    assert!(approx(lento.bob_amount(), 0.5, 0.05), "{}", lento.bob_amount());
    assert!(approx(rapido.bob_amount(), 1.0, 0.05), "{}", rapido.bob_amount());

    // Andando, o offset realmente oscila (não fica grudado num valor).
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for _ in 0..120 {
        rapido.update(DT, BOB_FULL_SPEED, true);
        let (off, _) = rapido.transform();
        min_y = min_y.min(off[1]);
        max_y = max_y.max(off[1]);
    }
    assert!(max_y - min_y > 0.02, "bob devia oscilar: {min_y}..{max_y}");

    // Parar faz a amplitude decair até zero (sem pulo, mas chega lá).
    for _ in 0..180 {
        rapido.update(DT, 0.0, true);
    }
    assert_eq!(rapido.bob_amount(), 0.0);

    // No ar não há bob, mesmo rápido.
    let mut no_ar = ViewmodelAnim::new();
    for _ in 0..180 {
        no_ar.update(DT, 6.0, false);
    }
    assert_eq!(no_ar.bob_amount(), 0.0);
}

#[test]
fn dip_de_pouso_e_equip_abaixa_e_volta() {
    let mut vm = ViewmodelAnim::new();
    vm.trigger_land(1.0);
    for _ in 0..8 {
        vm.update(DT, 0.0, true);
    }
    let (off, _) = vm.transform();
    assert!(off[1] < -0.08, "dip de pouso forte: {off:?}");
    for _ in 0..60 {
        vm.update(DT, 0.0, true);
    }
    let (off, _) = vm.transform();
    assert!(off[1].abs() < 0.01, "dip devia ter acabado: {off:?}");

    // Pouso suave mergulha menos que pouso forte.
    let mut suave = ViewmodelAnim::new();
    suave.trigger_land(0.0);
    for _ in 0..8 {
        suave.update(DT, 0.0, true);
    }
    assert!(suave.transform().0[1] > off[1] - 0.2);
    assert!(suave.transform().0[1] > -0.08, "{:?}", suave.transform().0);
}

// ---------------------------------------------------------------- rachadura

#[test]
fn crack_stage_limites_e_monotonico() {
    assert_eq!(crack_stage(0.0), None);
    assert_eq!(crack_stage(-0.5), None);
    assert_eq!(crack_stage(f32::NAN), None);
    assert_eq!(crack_stage(0.01), Some(0));
    assert_eq!(crack_stage(1.0), Some(CRACK_STAGES - 1));
    assert_eq!(crack_stage(2.0), Some(CRACK_STAGES - 1));

    let mut prev = 0usize;
    let mut seen = [false; CRACK_STAGES];
    for i in 1..=1000 {
        let stage = crack_stage(i as f32 / 1000.0).unwrap();
        assert!(stage >= prev, "regrediu em {i}: {prev} -> {stage}");
        assert!(stage < CRACK_STAGES);
        seen[stage] = true;
        prev = stage;
    }
    assert!(seen.iter().all(|s| *s), "todos os estágios aparecem: {seen:?}");
}

// ---------------------------------------------------------------- partículas

#[test]
fn particulas_respeitam_teto() {
    let mut ps = ParticleSystem::new(50, 42);
    let spawned = ps.spawn_burst(Vec3::ZERO, 3, 200, 2.0, 10.0, 1.0);
    assert_eq!(spawned, 50);
    assert_eq!(ps.len(), 50);
    // Cheio: nada mais nasce até morrer alguma.
    assert_eq!(ps.burst_break(IVec3::new(0, 0, 0), 3), 0);
    assert_eq!(ps.len(), 50);

    // Encolher o teto (troca de preset) descarta o excedente na hora.
    ps.set_cap(10);
    assert_eq!(ps.len(), 10);
    assert_eq!(ps.cap(), 10);
}

#[test]
fn particulas_morrem_apos_a_vida() {
    let mut ps = ParticleSystem::new(100, 7);
    ps.spawn_burst(Vec3::ZERO, 3, 20, 1.0, 0.0, 0.5);
    assert_eq!(ps.len(), 20);
    // Vida varia 0,6x–1,4x de 0,5 s: em 0,2 s todas vivas...
    for _ in 0..12 {
        ps.update(DT);
    }
    assert_eq!(ps.len(), 20);
    // ...e depois de 1 s (acima do máximo 0,7 s) nenhuma sobra.
    for _ in 0..60 {
        ps.update(DT);
    }
    assert!(ps.is_empty());
}

#[test]
fn burst_gera_quantidade_esperada_e_densidade_escala() {
    let mut ps = ParticleSystem::new(10_000, 99);
    assert_eq!(ps.burst_break(IVec3::new(1, 2, 3), 3), 28);
    assert_eq!(ps.burst_place(IVec3::new(1, 2, 3), 3), 10);
    assert_eq!(ps.burst_hit(Vec3::ZERO, 3), 8);
    assert_eq!(ps.burst_step(Vec3::ZERO, 3, Vec3::new(1.0, 0.0, 0.0)), 3);
    // Pouso: intensidade 0 -> 6, intensidade 1 -> 24.
    assert_eq!(ps.burst_land(Vec3::ZERO, 3, 0.0), 6);
    assert_eq!(ps.burst_land(Vec3::ZERO, 3, 1.0), 24);

    // Densidade metade (preset leve) corta as receitas pela metade.
    ps.set_density(0.5);
    assert_eq!(ps.burst_break(IVec3::new(0, 0, 0), 3), 14);
    // spawn_burst explícito ignora a densidade.
    assert_eq!(ps.spawn_burst(Vec3::ZERO, 3, 5, 1.0, 10.0, 1.0), 5);
    // Densidade zero desliga as receitas.
    ps.set_density(0.0);
    assert_eq!(ps.burst_break(IVec3::new(0, 0, 0), 3), 0);
}

#[test]
fn particulas_caem_com_gravidade_e_pousam_no_chao() {
    let mut ps = ParticleSystem::new(10, 5);
    ps.spawn_particle(Particle {
        pos: Vec3::new(0.0, 2.0, 0.0),
        vel: Vec3::ZERO,
        tile: 3,
        tint: [1.0, 1.0, 1.0],
        age: 0.0,
        life: 10.0,
        size: 0.1,
        gravity: 20.0,
        drag: 0.0,
    });
    // Sem chão: cai abaixo de zero.
    let mut livre = ps.clone();
    for _ in 0..60 {
        livre.update(DT);
    }
    assert!(livre.particles()[0].pos.y < 0.0);

    // Com chão em y=0: assenta em cima (size/2) e para de cair.
    for _ in 0..180 {
        ps.update_with_ground(DT, |_| Some(0.0));
    }
    let p = ps.particles()[0];
    assert!(approx(p.pos.y, 0.05, 0.01), "y={}", p.pos.y);
    assert!(approx(p.vel.y, 0.0, 0.01), "vel.y={}", p.vel.y);
}

#[test]
fn particulas_deterministicas_com_mesma_seed() {
    let run = |seed: u64| {
        let mut ps = ParticleSystem::new(500, seed);
        ps.burst_break(IVec3::new(3, 64, -2), 3);
        ps.burst_land(Vec3::new(0.5, 64.0, 0.5), 2, 0.8);
        for _ in 0..30 {
            ps.update(DT);
        }
        ps.particles().to_vec()
    };
    assert_eq!(run(1234), run(1234), "mesma seed = mesmo resultado");
    assert_ne!(run(1234), run(4321), "seed diferente = explosão diferente");
}

#[test]
fn alpha_some_no_fim_da_vida() {
    let mut p = Particle {
        pos: Vec3::ZERO,
        vel: Vec3::ZERO,
        tile: 0,
        tint: [1.0, 1.0, 1.0],
        age: 0.0,
        life: 1.0,
        size: 0.05,
        gravity: 0.0,
        drag: 0.0,
    };
    assert_eq!(p.alpha(), 1.0);
    p.age = 0.85;
    assert!(approx(p.alpha(), 0.5, 0.01));
    p.age = 1.0;
    assert_eq!(p.alpha(), 0.0);
}

// ---------------------------------------------------------------- gait

#[test]
fn gait_pernas_em_antifase() {
    for i in 0..64 {
        let phase = i as f32 * 0.37;
        let (l, r) = leg_swing(phase, 2.5);
        assert!(approx(l, -r, 1e-6), "fase {phase}: {l} vs {r}");
    }
    // Pico da passada: pernas bem abertas em sentidos opostos.
    let (l, r) = leg_swing(std::f32::consts::FRAC_PI_2, GAIT_FULL_SPEED);
    assert!(approx(l, LEG_MAX_SWING, 1e-5));
    assert!(approx(r, -LEG_MAX_SWING, 1e-5));
}

#[test]
fn gait_amplitude_cresce_com_velocidade_e_zero_parado() {
    assert_eq!(leg_amplitude(0.0), 0.0);
    let a1 = leg_amplitude(0.8);
    let a2 = leg_amplitude(1.6);
    let a3 = leg_amplitude(3.2);
    assert!(0.0 < a1 && a1 < a2 && a2 < a3, "{a1} {a2} {a3}");
    // Satura: correr mais não abre a perna além do máximo.
    assert_eq!(leg_amplitude(10.0), LEG_MAX_SWING);

    // Parado: pernas neutras, só idle pequeno (respiração/cabeça).
    let pose = mob_pose(3.7, 123.4, 0.0, 42);
    assert_eq!(pose.leg_l, 0.0);
    assert_eq!(pose.leg_r, 0.0);
    assert!(pose.body_y.abs() <= 0.01, "respiração: {}", pose.body_y);
    assert!(pose.head_yaw.abs() <= 0.28, "olhar ao redor: {}", pose.head_yaw);

    // Andando: corpo sobe no meio do ciclo e braços opõem as pernas.
    let pose = mob_pose_phase(0.0, std::f32::consts::FRAC_PI_2, 2.5, 42, 0.0, None);
    assert!(pose.leg_l > 0.3 && pose.leg_r < -0.3, "{pose:?}");
    assert!(pose.arm_l < 0.0 && pose.arm_r > 0.0, "braços opostos: {pose:?}");
    assert!(pose.body_y > 0.02, "bob do corpo: {}", pose.body_y);
}

#[test]
fn gait_fase_por_distancia_bate_com_walk_phase() {
    // Mesmo fator 2,2 rad/bloco que mobs.rs usa no walk_phase.
    assert!(approx(gait_phase(10.0), 22.0, 1e-4));
    let por_dist = mob_pose(1.0, 10.0, 2.0, 7);
    let por_fase = mob_pose_phase(1.0, 22.0, 2.0, 7, 0.0, None);
    assert_eq!(por_dist, por_fase);
}

#[test]
fn zumbi_bracos_levantados_e_golpe() {
    // arm_raise=1: braços esticados para a frente mesmo parado.
    let pose = mob_pose_phase(0.0, 0.0, 0.0, 1, 1.0, None);
    assert!(pose.arm_l > 1.3 && pose.arm_r > 1.3, "{pose:?}");
    // Meio do golpe os braços descem mais (cortando).
    let golpe = mob_pose_phase(0.0, 0.0, 0.0, 1, 1.0, Some(0.5));
    assert!(golpe.arm_l > pose.arm_l + 0.5, "{golpe:?} vs {pose:?}");
    // Começo/fim do golpe = pose base.
    let inicio = mob_pose_phase(0.0, 0.0, 0.0, 1, 1.0, Some(0.0));
    assert!(approx(inicio.arm_l, pose.arm_l, 1e-6));
}

#[test]
fn idle_dessincroniza_por_seed_mas_e_deterministico() {
    let a = mob_pose(5.0, 0.0, 0.0, 111);
    let b = mob_pose(5.0, 0.0, 0.0, 222);
    assert_ne!(a.head_yaw, b.head_yaw);
    assert_eq!(a, mob_pose(5.0, 0.0, 0.0, 111));
}

// ---------------------------------------------------------------- drop/vento

#[test]
fn drop_bob_oscila_em_faixa_e_gira() {
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for i in 0..600 {
        let (y, yaw) = drop_pose(i as f32 * DT, 9);
        assert!((0.0..=0.10).contains(&y), "y fora da faixa: {y}");
        assert!((0.0..std::f32::consts::TAU).contains(&yaw), "yaw: {yaw}");
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    assert!(max_y - min_y > 0.08, "bob devia oscilar: {min_y}..{max_y}");
    // Gira: yaw muda com o tempo; seeds diferentes dessincronizam.
    assert_ne!(drop_pose(1.0, 9).1, drop_pose(2.0, 9).1);
    assert_ne!(drop_pose(1.0, 9), drop_pose(1.0, 10));
    assert_eq!(drop_pose(1.0, 9), drop_pose(1.0, 9));
}

#[test]
fn vento_limitado_e_zero_sem_forca() {
    assert_eq!(sway_offset(Vec3::new(10.0, 64.0, -3.0), 5.0, 0.0), Vec3::ZERO);
    for i in 0..200 {
        let pos = Vec3::new(i as f32 * 0.7, 64.0, i as f32 * -1.3);
        let off = sway_offset(pos, i as f32 * 0.11, 1.0);
        assert!(off.x.abs() <= 0.06 && off.z.abs() <= 0.06, "{off:?}");
        assert!(off.y.abs() <= 0.02, "{off:?}");
    }
    // Peso por altura: base presa, topo livre, monotônico.
    assert_eq!(foliage_sway_weight(0.0), 0.0);
    assert_eq!(foliage_sway_weight(1.0), 1.0);
    assert!(foliage_sway_weight(0.5) < 0.5);
}

#[test]
fn entradas_invalidas_nao_geram_nan() {
    let mut vm = ViewmodelAnim::new();
    vm.update(f32::NAN, f32::INFINITY, true);
    vm.trigger_land(f32::NAN);
    let (off, rot) = vm.transform();
    assert!(off.iter().chain(rot.iter()).all(|v| v.is_finite()));

    let pose = mob_pose(f32::NAN, f32::INFINITY, f32::NAN, 0);
    assert!(pose.leg_l.is_finite() && pose.body_y.is_finite());

    let (y, yaw) = drop_pose(f32::NAN, 0);
    assert!(y.is_finite() && yaw.is_finite());
    assert_eq!(crack_stage(f32::INFINITY), Some(CRACK_STAGES - 1));
}
