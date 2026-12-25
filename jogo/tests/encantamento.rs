//! Testes da rodada de encantamento/preparo: mesa + estantes, efeitos,
//! bigorna, balde/fluidos/obsidiana, natação/queima, cana e save v5.

use std::collections::HashMap;

use jogo_voxel::block::{
    fluid_info, is_water, BlockId, FluidKind, AIR, ANVIL, BOOKSHELF, COBBLESTONE,
    DIAMOND_ORE, ENCHANTING_TABLE, GLASS, LAVA, OBSIDIAN, SAND, STONE, SUGAR_CANE, WATER,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::enchant::{
    apply_enchant_option, bookshelf_power, enchant_options, is_enchantable, wear_anvil,
    AnvilState, EnchantSet, EnchantingState, Enchantment,
};
use jogo_voxel::experience::Experience;
use jogo_voxel::farming::{can_plant_cane, cane_supported};
use jogo_voxel::fluid::{empty_bucket, fill_bucket, FluidSystem};
use jogo_voxel::hud::{
    anvil_hit_test, anvil_layout, enchant_hit_test, enchant_layout, AnvilHit, EnchantHit,
};
use jogo_voxel::item::{
    attack_damage, ItemId, ItemRegistry, ItemStack, ITEM_ANVIL, ITEM_BOOK, ITEM_BOOKSHELF,
    ITEM_BUCKET, ITEM_DIAMOND, ITEM_DIAMOND_PICKAXE, ITEM_DIAMOND_SWORD, ITEM_ENCHANTING_TABLE,
    ITEM_IRON_AXE, ITEM_IRON_BLOCK, ITEM_IRON_BOOTS, ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET,
    ITEM_IRON_INGOT, ITEM_IRON_LEGGINGS, ITEM_IRON_PICKAXE, ITEM_IRON_SWORD, ITEM_LAPIS,
    ITEM_LAVA_BUCKET, ITEM_LEATHER, ITEM_OBSIDIAN, ITEM_PAPER, ITEM_PLANKS, ITEM_STICK,
    ITEM_SUGAR, ITEM_SUGAR_CANE, ITEM_WATER_BUCKET,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::physics::Player;
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, PlayerSave, SaveExtras};
use jogo_voxel::storage::ChestState;
use jogo_voxel::survival::{
    block_drop_id, break_time, damage_held_tool, fortune_multiplier, GameMode, SurvivalState,
};
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

fn enchanted(reg: &ItemRegistry, item: ItemId, enchants: &[(Enchantment, u8)]) -> ItemStack {
    let mut s = stack(reg, item, 1);
    for (e, l) in enchants {
        s.enchants.set(*e, *l);
    }
    s
}

/// Mundo plano: chão de pedra em y=40, ar acima.
fn flat_world() -> World {
    let mut world = World::new(7);
    for cx in -2..=2 {
        for cz in -2..=2 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, 40, z, STONE);
                }
            }
            chunk.edited = true;
            world.insert_chunk(chunk);
        }
    }
    world
}

fn recipe_output(
    grid: &[Option<ItemId>],
    w: usize,
    h: usize,
) -> Option<(ItemId, u8)> {
    let all = recipes();
    find_recipe(&all, grid, w, h).map(|r| (r.output, r.output_count))
}

#[test]
fn mesa_poder_estantes_e_opcoes_deterministicas() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    let table = IVec3::new(8, 41, 8);
    world.set_block(table, ENCHANTING_TABLE);
    assert_eq!(bookshelf_power(&world, table), 0);

    // Anel de estantes a 2 blocos, com ar no meio: poder sobe até 15.
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            if dx.abs() != 2 && dz.abs() != 2 {
                continue;
            }
            world.set_block(IVec3::new(table.x + dx, 41, table.z + dz), BOOKSHELF);
            world.set_block(IVec3::new(table.x + dx, 42, table.z + dz), BOOKSHELF);
        }
    }
    assert_eq!(bookshelf_power(&world, table), 15, "teto clássico de 15");

    // Bloco no caminho entre mesa e estante bloqueia aquela estante.
    let mut world2 = flat_world();
    world2.set_block(table, ENCHANTING_TABLE);
    world2.set_block(IVec3::new(10, 41, 8), BOOKSHELF);
    assert_eq!(bookshelf_power(&world2, table), 1);
    world2.set_block(IVec3::new(9, 41, 8), STONE);
    assert_eq!(bookshelf_power(&world2, table), 0, "gap bloqueado não conta");

    // Opções: determinísticas pela seed, custos 1/2/3, exigência cresce.
    let pick = stack(&reg, ITEM_IRON_PICKAXE, 1);
    assert!(is_enchantable(pick, &reg));
    let a = enchant_options(42, table, pick, 15, &reg);
    let b = enchant_options(42, table, pick, 15, &reg);
    assert_eq!(a.len(), 3);
    for i in 0..3 {
        assert_eq!(a[i].requirement, b[i].requirement);
        assert_eq!(a[i].result, b[i].result);
        assert_eq!(a[i].level_cost, (i + 1) as u32);
        assert_eq!(a[i].lapis_cost, (i + 1) as u32);
        // Fortuna e Toque Suave nunca juntos.
        assert!(
            a[i].result.level(Enchantment::Fortune) == 0
                || a[i].result.level(Enchantment::SilkTouch) == 0
        );
    }
    assert!(a[2].requirement >= 30, "15 estantes: opção 3 pede 30+");
    assert!(a[0].requirement < a[2].requirement);
    // Sem estante, opção 3 é bem mais fraca.
    let weak = enchant_options(42, table, pick, 0, &reg);
    assert!(weak[2].requirement < 30);
    // Item já encantado não volta para a mesa.
    let done = enchanted(&reg, ITEM_IRON_PICKAXE, &[(Enchantment::Efficiency, 3)]);
    assert!(!is_enchantable(done, &reg));
    assert!(enchant_options(42, table, done, 15, &reg).is_empty());
    // Armadura encanta (Proteção), comida não.
    assert!(is_enchantable(stack(&reg, ITEM_IRON_CHESTPLATE, 1), &reg));
}

#[test]
fn mesa_aplicar_cobra_nivel_e_lapis_e_gira_seed() {
    let reg = ItemRegistry::new();
    let table = IVec3::new(8, 41, 8);
    let pick = stack(&reg, ITEM_DIAMOND_PICKAXE, 1);
    let options = enchant_options(99, table, pick, 15, &reg);
    let option = options[2];

    let mut state = EnchantingState {
        item: Some(pick),
        lapis: Some(stack(&reg, ITEM_LAPIS, 10)),
    };
    let mut xp = Experience::new();
    xp.level = 40;
    xp.total = 2000;
    let mut seed = 99u64;
    let applied = apply_enchant_option(&mut state, &option, &mut xp, &mut seed, false);
    assert!(applied.is_some());
    assert_eq!(xp.level, 37, "custou 3 níveis");
    assert_eq!(state.lapis.unwrap().count, 7, "custou 3 lápis");
    assert!(!state.item.unwrap().enchants.is_empty());
    assert_ne!(seed, 99, "seed gira: próximas opções mudam");

    // Sem nível ou sem lápis, não aplica e não cobra.
    let mut poor = EnchantingState {
        item: Some(pick),
        lapis: Some(stack(&reg, ITEM_LAPIS, 1)),
    };
    let mut xp2 = Experience::new();
    xp2.level = 40;
    let mut seed2 = 99u64;
    assert!(apply_enchant_option(&mut poor, &option, &mut xp2, &mut seed2, false).is_none());
    assert_eq!(xp2.level, 40);
    let mut xp3 = Experience::new();
    xp3.level = 5; // abaixo da exigência 30
    poor.lapis = Some(stack(&reg, ITEM_LAPIS, 10));
    assert!(apply_enchant_option(&mut poor, &option, &mut xp3, &mut seed2, false).is_none());
    // Criativo não cobra.
    let mut xp4 = Experience::new();
    assert!(apply_enchant_option(&mut poor, &option, &mut xp4, &mut seed2, true).is_some());
}

#[test]
fn efeitos_eficiencia_afiacao_fortuna_toque_inquebravel_protecao() {
    let reg = ItemRegistry::new();
    let world = flat_world();
    let stone_def = *world.registry.get(STONE);
    let plain = stack(&reg, ITEM_IRON_PICKAXE, 1);
    let eff5 = enchanted(&reg, ITEM_IRON_PICKAXE, &[(Enchantment::Efficiency, 5)]);
    let t_plain = break_time(&stone_def, Some(plain), &reg, GameMode::Survival).unwrap();
    let t_eff = break_time(&stone_def, Some(eff5), &reg, GameMode::Survival).unwrap();
    assert!(t_eff < t_plain / 3.0, "Eficiência V quebra muito mais rápido: {t_plain} -> {t_eff}");

    // Afiação: espada de ferro 6 -> +3 no nível V.
    let sword = stack(&reg, ITEM_IRON_SWORD, 1);
    let sharp = enchanted(&reg, ITEM_IRON_SWORD, &[(Enchantment::Sharpness, 5)]);
    assert_eq!(attack_damage(Some(sword), &reg), 6.0);
    assert_eq!(attack_damage(Some(sharp), &reg), 9.0);

    // Toque Suave: pedra, minério e vidro dropam o bloco em si.
    let silk = enchanted(&reg, ITEM_DIAMOND_PICKAXE, &[(Enchantment::SilkTouch, 1)]);
    for (id, item) in [
        (STONE, ItemId(STONE.0)),
        (DIAMOND_ORE, ItemId(DIAMOND_ORE.0)),
        (GLASS, ItemId(GLASS.0)),
    ] {
        let def = *world.registry.get(id);
        let drop = block_drop_id(id, &def, IVec3::new(3, 20, 3), Some(silk), &reg)
            .expect("toque suave dropa");
        assert_eq!(drop.item, item);
        assert_eq!(drop.count, 1);
    }
    // Sem toque, vidro não dropa nada.
    let glass_def = *world.registry.get(GLASS);
    assert!(block_drop_id(GLASS, &glass_def, IVec3::new(3, 20, 3), Some(plain), &reg).is_none());

    // Fortuna multiplica gema em média e às vezes passa de 1.
    let fortune = enchanted(&reg, ITEM_DIAMOND_PICKAXE, &[(Enchantment::Fortune, 3)]);
    let ore_def = *world.registry.get(DIAMOND_ORE);
    let mut total = 0u32;
    let mut extra = 0;
    for i in 0..200 {
        let pos = IVec3::new(i, 8, i * 3);
        let drop = block_drop_id(DIAMOND_ORE, &ore_def, pos, Some(fortune), &reg).unwrap();
        total += drop.count as u32;
        if drop.count > 1 {
            extra += 1;
        }
        assert_eq!(fortune_multiplier(pos, 0), 1);
    }
    assert!(extra > 20, "Fortuna III rende extra com frequência ({extra}/200)");
    assert!(total > 260, "média bem acima de 1 por minério ({total}/200)");

    // Inquebrável III poupa a maioria dos usos.
    let mut state = SurvivalState::new();
    let mut tool = enchanted(&reg, ITEM_IRON_PICKAXE, &[(Enchantment::Unbreaking, 3)]);
    tool.durability = Some(250);
    state.inventory.slots[0] = Some(tool);
    state.inventory.selected = 0;
    for _ in 0..100 {
        damage_held_tool(&mut state, &reg);
    }
    let left = state.inventory.slots[0].unwrap().durability.unwrap();
    assert!(left > 200, "100 usos gastaram só {} de durabilidade", 250 - left);
    // Sem encantamento, 100 usos gastam 100.
    let mut state2 = SurvivalState::new();
    state2.inventory.slots[0] = Some(stack(&reg, ITEM_IRON_PICKAXE, 1));
    state2.inventory.selected = 0;
    for _ in 0..100 {
        damage_held_tool(&mut state2, &reg);
    }
    assert_eq!(state2.inventory.slots[0].unwrap().durability, Some(150));

    // Proteção + armadura de ferro: dano cai bastante e gasta a peça.
    let mut armored = SurvivalState::new();
    armored.armor = [
        Some(enchanted(&reg, ITEM_IRON_HELMET, &[(Enchantment::Protection, 4)])),
        Some(enchanted(&reg, ITEM_IRON_CHESTPLATE, &[(Enchantment::Protection, 4)])),
        Some(stack(&reg, ITEM_IRON_LEGGINGS, 1)),
        Some(stack(&reg, ITEM_IRON_BOOTS, 1)),
    ];
    assert_eq!(armored.armor_points(&reg), 15);
    let (applied, _) = armored.damage_reduced(10.0, &reg);
    // Java damage-dependent effective armor: 15 - 10/2 = 10,
    // then 40% reduction and Protection VIII = 32%.
    assert!((applied-4.08).abs()<0.00001,"10 de dano viraram {applied} com ferro + Proteção");
    assert!(armored.armor[1].unwrap().durability.unwrap() < 240, "peitoral gastou");
    // Vestir pela mão troca com a peça atual.
    let mut dresser = SurvivalState::new();
    dresser.inventory.slots[0] = Some(stack(&reg, ITEM_IRON_HELMET, 1));
    dresser.inventory.selected = 0;
    assert!(dresser.equip_held_armor(&reg));
    assert!(dresser.armor[0].is_some());
    assert!(dresser.inventory.slots[0].is_none());
}

#[test]
fn bigorna_reparo_combinacao_renomear_e_desgaste() {
    let reg = ItemRegistry::new();
    // Reparo com material: picareta de ferro gasta + barras.
    let mut pick = stack(&reg, ITEM_IRON_PICKAXE, 1);
    pick.durability = Some(50);
    let mut anvil = AnvilState {
        left: Some(pick),
        right: Some(stack(&reg, ITEM_IRON_INGOT, 4)),
        rename: String::new(),
    };
    let preview = anvil.preview(&reg).expect("reparo válido");
    // 25% de 250 = 62 por barra; faltam 200 -> 4 barras, custo 4.
    assert_eq!(preview.right_consumed, 4);
    assert_eq!(preview.level_cost, 4);
    assert_eq!(preview.output.durability, Some(250));
    let mut xp = Experience::new();
    xp.level = 10;
    let out = anvil.apply(&mut xp, false, &reg).expect("aplica");
    assert_eq!(out.durability, Some(250));
    assert_eq!(xp.level, 6);
    assert!(anvil.right.is_none(), "consumiu as barras");

    // Combinar iguais: durabilidade soma + bônus, encantamento igual sobe.
    let mut a = enchanted(&reg, ITEM_DIAMOND_SWORD, &[(Enchantment::Sharpness, 3)]);
    a.durability = Some(500);
    let mut b = enchanted(&reg, ITEM_DIAMOND_SWORD, &[(Enchantment::Sharpness, 3), (Enchantment::Unbreaking, 2)]);
    b.durability = Some(500);
    let anvil2 = AnvilState { left: Some(a), right: Some(b), rename: String::new() };
    let preview2 = anvil2.preview(&reg).expect("combinação válida");
    assert_eq!(preview2.output.enchants.level(Enchantment::Sharpness), 4);
    assert_eq!(preview2.output.enchants.level(Enchantment::Unbreaking), 2);
    assert!(preview2.output.durability.unwrap() > 1000, "soma + 12% de bônus");
    assert!(preview2.level_cost >= 2);

    // Renomear sozinho custa 1 e grava o nome.
    let mut anvil3 = AnvilState {
        left: Some(stack(&reg, ITEM_IRON_AXE, 1)),
        right: None,
        rename: "MACHADO DO DAVID".to_string(),
    };
    let mut xp3 = Experience::new();
    xp3.level = 3;
    let named = anvil3.apply(&mut xp3, false, &reg).expect("renomeia");
    assert_eq!(named.name.unwrap().as_str(), "MACHADO DO DAVID");
    assert_eq!(xp3.level, 2);

    // Caro demais (>39) recusa no survival.
    let mut rich_a = stack(&reg, ITEM_DIAMOND_SWORD, 1);
    rich_a.enchants.set(Enchantment::Sharpness, 5);
    rich_a.enchants.set(Enchantment::Unbreaking, 3);
    let mut rich_b = rich_a;
    rich_b.enchants.set(Enchantment::Efficiency, 5);
    let mut anvil4 = AnvilState {
        left: Some(rich_a),
        right: Some(rich_b),
        rename: "X".to_string(),
    };
    if let Some(p) = anvil4.preview(&reg) {
        if p.level_cost > 39 {
            let mut xp4 = Experience::new();
            xp4.level = 100;
            assert!(anvil4.apply(&mut xp4, false, &reg).is_none());
            assert_eq!(xp4.level, 100, "não cobrou");
        }
    }

    // Desgaste: roll baixo degrada, no último estágio quebra.
    let mut world = flat_world();
    let pos = IVec3::new(8, 41, 8);
    world.set_block(pos, ANVIL);
    assert!(!wear_anvil(&mut world, pos, 0.5), "roll alto não desgasta");
    assert_eq!(world.get_block(pos), ANVIL);
    assert!(!wear_anvil(&mut world, pos, 0.0));
    assert_eq!(world.get_block(pos).0, ANVIL.0 + 1);
    assert!(!wear_anvil(&mut world, pos, 0.0));
    assert!(wear_anvil(&mut world, pos, 0.0), "terceiro desgaste quebra");
    assert_eq!(world.get_block(pos), AIR);
}

#[test]
fn receitas_da_cadeia_e_preparo() {
    let cane = Some(ITEM_SUGAR_CANE);
    assert_eq!(recipe_output(&[cane, cane, cane], 3, 1), Some((ITEM_PAPER, 3)));
    assert_eq!(recipe_output(&[cane], 1, 1), Some((ITEM_SUGAR, 1)));
    let paper = Some(ITEM_PAPER);
    assert_eq!(
        recipe_output(&[paper, paper, paper, Some(ITEM_LEATHER)], 2, 2),
        Some((ITEM_BOOK, 1))
    );
    let p = Some(ITEM_PLANKS);
    let bk = Some(ITEM_BOOK);
    assert_eq!(
        recipe_output(&[p, p, p, bk, bk, bk, p, p, p], 3, 3),
        Some((ITEM_BOOKSHELF, 1))
    );
    let d = Some(ITEM_DIAMOND);
    let o = Some(ITEM_OBSIDIAN);
    assert_eq!(
        recipe_output(&[None, bk, None, d, o, d, o, o, o], 3, 3),
        Some((ITEM_ENCHANTING_TABLE, 1))
    );
    let i = Some(ITEM_IRON_INGOT);
    assert_eq!(
        recipe_output(&[i, i, i, i, i, i, i, i, i], 3, 3),
        Some((ITEM_IRON_BLOCK, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_IRON_BLOCK)], 1, 1),
        Some((ITEM_IRON_INGOT, 9))
    );
    let ib = Some(ITEM_IRON_BLOCK);
    assert_eq!(
        recipe_output(&[ib, ib, ib, None, i, None, i, i, i], 3, 3),
        Some((ITEM_ANVIL, 1))
    );
    assert_eq!(
        recipe_output(&[i, None, i, None, i, None], 3, 2),
        Some((ITEM_BUCKET, 1))
    );
    let s = Some(ITEM_STICK);
    assert_eq!(
        recipe_output(&[d, d, d, None, s, None, None, s, None], 3, 3),
        Some((ITEM_DIAMOND_PICKAXE, 1))
    );
    assert_eq!(
        recipe_output(&[i, None, i, i, i, i, i, i, i], 3, 3),
        Some((ITEM_IRON_CHESTPLATE, 1))
    );
}

fn run_fluids(world: &mut World, fluids: &mut FluidSystem, seconds: f32) {
    let steps = (seconds / 0.05) as usize;
    for _ in 0..steps {
        fluids.tick(world, 0.05);
    }
}

#[test]
fn fluido_espalha_seca_e_respeita_orcamento() {
    let mut world = flat_world();
    let mut fluids = FluidSystem::new();
    let source = IVec3::new(8, 41, 8);
    world.set_block(source, WATER);
    fluids.notify(source);
    run_fluids(&mut world, &mut fluids, 5.0);
    // Espalhou para os lados com níveis crescentes e para no 7.
    let near = fluid_info(world.get_block(IVec3::new(9, 41, 8))).expect("água ao lado");
    assert_eq!(near, (FluidKind::Water, 1, false));
    assert!(is_water(world.get_block(IVec3::new(15, 41, 8))), "chegou ao nível 7");
    assert!(!is_water(world.get_block(IVec3::new(16, 41, 8))), "não passa do 7");
    // Cai pela borda: fonte suspensa vira caindo embaixo.
    let high = IVec3::new(8, 45, 20);
    world.set_block(high, WATER);
    fluids.notify(high);
    run_fluids(&mut world, &mut fluids, 3.0);
    assert!(is_water(world.get_block(IVec3::new(8, 41, 20))), "água caiu até o chão");
    // Tirar a fonte seca o rastro (sem simulação infinita).
    world.set_block(source, AIR);
    fluids.notify(source);
    run_fluids(&mut world, &mut fluids, 8.0);
    assert!(!is_water(world.get_block(IVec3::new(9, 41, 8))), "secou sem fonte");
    assert!(!is_water(world.get_block(IVec3::new(13, 41, 8))), "secou longe também");

    // Água infinita: duas fontes com um vão viram fonte no meio.
    let mut world2 = flat_world();
    let mut fluids2 = FluidSystem::new();
    world2.set_block(IVec3::new(8, 41, 8), WATER);
    world2.set_block(IVec3::new(10, 41, 8), WATER);
    fluids2.notify(IVec3::new(8, 41, 8));
    fluids2.notify(IVec3::new(10, 41, 8));
    run_fluids(&mut world2, &mut fluids2, 3.0);
    assert_eq!(world2.get_block(IVec3::new(9, 41, 8)), WATER, "meio virou fonte");

    // Lava: mais lenta e só até o nível 3.
    let mut world3 = flat_world();
    let mut fluids3 = FluidSystem::new();
    let lava = IVec3::new(8, 41, 8);
    world3.set_block(lava, LAVA);
    fluids3.notify(lava);
    run_fluids(&mut world3, &mut fluids3, 0.5);
    assert!(!is_water(world3.get_block(IVec3::new(11, 41, 8))));
    run_fluids(&mut world3, &mut fluids3, 15.0);
    assert_eq!(
        fluid_info(world3.get_block(IVec3::new(11, 41, 8))),
        Some((FluidKind::Lava, 3, false))
    );
    assert_eq!(fluid_info(world3.get_block(IVec3::new(12, 41, 8))), None, "lava para no 3");
}

#[test]
fn agua_lava_geram_obsidiana_pedra_e_pedregulho() {
    // Fonte de lava + água ao lado = obsidiana.
    let mut world = flat_world();
    let mut fluids = FluidSystem::new();
    world.set_block(IVec3::new(8, 41, 8), LAVA);
    world.set_block(IVec3::new(9, 41, 8), WATER);
    fluids.notify(IVec3::new(8, 41, 8));
    run_fluids(&mut world, &mut fluids, 1.0);
    assert_eq!(world.get_block(IVec3::new(8, 41, 8)), OBSIDIAN);

    // Lava correndo + água de lado = pedregulho.
    let mut world2 = flat_world();
    let mut fluids2 = FluidSystem::new();
    let flowing = jogo_voxel::block::fluid_block(FluidKind::Lava, 2, false);
    world2.set_block(IVec3::new(8, 41, 8), flowing);
    world2.set_block(IVec3::new(9, 41, 8), WATER);
    fluids2.notify(IVec3::new(8, 41, 8));
    run_fluids(&mut world2, &mut fluids2, 1.0);
    assert_eq!(world2.get_block(IVec3::new(8, 41, 8)), COBBLESTONE);

    // Água por cima de lava correndo = pedra.
    let mut world3 = flat_world();
    let mut fluids3 = FluidSystem::new();
    world3.set_block(IVec3::new(8, 41, 8), flowing);
    world3.set_block(IVec3::new(8, 42, 8), WATER);
    fluids3.notify(IVec3::new(8, 41, 8));
    run_fluids(&mut world3, &mut fluids3, 1.0);
    assert_eq!(world3.get_block(IVec3::new(8, 41, 8)), STONE);
}

#[test]
fn balde_pega_fonte_e_coloca_fonte() {
    let mut world = flat_world();
    let pos = IVec3::new(8, 41, 8);
    world.set_block(pos, WATER);
    assert_eq!(fill_bucket(&mut world, pos), Some(ITEM_WATER_BUCKET));
    assert_eq!(world.get_block(pos), AIR, "fonte foi consumida");
    assert_eq!(empty_bucket(&mut world, pos, ITEM_WATER_BUCKET), Some(ITEM_BUCKET));
    assert_eq!(world.get_block(pos), WATER);
    // Correndo não enche; sólido não recebe.
    let flowing = jogo_voxel::block::fluid_block(FluidKind::Water, 3, false);
    world.set_block(IVec3::new(9, 41, 8), flowing);
    assert_eq!(fill_bucket(&mut world, IVec3::new(9, 41, 8)), None);
    assert_eq!(empty_bucket(&mut world, IVec3::new(8, 40, 8), ITEM_LAVA_BUCKET), None);
    // Lava também.
    world.set_block(IVec3::new(10, 41, 8), LAVA);
    assert_eq!(fill_bucket(&mut world, IVec3::new(10, 41, 8)), Some(ITEM_LAVA_BUCKET));
}

#[test]
fn nadar_subir_e_queimar_em_logica_pura() {
    let mut world = flat_world();
    // Piscina funda: água de y=41 até 46 sobre o chão.
    for y in 41..=46 {
        for x in 6..=10 {
            for z in 6..=10 {
                world.set_block(IVec3::new(x, y, z), WATER);
            }
        }
    }
    let mut player = Player::new(Vec3::new(8.5, 42.0, 8.5));
    // Sem pular, afunda devagar (não despenca).
    for _ in 0..40 {
        player.update(&world, Vec3::ZERO, false, false, 0.05);
    }
    assert!(player.in_water);
    assert!(player.vel.y > -3.0, "afunda devagar: vel.y={}", player.vel.y);
    // Segurando pulo, nada para cima.
    let y_before = player.pos.y;
    for _ in 0..20 {
        player.update(&world, Vec3::ZERO, true, false, 0.05);
    }
    assert!(player.pos.y > y_before + 1.0, "nadou para cima");
    assert!(player.vel.y > 0.0, "ainda subindo: vel.y={}", player.vel.y);

    // Lava queima, fogo continua fora dela, água apaga.
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    let applied = state.tick_environment(0.5, false, false, true, &reg);
    assert!(applied >= 4.0, "lava tirou {applied}");
    assert!(state.fire_timer > 0.0);
    let health = state.health;
    state.tick_environment(1.0, false, false, false, &reg);
    assert!(state.health < health, "fogo continua queimando fora da lava");
    state.tick_environment(0.1, true, false, false, &reg);
    assert_eq!(state.fire_timer, 0.0, "água apaga");
    // Cabeça submersa gasta ar e afoga.
    let mut diver = SurvivalState::new();
    for _ in 0..16 {
        diver.tick_environment(1.0, true, true, false, &reg);
    }
    assert!(diver.health < 20.0, "afogou sem ar");
}

#[test]
fn cana_planta_com_agua_ao_lado() {
    let mut world = flat_world();
    world.set_block(IVec3::new(8, 41, 8), SAND);
    world.set_block(IVec3::new(9, 41, 8), WATER);
    let pos = IVec3::new(8, 42, 8);
    assert!(can_plant_cane(&world, pos));
    world.set_block(pos, SUGAR_CANE);
    assert!(cane_supported(&world, pos));
    // Sem água ao lado do apoio, não planta.
    world.set_block(IVec3::new(20, 41, 8), SAND);
    assert!(!can_plant_cane(&world, IVec3::new(20, 42, 8)));
    // Tirar a água derruba o apoio.
    world.set_block(IVec3::new(9, 41, 8), AIR);
    assert!(!cane_supported(&world, pos));
}

#[test]
fn hud_mesa_e_bigorna_hit_test() {
    let layout = enchant_layout(16.0 / 9.0);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(enchant_hit_test(&layout, center(layout.item)), Some(EnchantHit::Item));
    assert_eq!(enchant_hit_test(&layout, center(layout.lapis)), Some(EnchantHit::Lapis));
    assert_eq!(
        enchant_hit_test(&layout, center(layout.options[1])),
        Some(EnchantHit::Option(1))
    );
    assert_eq!(
        enchant_hit_test(&layout, center(layout.inventory[0])),
        Some(EnchantHit::Inventory(0))
    );
    let anvil = anvil_layout(16.0 / 9.0);
    assert_eq!(anvil_hit_test(&anvil, center(anvil.left)), Some(AnvilHit::Left));
    assert_eq!(anvil_hit_test(&anvil, center(anvil.right)), Some(AnvilHit::Right));
    assert_eq!(anvil_hit_test(&anvil, center(anvil.output)), Some(AnvilHit::Output));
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
fn save_v5_encantamentos_armadura_e_migracao_v4() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    world.set_block(IVec3::new(8, 41, 8), ENCHANTING_TABLE);
    world.set_block(IVec3::new(10, 41, 8), ANVIL);
    world.set_block(IVec3::new(12, 41, 8), OBSIDIAN);

    let mut survival = SurvivalState::new();
    let mut pick = enchanted(
        &reg,
        ITEM_DIAMOND_PICKAXE,
        &[(Enchantment::Efficiency, 4), (Enchantment::Fortune, 3)],
    );
    pick.name = jogo_voxel::item::ItemName::new("QUEBRA TUDO");
    pick.durability = Some(1234);
    survival.inventory.slots[0] = Some(pick);
    survival.armor[1] = Some(enchanted(
        &reg,
        ITEM_IRON_CHESTPLATE,
        &[(Enchantment::Protection, 3)],
    ));
    survival.enchant_seed = 0xDEAD_BEEF;
    survival.fire_timer = 2.5;
    survival.experience.level = 33;

    let mut chest = ChestState::new();
    chest.slots[0] = Some(enchanted(&reg, ITEM_IRON_SWORD, &[(Enchantment::Sharpness, 2)]));
    let mut chests = HashMap::new();
    chests.insert(IVec3::new(14, 41, 8), chest);
    let mut enchanting = HashMap::new();
    enchanting.insert(
        IVec3::new(8, 41, 8),
        EnchantingState {
            item: Some(stack(&reg, ITEM_IRON_AXE, 1)),
            lapis: Some(stack(&reg, ITEM_LAPIS, 5)),
        },
    );
    let mut anvils = HashMap::new();
    anvils.insert(
        IVec3::new(10, 41, 8),
        AnvilState {
            left: Some(stack(&reg, ITEM_IRON_PICKAXE, 1)),
            right: None,
            rename: "NOME TESTE".to_string(),
        },
    );
    let player = PlayerSave::new(
        Vec3::new(8.5, 41.0, 10.5),
        0.0,
        0.0,
        Vec3::new(8.5, 41.0, 8.5),
        survival,
    );
    let furnaces = HashMap::new();
    let buttons = HashMap::new();
    let bytes = game_to_bytes_extras(
        &world,
        Some(&player),
        &SaveExtras {
            furnaces: &furnaces,
            chests: &chests,
            button_timers: &buttons,
            enchanting: &enchanting,
            anvils: &anvils,
            tech: None,
            village: None, endgame: None,
        structures: None, brewing: None, wither: None, beacons: None,
        },
    );
    let loaded = game_from_bytes(&bytes).expect("save v5 carrega");
    let loaded_player = loaded.player.expect("jogador");
    let loaded_pick = loaded_player.survival.inventory.slots[0].unwrap();
    assert_eq!(loaded_pick.enchants.level(Enchantment::Efficiency), 4);
    assert_eq!(loaded_pick.enchants.level(Enchantment::Fortune), 3);
    assert_eq!(loaded_pick.name.unwrap().as_str(), "QUEBRA TUDO");
    assert_eq!(loaded_pick.durability, Some(1234));
    assert_eq!(
        loaded_player.survival.armor[1].unwrap().enchants.level(Enchantment::Protection),
        3
    );
    assert_eq!(loaded_player.survival.enchant_seed, 0xDEAD_BEEF);
    assert_eq!(loaded_player.survival.fire_timer, 2.5);
    assert_eq!(loaded.world.get_block(IVec3::new(12, 41, 8)), OBSIDIAN);
    assert_eq!(
        loaded.chests[&IVec3::new(14, 41, 8)].slots[0]
            .unwrap()
            .enchants
            .level(Enchantment::Sharpness),
        2
    );
    assert_eq!(loaded.enchanting[&IVec3::new(8, 41, 8)].lapis.unwrap().count, 5);
    assert_eq!(loaded.anvils[&IVec3::new(10, 41, 8)].rename, "NOME TESTE");

    // Migração v4: slot antigo de 5 bytes, sem armadura/mesa/bigorna.
    let mut body = Vec::new();
    body.extend_from_slice(b"DVXL");
    body.extend_from_slice(&4u32.to_le_bytes());
    body.extend_from_slice(&777u64.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.push(1);
    body.push(0);
    for v in [20.0f32, 20.0, 5.0, 8.5, 41.0, 8.5, 0.0, 0.0, 8.5, 41.0, 8.5] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.push(0);
    for i in 0..36 {
        if i == 0 {
            body.extend_from_slice(&ITEM_IRON_PICKAXE.0.to_le_bytes());
            body.push(1);
            body.extend_from_slice(&200u16.to_le_bytes());
        } else {
            body.extend_from_slice(&0u16.to_le_bytes());
            body.push(0);
            body.extend_from_slice(&0xFFFFu16.to_le_bytes());
        }
    }
    for v in [12u32, 3, 300] {
        body.extend_from_slice(&v.to_le_bytes());
    }
    body.extend_from_slice(&0u32.to_le_bytes()); // fornalhas
    body.extend_from_slice(&0u32.to_le_bytes()); // baús
    body.extend_from_slice(&0u32.to_le_bytes()); // botões
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    let loaded_v4 = game_from_bytes(&body).expect("save v4 migra");
    let p4 = loaded_v4.player.expect("jogador v4");
    assert_eq!(p4.survival.experience.level, 12);
    let pick4 = p4.survival.inventory.slots[0].unwrap();
    assert_eq!(pick4.durability, Some(200));
    assert!(pick4.enchants.is_empty());
    assert!(p4.survival.armor.iter().all(|a| a.is_none()));
    assert!(loaded_v4.enchanting.is_empty() && loaded_v4.anvils.is_empty());

    // EnchantSet empacota/desempacota sem perder nível.
    let mut set = EnchantSet::new();
    set.set(Enchantment::Efficiency, 5);
    set.set(Enchantment::SilkTouch, 1);
    assert_eq!(EnchantSet::unpack(set.pack()), set);
    let _ = BlockId::AIR;
}

#[test]
fn nome_pt_br_aplicado_e_rascunho_reabrem_sem_cortar_utf8() {
    use jogo_voxel::item::ItemName;
    let text = "Guardião do Açude";
    let items = ItemRegistry::new();
    let mut item = stack(&items, ITEM_IRON_PICKAXE, 1);
    item.durability = Some(117);
    let mut anvil = AnvilState {
        left: Some(item),
        right: None,
        rename: text.to_owned(),
    };
    let mut survival = SurvivalState::new();
    survival.experience.add(7);
    let mut player = PlayerSave::new(Vec3::new(0.5, 120.0, 0.5),0.,0.,Vec3::ZERO,survival);
    let output = anvil.apply(&mut player.survival.experience, false, &items).unwrap();
    assert_eq!(output.name.unwrap().as_str(),text);
    assert_eq!(output.durability,Some(117));
    assert_eq!(player.survival.experience.level,0);
    player.survival.inventory.slots[0]=Some(output);

    let partial = format!("{}ç", "a".repeat(23));
    assert_eq!(ItemName::new(&partial).unwrap().as_str(),"a".repeat(23));
    assert_eq!(ItemName::new("  Aço\n\t Ágil 🙂  ").unwrap().as_str(),"Aço Ágil");
    let pos=IVec3::new(0,120,0);
    let other=IVec3::new(1,120,0);
    let anvils=HashMap::from([
        (pos,AnvilState { left: Some(item),right:None,rename:partial }),
        (other,AnvilState { left:Some(item),right:None,rename:"É".repeat(12) }),
    ]);
    let world=World::new(7);
    let bytes=game_to_bytes_extras(&world,Some(&player),&SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&anvils,tech:None,village:None,endgame:None,
        structures:None,brewing:None,wither:None,beacons:None,
    });
    let reopened=game_from_bytes(&bytes).unwrap();
    assert_eq!(reopened.anvils[&pos].rename,"a".repeat(23));
    assert_eq!(reopened.anvils[&other].rename,"É".repeat(12));
    let saved=reopened.player.unwrap().survival.inventory.slots[0].unwrap();
    assert_eq!(saved,output);
    assert_eq!(saved.name.unwrap().as_str(),text);
    println!("ANVIL_PT_BR_SAVE_OK item=1 drafts=2 max_bytes=24");
}
