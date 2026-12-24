//! Testes da rodada de progressão: fornalha, XP/orbes, mobs, agricultura
//! e save v3 (com migração de v2).

use std::collections::HashMap;

use jogo_voxel::block::{
    wheat_block, wheat_stage, BlockRegistry, COAL_ORE, DIAMOND_ORE, DIRT, FARMLAND, GRASS,
    IRON_ORE, LOG, PLANKS, SAPLING, STONE,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::drops::{split_xp_orbs, update_xp_orbs, XpOrb};
use jogo_voxel::experience::{xp_to_next, Experience};
use jogo_voxel::farming::{
    grass_seed_drop, leaf_sapling_drop, plant_seeds, random_tick, till, wheat_drops, FarmRng,
};
use jogo_voxel::furnace::{fuel_burn_secs, is_fuel, smelt_recipe, FurnaceState};
use jogo_voxel::hud::{build_furnace_ui, furnace_hit_test, furnace_layout, FurnaceHit, SlotView};
use jogo_voxel::item::{
    attack_damage, ItemRegistry, ItemStack, ITEM_BREAD, ITEM_CHARCOAL, ITEM_COAL,
    ITEM_COOKED_PORK, ITEM_GLASS, ITEM_IRON_INGOT, ITEM_IRON_SWORD, ITEM_LOG, ITEM_PLANKS,
    ITEM_RAW_IRON, ITEM_RAW_PORK, ITEM_SAND, ITEM_SEEDS, ITEM_SMOOTH_STONE, ITEM_STICK,
    ITEM_STONE, ITEM_WHEAT, ITEM_WOODEN_HOE, ITEM_WOODEN_PICKAXE,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{
    mob_def, nearest_mob_hit, update_mobs, Mob, MobKind, MobState, Spawner, MAX_HOSTILE,
    MAX_PASSIVE,
};
use jogo_voxel::save::{game_from_bytes, game_to_bytes, PlayerSave};
use jogo_voxel::survival::{block_xp_drop, SurvivalState};
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: jogo_voxel::item::ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

/// Mundo plano de laboratório: chão de grama em y=40, ar acima.
fn flat_world() -> World {
    let mut world = World::new(99);
    for cx in -2..=2 {
        for cz in -2..=2 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, 39, z, DIRT);
                    chunk.set(x, 40, z, GRASS);
                }
            }
            chunk.edited = true;
            world.insert_chunk(chunk);
        }
    }
    world
}

#[test]
fn fornalha_receitas_combustivel_e_progresso() {
    let reg = ItemRegistry::new();
    // Receitas do ciclo inicial.
    assert_eq!(smelt_recipe(ITEM_RAW_IRON).unwrap().output, ITEM_IRON_INGOT);
    assert_eq!(smelt_recipe(ITEM_SAND).unwrap().output, ITEM_GLASS);
    assert_eq!(smelt_recipe(ITEM_STONE).unwrap().output, ITEM_SMOOTH_STONE);
    assert_eq!(smelt_recipe(ITEM_LOG).unwrap().output, ITEM_CHARCOAL);
    assert_eq!(smelt_recipe(ITEM_RAW_PORK).unwrap().output, ITEM_COOKED_PORK);
    assert!(smelt_recipe(ITEM_SEEDS).is_none());
    // Combustíveis no modelo clássico.
    assert_eq!(fuel_burn_secs(ITEM_COAL), 80.0);
    assert_eq!(fuel_burn_secs(ITEM_CHARCOAL), 80.0);
    assert_eq!(fuel_burn_secs(ITEM_PLANKS), 15.0);
    assert_eq!(fuel_burn_secs(ITEM_STICK), 5.0);
    assert!(!is_fuel(ITEM_RAW_IRON));

    // Fundir ferro bruto com carvão: 10 s por item, XP guardado.
    let mut furnace = FurnaceState::new();
    furnace.input = Some(stack(&reg, ITEM_RAW_IRON, 3));
    furnace.fuel = Some(stack(&reg, ITEM_COAL, 1));
    assert_eq!(furnace.tick(5.0, &reg), 0);
    assert!(furnace.is_burning());
    assert!((furnace.cook_fraction() - 0.5).abs() < 0.01);
    assert_eq!(furnace.tick(5.0, &reg), 1);
    assert_eq!(furnace.output.unwrap().item, ITEM_IRON_INGOT);
    assert_eq!(furnace.input.unwrap().count, 2);
    assert!(furnace.xp_pending > 0.6 && furnace.xp_pending < 0.8);
    // Um carvão funde 8: os 2 restantes terminam sem novo combustível.
    assert_eq!(furnace.tick(25.0, &reg), 2);
    assert!(furnace.input.is_none());
    assert_eq!(furnace.output.unwrap().count, 3);
    // Retirar a saída consome o saldo e sorteia a parte fracionária.
    let mut counter = 0;
    assert!(matches!(furnace.claim_player_xp(17, IVec3::new(0, 0, 0), &mut counter), 2 | 3));
    assert_eq!(counter, 1);
    assert_eq!(furnace.xp_pending, 0.);
    assert_eq!(furnace.claim_player_xp(17, IVec3::new(0, 0, 0), &mut counter), 0);

    // Sem combustível não funde e o progresso regride.
    let mut cold = FurnaceState::new();
    cold.input = Some(stack(&reg, ITEM_RAW_IRON, 1));
    cold.cook_progress = 6.0;
    assert_eq!(cold.tick(2.0, &reg), 0);
    assert_eq!(cold.cook_progress, 2.0);
    assert!(cold.output.is_none());

    // Saída cheia de outro item trava a fundição sem gastar combustível.
    let mut blocked = FurnaceState::new();
    blocked.input = Some(stack(&reg, ITEM_RAW_IRON, 1));
    blocked.fuel = Some(stack(&reg, ITEM_COAL, 1));
    blocked.output = Some(stack(&reg, ITEM_GLASS, 64));
    assert_eq!(blocked.tick(20.0, &reg), 0);
    assert_eq!(blocked.fuel.unwrap().count, 1, "não acendeu à toa");

    // Tronco vira carvão vegetal, que serve de combustível e de tocha.
    let mut charcoal = FurnaceState::new();
    charcoal.input = Some(stack(&reg, ITEM_LOG, 1));
    charcoal.fuel = Some(stack(&reg, ITEM_PLANKS, 1));
    assert_eq!(charcoal.tick(10.0, &reg), 1);
    assert_eq!(charcoal.output.unwrap().item, ITEM_CHARCOAL);
    let all = recipes();
    let torch_grid = vec![Some(ITEM_CHARCOAL), None, Some(ITEM_STICK), None];
    assert!(find_recipe(&all, &torch_grid, 2, 2).is_some());
}

#[test]
fn experiencia_curva_orbes_e_morte() {
    // Curva clássica.
    assert_eq!(xp_to_next(0), 7);
    assert_eq!(xp_to_next(15), 37);
    assert_eq!(xp_to_next(16), 42);
    assert_eq!(xp_to_next(30), 112);
    assert_eq!(xp_to_next(31), 121);

    let mut xp = Experience::new();
    assert_eq!(xp.add(7), 1, "7 pontos = nível 1");
    assert_eq!((xp.level, xp.points), (1, 0));
    assert_eq!(xp.add(100), 6);
    assert!(xp.fraction() >= 0.0 && xp.fraction() < 1.0);
    assert_eq!((xp.total, xp.level), (107, 7));
    assert_eq!(xp.die(), 49);
    assert_eq!(xp.level, 0);

    // Orbe voa até o jogador e coleta; longe, pousa e fica.
    let world = flat_world();
    let player = Vec3::new(8.5, 41.0, 8.5);
    let mut orbs = vec![XpOrb::new(5, player + Vec3::new(4.0, 0.5, 0.0))];
    let mut collected = 0;
    for _ in 0..200 {
        collected += update_xp_orbs(&mut orbs, &world, player, 0.05);
        if orbs.is_empty() {
            break;
        }
    }
    assert_eq!(collected, 5);

    let mut far = vec![XpOrb::new(3, Vec3::new(30.5, 46.0, 8.5))];
    for _ in 0..100 {
        update_xp_orbs(&mut far, &world, player, 0.05);
    }
    assert_eq!(far.len(), 1, "orbe longe não é coletado");
    assert!(far[0].pos.y < 43.0, "orbe pousou perto do chão: {}", far[0].pos.y);

    // Divisão em orbes soma o total sem encher a tela.
    let orbs = split_xp_orbs(100, player);
    assert_eq!(orbs.iter().map(|o| o.amount).sum::<u32>(), 100);
    assert!(orbs.len() <= 8);

    // XP direto de minério: carvão/diamante dão, ferro não (dá na fornalha).
    let blocks = BlockRegistry::new();
    let reg = ItemRegistry::new();
    let pick = Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1));
    let mut coal_xp = 0;
    for x in 0..40 {
        coal_xp += block_xp_drop(blocks.get(COAL_ORE), IVec3::new(x, 20, 0), pick, &reg);
    }
    assert!(coal_xp > 0 && coal_xp <= 80);
    assert_eq!(
        block_xp_drop(blocks.get(IRON_ORE), IVec3::new(0, 20, 0), pick, &reg),
        0
    );
    let iron_sword = Some(stack(&reg, ITEM_IRON_SWORD, 1));
    assert_eq!(
        block_xp_drop(blocks.get(DIAMOND_ORE), IVec3::new(0, 5, 0), iron_sword, &reg),
        0,
        "espada não colhe diamante"
    );
}

#[test]
fn mobs_ia_combate_e_spawn() {
    let reg = ItemRegistry::new();
    let world = flat_world();
    let player = Vec3::new(8.5, 41.0, 8.5);

    // Porco passeia/pasta sem atacar; não sai do chão.
    let mut mobs = vec![Mob::new(MobKind::Pig, Vec3::new(14.5, 41.0, 8.5), 12345)];
    let start = mobs[0].pos;
    for _ in 0..600 {
        let outcome = update_mobs(&mut mobs, &world, player, true, 0.8, 0.05);
        assert_eq!(outcome.player_damage, 0.0);
    }
    assert_eq!(mobs.len(), 1);
    assert!((mobs[0].pos.y - 41.0).abs() < 0.6, "porco no chão: {}", mobs[0].pos.y);
    assert!(
        (mobs[0].pos - start).length() > 0.5,
        "porco se mexeu em 30 s de IA"
    );
    assert!(matches!(mobs[0].state, MobState::Wander | MobState::Graze | MobState::Idle));

    // Zumbi persegue, bate com cooldown e empurra.
    let mut mobs = vec![Mob::new(MobKind::Zombie, Vec3::new(16.5, 41.0, 8.5), 777)];
    let mut damage = 0.0;
    let mut knockback = Vec3::ZERO;
    for _ in 0..400 {
        let outcome = update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
        damage += outcome.player_damage;
        knockback = knockback + outcome.player_knockback;
        if damage > 0.0 {
            break;
        }
    }
    assert_eq!(mobs[0].state, MobState::Chase);
    assert!(damage >= mob_def(MobKind::Zombie).damage, "zumbi alcançou e bateu");
    assert!(knockback.length() > 0.0);
    // Cooldown: no passo seguinte não bate de novo.
    let outcome = update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
    assert_eq!(outcome.player_damage, 0.0);

    // Criativo não atrai nem apanha.
    let mut mobs = vec![Mob::new(MobKind::Zombie, Vec3::new(10.5, 41.0, 8.5), 42)];
    for _ in 0..100 {
        let outcome = update_mobs(&mut mobs, &world, player, false, -0.8, 0.05);
        assert_eq!(outcome.player_damage, 0.0);
    }
    assert_ne!(mobs[0].state, MobState::Chase);

    // Zumbi sob céu aberto de dia queima até morrer e dropa.
    let mut mobs = vec![Mob::new(MobKind::Zombie, Vec3::new(20.5, 41.0, 8.5), 99)];
    let mut deaths = Vec::new();
    for _ in 0..600 {
        let outcome = update_mobs(&mut mobs, &world, player, true, 0.9, 0.05);
        deaths.extend(outcome.deaths);
        if mobs.is_empty() {
            break;
        }
    }
    assert!(mobs.is_empty(), "zumbi queimou de dia");
    assert_eq!(deaths.len(), 1);

    // Despawn por distância.
    let mut mobs = vec![Mob::new(MobKind::Pig, Vec3::new(120.5, 41.0, 8.5), 5)];
    update_mobs(&mut mobs, &world, player, true, 0.8, 0.05);
    assert!(mobs.is_empty());

    // Combate do jogador: raio acerta o mob da frente; dano por arma.
    let mobs = vec![
        Mob::new(MobKind::Pig, Vec3::new(8.5, 41.0, 5.5), 1),
        Mob::new(MobKind::Zombie, Vec3::new(8.5, 41.0, 2.5), 2),
    ];
    let eye = Vec3::new(8.5, 42.62, 8.5);
    let (index, dist) = nearest_mob_hit(&mobs, eye, Vec3::new(0.0, -0.35, -1.0), 6.0).unwrap();
    assert_eq!(index, 0, "acerta o porco, que está na frente");
    assert!(dist < 4.0);
    assert!(nearest_mob_hit(&mobs, eye, Vec3::new(0.0, 0.0, 1.0), 6.0).is_none());
    assert_eq!(attack_damage(None, &reg), 1.0);
    assert_eq!(attack_damage(Some(stack(&reg, ITEM_IRON_SWORD, 1)), &reg), 6.0);

    // Morte do porco: carne crua + XP.
    let mut pig = Mob::new(MobKind::Pig, player, 31415);
    assert!(pig.hurt(100.0, Vec3::new(0.0, 0.0, -1.0)));
    let (loot, xp) = pig.death_loot(&reg);
    assert_eq!(loot.unwrap().item, ITEM_RAW_PORK);
    assert!((1..=3).contains(&xp));

    // Spawn: de dia nasce passivo (porco ou ovelha) na grama; de noite,
    // zumbi no escuro; tetos respeitados.
    let mut spawner = Spawner::new(2026);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) = spawner.tick(&world, &[], player, 0.8, 2.1) {
            spawned = Some(mob);
            break;
        }
    }
    let pig = spawned.expect("passivo spawnou de dia");
    assert!(matches!(pig.kind, MobKind::Pig | MobKind::Sheep | MobKind::Rabbit | MobKind::Cow | MobKind::Chicken));
    let dist = (pig.pos - player).length();
    assert!(dist >= 16.0 && dist <= 40.0, "anel de spawn: {dist}");

    let mut spawner = Spawner::new(777);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) = spawner.tick(&world, &[], player, -0.8, 2.1) {
            spawned = Some(mob);
            break;
        }
    }
    assert_eq!(spawned.expect("zumbi spawnou de noite").kind, MobKind::Zombie);

    let full_passive: Vec<Mob> = (0..MAX_PASSIVE)
        .map(|i| Mob::new(MobKind::Pig, player, i as u64 + 1))
        .collect();
    let mut spawner = Spawner::new(1);
    assert!(spawner.tick(&world, &full_passive, player, 0.8, 2.1).is_none());
    let full_hostile: Vec<Mob> = (0..MAX_HOSTILE)
        .map(|i| Mob::new(MobKind::Zombie, player, i as u64 + 1))
        .collect();
    let mut spawner = Spawner::new(1);
    assert!(spawner.tick(&world, &full_hostile, player, -0.8, 2.1).is_none());
}

#[test]
fn agricultura_arar_plantar_crescer_colher() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    let ground = IVec3::new(8, 40, 8);
    let above = IVec3::new(8, 41, 8);

    // Arar e plantar; sem terra arada não planta.
    assert!(!plant_seeds(&mut world, above));
    assert!(till(&mut world, ground));
    assert_eq!(world.get_block(ground), FARMLAND);
    assert!(!till(&mut world, ground), "já arado não ara de novo");
    assert!(plant_seeds(&mut world, above));
    assert_eq!(wheat_stage(world.get_block(above)), Some(0));

    // Crescimento por random tick com luz do céu: em algum momento amadurece.
    let mut rng = FarmRng::new(4242);
    let mut matured = false;
    for _ in 0..400 {
        random_tick(&mut world, above, 512, &mut rng);
        if wheat_stage(world.get_block(above)) == Some(3) {
            matured = true;
            break;
        }
    }
    assert!(matured, "trigo amadureceu com luz");
    assert_eq!(world.get_block(above), wheat_block(3));

    // Colheita: maduro dá trigo + sementes; verde, só sementes.
    let drops = wheat_drops(3, above, &reg);
    assert_eq!(drops[0].item, ITEM_WHEAT);
    assert_eq!(drops[1].item, ITEM_SEEDS);
    assert!((1..=4).contains(&drops[1].count));
    let drops = wheat_drops(1, above, &reg);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].item, ITEM_SEEDS);

    // Pão de 3 trigos e enxada de madeira nas receitas.
    let all = recipes();
    let bread_grid = vec![Some(ITEM_WHEAT), Some(ITEM_WHEAT), Some(ITEM_WHEAT)];
    let recipe = find_recipe(&all, &bread_grid, 3, 1).expect("receita de pão");
    assert_eq!(recipe.output, ITEM_BREAD);
    let hoe_grid = vec![
        Some(ITEM_PLANKS), Some(ITEM_PLANKS), None,
        None, Some(ITEM_STICK), None,
        None, Some(ITEM_STICK), None,
    ];
    let recipe = find_recipe(&all, &hoe_grid, 3, 3).expect("receita de enxada");
    assert_eq!(recipe.output, ITEM_WOODEN_HOE);

    // Muda cai de folhas (5%) e sementes de grama (15%), por hash.
    let mut saplings = 0;
    let mut seeds = 0;
    for x in 0..400 {
        if leaf_sapling_drop(IVec3::new(x, 45, 3), &reg).is_some() {
            saplings += 1;
        }
        if grass_seed_drop(IVec3::new(x, 40, 3), &reg).is_some() {
            seeds += 1;
        }
    }
    assert!(saplings > 0 && saplings < 60, "mudas: {saplings}/400");
    assert!(seeds > 20 && seeds < 120, "sementes: {seeds}/400");

    // Muda plantada vira árvore pelo random tick.
    let sapling_pos = IVec3::new(20, 41, 20);
    world.set_block(sapling_pos, SAPLING);
    let mut rng = FarmRng::new(8080);
    let mut grew = false;
    for _ in 0..600 {
        random_tick(&mut world, sapling_pos, 512, &mut rng);
        if world.get_block(sapling_pos) == LOG {
            grew = true;
            break;
        }
    }
    assert!(grew, "muda virou tronco");
    assert_eq!(world.get_block(IVec3::new(20, 44, 20)), LOG);
}

#[test]
fn hud_fornalha_layout_e_clique() {
    let layout = furnace_layout(16.0 / 9.0);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(furnace_hit_test(&layout, center(layout.input)), Some(FurnaceHit::Input));
    assert_eq!(furnace_hit_test(&layout, center(layout.fuel)), Some(FurnaceHit::Fuel));
    assert_eq!(furnace_hit_test(&layout, center(layout.output)), Some(FurnaceHit::Output));
    assert_eq!(
        furnace_hit_test(&layout, center(layout.inventory[0])),
        Some(FurnaceHit::Inventory(0))
    );
    assert_eq!(furnace_hit_test(&layout, (0.99, 0.99)), None);

    let slot = SlotView { color: Some([0.8, 0.6, 0.5, 1.0]), count: 12, durability_frac: None, enchanted: false, ..Default::default() };
    let lit = build_furnace_ui(
        16.0 / 9.0,
        &layout,
        &[SlotView::default(); 36],
        slot,
        slot,
        slot,
        0.8,
        0.5,
        None,
        (0.0, 0.0),
    );
    let dark = build_furnace_ui(
        16.0 / 9.0,
        &layout,
        &[SlotView::default(); 36],
        SlotView::default(),
        SlotView::default(),
        SlotView::default(),
        0.0,
        0.0,
        None,
        (0.0, 0.0),
    );
    assert!(lit.len() > dark.len(), "chama e progresso desenham mais");
    assert!(lit.len() < 16384, "cabe no buffer do HUD");
}

#[test]
fn save_v3_xp_fornalhas_e_migracao_v2() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    world.set_block(IVec3::new(8, 41, 8), jogo_voxel::block::FURNACE);

    let mut survival = SurvivalState::new();
    survival.experience.add(50);
    let player = PlayerSave::new(
        Vec3::new(8.5, 41.0, 10.5),
        0.5,
        0.0,
        Vec3::new(8.5, 41.0, 8.5),
        survival,
    );
    let mut furnace = FurnaceState::new();
    furnace.input = Some(stack(&reg, ITEM_RAW_IRON, 5));
    furnace.fuel = Some(stack(&reg, ITEM_COAL, 2));
    furnace.output = Some(stack(&reg, ITEM_IRON_INGOT, 3));
    furnace.burn_remaining = 42.0;
    furnace.burn_total = 80.0;
    furnace.cook_progress = 4.0;
    furnace.xp_pending = 2.1;
    let mut furnaces = HashMap::new();
    furnaces.insert(IVec3::new(8, 41, 8), furnace);

    let bytes = game_to_bytes(&world, Some(&player), &furnaces);
    let loaded = game_from_bytes(&bytes).expect("save v3 carrega");
    let p = loaded.player.expect("jogador");
    assert_eq!(p.survival.experience.total, 50);
    assert_eq!(p.survival.experience.level, player.survival.experience.level);
    let f = loaded.furnaces.get(&IVec3::new(8, 41, 8)).expect("fornalha no save");
    assert_eq!(f.input.unwrap().count, 5);
    assert_eq!(f.fuel.unwrap().item, ITEM_COAL);
    assert_eq!(f.output.unwrap().count, 3);
    assert_eq!(f.burn_remaining, 42.0);
    assert_eq!(f.cook_progress, 4.0);
    assert!((f.xp_pending - 2.1).abs() < 0.001);
    // A fornalha carregada continua fundindo de onde parou.
    let mut f = *f;
    assert_eq!(f.tick(6.0, &reg), 1);
    assert_eq!(f.output.unwrap().count, 4);

    // Save v2 (sem XP nem fornalhas) continua carregando: monta um v2
    // de verdade na mão (o gravador atual já é v6, não dá para fatiar).
    let mut v2_body = Vec::new();
    v2_body.extend_from_slice(b"DVXL");
    v2_body.extend_from_slice(&2u32.to_le_bytes());
    v2_body.extend_from_slice(&777u64.to_le_bytes()); // seed
    v2_body.extend_from_slice(&0u32.to_le_bytes()); // chunks
    v2_body.push(1); // tem jogador
    v2_body.push(0); // survival
    for v in [20.0f32, 20.0, 5.0, 8.5, 41.0, 10.5, 0.5, 0.0, 8.5, 41.0, 8.5] {
        v2_body.extend_from_slice(&v.to_le_bytes());
    }
    v2_body.push(0); // slot selecionado
    for _ in 0..36 {
        // slot v2 vazio: item 0, quantidade 0, durabilidade 0xFFFF
        v2_body.extend_from_slice(&0u16.to_le_bytes());
        v2_body.push(0);
        v2_body.extend_from_slice(&0xFFFFu16.to_le_bytes());
    }
    let crc = {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in &v2_body {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    };
    v2_body.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&v2_body).expect("save v2 migra");
    assert!(loaded.furnaces.is_empty());
    assert_eq!(loaded.player.unwrap().survival.experience.level, 0);
    let _ = (STONE, LOG, PLANKS);
}
