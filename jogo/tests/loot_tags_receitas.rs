//! Integração profunda de dados vanilla (v-dados): loot tables
//! como fonte dos drops, tags recursivas e receitas/fundição
//! mescladas no runtime. Fixtures 100% sintéticas, montadas aqui
//! no formato público do datapack — nenhum dado real no repo.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use jogo_voxel::block::{BlockRegistry, DIAMOND_ORE, GLASS, GRASS, GRAVEL, LEAVES, OBSIDIAN, STONE};
use jogo_voxel::crafting::{recipes, CraftingGrid};
use jogo_voxel::enchant::Enchantment;
use jogo_voxel::furnace::{own_smelt_recipe, smelt_recipe};
use jogo_voxel::item::{
    ItemRegistry, ItemStack, ITEM_APPLE, ITEM_BLAZE_ROD, ITEM_COOKED_PORK, ITEM_DIAMOND,
    ITEM_DIAMOND_ORE, ITEM_DIAMOND_PICKAXE, ITEM_DIRT, ITEM_ENDER_PEARL, ITEM_FLINT, ITEM_GLASS,
    ITEM_GRAVEL, ITEM_IRON_PICKAXE, ITEM_RAW_PORK, ITEM_SAND, ITEM_SAPLING, ITEM_SEEDS,
    ITEM_STICK, ITEM_WOOL,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::mobs::{Mob, MobKind};
use jogo_voxel::survival::{block_drops_with, can_harvest_block, effective_tool};
use jogo_voxel::vanilla_data::{load_from_path, VanillaData};
use jogo_voxel::vanilla_loot::ChestLootKind;

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "techcraft-loot-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("criar pasta temporária");
    dir
}

fn write(path: &PathBuf, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("criar pastas da fixture");
    }
    std::fs::write(path, content).expect("escrever fixture");
}

/// Pasta sintética completa: tags + receitas + loot de bloco/mob/baú.
fn fixture(label: &str) -> (PathBuf, VanillaData) {
    let dir = temp_dir(label);
    let data = dir.join("data/minecraft");

    // Tags: recursiva (logs -> logs_that_burn), ciclo, required:false.
    write(
        &data.join("tags/item/planks.json"),
        r#"{"values":["minecraft:oak_planks","minecraft:spruce_planks","minecraft:birch_planks"]}"#,
    );
    write(
        &data.join("tags/item/logs_that_burn.json"),
        r#"{"values":["minecraft:oak_log","minecraft:spruce_log"]}"#,
    );
    write(
        &data.join("tags/item/logs.json"),
        r##"{"values":["#minecraft:logs_that_burn","minecraft:crimson_stem",{"id":"minecraft:nao_existe","required":false}]}"##,
    );
    write(
        &data.join("tags/item/ciclo_a.json"),
        r##"{"values":["#minecraft:ciclo_b","minecraft:stick"]}"##,
    );
    write(
        &data.join("tags/item/ciclo_b.json"),
        r##"{"values":["#minecraft:ciclo_a","minecraft:apple"]}"##,
    );
    write(
        &data.join("tags/block/mineable/pickaxe.json"),
        r#"{"values":["minecraft:diamond_ore","minecraft:obsidian","minecraft:stone"]}"#,
    );
    write(
        &data.join("tags/block/needs_iron_tool.json"),
        r#"{"values":["minecraft:diamond_ore"]}"#,
    );
    write(
        &data.join("tags/block/needs_diamond_tool.json"),
        r#"{"values":["minecraft:obsidian"]}"#,
    );

    // Receitas: graveto via tag (duplicada da própria), uma nova
    // (vidro a partir de areia+graveto, inventada), conflito de
    // grade (tronco -> 2 tábuas; a própria dá 4 e vence) e
    // fundição nova (areia já funde própria; grama->terra nova).
    write(
        &data.join("recipe/stick.json"),
        r###"{"type":"minecraft:crafting_shaped","pattern":["#","#"],
             "key":{"#":{"tag":"minecraft:planks"}},
             "result":{"id":"minecraft:stick","count":4}}"###,
    );
    write(
        &data.join("recipe/vidro_teste.json"),
        r###"{"type":"minecraft:crafting_shapeless",
             "ingredients":[{"item":"minecraft:sand"},{"item":"minecraft:stick"}],
             "result":{"id":"minecraft:glass","count":2}}"###,
    );
    write(
        &data.join("recipe/tabuas_conflito.json"),
        r#"{"type":"minecraft:crafting_shapeless",
            "ingredients":[{"item":"minecraft:oak_log"}],
            "result":{"id":"minecraft:oak_planks","count":2}}"#,
    );
    write(
        &data.join("recipe/terra_fundida.json"),
        r#"{"type":"minecraft:smelting","ingredient":{"item":"minecraft:grass_block"},
            "result":{"id":"minecraft:dirt"},"experience":0.1}"#,
    );

    // Loot de bloco: minério com toque suave/fortuna/explosão.
    write(
        &data.join("loot_table/blocks/diamond_ore.json"),
        r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:alternatives","children":[
              {"type":"minecraft:item","name":"minecraft:diamond_ore",
               "conditions":[{"condition":"minecraft:match_tool",
                 "predicate":{"predicates":{"minecraft:enchantments":[
                   {"enchantments":"minecraft:silk_touch","levels":{"min":1}}]}}}]},
              {"type":"minecraft:item","name":"minecraft:diamond",
               "functions":[
                 {"function":"minecraft:apply_bonus","enchantment":"minecraft:fortune",
                  "formula":"minecraft:ore_drops"},
                 {"function":"minecraft:explosion_decay"}]}
            ]}]}]}"#,
    );
    // Grama: toque suave -> grama; senão terra se sobreviver.
    write(
        &data.join("loot_table/blocks/grass_block.json"),
        r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:alternatives","children":[
              {"type":"minecraft:item","name":"minecraft:grass_block",
               "conditions":[{"condition":"minecraft:match_tool",
                 "predicate":{"predicates":{"minecraft:enchantments":[
                   {"enchantments":"minecraft:silk_touch","levels":{"min":1}}]}}}]},
              {"type":"minecraft:item","name":"minecraft:dirt",
               "conditions":[{"condition":"minecraft:survives_explosion"}]}
            ]}]}]}"#,
    );
    // Cascalho: sílex por table_bonus de fortuna, senão cascalho.
    write(
        &data.join("loot_table/blocks/gravel.json"),
        r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:alternatives","children":[
              {"type":"minecraft:item","name":"minecraft:flint",
               "conditions":[{"condition":"minecraft:table_bonus",
                 "enchantment":"minecraft:fortune",
                 "chances":[0.1,0.14,0.25,1.0]}]},
              {"type":"minecraft:item","name":"minecraft:gravel"}
            ]}]}]}"#,
    );
    // Folhas: tesoura/toque -> folhas; senão muda/maçã por chance.
    write(
        &data.join("loot_table/blocks/oak_leaves.json"),
        r#"{"type":"minecraft:block","pools":[
            {"rolls":1,"entries":[
              {"type":"minecraft:item","name":"minecraft:oak_leaves",
               "conditions":[{"condition":"minecraft:match_tool",
                 "predicate":{"items":"minecraft:shears"}}]}]},
            {"rolls":1,"entries":[
              {"type":"minecraft:item","name":"minecraft:oak_sapling",
               "conditions":[{"condition":"minecraft:random_chance","chance":0.05}]}]},
            {"rolls":1,"entries":[
              {"type":"minecraft:item","name":"minecraft:apple",
               "conditions":[{"condition":"minecraft:random_chance","chance":0.005}]}]}
          ]}"#,
    );
    // Vidro: só toque suave (sem ele, nada — nem fallback).
    write(
        &data.join("loot_table/blocks/glass.json"),
        r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:glass",
             "conditions":[{"condition":"minecraft:match_tool",
               "predicate":{"predicates":{"minecraft:enchantments":[
                 {"enchantments":"minecraft:silk_touch","levels":{"min":1}}]}}}]}]}]}"#,
    );
    // Pedra: item sem equivalente derruba a tabela inteira.
    write(
        &data.join("loot_table/blocks/stone.json"),
        r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:item_que_nao_temos"}]}]}"#,
    );

    // Loot de mob: porco (smelt se pegando fogo), blaze (só morto
    // pelo jogador), enderman (0-1), ovelha (preservada).
    write(
        &data.join("loot_table/entities/pig.json"),
        r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:porkchop",
             "functions":[
               {"function":"minecraft:set_count",
                "count":{"type":"minecraft:uniform","min":1,"max":3}},
               {"function":"minecraft:furnace_smelt",
                "conditions":[{"condition":"minecraft:entity_properties",
                  "entity":"this","predicate":{"flags":{"is_on_fire":true}}}]}]}]}]}"#,
    );
    write(
        &data.join("loot_table/entities/blaze.json"),
        r#"{"type":"minecraft:entity","pools":[
            {"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"}],
             "entries":[{"type":"minecraft:item","name":"minecraft:blaze_rod",
               "functions":[{"function":"minecraft:set_count",
                 "count":{"type":"minecraft:uniform","min":0,"max":1}}]}]}]}"#,
    );
    write(
        &data.join("loot_table/entities/enderman.json"),
        r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:ender_pearl",
             "functions":[{"function":"minecraft:set_count",
               "count":{"type":"minecraft:uniform","min":0,"max":1}}]}]}]}"#,
    );
    write(
        &data.join("loot_table/entities/sheep.json"),
        r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:mutton"}]}]}"#,
    );

    // Baú: tabela que converte (maçã/pão ponderados) e uma que não.
    write(
        &data.join("loot_table/chests/desert_pyramid.json"),
        r#"{"type":"minecraft:chest","pools":[{"rolls":2,"entries":[
            {"type":"minecraft:item","name":"minecraft:apple","weight":3},
            {"type":"minecraft:item","name":"minecraft:bread","weight":1,
             "functions":[{"function":"minecraft:set_count","count":2}]}]}]}"#,
    );
    write(
        &data.join("loot_table/chests/end_city_treasure.json"),
        r#"{"type":"minecraft:chest","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:saddle"}]}]}"#,
    );

    write(
        &data.join("loot_table/chests/shipwreck_treasure.json"),
        r#"{"type":"minecraft:chest","pools":[{"rolls":1,"entries":[
            {"type":"minecraft:item","name":"minecraft:tc_unknown_fixture_item"}]}]}"#,
    );

    let loaded = load_from_path(&dir).expect("carregar fixture completa");
    (dir, loaded)
}

fn held(item: jogo_voxel::item::ItemId, registry: &ItemRegistry) -> ItemStack {
    ItemStack::new(registry, item, 1)
}

fn held_enchanted(
    item: jogo_voxel::item::ItemId,
    registry: &ItemRegistry,
    enchant: Enchantment,
    level: u8,
) -> ItemStack {
    let mut stack = ItemStack::new(registry, item, 1);
    stack.enchants.set(enchant, level);
    stack
}

#[test]
fn loot_bloco_toque_suave_fortuna_e_explosao() {
    let (dir, data) = fixture("bloco");
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let def = *blocks.get(DIAMOND_ORE);
    assert!(data.block_loot(DIAMOND_ORE).is_some());

    // Toque suave: o minério em si, exatamente 1.
    let silk = held_enchanted(ITEM_IRON_PICKAXE, &items, Enchantment::SilkTouch, 1);
    let drops = block_drops_with(
        Some(&data), DIAMOND_ORE, &def, IVec3::new(1, 2, 3), Some(silk), &items, None, true,
    );
    assert_eq!(drops.len(), 1);
    assert_eq!((drops[0].item, drops[0].count), (ITEM_DIAMOND_ORE, 1));

    // Sem fortuna: 1 diamante. Com fortuna III: 1..4, às vezes >1.
    let plain = held(ITEM_IRON_PICKAXE, &items);
    let drops = block_drops_with(
        Some(&data), DIAMOND_ORE, &def, IVec3::new(1, 2, 3), Some(plain), &items, None, true,
    );
    assert_eq!((drops[0].item, drops[0].count), (ITEM_DIAMOND, 1));
    let fortune = held_enchanted(ITEM_IRON_PICKAXE, &items, Enchantment::Fortune, 3);
    let mut saw_bonus = false;
    for x in 0..60 {
        let drops = block_drops_with(
            Some(&data), DIAMOND_ORE, &def, IVec3::new(x, 2, 3), Some(fortune), &items, None,
            true,
        );
        assert_eq!(drops.len(), 1);
        assert!((1..=4).contains(&drops[0].count), "fortuna III: {}", drops[0].count);
        saw_bonus |= drops[0].count > 1;
    }
    assert!(saw_bonus, "fortuna III tem de multiplicar às vezes");

    // Sem ferramenta que colhe: nada (nem pela tabela vanilla).
    let drops = block_drops_with(
        Some(&data), DIAMOND_ORE, &def, IVec3::new(1, 2, 3), None, &items, None, true,
    );
    assert!(drops.is_empty());

    // Explosão: explosion_decay derruba parte; sem arquivo, nada.
    let mut survived = 0;
    for x in 0..60 {
        let drops = block_drops_with(
            Some(&data), DIAMOND_ORE, &def, IVec3::new(x, 2, 3), None, &items, Some(3.0),
            false,
        );
        survived += drops.iter().map(|s| s.count as usize).sum::<usize>();
    }
    assert!(survived > 0 && survived < 60, "decay 1/3: {survived}/60");
    let drops = block_drops_with(
        None, DIAMOND_ORE, &def, IVec3::new(1, 2, 3), None, &items, Some(3.0), false,
    );
    assert!(drops.is_empty(), "sem arquivo explosão não dropa, como antes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loot_bloco_casos_conhecidos_e_fallback_inteiro() {
    let (dir, data) = fixture("casos");
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();

    // Grama sem toque: terra (não grama, sem sementes extras).
    let def = *blocks.get(GRASS);
    let drops = block_drops_with(
        Some(&data), GRASS, &def, IVec3::new(0, 0, 0), None, &items, None, true,
    );
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].item, ITEM_DIRT);

    // Cascalho fortuna III: sílex sempre (chance 1.0 da tabela).
    let def = *blocks.get(GRAVEL);
    let fortune = held_enchanted(ITEM_IRON_PICKAXE, &items, Enchantment::Fortune, 3);
    for x in 0..20 {
        let drops = block_drops_with(
            Some(&data), GRAVEL, &def, IVec3::new(x, 0, 0), Some(fortune), &items, None, true,
        );
        assert_eq!(drops[0].item, ITEM_FLINT);
    }
    // Sem fortuna: maioria cascalho.
    let mut flint = 0;
    for x in 0..100 {
        let drops = block_drops_with(
            Some(&data), GRAVEL, &def, IVec3::new(x, 0, 0), None, &items, None, true,
        );
        assert!(matches!(drops[0].item, ITEM_FLINT | ITEM_GRAVEL));
        flint += usize::from(drops[0].item == ITEM_FLINT);
    }
    assert!(flint < 40, "sílex ~10%: {flint}/100");

    // Vidro sem toque suave: nada (tabela converteu; sem fallback).
    let def = *blocks.get(GLASS);
    let drops = block_drops_with(
        Some(&data), GLASS, &def, IVec3::new(0, 0, 0), None, &items, None, true,
    );
    assert!(drops.is_empty());
    let silk = held_enchanted(ITEM_IRON_PICKAXE, &items, Enchantment::SilkTouch, 1);
    let drops = block_drops_with(
        Some(&data), GLASS, &def, IVec3::new(0, 0, 0), Some(silk), &items, None, true,
    );
    assert_eq!(drops[0].item, ITEM_GLASS);

    // Pedra: tabela com item sem equivalente -> fallback próprio
    // inteiro (pedregulho), contado no bake.
    assert!(data.block_loot(STONE).is_none());
    assert!(data.loot.blocks_fallback > 0);
    assert!(
        data.loot.fallback_reasons.iter().any(|r| r.contains("stone")),
        "motivo registrado: {:?}",
        data.loot.fallback_reasons
    );
    let def = *blocks.get(STONE);
    let pick = held(ITEM_IRON_PICKAXE, &items);
    let drops = block_drops_with(
        Some(&data), STONE, &def, IVec3::new(0, 0, 0), Some(pick), &items, None, true,
    );
    assert_eq!(drops.len(), 1, "fallback próprio da pedra");

    // Folhas: sem tesoura não dropa folha; muda/maçã são raras e
    // não duplicam com os extras próprios.
    let def = *blocks.get(LEAVES);
    let mut saplings = 0;
    for x in 0..200 {
        let drops = block_drops_with(
            Some(&data), LEAVES, &def, IVec3::new(x, 0, 0), None, &items, None, true,
        );
        for stack in &drops {
            assert!(matches!(stack.item, ITEM_SAPLING | ITEM_APPLE));
            saplings += usize::from(stack.item == ITEM_SAPLING);
        }
    }
    assert!(saplings > 0 && saplings < 40, "muda ~5%: {saplings}/200");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn loot_mob_contexto_e_excecao_ovelha() {
    let (dir, data) = fixture("mob");
    let items = ItemRegistry::new();

    // Porco: 1-3 cru; pegando fogo, assado (furnace_smelt).
    let mut pig = Mob::new(MobKind::Pig, jogo_voxel::math::Vec3::ZERO, 42);
    let (stacks, _xp) = pig.death_loot_with(Some(&data), &items, true);
    assert_eq!(stacks.len(), 1);
    assert_eq!(stacks[0].item, ITEM_RAW_PORK);
    assert!((1..=3).contains(&stacks[0].count));
    let mut pig = Mob::new(MobKind::Pig, jogo_voxel::math::Vec3::ZERO, 42);
    pig.burn_timer = 0.5;
    let (stacks, _) = pig.death_loot_with(Some(&data), &items, true);
    assert_eq!(stacks[0].item, ITEM_COOKED_PORK);

    // Blaze: só morto pelo jogador, 0-1 vara (não garantida).
    let mut rods = 0;
    for seed in 0..40u64 {
        let mut blaze = Mob::new(MobKind::Blaze, jogo_voxel::math::Vec3::ZERO, seed | 1);
        let (stacks, _) = blaze.death_loot_with(Some(&data), &items, false);
        assert!(stacks.is_empty(), "blaze sem jogador não dropa vara");
        let mut blaze = Mob::new(MobKind::Blaze, jogo_voxel::math::Vec3::ZERO, seed | 1);
        let (stacks, _) = blaze.death_loot_with(Some(&data), &items, true);
        rods += stacks.iter().filter(|s| s.item == ITEM_BLAZE_ROD).count();
    }
    assert!(rods > 0 && rods < 40, "vara 0-1: {rods}/40");

    // Enderman: pérola 0-1 (deixa de ser garantida com arquivo).
    let mut pearls = 0;
    for seed in 0..40u64 {
        let mut mob = Mob::new(MobKind::Enderman, jogo_voxel::math::Vec3::ZERO, seed | 1);
        let (stacks, _) = mob.death_loot_with(Some(&data), &items, true);
        pearls += stacks.iter().filter(|s| s.item == ITEM_ENDER_PEARL).count();
    }
    assert!(pearls > 0 && pearls < 40, "pérola 0-1: {pearls}/40");
    // Sem arquivo: garantida, como antes.
    let mut mob = Mob::new(MobKind::Enderman, jogo_voxel::math::Vec3::ZERO, 7);
    let (stacks, _) = mob.death_loot_with(None, &items, true);
    assert!(stacks.iter().any(|s| s.item == ITEM_ENDER_PEARL));

    // Ovelha: tabela converte mas é preservada (lã sem tosquia).
    assert!(data.mob_loot(MobKind::Sheep).is_none());
    let mut sheep = Mob::new(MobKind::Sheep, jogo_voxel::math::Vec3::ZERO, 7);
    let (stacks, _) = sheep.death_loot_with(Some(&data), &items, true);
    assert!(stacks.iter().any(|s| s.item == ITEM_WOOL), "lã preservada");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tags_recursivas_ciclo_e_ferramenta_certa() {
    let (dir, data) = fixture("tags");
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();

    // Recursiva: logs contém tronco via logs_that_burn.
    assert!(data.tag_contains_item("logs", jogo_voxel::item::ITEM_LOG));
    assert!(data.tag_contains_item("planks", jogo_voxel::item::ITEM_PLANKS));
    // Ciclo cortado sem travar, membros dos dois lados presentes.
    assert!(data.tag_contains_item("ciclo_a", ITEM_STICK));
    assert!(data.tag_contains_item("ciclo_a", ITEM_APPLE));
    assert!(data.tags.cycles_cut > 0);
    // required:false ausente tolerado; tag de bloco resolve.
    assert!(data.tag_contains_block("mineable/pickaxe", DIAMOND_ORE));

    // Ferramenta certa pelas tags: obsidiana exige diamante,
    // minério de diamante exige ferro; sem afrouxar o próprio.
    let def = *blocks.get(OBSIDIAN);
    let iron = held(ITEM_IRON_PICKAXE, &items);
    let diamond = held(ITEM_DIAMOND_PICKAXE, &items);
    assert!(!can_harvest_block(Some(&data), OBSIDIAN, &def, Some(iron), &items));
    assert!(can_harvest_block(Some(&data), OBSIDIAN, &def, Some(diamond), &items));
    let (_kind, tier) = effective_tool(Some(&data), DIAMOND_ORE, blocks.get(DIAMOND_ORE));
    assert!(tier >= 3, "needs_iron_tool: tier {tier}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn receitas_mescladas_sem_duplicar_nem_perder_propria() {
    let (dir, data) = fixture("receitas");
    let own = recipes();
    let merged = data.merged_recipes();

    // Nova vanilla entra (areia+graveto -> 2 vidros).
    assert_eq!(data.recipes_merged_added, 1);
    // Graveto via tag = duplicada da própria; tábuas x2 = conflito.
    assert_eq!(data.recipes_merged_duplicates, 1);
    assert_eq!(data.recipes_merged_conflicts, 1);
    assert_eq!(merged.len(), own.len() + 1);

    // Grade da receita nova casa; grade do conflito dá 4 (própria).
    let items = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    grid.cells[0] = Some(ItemStack::new(&items, ITEM_SAND, 1));
    grid.cells[1] = Some(ItemStack::new(&items, ITEM_STICK, 1));
    let matched = grid.preview(&merged, &items).expect("receita vanilla nova casa");
    assert_eq!((matched.item, matched.count), (ITEM_GLASS, 2));

    let mut grid = CraftingGrid::new(3, 3);
    grid.cells[0] = Some(ItemStack::new(&items, jogo_voxel::item::ITEM_LOG, 1));
    let matched = grid.preview(&merged, &items).expect("tábuas casam");
    assert_eq!(matched.count, 4, "própria vence o conflito");

    // Tech/cinética/digital próprias continuam na lista mesclada.
    for recipe in &own {
        assert!(
            merged.iter().any(|r| r.name == recipe.name && r.output == recipe.output),
            "receita própria perdida: {}",
            recipe.name
        );
    }

    // Fundição: nova entra, própria intacta.
    assert_eq!(data.smelting_merged_added, 1);
    let smelt = data.merged_smelt_recipe(jogo_voxel::item::ITEM_GRASS).expect("fundição nova");
    assert_eq!(smelt.output, ITEM_DIRT);
    assert!(own_smelt_recipe(ITEM_SAND).is_some());
    assert_eq!(
        data.merged_smelt_recipe(ITEM_SAND).map(|r| r.output),
        own_smelt_recipe(ITEM_SAND).map(|r| r.output)
    );
    // Runtime sem arquivo (global dos testes): só a própria.
    assert!(smelt_recipe(ITEM_SAND).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bau_vanilla_quando_converte_fallback_quando_nao() {
    let (dir, data) = fixture("bau");
    let items = ItemRegistry::new();
    let loot = data
        .chest_loot_roll(ChestLootKind::DesertTemple, 123, &items)
        .expect("baú do templo converteu");
    assert!(!loot.is_empty());
    assert!(loot.iter().all(|s| matches!(s.item, ITEM_APPLE | jogo_voxel::item::ITEM_BREAD)));
    let saddle = data.chest_loot_roll(ChestLootKind::OuterIsland, 123, &items)
        .expect("sela já tem equivalente");
    assert_eq!(saddle, vec![ItemStack::new(&items, jogo_voxel::item::ITEM_SADDLE, 1)]);
    // Um item realmente desconhecido deve preservar a tabela de fallback.
    assert!(data.chest_loot_roll(ChestLootKind::ShipwreckTreasure, 123, &items).is_none());
    assert_eq!(data.loot.chests_converted, 2);
    assert!(data.loot.chests_fallback >= 1);
    // Sementes não entram pelo baú sintético (sanidade do fixture).
    assert!(!loot.iter().any(|s| s.item == ITEM_SEEDS));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sem_arquivo_tudo_proprio() {
    // Fallback completo: drops próprios conhecidos intactos.
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let def = *blocks.get(GRASS);
    let drops = block_drops_with(None, GRASS, &def, IVec3::new(0, 0, 0), None, &items, None, true);
    assert!(drops.iter().any(|s| s.item == ITEM_DIRT));
    let def = *blocks.get(GLASS);
    let drops = block_drops_with(None, GLASS, &def, IVec3::new(0, 0, 0), None, &items, None, true);
    assert!(drops.is_empty(), "vidro próprio sem toque não dropa");
}
