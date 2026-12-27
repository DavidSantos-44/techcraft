use jogo_voxel::{
    audio::{synth, Sound},
    block::{GRASS, STONE},
    item::{ItemRegistry, ITEM_GUNPOWDER},
    math::{IVec3, Vec3},
    mob_model::{mob_parts, procedural_sheet, EntitySheet, MobModelParams},
    mobs::{
        creeper_blast_exposure, update_mobs, Mob, MobKind, Spawner, CREEPER_BLAST_RADIUS,
        CREEPER_FUSE_SECS,
    },
    soundpack::candidate_stems,
    texture::{generate_atlas, atlas_layers, ATLAS_LAYERS, TILE_BONE_MEAL, TILE_SIZE},
    world::World,
};

const FEET: Vec3 = Vec3::new(4.5, 81.0, 8.5);
const NEAR: Vec3 = Vec3::new(7.0, 81.0, 8.5);
const FAR: Vec3 = Vec3::new(14.5, 81.0, 8.5);

fn flat(radius: i32) -> World {
    let mut world = World::new(19);
    for x in -radius..radius {
        for z in -radius..radius {
            world.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    world
}

fn barrier(world: &mut World) {
    for y in 81..85 {
        for z in 3..13 {
            world.set_block_quiet(IVec3::new(6, y, z), STONE);
        }
    }
}

#[test]
fn pavio_um_aviso_um_evento_sem_drop_ou_edicao() {
    let w = flat(16);
    let mut m = vec![Mob::new(MobKind::Creeper, FEET, 7)];
    let mut lit = 0;
    let mut detonations = 0;
    for tick in 1..=120 {
        let result = update_mobs(&mut m, &w, NEAR, true, -0.4, 0.05);
        lit += result.creeper_ignited.len();
        detonations += result.creeper_explosions.len();
        assert!(result.deaths.is_empty());
        assert_eq!(result.player_damage, 0.0);
        if tick <= 29 {
            assert_eq!(detonations, 0);
            assert!(m[0].creeper_fuse_progress() > 0.0);
        }
        if tick == 30 {
            assert_eq!(CREEPER_FUSE_SECS, 1.5);
            assert_eq!(result.creeper_explosions.len(), 1);
            assert!(m.is_empty());
        }
    }
    assert_eq!((lit, detonations), (1, 1));
    assert_eq!(w.get_block(IVec3::new(4, 80, 8)), GRASS, "núcleo só emite evento");
}

#[test]
fn jogador_pode_apagar_pavio_com_distancia_parede_ou_invulnerabilidade() {
    for escape in 0..3 {
        let mut w = flat(16);
        let mut m = vec![Mob::new(MobKind::Creeper, FEET, 9)];
        for _ in 0..23 {
            assert!(update_mobs(&mut m, &w, NEAR, true, 0.4, 0.05).creeper_explosions.is_empty());
        }
        assert!(m[0].creeper_fuse_progress() > 0.5);
        if escape == 1 {
            barrier(&mut w);
        }
        let target = if escape == 0 { FAR } else { NEAR };
        let result = update_mobs(&mut m, &w, target, escape != 2, 0.4, 0.05);
        assert_eq!(m[0].creeper_fuse_progress(), 0.0);
        assert!(result.creeper_ignited.is_empty() && result.creeper_explosions.is_empty());
        if escape == 1 {
            for _ in 0..40 {
                let result = update_mobs(&mut m, &w, target, true, 0.4, 0.05);
                assert!(result.creeper_ignited.is_empty() && result.creeper_explosions.is_empty());
            }
        } else {
            let relit = update_mobs(&mut m, &w, NEAR, true, 0.4, 0.05);
            assert_eq!(relit.creeper_ignited.len(), 1);
            assert!(m[0].creeper_fuse_progress() < 0.1);
        }
    }
}

#[test]
fn corta_pavio_ao_ser_morto_e_exposicao_usa_geometria_intacta() {
    let mut w = flat(16);
    let center = FEET + Vec3::new(0.0, 0.85, 0.0);
    assert_eq!(CREEPER_BLAST_RADIUS, 3);
    assert_eq!(creeper_blast_exposure(&w, center, NEAR), 1.0);
    assert_eq!(creeper_blast_exposure(&w, center, FAR), 0.0);
    let mut m = vec![Mob::new(MobKind::Creeper, FEET, 11)];
    for _ in 0..29 {
        update_mobs(&mut m, &w, NEAR, true, -0.4, 0.05);
    }
    m[0].health = 0.0;
    let result = update_mobs(&mut m, &w, NEAR, true, -0.4, 0.05);
    assert!(result.creeper_explosions.is_empty());
    assert_eq!(result.deaths.len(), 1);
    barrier(&mut w);
    assert_eq!(creeper_blast_exposure(&w, center, NEAR), 0.0);
}

#[test]
fn hostil_principal_usa_teto_pacifico_e_drop_existente() {
    let w = flat(40);
    let p = Vec3::new(0.5, 81.0, 0.5);
    let existing = [Mob::new(MobKind::Creeper, p, 999)];
    let mut creepers = 0;
    for seed in 0..100 {
        if let Some(mob) = Spawner::new(seed).tick_difficulty(&w, &[], p, -0.5, 10.0, 8) {
            creepers += usize::from(mob.kind == MobKind::Creeper);
        }
        assert!(Spawner::new(seed).tick_difficulty(&w, &existing, p, -0.5, 10.0, 1).is_none());
        assert!(Spawner::new(seed).tick_difficulty(&w, &[], p, -0.5, 10.0, 0).is_none());
    }
    assert!(creepers > 0);
    let reg = ItemRegistry::new();
    let mut total = 0;
    for seed in 0..30 {
        let mut m = Mob::new(MobKind::Creeper, p, seed);
        let (items, xp) = m.death_loot_with(None, &reg, true);
        assert_eq!(xp, 5);
        for stack in items {
            assert_eq!(stack.item, ITEM_GUNPOWDER);
            assert!(stack.count <= 2);
            total += stack.count;
        }
        let mut zombie = Mob::new(MobKind::Zombie, p, seed);
        assert!(!zombie.death_loot_with(None, &reg, true).0.iter().any(|item| item.item == ITEM_GUNPOWDER));
    }
    assert!(total > 0);
}

#[test]
fn modelo_e_aviso_originais_sem_instalacao() {
    assert_eq!(mob_parts(MobKind::Creeper, &MobModelParams::idle()).len(), 6);
    assert_eq!(EntitySheet::Creeper.layer(), TILE_BONE_MEAL + 1);
    let len = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let atlas = generate_atlas();
    // The core prefix is unchanged by later optional rooms, but the
    // consolidated profile reserves 8 dungeon slots + 1 trident slot.
    // Exact total, not a lower bound; the Creeper pixels below still
    // have to match their historical layer byte-for-byte.
    let suffix = if cfg!(feature="qa-tridente") { 9 } else if cfg!(feature="qa-masmorra") { 8 } else { 0 };
    #[cfg(not(any(feature="qa-stonecutter-runtime",feature="qa-recovery-compass-runtime",feature="qa-chiseled-bookshelf-runtime",feature="qa-composter-runtime")))]
    assert_eq!(atlas_layers(), ATLAS_LAYERS + suffix);
    assert_eq!(atlas.len(), atlas_layers() as usize * len);
    let start = EntitySheet::Creeper.layer() as usize * len;
    assert_eq!(&atlas[start..start + len], &procedural_sheet(EntitySheet::Creeper));
    let alarm = synth(Sound::CreeperFuse, 8_000, 9);
    assert_eq!(alarm.len(), 5600);
    assert!(alarm.iter().any(|v| v.abs() > 0.1));
    assert!(alarm.iter().all(|v| v.is_finite()));
    assert_eq!(candidate_stems(Sound::CreeperFuse), &["random/fuse"]);
}
