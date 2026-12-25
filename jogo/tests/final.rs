//! Dimensão final contida: progressão (enderman/blaze/olho), fortaleza
//! subterrânea, portal de 12 olhos, fortaleza infernal, ilha final,
//! chefe dragão/cristais em lógica pura, projéteis, save v12 e
//! migração v11.

use std::collections::HashMap;

use jogo_voxel::block::{
    BlockRegistry, AIR, BLAZE_SPAWNER, BOOKSHELF, CHEST, CHORUS_FLOWER, CHORUS_STEM, DRAGON_EGG,
    END_CRYSTAL, FINAL_FRAME, FINAL_FRAME_EYE, FINAL_PORTAL, INFERNAL_BRICKS, LAVA, OBSIDIAN,
    STONE, STONE_BRICKS, VOID_STONE,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::dimension::{travel_target, Dimension};
use jogo_voxel::endgame::{
    blaze_spawner_positions, build_exit_portal, chorus_height, chorus_teleport_target,
    crystal_explosion_damage, crystal_index_at, crystal_positions, eye_throw_velocity,
    final_frame_positions, final_portal_cells, final_portal_center, final_portal_eye_count,
    infernal_fortress_center, infernal_fortress_placements, insert_eye, locator_hint,
    nearest_stronghold, outer_islands, player_in_final_portal, ray_hit_aabb, step_projectile,
    stronghold_centers, stronghold_placements, stronghold_prefilled_eyes, update_dragon,
    DragonBoss, DragonPhase, EndgameState, Projectile, ProjectileEvent, ProjectileKind,
    CRYSTAL_COUNT, DRAGON_MAX_HEALTH,
};
use jogo_voxel::generation::generate_chunk_for;
use jogo_voxel::hud::build_boss_bar;
use jogo_voxel::jobs::GenerationPool;
use jogo_voxel::item::{
    ItemRegistry, ITEM_BLAZE_POWDER, ITEM_BLAZE_ROD, ITEM_ENDER_PEARL, ITEM_EYE_OF_ENDER,
    ITEM_INFERNAL_BRICKS, ITEM_NETHERRACK, ITEM_STONE, ITEM_STONE_BRICKS,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{aggro_endermen_by_look, mob_def, update_mobs, Mob, MobKind, MobState, Spawner};
use jogo_voxel::perf::DebugInfo;
use jogo_voxel::save::{game_from_bytes, game_to_bytes_dimensions, SaveExtras, SAVE_VERSION};
use jogo_voxel::shaders::world_shader;
use jogo_voxel::texture::{ATLAS_LAYERS, generate_atlas, TILE_FINAL_PORTAL, TILE_SIZE};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

fn platform(world: &mut World, radius: i32, y: i32, block: jogo_voxel::block::BlockId) {
    for z in -radius..=radius {
        for x in -radius..=radius {
            world.set_block_quiet(IVec3::new(x, y, z), block);
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

#[test]
fn receitas_e_registros_da_progressao_final() {
    let all = recipes();
    let eye = find_recipe(
        &all,
        &[Some(ITEM_ENDER_PEARL), Some(ITEM_BLAZE_POWDER), None, None],
        2,
        2,
    )
    .expect("olho do vazio craftável");
    assert_eq!((eye.output, eye.output_count), (ITEM_EYE_OF_ENDER, 1));

    let powder = find_recipe(&all, &[Some(ITEM_BLAZE_ROD), None, None, None], 2, 2)
        .expect("vara vira pó");
    assert_eq!((powder.output, powder.output_count), (ITEM_BLAZE_POWDER, 2));

    let bricks = find_recipe(&all, &[Some(ITEM_STONE); 4], 2, 2).expect("tijolos de pedra");
    assert_eq!((bricks.output, bricks.output_count), (ITEM_STONE_BRICKS, 4));

    let infernal = find_recipe(&all, &[Some(ITEM_NETHERRACK); 4], 2, 2)
        .expect("tijolos infernais");
    assert_eq!((infernal.output, infernal.output_count), (ITEM_INFERNAL_BRICKS, 4));

    // Valida os blocos da progressão, sem congelar o tamanho do registro.
    let blocks = BlockRegistry::new();
    for id in [STONE_BRICKS, INFERNAL_BRICKS, FINAL_PORTAL] {
        assert!(usize::from(id.0) < blocks.len());
        assert_ne!(blocks.get(id).name, blocks.get(AIR).name);
    }
    let items = ItemRegistry::new();
    assert!(items.get(ITEM_EYE_OF_ENDER).is_some());
    assert_eq!(items.item_for_block(STONE_BRICKS), Some(ITEM_STONE_BRICKS));
    assert_eq!(items.item_for_block(INFERNAL_BRICKS), Some(ITEM_INFERNAL_BRICKS));

    let atlas = generate_atlas();
    assert_eq!(atlas.len(), jogo_voxel::texture::atlas_layers() as usize * TILE_SIZE as usize * TILE_SIZE as usize * 4);
    let start = TILE_FINAL_PORTAL as usize * TILE_SIZE as usize * TILE_SIZE as usize * 4;
    let tile = &atlas[start..start + TILE_SIZE as usize * TILE_SIZE as usize * 4];
    assert!(tile.iter().any(|&b| b != tile[0]), "tile do portal final não é chapado");
    assert!(world_shader().contains("130u"), "shader anima o portal final");
}

#[test]
fn fortaleza_deterministica_e_localizador() {
    let a = stronghold_centers(SEED);
    let b = stronghold_centers(SEED);
    assert_eq!(a, b);
    for (center, radius) in a.into_iter().zip([720.0f32, 840.0, 960.0]) {
        assert_eq!(center.y, 44); // exibido -20: fortaleza funda na geografia nova
        let dist = ((center.x * center.x + center.z * center.z) as f32).sqrt();
        assert!((dist - radius).abs() < 2.0, "anel {radius}: {dist}");
    }
    let (nearest, dist) = nearest_stronghold(SEED, Vec3::ZERO);
    assert!(a.contains(&nearest));
    assert!((700.0..=980.0).contains(&dist));
    let hint = locator_hint(Vec3::ZERO, nearest);
    assert!(hint.contains('X') && hint.contains('Z'), "{hint}");
    let here = locator_hint(
        Vec3::new(nearest.x as f32 + 0.5, 70.0, nearest.z as f32 + 0.5),
        nearest,
    );
    assert!(here.contains("AQUI"), "{here}");

    let placements = stronghold_placements(SEED, nearest);
    let frames = placements
        .iter()
        .filter(|(_, id)| *id == FINAL_FRAME || *id == FINAL_FRAME_EYE)
        .count();
    assert_eq!(frames, 12);
    let prefilled = stronghold_prefilled_eyes(SEED, nearest);
    assert!((1..=4).contains(&prefilled.len()));
    assert!(placements.iter().any(|(_, id)| *id == LAVA));
    assert!(placements.iter().any(|(_, id)| *id == CHEST));
    assert!(placements.iter().any(|(_, id)| *id == BOOKSHELF));
    assert!(placements.iter().any(|(_, id)| *id == STONE_BRICKS));
}

#[test]
fn geracao_carimba_fortaleza_sem_costura() {
    let (center, _) = nearest_stronghold(SEED, Vec3::ZERO);
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::from_world(center.x, center.z), 1);
    let mut frames = 0;
    let mut eyes = 0;
    for dz in -2..=2 {
        for dx in -2..=2 {
            let id = world.get_block(IVec3::new(center.x + dx, center.y + 2, center.z + dz));
            if id == FINAL_FRAME {
                frames += 1;
            } else if id == FINAL_FRAME_EYE {
                eyes += 1;
            }
        }
    }
    assert_eq!(frames + eyes, 12);
    assert_eq!(eyes, stronghold_prefilled_eyes(SEED, center).len());
    assert_eq!(world.get_block(center), LAVA);

    let chunk_pos = ChunkPos::from_world(center.x, center.z);
    let one = generate_chunk_for(Dimension::Overworld, SEED, chunk_pos);
    let two = generate_chunk_for(Dimension::Overworld, SEED, chunk_pos);
    assert_eq!(one.blocks(), two.blocks());
}

#[test]
fn portal_final_ativa_com_doze_olhos() {
    let center = IVec3::new(0, 26, 0);
    let mut world = World::new(SEED);
    let frames = final_frame_positions(center);
    for frame in frames {
        world.set_block_quiet(frame, FINAL_FRAME);
    }
    assert_eq!(final_portal_center(&world, frames[0]), Some(center));
    for (i, frame) in frames.into_iter().enumerate() {
        let outcome = insert_eye(&mut world, frame).expect("encaixa olho");
        assert_eq!(outcome.eyes, i + 1);
        assert_eq!(outcome.activated, i == 11);
    }
    assert_eq!(final_portal_eye_count(&world, center), 12);
    for cell in final_portal_cells(center) {
        assert_eq!(world.get_block(cell), FINAL_PORTAL);
    }
    assert!(player_in_final_portal(&world, Vec3::new(0.5, 28.0, 0.5)));
    assert!(insert_eye(&mut world, frames[0]).is_none(), "moldura cheia recusa");
}

#[test]
fn dimensoes_escala_e_ambiente_final() {
    assert_eq!(Dimension::Final.id(), 2);
    assert_eq!(Dimension::from_id(2), Some(Dimension::Final));
    assert_eq!(Dimension::Final.other(), Dimension::Overworld);
    assert_ne!(Dimension::Final.seed_for(SEED), SEED);
    assert_ne!(
        Dimension::Final.seed_for(SEED),
        Dimension::Infernal.seed_for(SEED)
    );
    assert_eq!(Dimension::Final.ambient_sky_light(), Some(9));
    assert!(Dimension::Final.fixed_sky_color().is_some());
    assert!(!Dimension::Final.water_evaporates());

    let infernal = travel_target(Dimension::Overworld, Vec3::new(800.0, 70.0, -1600.0));
    assert_eq!(infernal, Vec3::new(100.0, 70.0, -200.0));
    let back = travel_target(Dimension::Infernal, infernal);
    assert_eq!(back, Vec3::new(800.0, 70.0, -1600.0));
    let from_final = travel_target(Dimension::Final, Vec3::new(12.0, 65.0, -9.0));
    assert_eq!(from_final, Vec3::new(12.0, 65.0, -9.0));
}

#[test]
fn fortaleza_infernal_e_blaze() {
    let infernal_seed = Dimension::Infernal.seed_for(SEED);
    let center = infernal_fortress_center(infernal_seed);
    assert_eq!(center, infernal_fortress_center(infernal_seed));
    let spawners = blaze_spawner_positions(center);
    let placements = infernal_fortress_placements(center);
    assert_eq!(
        placements.iter().filter(|(_, id)| *id == BLAZE_SPAWNER).count(),
        2
    );
    assert!(placements.iter().filter(|(_, id)| *id == INFERNAL_BRICKS).count() > 100);
    assert!(placements.iter().any(|(_, id)| *id == CHEST));

    let def = mob_def(MobKind::Blaze);
    assert_eq!(def.home, Dimension::Infernal);
    assert_eq!(def.drop, (ITEM_BLAZE_ROD, 1, 1));

    // Geração carimba geradores; spawner só gera blaze com o bloco lá.
    let mut world = World::new_dimension(SEED, Dimension::Infernal);
    for spawner in spawners {
        world.ensure_chunk(ChunkPos::from_world(spawner.x, spawner.z));
        assert_eq!(world.get_block(spawner), BLAZE_SPAWNER);
    }
    let player = Vec3::new(center.x as f32 + 0.5, center.y as f32 + 1.0, center.z as f32 + 0.5);
    let mut spawner = Spawner::new(12345);
    let mut spawned = None;
    for _ in 0..80 {
        if let Some(mob) = spawner.tick(&world, &[], player, 0.0, 2.0) {
            if mob.kind == MobKind::Blaze {
                spawned = Some(mob);
                break;
            }
        }
    }
    assert!(spawned.is_some(), "gerador da fortaleza cospe blaze");

    let empty = World::new_dimension(SEED, Dimension::Infernal);
    let mut spawner = Spawner::new(999);
    for _ in 0..40 {
        let mob = spawner.tick(&empty, &[], player, 0.0, 2.0);
        assert!(mob.map(|m| m.kind) != Some(MobKind::Blaze), "sem bloco, sem blaze");
    }

    // Blaze persegue mantendo distância e atira bola de fogo.
    let mut blaze = Mob::new(MobKind::Blaze, Vec3::new(0.5, 68.0, 0.5), 7);
    blaze.shoot_cooldown = 0.0;
    let mut mobs = vec![blaze];
    let outcome = update_mobs(
        &mut mobs,
        &empty,
        Vec3::new(10.5, 65.0, 0.5),
        true,
        0.0,
        0.05,
    );
    assert_eq!(outcome.projectiles.len(), 1);
    assert_eq!(outcome.projectiles[0].kind, ProjectileKind::BlazeFireball);
    assert_eq!(outcome.projectiles[0].damage, 5.0);
}

#[test]
fn enderman_olhar_teleporte_e_spawn_final() {
    let def = mob_def(MobKind::Enderman);
    assert_eq!(def.height, 2.9);
    assert!(def.neutral);
    assert_eq!(def.drop, (ITEM_ENDER_PEARL, 1, 1));

    let mut world = World::new_dimension(SEED, Dimension::Final);
    platform(&mut world, 24, 64, VOID_STONE);
    let mut mobs = vec![Mob::new(MobKind::Enderman, Vec3::new(10.5, 65.0, 0.5), 42)];
    let aggroed = aggro_endermen_by_look(
        &mut mobs,
        &world,
        Vec3::new(0.5, 67.55, 0.5),
        Vec3::new(1.0, 0.0, 0.0),
    );
    assert_eq!(aggroed, 1);
    assert_eq!(mobs[0].state, MobState::Chase);

    let before = mobs[0].pos;
    mobs[0].hurt_timer = 1.0;
    mobs[0].teleport_cooldown = 0.0;
    update_mobs(&mut mobs, &world, Vec3::new(0.5, 65.0, 0.5), true, 0.0, 0.05);
    assert_ne!(mobs[0].pos, before, "apanhou e teleportou");
    let dx = mobs[0].pos.x - 0.5;
    let dz = mobs[0].pos.z - 0.5;
    assert!((dx * dx + dz * dz).sqrt() < 10.0, "teleporta para perto do jogador");

    let mut spawner = Spawner::new(777);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) = spawner.tick(&world, &[], Vec3::new(0.5, 65.0, 0.5), 0.0, 2.0) {
            spawned = Some(mob);
            break;
        }
    }
    assert_eq!(spawned.map(|m| m.kind), Some(MobKind::Enderman));
}

#[test]
fn ilha_final_geracao_cristais_e_coro() {
    let final_seed = Dimension::Final.seed_for(SEED);
    let one = generate_chunk_for(Dimension::Final, final_seed, ChunkPos::new(0, 0));
    let two = generate_chunk_for(Dimension::Final, final_seed, ChunkPos::new(0, 0));
    assert_eq!(one.blocks(), two.blocks());
    assert!(one.blocks().iter().filter(|&&id| id == VOID_STONE).count() > 500);

    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.ensure_chunk(ChunkPos::from_world(48, 0));
    assert_eq!(world.get_block(IVec3::new(48, 160, 0)), VOID_STONE, "plataforma de chegada");
    world.ensure_chunk(ChunkPos::from_world(36, 0));
    assert_eq!(world.get_block(IVec3::new(36, 160, 0)), VOID_STONE, "ponte para a ilha");

    assert_eq!(crystal_positions().len(), CRYSTAL_COUNT);
    for (i, pos) in crystal_positions().into_iter().enumerate() {
        assert_eq!(crystal_index_at(pos), Some(i));
        world.ensure_chunk(ChunkPos::from_world(pos.x, pos.z));
        assert_eq!(world.get_block(pos), END_CRYSTAL, "cristal {i}");
        assert_eq!(world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z)), OBSIDIAN);
    }

    // Ilhas externas com coro: acha coluna determinística com altura > 0
    // e confere o carimbo na geração.
    let islands = outer_islands(final_seed);
    assert_eq!(islands.len(), 8);
    let mut chorus_column = None;
    'search: for (cx, cz, _top, radius) in islands {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                // Bem dentro da ilha: na borda irregular a coluna pode
                // nem existir, e aí não há coro para carimbar.
                let inner = (radius - 8).max(1);
                if dx * dx + dz * dz <= inner * inner
                    && chorus_height(final_seed, cx + dx, cz + dz) > 0
                {
                    chorus_column = Some((cx + dx, cz + dz));
                    break 'search;
                }
            }
        }
    }
    let (x, z) = chorus_column.expect("alguma ilha externa tem coro");
    world.ensure_chunk(ChunkPos::from_world(x, z));
    let has_chorus = (0..256).any(|y| {
        matches!(world.get_block(IVec3::new(x, y, z)), CHORUS_STEM | CHORUS_FLOWER)
    });
    assert!(has_chorus, "coro carimbado em {x},{z}");
}

#[test]
fn chefe_dragao_logica_pura() {
    let mut state = EndgameState::default();
    assert_eq!(state.crystals_alive(), CRYSTAL_COUNT);
    assert!(state.ensure_boss());
    assert!(!state.ensure_boss(), "não duplica chefe");
    assert!(state.break_crystal(0));
    assert!(!state.break_crystal(0));
    assert_eq!(state.crystals_alive(), CRYSTAL_COUNT - 1);

    // Um pulso do vínculo cura até o teto; sem pulso, não cura.
    let mut boss = DragonBoss::new();
    boss.health = DRAGON_MAX_HEALTH - 0.01;
    let outcome = update_dragon(&mut boss, 1, Vec3::new(0.0, 65.0, 0.0), false, 0.05);
    assert!(outcome.healed > 0.0);
    assert_eq!(boss.health, DRAGON_MAX_HEALTH);
    boss.health = 100.0;
    let outcome = update_dragon(&mut boss, 0, Vec3::new(0.0, 65.0, 0.0), false, 0.05);
    assert_eq!(outcome.healed, 0.0);
    assert_eq!(boss.health, 100.0);

    // Fases circulam: círculo -> mergulho -> subida -> círculo.
    boss.phase = DragonPhase::Circle;
    boss.phase_timer = 0.01;
    update_dragon(&mut boss, 0, Vec3::ZERO, false, 0.05);
    assert_eq!(boss.phase, DragonPhase::Dive);
    boss.phase_timer = 0.01;
    update_dragon(&mut boss, 0, Vec3::ZERO, false, 0.05);
    assert_eq!(boss.phase, DragonPhase::Climb);
    boss.phase_timer = 0.01;
    update_dragon(&mut boss, 0, Vec3::ZERO, false, 0.05);
    assert_eq!(boss.phase, DragonPhase::Circle);

    // Contato machuca e empurra; de longe atira bola de fogo.
    let player = jogo_voxel::endgame::FINAL_ARRIVAL;
    boss.pos = player + Vec3::new(1.0, 0.9, 0.0);
    boss.vel = Vec3::ZERO;
    boss.attack_cooldown = 0.0;
    boss.shoot_cooldown = 99.0;
    let outcome = update_dragon(&mut boss, 0, player, true, 0.05);
    assert_eq!(outcome.player_damage, 8.0);
    assert!(outcome.player_knockback.length() > 1.0);

    boss.pos = Vec3::new(10.0, player.y + 23.0, 0.0);
    boss.shoot_cooldown = 0.0;
    let outcome = update_dragon(&mut boss, 0, player, true, 0.05);
    let projectile = outcome.projectile.expect("dragão atira de longe");
    assert_eq!(projectile.kind, ProjectileKind::DragonFireball);
    assert_eq!(projectile.damage, 0.0);

    assert!(boss.hurt(1000.0), "dano fatal mata");
    assert_eq!(crystal_explosion_damage(8.0), 0.0);
    assert!(crystal_explosion_damage(0.0) > crystal_explosion_damage(4.0));

    let boss = DragonBoss::new();
    let hit = ray_hit_aabb(
        boss.aabb(),
        boss.pos + Vec3::new(-10.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        20.0,
    )
    .expect("raio acerta a caixa do chefe");
    assert!((hit - 7.0).abs() < 0.01);
    assert!(ray_hit_aabb(
        boss.aabb(),
        boss.pos + Vec3::new(-10.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        20.0,
    )
    .is_none());
}

#[test]
fn projeteis_olho_perola_e_fogo() {
    let far = eye_throw_velocity(Vec3::new(0.0, 65.0, 0.0), IVec3::new(100, 26, 0));
    assert!(far.x > 10.0 && far.y > 6.0, "olho voa para a fortaleza: {far:?}");
    let near = eye_throw_velocity(Vec3::new(0.0, 65.0, 0.0), IVec3::new(2, 26, 0));
    assert!(near.y < 0.0 && near.x.abs() < 1.0, "perto, aponta para baixo se o portal está abaixo");

    let mut world = World::new(SEED);
    world.set_block_quiet(IVec3::new(2, 65, 0), STONE);
    let player = Vec3::new(0.5, 65.0, 0.5);

    let mut fireball = Projectile::new(
        ProjectileKind::BlazeFireball,
        Vec3::new(0.5, 65.9, 0.5),
        Vec3::new(14.0, 0.0, 0.0),
        5.0,
    );
    assert_eq!(
        step_projectile(&mut fireball, &world, player, true, 0.05),
        ProjectileEvent::HitPlayer
    );

    let mut pearl = Projectile::new(
        ProjectileKind::Pearl,
        Vec3::new(1.5, 65.5, 0.5),
        Vec3::new(20.0, 0.0, 0.0),
        0.0,
    );
    assert_eq!(
        step_projectile(&mut pearl, &world, player, true, 0.05),
        ProjectileEvent::HitBlock
    );
    assert!(pearl.vel.y < 0.0, "pérola cai com gravidade");

    let mut eye = Projectile::new(ProjectileKind::Eye, Vec3::new(0.0, 80.0, 0.0), Vec3::ZERO, 0.0);
    eye.age = eye.lifetime - 0.01;
    assert_eq!(
        step_projectile(&mut eye, &world, player, true, 0.05),
        ProjectileEvent::Expired
    );
}

#[test]
fn portal_de_saida_e_fruta_do_coro() {
    let mut world = World::new_dimension(SEED, Dimension::Final);
    let changed = build_exit_portal(&mut world);
    assert!(!changed.is_empty());
    assert_eq!(world.get_block(IVec3::new(0, 165, 0)), DRAGON_EGG);
    assert_eq!(world.get_block(IVec3::new(1, 161, 0)), FINAL_PORTAL);
    assert_eq!(world.get_block(IVec3::new(0, 161, 0)), OBSIDIAN);
    assert!(player_in_final_portal(&world, Vec3::new(1.5, 161.0, 0.5)));

    platform(&mut world, 20, 160, VOID_STONE);
    let mut target = None;
    for seed in 0..200u64 {
        if let Some(dest) = chorus_teleport_target(&world, Vec3::new(0.5, 161.0, 0.5), seed) {
            target = Some(dest);
            break;
        }
    }
    let dest = target.expect("fruta acha lugar válido na ilha");
    let feet = dest.block_pos();
    assert!(world.is_solid(IVec3::new(feet.x, feet.y - 1, feet.z)));
    assert!(!world.is_solid(feet));

    let void = World::new_dimension(SEED, Dimension::Final);
    assert!(chorus_teleport_target(&void, Vec3::new(0.5, 161.0, 0.5), 1).is_none());
}

#[test]
fn save_v12_tres_dimensoes_e_migracao_v11() {
    assert_eq!(SAVE_VERSION, 16);
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();

    let mut final_world = World::new_dimension(SEED, Dimension::Final);
    final_world.set_block_quiet(IVec3::new(1, 64, 1), VOID_STONE);
    let mut endgame = EndgameState::default();
    endgame.break_crystal(0);
    endgame.break_crystal(2);
    endgame.ensure_boss();
    {
        let boss = endgame.boss.as_mut().unwrap();
        boss.health = 123.0;
        boss.pos = Vec3::new(10.0, 90.0, -5.0);
        boss.phase = DragonPhase::Dive;
    }
    let active_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: Some(&endgame),
    structures: None, brewing: None, wither: None, beacons: None,
    };

    let mut overworld = World::new(SEED);
    overworld.set_block_quiet(IVec3::new(3, 70, 3), STONE_BRICKS);
    let defeated = EndgameState {
        boss_defeated: true,
        exit_portal_built: true,
        crystal_mask: 0,
        boss: None,
        ..EndgameState::default()
    };
    let over_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: Some(&defeated),
    structures: None, brewing: None, wither: None, beacons: None,
    };

    let mut infernal = World::new_dimension(SEED, Dimension::Infernal);
    infernal.set_block_quiet(IVec3::new(-2, 44, 2), INFERNAL_BRICKS);
    let infernal_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
    structures: None, brewing: None, wither: None, beacons: None,
    };

    let bytes = game_to_bytes_dimensions(
        SEED,
        &final_world,
        None,
        &active_extras,
        &[(&overworld, &over_extras), (&infernal, &infernal_extras)],
    );
    let loaded = game_from_bytes(&bytes).expect("save v12 carrega");
    assert_eq!(loaded.base_seed, SEED);
    assert_eq!(loaded.dimension, Dimension::Final);
    assert_eq!(loaded.world.get_block(IVec3::new(1, 64, 1)), VOID_STONE);
    assert_eq!(loaded.endgame.crystals_alive(), CRYSTAL_COUNT - 2);
    let boss = loaded.endgame.boss.expect("chefe vivo persiste");
    assert_eq!(boss.health, 123.0);
    assert_eq!(boss.pos, Vec3::new(10.0, 90.0, -5.0));
    assert_eq!(boss.phase, DragonPhase::Dive);
    assert_eq!(loaded.others.len(), 2);
    let over = loaded
        .others
        .iter()
        .find(|o| o.dimension == Dimension::Overworld)
        .expect("principal inativo");
    assert_eq!(over.world.get_block(IVec3::new(3, 70, 3)), STONE_BRICKS);
    assert!(over.endgame.boss_defeated && over.endgame.exit_portal_built);
    let inf = loaded
        .others
        .iter()
        .find(|o| o.dimension == Dimension::Infernal)
        .expect("infernal inativo");
    assert_eq!(inf.world.get_block(IVec3::new(-2, 44, 2)), INFERNAL_BRICKS);
    assert!(!inf.endgame.boss_defeated);
    assert_eq!(inf.endgame.crystals_alive(), CRYSTAL_COUNT);

    // Migração: save v11 montado na mão (principal + infernal, extras
    // vazios = 15 contagens zeradas por dimensão) nasce com endgame
    // padrão e uma dimensão inativa só.
    let mut v11 = Vec::new();
    v11.extend_from_slice(b"DVXL");
    v11.extend_from_slice(&11u32.to_le_bytes());
    v11.extend_from_slice(&SEED.to_le_bytes());
    v11.push(0); // dimensão ativa: principal
    v11.extend_from_slice(&0u32.to_le_bytes()); // chunks editados
    v11.push(0); // sem jogador
    for _ in 0..15 {
        v11.extend_from_slice(&0u32.to_le_bytes());
    }
    v11.push(1); // inativa: infernal
    v11.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..15 {
        v11.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&v11);
    v11.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&v11).expect("save v11 migra");
    assert_eq!(loaded.dimension, Dimension::Overworld);
    assert_eq!(loaded.others.len(), 1);
    assert_eq!(loaded.others[0].dimension, Dimension::Infernal);
    assert!(!loaded.endgame.boss_defeated);
    assert!(loaded.endgame.boss.is_none());
    assert_eq!(loaded.endgame.crystals_alive(), CRYSTAL_COUNT);
}

#[test]
fn hud_chefe_e_f3_endgame() {
    let full = build_boss_bar(16.0 / 9.0, "DRAGAO DO VAZIO", 1.0);
    let empty = build_boss_bar(16.0 / 9.0, "DRAGAO DO VAZIO", 0.0);
    assert!(!empty.is_empty());
    assert!(full.len() > empty.len(), "barra cheia tem o preenchimento");
    let over = build_boss_bar(16.0 / 9.0, "DRAGAO DO VAZIO", 5.0);
    assert_eq!(over.len(), full.len(), "fração é presa em 0..=1");

    let info = DebugInfo {
        endgame: "FORTALEZA NORTE 720M X 1 Z 2".to_string(),
        ..DebugInfo::default()
    };
    assert!(info.lines().iter().any(|line| line.contains("FORTALEZA")));
}


#[test]
fn geracao_em_voo_vem_etiquetada_por_dimensao() {
    // Trocar de dimensão com chunk gerando não pode contaminar a nova:
    // o resultado carrega dimensão+seed do pedido para a casca descartar.
    let mut pool = GenerationPool::new(1);
    let final_seed = Dimension::Final.seed_for(SEED);
    pool.submit_dimension(Dimension::Final, final_seed, ChunkPos::new(0, 0));
    let mut got = None;
    for _ in 0..500 {
        if let Some(result) = pool.try_recv() {
            got = Some(result);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (dimension, seed, chunk) = got.expect("pool devolve o chunk");
    assert_eq!(dimension, Dimension::Final);
    assert_eq!(seed, final_seed);
    assert_eq!(chunk.pos, ChunkPos::new(0, 0));
}

#[test]
fn dragao_novo_e_antigo_voam_e_pousam_acima_da_ilha() {
    let arrival = jogo_voxel::endgame::FINAL_ARRIVAL;
    for legado in [false, true] {
        let mut boss = DragonBoss::new();
        if legado {
            boss.pos.y = 104.0;
            boss.vel.y = -8.0;
            boss.health = 127.0;
        }
        let hp = boss.health;
        let mut fases = 0u8;
        let mut piso = f32::INFINITY;
        for tick in 0..800 {
            // Primeiro ciclo na plataforma; depois simula o jogador abaixo da ilha.
            let player = if tick < 400 { arrival } else { Vec3::new(0.5, 115.0, 0.5) };
            update_dragon(&mut boss, 0, player, false, 0.05);
            fases |= 1 << boss.phase.id();
            piso = piso.min(boss.aabb().min.y);
            assert!(boss.aabb().min.y >= arrival.y + 2.0, "legado={legado} tick={tick} y={}", boss.pos.y);
        }
        assert_eq!(fases, 0b1_1111);
        assert_eq!(boss.health, hp, "corrigir altitude não pode reiniciar a luta");
        eprintln!("legado={legado}, menor Y da hitbox={piso:.2}, 800 passos");
    }
}

#[test]
fn pouso_desvia_flecha_e_decolagem_volta_a_aceitar_impacto() {
    use jogo_voxel::bow::{step_player_arrow_with_dragon, ArrowEvent};
    let mut world = World::new_dimension(91, Dimension::Final);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let mut boss = DragonBoss::new();
    let player = Vec3::new(7.5, 162., 0.5);
    for _ in 0..800 {
        update_dragon(&mut boss, 0, player, false, 0.05);
        if boss.phase == DragonPhase::Perched { break; }
    }
    assert_eq!(boss.phase, DragonPhase::Perched);
    assert!((boss.pos.x - 0.5).abs() < 0.01 && (boss.pos.z - 0.5).abs() < 0.01);

    let make_arrow = |boss: &DragonBoss| Projectile::new(
        ProjectileKind::PlayerArrow, boss.pos + Vec3::new(3.5, 0., 0.),
        Vec3::new(-30., 0., 0.), 9.,
    );
    let mut arrow = make_arrow(&boss);
    assert!(matches!(step_player_arrow_with_dragon(&mut arrow, &world, &[], Some(&boss), 0.05), ArrowEvent::Flying));
    assert!(arrow.vel.x > 0.0 && arrow.pos.x > boss.aabb().max.x);
    let p = arrow.pos.x;
    step_player_arrow_with_dragon(&mut arrow, &world, &[], Some(&boss), 0.05);
    assert!(arrow.pos.x > p);
    let at = boss.pos;
    for _ in 0..60 {
        update_dragon(&mut boss, 0, player, false, 0.05);
        assert_eq!(boss.phase, DragonPhase::Perched);
        assert_eq!(boss.pos, at);
    }
    for _ in 0..180 {
        update_dragon(&mut boss, 0, player, false, 0.05);
        if boss.phase != DragonPhase::Perched { break; }
    }
    assert_eq!(boss.phase, DragonPhase::Circle);
    let mut arrow = make_arrow(&boss);
    assert!(matches!(step_player_arrow_with_dragon(&mut arrow, &world, &[], Some(&boss), 0.05), ArrowEvent::HitDragon { damage } if damage == 9.));
    for id in 0..5 {
        assert_eq!(DragonPhase::from_id(id).id(), id);
    }
}
