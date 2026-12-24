use std::cell::Cell;

use jogo_voxel::{
    anim::{HeartBurst, ParticleSystem, HEART_MAX_LIFE, HEART_PARTICLE_CAP},
    block::GRASS,
    breeding::{advance_with_births, feed_with_hearts, COURTSHIP_TICKS},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    texture::{generate_atlas, ATLAS_LAYERS, TILE_HEART_PARTICLE, TILE_SIZE},
    world::World,
};

#[test]
fn so_feed_aceito_e_uma_cria_real_emitem_coracoes() {
    let mut world = World::new(11);
    world.set_block_quiet(IVec3::new(7, 80, 7), GRASS);
    let p = Vec3::new(7.5, 81.0, 7.5);
    let mut sheep = vec![
        Mob::new(MobKind::Sheep, p, 1),
        Mob::new(MobKind::Sheep, p + Vec3::new(0.5, 0.0, 0.0), 3),
    ];
    let mut pool = ParticleSystem::new(64, 9);
    use jogo_voxel::item::{ITEM_CARROT, ITEM_WHEAT};
    assert!(!feed_with_hearts(&mut sheep[0], ITEM_CARROT, 0, &mut pool));
    assert!(pool.is_empty());
    assert!(feed_with_hearts(&mut sheep[0], ITEM_WHEAT, 0, &mut pool));
    assert_eq!(pool.len(), 4);
    assert!(!feed_with_hearts(&mut sheep[0], ITEM_WHEAT, 1, &mut pool));
    assert_eq!(pool.len(), 4);
    assert!(feed_with_hearts(&mut sheep[1], ITEM_WHEAT, 0, &mut pool));
    assert_eq!(pool.len(), 8);

    let mut births = 0;
    let mut on_birth = |above: Vec3| {
        assert!(above.y > p.y + 0.2);
        births += 1;
        assert_eq!(pool.burst_hearts(above, HeartBurst::Birth), 7);
    };
    advance_with_births(&mut sheep, &world, COURTSHIP_TICKS - 1, true, &mut on_birth);
    advance_with_births(&mut sheep, &world, COURTSHIP_TICKS, false, &mut on_birth);
    advance_with_births(&mut sheep, &world, COURTSHIP_TICKS, true, &mut on_birth);
    advance_with_births(&mut sheep, &world, COURTSHIP_TICKS + 1, true, &mut on_birth);
    assert_eq!(births, 1);
    assert_eq!(sheep.len(), 3);
    assert_eq!(pool.len(), 15);
    assert!(!feed_with_hearts(
        &mut sheep[0],
        ITEM_WHEAT,
        COURTSHIP_TICKS + 1,
        &mut pool
    ));
    assert!(!feed_with_hearts(
        &mut sheep[2],
        ITEM_WHEAT,
        COURTSHIP_TICKS + 1,
        &mut pool
    ));
    assert_eq!(pool.len(), 15);
}

#[test]
fn limite_do_pool_do_efeito_e_vaga_reutilizavel() {
    let mut pool = ParticleSystem::new(128, 29);
    pool.set_density(2.0);
    let mut emitted = 0;
    for _ in 0..1_000 {
        let n = pool.burst_hearts(Vec3::ZERO, HeartBurst::Birth);
        assert!(n <= 9);
        emitted += n;
    }
    assert_eq!(emitted, HEART_PARTICLE_CAP);
    assert_eq!(pool.len(), HEART_PARTICLE_CAP);
    // Corações não tomam o orçamento inteiro de detritos.
    assert!(pool.burst_hit(Vec3::ZERO, 0) > 0);
    assert!(pool.len() <= pool.cap());
    pool.set_cap(8);
    assert_eq!(pool.len(), 8);
    pool.set_cap(128);
    assert_eq!(pool.burst_hearts(Vec3::ZERO, HeartBurst::Birth), 9);
    pool.clear();
    assert!(pool.is_empty());
    assert_eq!(pool.burst_hearts(Vec3::ZERO, HeartBurst::Birth), 9);
    pool.set_density(0.0);
    assert_eq!(pool.burst_hearts(Vec3::ZERO, HeartBurst::Fed), 0);
    pool.set_density(1.0);
    let mut tiny = ParticleSystem::new(3, 7);
    assert_eq!(tiny.burst_hearts(Vec3::ZERO, HeartBurst::Birth), 3);
    assert_eq!(tiny.burst_hearts(Vec3::ZERO, HeartBurst::Fed), 0);
    assert_eq!(
        tiny.burst_hearts(Vec3::new(f32::NAN, 0.0, 0.0), HeartBurst::Fed),
        0
    );
}

#[test]
fn sobem_sem_consultar_chao_expiram_e_quad_nao_vira_de_costas() {
    let mut pool = ParticleSystem::new(32, 83);
    pool.burst_hearts(Vec3::ZERO, HeartBurst::Fed);
    let initial = pool.particles()[0];
    let checks = Cell::new(0);
    for _ in 0..4 {
        pool.update_with_ground(0.1, |_| {
            checks.set(checks.get() + 1);
            Some(100.0)
        });
    }
    assert_eq!(checks.get(), 0);
    assert!(pool.particles()[0].pos.y > initial.pos.y + 0.16);
    assert!(pool
        .particles()
        .iter()
        .all(|p| p.life <= HEART_MAX_LIFE && p.gravity == 0.0));
    for eye in [
        Vec3::new(0.0, 0.0, -4.0),
        Vec3::new(0.0, 0.0, 4.0),
        initial.pos + Vec3::new(0.0, 2.0, 0.0),
    ] {
        let quad = initial.heart_quad(eye).unwrap();
        assert!((eye - initial.pos).dot(quad.normal) > 0.0);
        let c = quad.corners;
        assert!((c[1] - c[0]).cross(c[2] - c[0]).dot(quad.normal) > 0.0);
        assert_eq!(quad.uv, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }
    for _ in 0..12 {
        pool.update(0.1);
    }
    assert!(pool.is_empty());
    assert_eq!(pool.burst_hearts(Vec3::ZERO, HeartBurst::Birth), 7);
}

#[test]
fn sprite_procedural_anexado_sem_mover_atlas_antigo() {
    const ATLAS_BYTES: usize = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let atlas = generate_atlas();
    assert_eq!(atlas.len(), ATLAS_LAYERS as usize * ATLAS_BYTES);
    assert_eq!(
        u32::from(TILE_HEART_PARTICLE),
        jogo_voxel::texture::TILE_COUNT + jogo_voxel::mob_model::EntitySheet::Skeleton as u32
    );
    let start = usize::from(TILE_HEART_PARTICLE) * ATLAS_BYTES;
    let sprite = &atlas[start..start + ATLAS_BYTES];
    assert_eq!(sprite.len(), ATLAS_BYTES);
    assert!(sprite.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255));
    assert!(sprite.chunks_exact(4).filter(|p| p[3] == 255).count() > 500);
    assert!(sprite.chunks_exact(4).filter(|p| p[3] == 0).count() > 500);
    assert_eq!(&sprite[..4], &[0, 0, 0, 0]);
}
