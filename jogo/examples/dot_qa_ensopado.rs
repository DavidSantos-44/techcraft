//! Cozinha e câmara escura construídas só para esta prévia.
use jogo_voxel::{
    block::{AIR, CRAFTING_TABLE, STONE}, chunk::ChunkPos,
    crafting::{recipes, CraftingGrid}, farming::can_plant_small_mushroom,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BOWL, ITEM_BROWN_MUSHROOM, ITEM_MUSHROOM_STEW, ITEM_PLANKS, ITEM_RED_MUSHROOM, ITEM_STICK},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_ensopado <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 2..=13 { for x in 2..=13 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=150 {
            let wall = (2..=8).contains(&x) && (2..=10).contains(&z)
                && y <= 144 && (y == 144 || x == 2 || x == 8 || z == 2 || (z == 10 && x != 5));
            world.set_block_quiet(IVec3::new(x, y, z), if wall { STONE } else { AIR });
        }
    } }
    world.set_block_quiet(IVec3::new(10, 141, 10), CRAFTING_TABLE);
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.hunger = 7.0;
    player.saturation = 0.0;
    player.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_BROWN_MUSHROOM, 2));
    player.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_RED_MUSHROOM, 2));
    player.inventory.slots[2] = Some(ItemStack::new(&reg, ITEM_PLANKS, 3));
    let start = Vec3::new(7.5, 141.0, 12.2);
    let entry = create_world_entry(&out.join("mundos"), "QA ensopado e cogumelos", seed, GameMode::Survival.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, -0.25, start, player), &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    let mut player = back.player.ok_or("sem jogador")?.survival;
    let dark = IVec3::new(5, 141, 4);
    let bright = IVec3::new(11, 141, 4);
    assert!(can_plant_small_mushroom(&back.world, dark), "câmara escura");
    assert!(!can_plant_small_mushroom(&back.world, bright), "solo exposto à luz");
    let all = recipes();
    let mut grid = CraftingGrid::new(3, 3);
    for slot in [0, 2, 4] {
        grid.cells[slot] = Some(ItemStack::new(&reg, ITEM_PLANKS, 1));
    }
    let bowls = grid.craft_once_with_remainders(&all, &reg).ok_or("receita da tigela")?.output;
    assert_eq!((bowls.item, bowls.count), (ITEM_BOWL, 4));
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(ItemStack::new(&reg, ITEM_BOWL, 1));
    grid.cells[1] = Some(ItemStack::new(&reg, ITEM_BROWN_MUSHROOM, 1));
    grid.cells[3] = Some(ItemStack::new(&reg, ITEM_RED_MUSHROOM, 1));
    let stew = grid.craft_once_with_remainders(&all, &reg).ok_or("receita do ensopado")?.output;
    assert_eq!((stew.item, stew.count), (ITEM_MUSHROOM_STEW, 1));
    for slot in &mut player.inventory.slots { *slot = Some(ItemStack::new(&reg, ITEM_STICK, 64)); }
    player.inventory.slots[0] = Some(stew);
    assert!(player.eat_selected(&reg));
    assert_eq!(player.hunger, 13.0);
    assert_eq!(player.inventory.slots[0].unwrap(), ItemStack::new(&reg, ITEM_BOWL, 1));
    assert!(player.inventory.slots.iter().all(Option::is_some));
    println!("QA ensopado: escuro aceitou e sol rejeitou; 3 tábuas→4 tigelas; fome 7→13 e tigela voltou com 36/36 slots ocupados.");
    Ok(())
}
