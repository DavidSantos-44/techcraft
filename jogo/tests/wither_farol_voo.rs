//! Testes da rodada chefe wither / farol / élitros: invocação em T,
//! chefe em lógica pura, pirâmide e efeitos do farol, planar com
//! foguete, baú de ilha externa e save v15 (chefe + farol, inclusive
//! em dimensão inativa; save v14 montado à mão carrega sem eles).

use std::collections::{HashMap, HashSet};

use jogo_voxel::alchemy::EffectKind;
use jogo_voxel::beacon::{
    beacon_amplifier, beacon_covers, beacon_duration, beacon_effect_min_level, beacon_level,
    beacon_range, is_beacon_payment, BeaconState, BEACON_EFFECTS,
};
use jogo_voxel::block::{
    BlockRegistry, BEACON, CHEST, DIAMOND_BLOCK, EMERALD_BLOCK, GOLD_BLOCK, IRON_BLOCK, SOUL_SAND,
    STONE, WITHER_SKULL,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{recipes, CraftingGrid};
use jogo_voxel::dimension::Dimension;
use jogo_voxel::endgame::{
    activate_outer_island_chests, outer_island_chest_loot, outer_island_chest_positions,
    ProjectileKind,
};
use jogo_voxel::flight::{elytra_usable, glide_target_speed, glide_velocity, ROCKET_BOOST_SECS};
use jogo_voxel::generation::generate_chunk_for;
use jogo_voxel::item::{
    ArmorSlot, ItemId, ItemRegistry, ItemStack, ITEM_BEACON, ITEM_BONE, ITEM_COAL, ITEM_DIAMOND,
    ITEM_DIAMOND_BLOCK, ITEM_ELYTRA, ITEM_EMERALD, ITEM_EMERALD_BLOCK, ITEM_FIREWORK_ROCKET,
    ITEM_GLASS, ITEM_GOLD_BLOCK, ITEM_GOLD_INGOT, ITEM_GUNPOWDER, ITEM_IRON_INGOT,
    ITEM_NETHER_STAR, ITEM_OBSIDIAN, ITEM_PAPER, ITEM_WITHER_SKULL,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{mob_def, Mob, MobKind};
use jogo_voxel::physics::Player;
use jogo_voxel::save::{
    game_from_bytes, game_to_bytes_dimensions, PlayerSave, SaveExtras, SAVE_VERSION,
};
use jogo_voxel::shell::Difficulty;
use jogo_voxel::survival::{break_time, break_time_haste, GameMode, SurvivalState};
use jogo_voxel::texture::TILE_COUNT;
use jogo_voxel::wither::{
    detect_summon, pick_target, update_wither, wither_blast_radius, WitherBoss, WitherTarget,
    WITHER_MAX_HEALTH, WITHER_XP,
};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

fn preview(reg: &ItemRegistry, cells: &[Option<ItemId>]) -> Option<ItemStack> {
    let mut grid = CraftingGrid::new(3, 3);
    for (cell, item) in grid.cells.iter_mut().zip(cells) {
        *cell = item.map(|item| stack(reg, item, 1));
    }
    grid.preview(&recipes(), reg)
}

#[test]
fn ids_registro_e_receitas_novas() {
    let blocks = BlockRegistry::new();
    assert_eq!(BEACON.0, 230);
    assert!(usize::from(BEACON.0) < blocks.len());
    assert!(TILE_COUNT > u32::from(jogo_voxel::texture::TILE_WITHER_SKULL));
    let reg = ItemRegistry::new();
    // Item de bloco não colide com o número do bloco.
    for (item, block) in [
        (ITEM_WITHER_SKULL, WITHER_SKULL),
        (ITEM_BEACON, BEACON),
        (ITEM_GOLD_BLOCK, GOLD_BLOCK),
        (ITEM_DIAMOND_BLOCK, DIAMOND_BLOCK),
        (ITEM_EMERALD_BLOCK, EMERALD_BLOCK),
    ] {
        assert_ne!(item.0, block.0);
        assert_eq!(reg.get(item).and_then(|d| d.places), Some(block));
        assert_eq!(blocks.get(block).drop.map(|(d, _, _)| d), Some(item));
    }
    assert_eq!(blocks.get(BEACON).emission, 15);
    let elytra = reg.get(ITEM_ELYTRA).expect("élitros registrados");
    assert_eq!(elytra.max_stack, 1);
    let armor = elytra.armor.expect("élitros são armadura de peito");
    assert_eq!(armor.slot, ArmorSlot::Chestplate);
    assert_eq!(armor.points, 0);
    assert_eq!(armor.max_durability, 432);
    assert_eq!(stack(&reg, ITEM_ELYTRA, 1).durability, Some(432));

    // Farol: vidro / estrela / obsidiana.
    let g = Some(ITEM_GLASS);
    let out = preview(
        &reg,
        &[
            g,
            g,
            g,
            g,
            Some(ITEM_NETHER_STAR),
            g,
            Some(ITEM_OBSIDIAN),
            Some(ITEM_OBSIDIAN),
            Some(ITEM_OBSIDIAN),
        ],
    )
    .expect("receita do farol");
    assert_eq!((out.item, out.count), (ITEM_BEACON, 1));
    // Blocos minerais 9x e volta.
    for (material, block_item) in [
        (ITEM_GOLD_INGOT, ITEM_GOLD_BLOCK),
        (ITEM_DIAMOND, ITEM_DIAMOND_BLOCK),
        (ITEM_EMERALD, ITEM_EMERALD_BLOCK),
    ] {
        let out = preview(&reg, &[Some(material); 9]).expect("bloco mineral");
        assert_eq!(out.item, block_item);
        let back = preview(
            &reg,
            &[Some(block_item), None, None, None, None, None, None, None, None],
        )
        .expect("descrafta bloco mineral");
        assert_eq!((back.item, back.count), (material, 9));
    }
    // Foguete: papel + pólvora = 3.
    let out = preview(
        &reg,
        &[
            Some(ITEM_PAPER),
            Some(ITEM_GUNPOWDER),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
    )
    .expect("receita do foguete");
    assert_eq!((out.item, out.count), (ITEM_FIREWORK_ROCKET, 3));
}

#[test]
fn efeitos_novos_murcha_pressa_resistencia() {
    // IDs estáveis no fim da tabela (save antigo continua válido).
    assert_eq!(EffectKind::Wither.id(), 12);
    assert_eq!(EffectKind::Haste.id(), 13);
    assert_eq!(EffectKind::Resistance.id(), 14);
    assert!(EffectKind::Wither.is_harmful());

    // Murcha pode matar; veneno para em 1.
    let mut survival = SurvivalState::new();
    survival.health = 2.0;
    survival.hunger = 10.0; // sem regeneração por fome no meio
    survival.effects.apply(EffectKind::Wither, 0, 30.0);
    survival.tick(5.0);
    assert!(survival.is_dead(), "murcha mata");
    let mut survival = SurvivalState::new();
    survival.health = 2.0;
    survival.hunger = 10.0;
    survival.effects.apply(EffectKind::Poison, 0, 30.0);
    survival.tick(5.0);
    assert_eq!(survival.health, 1.0);

    // Pressa acelera a quebra; resistência corta o dano.
    let reg = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let stone = blocks.get(STONE);
    let normal = break_time(stone, None, &reg, GameMode::Survival).unwrap();
    let hasty = break_time_haste(stone, None, &reg, GameMode::Survival, 1.4).unwrap();
    assert!(hasty < normal * 0.75, "{hasty} vs {normal}");
    let mut survival = SurvivalState::new();
    survival.effects.apply(EffectKind::Haste, 1, 30.0);
    assert!((survival.effects.mining_multiplier() - 1.4).abs() < 0.001);
    survival.effects.apply(EffectKind::Resistance, 0, 30.0);
    let (applied, _) = survival.damage_reduced(10.0, &reg);
    assert!((applied - 8.0).abs() < 0.01, "resistência I corta 20%: {applied}");
}

#[test]
fn esqueleto_wither_def_e_drop_raro() {
    let def = mob_def(MobKind::WitherSkeleton);
    assert_eq!(def.home, Dimension::Infernal);
    assert!(def.hostile && !def.burns_in_day);
    assert_eq!(def.height, 2.4);
    assert_eq!(def.drop.0, ITEM_BONE);
    assert_eq!(def.extra_drop.map(|d| d.0), Some(ITEM_COAL));
    let reg = ItemRegistry::new();
    let mut skulls = 0;
    let mut bones = 0;
    for seed in 0..2000u64 {
        let mut mob = Mob::new(MobKind::WitherSkeleton, Vec3::ZERO, seed.wrapping_mul(7919) | 1);
        let (stacks, xp) = mob.death_loot_all(&reg);
        assert_eq!(xp, 5);
        for s in stacks {
            if s.item == ITEM_WITHER_SKULL {
                skulls += 1;
            }
            if s.item == ITEM_BONE {
                bones += s.count as u32;
            }
        }
    }
    // 2,5% esperado: nem comum nem impossível.
    assert!((15..=90).contains(&skulls), "crânios em 2000 mortes: {skulls}");
    assert!(bones > 1000, "osso é o drop comum: {bones}");
}

fn build_t(world: &mut World, center: IVec3, axis_x: bool) {
    let (dx, dz) = if axis_x { (1, 0) } else { (0, 1) };
    for offset in [-1, 0, 1] {
        world.set_block(
            IVec3::new(center.x + dx * offset, center.y, center.z + dz * offset),
            SOUL_SAND,
        );
        world.set_block(
            IVec3::new(center.x + dx * offset, center.y + 1, center.z + dz * offset),
            WITHER_SKULL,
        );
    }
    world.set_block(IVec3::new(center.x, center.y - 1, center.z), SOUL_SAND);
}

#[test]
fn invocacao_t_nos_dois_eixos_e_incompleto_falha() {
    for axis_x in [true, false] {
        let mut world = World::new(SEED);
        world.generate_area(ChunkPos::new(0, 0), 1);
        let center = IVec3::new(8, 60, 8);
        build_t(&mut world, center, axis_x);
        // Qualquer crânio pode ser o último colocado.
        let (dx, dz) = if axis_x { (1, 0) } else { (0, 1) };
        for offset in [-1, 0, 1] {
            let placed = IVec3::new(center.x + dx * offset, center.y + 1, center.z + dz * offset);
            let (spawn, cells) = detect_summon(&world, placed).expect("T completo invoca");
            assert_eq!(cells.len(), 7);
            assert_eq!(spawn, Vec3::new(8.5, 61.0, 8.5));
        }
        // Tirando um crânio, não invoca.
        world.set_block(IVec3::new(center.x, center.y + 1, center.z), jogo_voxel::block::AIR);
        let side = IVec3::new(center.x + dx, center.y + 1, center.z + dz);
        assert!(detect_summon(&world, side).is_none());
        // Bloco errado no lugar do crânio central também não.
        world.set_block(IVec3::new(center.x, center.y + 1, center.z), STONE);
        assert!(detect_summon(&world, side).is_none());
    }
}

#[test]
fn chefe_logica_pura_carrega_voa_atira_e_resiste() {
    // Raio de destruição por dificuldade (contido; pacífico não quebra).
    assert_eq!(wither_blast_radius(Difficulty::Peaceful, true), 0);
    assert_eq!(wither_blast_radius(Difficulty::Peaceful, false), 0);
    assert_eq!(wither_blast_radius(Difficulty::Easy, true), 2);
    assert_eq!(wither_blast_radius(Difficulty::Normal, true), 3);
    assert_eq!(wither_blast_radius(Difficulty::Normal, false), 1);
    assert_eq!(wither_blast_radius(Difficulty::Hard, false), 2);
    assert_eq!(WITHER_XP, 50);

    let mut boss = WitherBoss::new(Vec3::new(0.0, 60.0, 0.0));
    assert_eq!(boss.health, WITHER_MAX_HEALTH);
    assert!(boss.charging());
    assert!(!boss.hurt(50.0, false), "carregando é invencível");
    assert_eq!(boss.health, WITHER_MAX_HEALTH);
    // Carrega ~3,5 s e explode uma vez.
    let mut blasts = 0;
    for _ in 0..100 {
        let outcome = update_wither(&mut boss, None, Difficulty::Normal, 0.05);
        if outcome.initial_blast_radius.is_some() {
            blasts += 1;
            assert_eq!(outcome.initial_blast_radius, Some(3));
        }
    }
    assert_eq!(blasts, 1);
    assert!(!boss.charging());

    // Alvo mais próximo entre jogador/aldeão/golem; longe demais ignora.
    let candidates = [
        WitherTarget { pos: Vec3::new(30.0, 60.0, 0.0), is_player: true },
        WitherTarget { pos: Vec3::new(10.0, 60.0, 0.0), is_player: false },
        WitherTarget { pos: Vec3::new(200.0, 60.0, 0.0), is_player: false },
    ];
    let target = pick_target(boss.pos, &candidates).expect("alvo perto");
    assert!(!target.is_player);
    assert!(pick_target(boss.pos, &[candidates[2]]).is_none());

    // Voa na direção do alvo e atira crânio explosivo.
    let player = WitherTarget { pos: Vec3::new(20.0, 60.0, 0.0), is_player: true };
    let start_x = boss.pos.x;
    let mut projectile = None;
    for _ in 0..80 {
        let outcome = update_wither(&mut boss, Some(player), Difficulty::Normal, 0.05);
        if outcome.projectile.is_some() {
            projectile = outcome.projectile;
        }
    }
    assert!(boss.pos.x > start_x + 2.0, "voou atrás do alvo: {}", boss.pos.x);
    let projectile = projectile.expect("atirou crânio");
    assert_eq!(projectile.kind, ProjectileKind::WitherSkull);
    assert_eq!(projectile.damage, 8.0);

    // Contato machuca e aplica murcha.
    boss.pos = Vec3::new(20.0, 60.0, 0.0);
    boss.vel = Vec3::ZERO;
    boss.attack_cooldown = 0.0;
    let outcome = update_wither(&mut boss, Some(player), Difficulty::Normal, 0.05);
    assert_eq!(outcome.player_damage, 8.0);
    assert_eq!(outcome.player_wither_secs, 10.0);

    // Meia vida: projétil ignorado, corpo a corpo continua.
    boss.health = WITHER_MAX_HEALTH * 0.5;
    assert!(boss.projectile_immune());
    assert!(!boss.hurt(20.0, true));
    assert_eq!(boss.health, WITHER_MAX_HEALTH * 0.5);
    assert!(!boss.hurt(20.0, false));
    assert!(boss.health < WITHER_MAX_HEALTH * 0.5);
    assert!(boss.hurt(1000.0, false), "morre no golpe final");
}

fn build_pyramid(world: &mut World, beacon: IVec3, layers: i32) {
    let minerals = [IRON_BLOCK, GOLD_BLOCK, DIAMOND_BLOCK, EMERALD_BLOCK];
    for layer in 1..=layers {
        for dz in -layer..=layer {
            for dx in -layer..=layer {
                let mineral = minerals[((dx + dz).rem_euclid(4)) as usize];
                world.set_block(
                    IVec3::new(beacon.x + dx, beacon.y - layer, beacon.z + dz),
                    mineral,
                );
            }
        }
    }
    world.set_block(beacon, BEACON);
}

#[test]
fn farol_piramide_alcance_efeito_e_ceu() {
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let beacon = IVec3::new(8, 190, 8);
    // Limpa a coluna acima (terreno gerado pode ter árvore etc.).
    for y in 180..230 {
        world.set_block(IVec3::new(8, y, 8), jogo_voxel::block::AIR);
    }
    build_pyramid(&mut world, beacon, 4);
    assert_eq!(beacon_level(&world, beacon), 4);
    assert_eq!(beacon_range(1), 20.0);
    assert_eq!(beacon_range(4), 50.0);
    assert_eq!(beacon_duration(4), 17.0);
    assert_eq!(beacon_amplifier(4, false), 1);
    assert_eq!(beacon_amplifier(4, true), 0);
    assert_eq!(beacon_amplifier(3, false), 0);
    assert!(beacon_covers(4, beacon, Vec3::new(8.5 + 50.0, 190.0, 8.5)));
    assert!(!beacon_covers(4, beacon, Vec3::new(8.5 + 51.0, 190.0, 8.5)));
    assert!(!beacon_covers(0, beacon, Vec3::new(8.5, 190.0, 8.5)));

    // Camada incompleta para de contar nela.
    world.set_block(IVec3::new(8 + 3, 190 - 3, 8), STONE);
    assert_eq!(beacon_level(&world, beacon), 2);
    // Céu bloqueado desliga.
    build_pyramid(&mut world, beacon, 4);
    world.set_block(IVec3::new(8, 200, 8), STONE);
    assert_eq!(beacon_level(&world, beacon), 0);
    world.set_block(IVec3::new(8, 200, 8), jogo_voxel::block::AIR);
    assert_eq!(beacon_level(&world, beacon), 4);

    #[cfg(feature="experimental-beacon-parity")]
    {
        // Bedrock is the explicit sky-column exception; ordinary opaque
        // mineral blocks still stop the beam.
        let p=IVec3::new(8,200,8);
        world.set_block(p,jogo_voxel::block::BEDROCK);
        assert_eq!(beacon_level(&world,beacon),4);
        world.set_block(p,STONE);assert_eq!(beacon_level(&world,beacon),0);
        world.set_block(p,jogo_voxel::block::AIR);
    }
    // Efeitos e níveis mínimos + pagamento.
    assert_eq!(BEACON_EFFECTS.len(), 5);
    assert_eq!(beacon_effect_min_level(EffectKind::Speed), 1);
    assert_eq!(beacon_effect_min_level(EffectKind::Haste), 1);
    assert_eq!(beacon_effect_min_level(EffectKind::Resistance), 2);
    assert_eq!(beacon_effect_min_level(EffectKind::Strength), 3);
    assert_eq!(beacon_effect_min_level(EffectKind::Regeneration), 4);
    for item in [ITEM_IRON_INGOT, ITEM_GOLD_INGOT, ITEM_DIAMOND, ITEM_EMERALD] {
        assert!(is_beacon_payment(item));
    }
    assert!(!is_beacon_payment(ITEM_GLASS));
}

#[test]
fn elitros_planar_foguete_e_durabilidade() {
    assert!(elytra_usable(Some(432)));
    assert!(elytra_usable(Some(2)));
    assert!(!elytra_usable(Some(1)), "durabilidade 1 = quebrados");
    assert!(elytra_usable(None));
    // Mergulhar acelera, subir desacelera, foguete empurra; teto seguro.
    assert!(glide_target_speed(-0.8, false) > glide_target_speed(0.0, false));
    assert!(glide_target_speed(0.8, false) < glide_target_speed(0.0, false));
    assert!(glide_target_speed(0.0, true) > glide_target_speed(0.0, false));
    assert!(glide_target_speed(-1.5, true) <= 38.0);
    assert!(glide_target_speed(1.5, false) >= 7.0);
    // Sem foguete não sustenta subida forte; com foguete sobe.
    let look_up = Vec3::new(0.0, 0.8, -0.6).normalized();
    let vel = glide_velocity(Vec3::ZERO, look_up, 0.9, false, 1.0);
    assert!(vel.y <= 1.5, "sem foguete afunda: {}", vel.y);
    let vel = glide_velocity(Vec3::ZERO, look_up, 0.9, true, 1.0);
    assert!(vel.y > 3.0, "com foguete ganha altura: {}", vel.y);

    // Física: planando anda para a frente (-Z) e o timer do foguete cai.
    let world = World::new(SEED);
    let mut player = Player::new(Vec3::new(0.5, 80.0, 0.5));
    player.pitch = -0.25;
    player.gliding = true;
    player.rocket_timer = ROCKET_BOOST_SECS;
    for _ in 0..40 {
        player.update(&world, Vec3::ZERO, false, false, 0.05);
    }
    assert!(player.pos.z < -8.0, "planou para a frente: {}", player.pos.z);
    assert_eq!(player.rocket_timer, 0.0);
}

#[test]
fn bau_de_ilha_externa_com_elitros_uma_vez() {
    let final_seed = Dimension::Final.seed_for(SEED);
    let positions = outer_island_chest_positions(final_seed);
    assert_eq!(positions.len(), 8);
    // A geração carimba o baú no centro da ilha.
    let pos = positions[0];
    let chunk = generate_chunk_for(
        Dimension::Final,
        final_seed,
        ChunkPos::from_world(pos.x, pos.z),
    );
    let local = (
        pos.x.rem_euclid(16),
        pos.z.rem_euclid(16),
    );
    assert_eq!(chunk.get(local.0, pos.y, local.1), CHEST);
    // Saque tem élitros e foguetes; entrega uma vez só.
    let reg = ItemRegistry::new();
    let loot = outer_island_chest_loot(&reg);
    assert_eq!(loot[0].item, ITEM_ELYTRA);
    assert!(loot.iter().any(|s| s.item == ITEM_FIREWORK_ROCKET && s.count == 8));
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.insert_chunk(chunk);
    let mut chests = HashMap::new();
    let mut delivered = HashSet::new();
    let near = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
    assert_eq!(
        activate_outer_island_chests(final_seed, &world, &mut chests, &mut delivered, &reg, near),
        1
    );
    assert_eq!(chests[&pos].slots[0].unwrap().item, ITEM_ELYTRA);
    assert_eq!(
        activate_outer_island_chests(final_seed, &world, &mut chests, &mut delivered, &reg, near),
        0,
        "não reenche"
    );
}

#[test]
fn save_v15_chefe_farol_e_migracao_v14() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.armor[1] = Some(stack(&reg, ITEM_ELYTRA, 1));
    survival.effects.restore(EffectKind::Haste, 1, 42.0, 0.0);
    let player = PlayerSave::new(
        Vec3::new(8.5, 41.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 41.0, 8.5),
        survival,
    );
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let mut boss = WitherBoss::new(Vec3::new(10.5, 70.0, 10.5));
    boss.health = 123.0;
    boss.charge_timer = 0.0;
    boss.vel = Vec3::new(1.0, 0.5, -2.0);
    let mut beacons = HashMap::new();
    beacons.insert(
        IVec3::new(8, 80, 8),
        BeaconState { effect: Some(EffectKind::Haste), secondary_regen: true, #[cfg(feature="experimental-beacon-parity")] explicit_secondary:None },
    );
    beacons.insert(IVec3::new(9, 80, 8), BeaconState::default());
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: Some(&boss),
        beacons: Some(&beacons),
    };
    // Inativa também guarda chefe/farol dela.
    let infernal = World::new_dimension(SEED, Dimension::Infernal);
    let mut infernal_boss = WitherBoss::new(Vec3::new(1.5, 50.0, 1.5));
    infernal_boss.charge_timer = 2.0;
    let infernal_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: Some(&infernal_boss),
        beacons: None,
    };
    let bytes = game_to_bytes_dimensions(
        SEED,
        &world,
        Some(&player),
        &extras,
        &[(&infernal, &infernal_extras)],
    );
    let loaded = game_from_bytes(&bytes).expect("save v15 carrega");
    let loaded_boss = loaded.wither.expect("chefe persiste");
    assert_eq!(loaded_boss.health, 123.0);
    assert_eq!(loaded_boss.pos, Vec3::new(10.5, 70.0, 10.5));
    assert_eq!(loaded_boss.vel, Vec3::new(1.0, 0.5, -2.0));
    assert_eq!(
        loaded.beacons.get(&IVec3::new(8, 80, 8)),
        Some(&BeaconState { effect: Some(EffectKind::Haste), secondary_regen: true, #[cfg(feature="experimental-beacon-parity")] explicit_secondary:None })
    );
    assert_eq!(loaded.beacons.get(&IVec3::new(9, 80, 8)), Some(&BeaconState::default()));
    let loaded_player = loaded.player.expect("jogador persiste");
    assert_eq!(loaded_player.survival.armor[1].unwrap().item, ITEM_ELYTRA);
    assert!(loaded_player.survival.effects.has(EffectKind::Haste));
    let other = loaded
        .others
        .iter()
        .find(|o| o.dimension == Dimension::Infernal)
        .expect("infernal inativo");
    let other_boss = other.wither.expect("chefe inativo persiste");
    assert!((other_boss.charge_timer - 2.0).abs() < 0.001);

    // Migração de verdade: monta o v14 cortando a seção v15 vazia
    // (flag do chefe 1 byte + contagem de faróis 4 bytes) que fica
    // antes de [inativas 1][clima 13][CRC 4], rebaixa a versão e
    // recalcula o CRC. Carrega sem chefe e sem farol escolhido.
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
    let empty_extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let mut v14 = game_to_bytes_dimensions(SEED, &world, Some(&player), &empty_extras, &[]);
    let cut = v14.len() - 5 - 1 - 13 - 4;
    assert_eq!(&v14[cut..cut + 5], &[0, 0, 0, 0, 0], "seção v15 vazia no lugar esperado");
    v14.drain(cut..cut + 5);
    v14[4..8].copy_from_slice(&14u32.to_le_bytes());
    let crc = crc32(&v14[..v14.len() - 4]);
    let tail = v14.len() - 4;
    v14[tail..].copy_from_slice(&crc.to_le_bytes());
    let loaded_v14 = game_from_bytes(&v14).expect("save v14 migra");
    assert!(loaded_v14.wither.is_none());
    assert!(loaded_v14.beacons.is_empty());
    assert!(loaded_v14.player.expect("jogador do v14").survival.effects.has(EffectKind::Haste));
}
