use jogo_voxel::{
    block::{AIR, END_CRYSTAL, STONE},
    bow::{step_player_arrow_with_dragon, ArrowEvent},
    chunk::{Chunk, ChunkPos},
    dimension::Dimension,
    endgame::{DragonBoss, DragonPhase, Projectile, ProjectileKind},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    world::World,
};

fn empty(d: Dimension) -> World {
    let mut world = World::new_dimension(91, d);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    world
}

fn boss(z: f32) -> DragonBoss {
    DragonBoss {
        pos: Vec3::new(8.5, 186.5, z),
        ..DragonBoss::new()
    }
}

fn shot(z: f32) -> Projectile {
    let mut p = Projectile::new(
        ProjectileKind::PlayerArrow,
        Vec3::new(8.5, 186.5, z),
        Vec3::new(0., 0.6, -30.),
        9.,
    );
    p.recoverable = true;
    p
}

fn trace(world: &World, d: &DragonBoss, mobs: &[Mob], p: &mut Projectile) -> ArrowEvent {
    (0..18)
        .find_map(|_| {
            let event = step_player_arrow_with_dragon(p, world, mobs, Some(d), 0.05);
            (event != ArrowEvent::Flying).then_some(event)
        })
        .unwrap()
}

#[test]
fn pedra_e_cristal_na_frente_ou_em_empate_ficam_prioritarios() {
    let mut w = empty(Dimension::Final);
    let block = IVec3::new(8, 186, 12);
    let mut p = shot(13.75);
    w.set_block_quiet(block, STONE);
    assert_eq!(
        trace(&w, &boss(8.5), &[], &mut p),
        ArrowEvent::HitBlock { recoverable: true }
    );
    // Face frontal: z=13 tanto na pedra quanto na caixa.
    assert_eq!(
        trace(&w, &boss(10.), &[], &mut shot(13.75)),
        ArrowEvent::HitBlock { recoverable: true }
    );
    w.set_block_quiet(block, END_CRYSTAL);
    assert_eq!(
        trace(&w, &boss(8.5), &[], &mut shot(13.75)),
        ArrowEvent::HitCrystal { pos: block }
    );
    assert_eq!(
        trace(&w, &boss(9.8125), &[], &mut shot(13.75)),
        ArrowEvent::HitCrystal { pos: block }
    );
    w.set_block_quiet(block, AIR);
    assert_eq!(
        trace(&w, &boss(8.5), &[], &mut shot(13.75)),
        ArrowEvent::HitDragon { damage: 9. }
    );
}

#[test]
fn mob_na_frente_ou_em_empate_vence_e_o_de_tras_nao_intercepta() {
    let w = empty(Dimension::Final);
    // Frente do Dragão z=12,5. A meia largura do coelho é 0,25.
    let mk = |z| Mob::new(MobKind::Rabbit, Vec3::new(8.5, 186.25, z), 91);
    for (z, expected) in [
        (
            12.75,
            ArrowEvent::HitMob {
                index: 0,
                damage: 9.,
            },
        ),
        (
            12.25,
            ArrowEvent::HitMob {
                index: 0,
                damage: 9.,
            },
        ),
        (11.75, ArrowEvent::HitDragon { damage: 9. }),
    ] {
        assert_eq!(trace(&w, &boss(9.5), &[mk(z)], &mut shot(13.75)), expected);
    }
}

#[test]
fn tres_fases_aereas_terminam_a_flecha_uma_vez() {
    let w = empty(Dimension::Final);
    for phase in [DragonPhase::Circle, DragonPhase::Dive, DragonPhase::Climb] {
        let d = DragonBoss { phase, ..boss(9.5) };
        let mut p = shot(13.75);
        assert_eq!(
            trace(&w, &d, &[], &mut p),
            ArrowEvent::HitDragon { damage: 9. }
        );
        assert_eq!(
            step_player_arrow_with_dragon(&mut p, &w, &[], Some(&d), 0.05),
            ArrowEvent::Expired
        );
    }
}

#[test]
fn sem_alvo_para_morto_em_chunk_ausente_ou_em_outra_dimensao() {
    let mut w = empty(Dimension::Final);
    w.set_block_quiet(IVec3::new(8, 186, 6), STONE);
    let dead = DragonBoss {
        health: 0.,
        ..boss(9.5)
    };
    assert_eq!(
        trace(&w, &dead, &[], &mut shot(13.75)),
        ArrowEvent::HitBlock { recoverable: true }
    );
    // O centro fora do chunk não é elegível nem quando a caixa cruza x/z residente.
    assert_eq!(
        trace(&w, &boss(-1.5), &[], &mut shot(3.75)),
        ArrowEvent::HitBlock { recoverable: false }
    );
    let mut w = empty(Dimension::Overworld);
    w.set_block_quiet(IVec3::new(8, 186, 6), STONE);
    assert_eq!(
        trace(&w, &boss(9.5), &[], &mut shot(13.75)),
        ArrowEvent::HitBlock { recoverable: true }
    );
}
