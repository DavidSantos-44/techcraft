use jogo_voxel::{
    block::{AIR, END_CRYSTAL, STONE},
    bow::{step_player_arrow, ArrowEvent},
    chunk::{Chunk, ChunkPos},
    dimension::Dimension,
    endgame::{Projectile, ProjectileKind},
    math::{IVec3, Vec3},
    world::World,
};

fn shoot(world: &World) -> (ArrowEvent, Projectile) {
    let mut p = Projectile::new(
        ProjectileKind::PlayerArrow,
        Vec3::new(8.5, 86.5, 11.5),
        Vec3::new(0., 0., -30.),
        9.,
    );
    p.recoverable = true;
    let event = (0..20)
        .find_map(|_| {
            let n = step_player_arrow(&mut p, world, &[], 0.05);
            (n != ArrowEvent::Flying).then_some(n)
        })
        .unwrap();
    (event, p)
}

#[test]
fn primeiro_impacto_preserva_parede_e_flecha_recuperavel_fora_do_cristal() {
    let mut w = World::new_dimension(91, Dimension::Final);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    let crystal = IVec3::new(8, 86, 8);
    let occluder = IVec3::new(8, 86, 9);
    w.set_block_quiet(crystal, END_CRYSTAL);
    w.set_block_quiet(occluder, STONE);
    w.set_block_quiet(IVec3::new(8, 86, 6), STONE);
    assert_eq!(shoot(&w).0, ArrowEvent::HitBlock { recoverable: true });
    w.set_block_quiet(occluder, AIR);
    let (hit, mut projectile) = shoot(&w);
    assert_eq!(hit, ArrowEvent::HitCrystal { pos: crystal });
    assert_eq!(
        step_player_arrow(&mut projectile, &w, &[], 0.05),
        ArrowEvent::Expired
    );
    w.set_block_quiet(crystal, AIR);
    assert_eq!(shoot(&w).0, ArrowEvent::HitBlock { recoverable: true });
}
