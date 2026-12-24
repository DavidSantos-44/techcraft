use jogo_voxel::{
    block::{GRASS, STONE},
    endgame::{step_projectile, Projectile, ProjectileEvent, ProjectileKind},
    chunk::ChunkPos,
    item::{ItemRegistry, ITEM_ARROW, ITEM_BONE},
    math::{IVec3, Vec3},
    mob_model::{mob_parts, procedural_sheet, EntitySheet, MobModelParams},
    mobs::{mob_def, update_mobs, Mob, MobKind, Spawner},
    texture::{generate_atlas, ATLAS_LAYERS, TILE_ARROW, TILE_HEART_PARTICLE, TILE_SIZE},
    world::World,
};

const FROM: Vec3 = Vec3::new(3.5, 81.0, 8.5);
const PLAYER: Vec3 = Vec3::new(13.5, 81.0, 8.5);

fn flat(radius: i32) -> World {
    let mut w = World::new(4);
    for x in -radius..radius {
        for z in -radius..radius {
            w.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    w
}

fn wall(world: &mut World) {
    for y in 81..85 {
        for z in 4..13 {
            world.set_block_quiet(IVec3::new(8, y, z), STONE);
        }
    }
}

fn charged() -> Vec<Mob> {
    let mut mob = Mob::new(MobKind::Skeleton, FROM, 4);
    mob.shoot_cooldown = 0.0;
    vec![mob]
}

fn resolve(p: &mut Projectile, w: &World, targetable: bool) -> ProjectileEvent {
    for _ in 0..125 {
        let hit = step_projectile(p, w, PLAYER, targetable, 0.05);
        if hit != ProjectileEvent::Flying {
            return hit;
        }
    }
    panic!("flecha não expirou");
}

#[test]
fn enxerga_atira_e_respeita_cooldown_e_jogador_nao_miravel() {
    let w = flat(16);
    let mut m = charged();
    assert!(update_mobs(&mut m, &w, PLAYER, false, -0.3, 0.05).projectiles.is_empty());
    let mut shot = update_mobs(&mut m, &w, PLAYER, true, -0.3, 0.05).projectiles;
    assert_eq!(shot.len(), 1);
    let p = &mut shot[0];
    assert_eq!(p.kind, ProjectileKind::SkeletonArrow);
    assert_eq!(p.origin,jogo_voxel::endgame::ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:m[0].id});
    println!("SKELETON_ACTUAL_ORIGIN_OK kind=1 id=1");
    assert_eq!(resolve(p, &w, true), ProjectileEvent::HitPlayer);
    for _ in 0..20 {
        assert!(update_mobs(&mut m, &w, PLAYER, true, -0.3, 0.05).projectiles.is_empty());
    }
}

#[test]
fn parede_bloqueia_visao_e_flecha_ja_disparada() {
    let mut w = flat(16);
    wall(&mut w);
    let mut m = charged();
    assert!(update_mobs(&mut m, &w, PLAYER, true, -0.3, 0.05).projectiles.is_empty());
    let from = FROM + Vec3::new(0.0, 1.55, 0.0);
    let mut p = Projectile::skeleton_arrow(from, PLAYER + Vec3::new(0.0, 0.9, 0.0));
    assert_eq!(resolve(&mut p, &w, true), ProjectileEvent::HitBlock);
    assert!(p.pos.x <= 8.001);
    // Paredes têm prioridade mesmo com jogador imediatamente atrás.
    for y in 81..85 {
        w.set_block_quiet(IVec3::new(13, y, 8), STONE);
    }
    let mut p = Projectile::skeleton_arrow(Vec3::new(12.75, 81.9, 8.5), PLAYER + Vec3::new(0.0, 0.9, 0.0));
    assert_eq!(resolve(&mut p, &w, true), ProjectileEvent::HitBlock);
}

#[test]
fn dia_mesma_regra_do_zumbi() {
    let mut w = flat(16);
    w.relight_positions(&[ChunkPos::new(0, 0)]);
    assert!(mob_def(MobKind::Skeleton).burns_in_day && mob_def(MobKind::Zombie).burns_in_day);
    assert_eq!(w.get_light(IVec3::new(3, 83, 8)).0, 15);
    let mut m = charged();
    let mut z = vec![Mob::new(MobKind::Zombie, FROM, 4)];
    m[0].think_timer = 30.0;
    z[0].think_timer = 30.0;
    for _ in 0..60 {
        update_mobs(&mut m, &w, PLAYER, false, 0.9, 0.05);
        update_mobs(&mut z, &w, PLAYER, false, 0.9, 0.05);
    }
    assert!(m[0].health < 20.0);
    assert_eq!(m[0].health, z[0].health);
    let mut m = charged();
    for _ in 0..45 {
        update_mobs(&mut m, &w, PLAYER, false, -0.2, 0.05);
    }
    assert_eq!(m[0].health, 20.0);
    for x in 0..8 {
        for z in 5..12 {
            w.set_block_quiet(IVec3::new(x, 86, z), STONE);
        }
    }
    w.relight_positions(&[ChunkPos::new(0, 0)]);
    assert!(w.get_light(IVec3::new(3, 83, 8)).0 < 15);
    let mut m = charged();
    m[0].think_timer = 30.0;
    for _ in 0..45 {
        update_mobs(&mut m, &w, PLAYER, false, 0.9, 0.05);
    }
    assert_eq!(m[0].health, 20.0);
}

#[test]
fn nasce_no_mesmo_teto_e_nunca_no_pacifico() {
    let w = flat(40);
    let p = Vec3::new(0.5, 81.0, 0.5);
    let all: Vec<_> = (0..80).filter_map(|seed| Spawner::new(seed).tick_difficulty(&w, &[], p, -0.6, 10.0, 8)).collect();
    assert!(all.iter().any(|m| m.kind == MobKind::Skeleton));
    assert!(all.iter().all(|m| m.def().hostile || m.kind == MobKind::Enderman));
    let existing = vec![Mob::new(MobKind::Skeleton, p, 55)];
    for seed in 0..30 {
        assert!(Spawner::new(seed).tick_difficulty(&w, &existing, p, -0.6, 10.0, 1).is_none());
        assert!(Spawner::new(seed).tick_difficulty(&w, &[], p, -0.6, 10.0, 0).is_none());
    }
}

#[test]
fn itens_modelo_e_atlas_originais() {
    let reg = ItemRegistry::new();
    assert_eq!(ITEM_ARROW.0, 617);
    assert_eq!(ITEM_BONE.0, 490);
    assert_eq!(reg.get(ITEM_ARROW).unwrap().tile, TILE_ARROW);
    let mut saw = [false; 2];
    for seed in 0..32 {
        let mut s = Mob::new(MobKind::Skeleton, FROM, seed);
        let (loot, xp) = s.death_loot_with(None, &reg, true);
        assert_eq!(xp, 5);
        for i in loot {
            assert!([ITEM_BONE, ITEM_ARROW].contains(&i.item) && i.count <= 2);
            saw[usize::from(i.item == ITEM_ARROW)] = true;
        }
    }
    assert_eq!(saw, [true; 2]);
    assert_eq!(mob_parts(MobKind::Skeleton, &MobModelParams::idle()).len(), 6);
    assert_ne!(procedural_sheet(EntitySheet::Skeleton), procedural_sheet(EntitySheet::WitherSkeleton));
    assert_eq!(EntitySheet::Skeleton.layer(), TILE_HEART_PARTICLE + 1);
    let atlas = generate_atlas();
    assert_eq!(atlas.len(), (jogo_voxel::texture::atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize);
    let pixels = &atlas[(u32::from(TILE_ARROW) * TILE_SIZE * TILE_SIZE * 4) as usize..];
    assert!(pixels.chunks_exact(4).any(|p| p[3] == 0));
    assert!(pixels.chunks_exact(4).any(|p| p[3] == 255));
}
