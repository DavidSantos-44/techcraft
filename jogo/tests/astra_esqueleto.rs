//! Validate the combat signals used to animate release without simulating a second shot.
use jogo_voxel::{
    block::STONE,
    endgame::{ProjectileKind, ProjectileOrigin},
    math::{IVec3, Vec3},
    mobs::{update_mobs, Mob, MobKind},
    tipped_arrow::{bogged_effect, stray_effect},
    world::World,
};

#[test]
fn a_retentativa_atras_da_parede_nao_e_um_disparo() {
    let mut arena = World::new(7);
    for z in 0..16 {
        for x in 0..16 {
            arena.set_block_quiet(IVec3::new(x, 99, z), STONE);
        }
    }
    let target = Vec3::new(8.5, 100., 12.5);
    for blocked in [false, true] {
        if blocked {
            for y in 100..104 {
                arena.set_block_quiet(IVec3::new(8, y, 8), STONE);
            }
        }
        for (kind, effect) in [
            (MobKind::Skeleton, None),
            (MobKind::Stray, Some(stray_effect())),
            (MobKind::Bogged, Some(bogged_effect())),
            (MobKind::WitherSkeleton, None),
        ] {
            let mut mobs = vec![Mob::new(kind, Vec3::new(8.5, 100., 3.5), 73)];
            mobs[0].shoot_cooldown = 0.;
            let result = update_mobs(&mut mobs, &arena, target, true, -0.3, 0.05);
            if kind == MobKind::WitherSkeleton {
                assert!(result.projectiles.is_empty());
            } else if blocked {
                assert!(result.projectiles.is_empty());
                assert_eq!(mobs[0].shoot_cooldown, 0.25);
            } else {
                assert_eq!(result.projectiles.len(), 1);
                let arrow = &result.projectiles[0];
                assert_eq!(arrow.kind, ProjectileKind::SkeletonArrow);
                assert_eq!(
                    arrow.origin,
                    ProjectileOrigin::Mob {
                        kind,
                        id: mobs[0].id
                    }
                );
                assert_eq!(arrow.arrow_effect, effect);
                assert_eq!(mobs[0].shoot_cooldown, 1.5);
            }
        }
    }
}
