//! Canteiro original para plantio, colheita, receita e teste de fome.
use jogo_voxel::{
    block::{AIR, BEETROOT_0, CRAFTING_TABLE, FARMLAND, STONE, WATER},
    chunk::ChunkPos, crafting::{recipes, CraftingGrid}, farming::{crop_drops, plant_crop},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BEETROOT, ITEM_BEETROOT_SEEDS, ITEM_BEETROOT_SOUP, ITEM_BONE_MEAL, ITEM_BOWL},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_beterraba <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 3..13 {
        for z in 4..13 {
            world.set_block_quiet(IVec3::new(x, 140, z), STONE);
            for y in 141..=146 { world.set_block_quiet(IVec3::new(x,y,z), AIR); }
        }
    }
    for x in 6..=11 {
        world.set_block_quiet(IVec3::new(x,140,8), FARMLAND);
        world.set_block_quiet(IVec3::new(x,141,8), jogo_voxel::block::crop_block(BEETROOT_0, 3));
    }
    world.set_block_quiet(IVec3::new(8,140,9), WATER);
    world.set_block_quiet(IVec3::new(6,140,7), FARMLAND);
    world.set_block_quiet(IVec3::new(7,141,7), CRAFTING_TABLE);
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.hunger = 9.0;
    player.saturation = 0.0;
    for (slot, item, count) in [
        (0, ITEM_BEETROOT_SEEDS, 4), (1, ITEM_BONE_MEAL, 16), (2, ITEM_BOWL, 1)
    ] { player.inventory.slots[slot] = Some(ItemStack::new(&reg, item, count)); }
    let pos = Vec3::new(5.0, 141.0, 6.5);
    let player = PlayerSave::new(pos, -2.3, -0.39, pos, player);
    let entry = create_world_entry(&out.join("mundos"), "QA beterraba e sopa", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let loaded = load_game(&entry.save_path)?;
    let mut world = loaded.world;
    let mut survival = loaded.player.ok_or("save sem jogador")?.survival;
    let mut roots = 0;
    for x in 6..=11 {
        let p = IVec3::new(x,141,8);
        let id = world.get_block(p);
        let loot = crop_drops(id, p, &reg);
        roots += loot.iter().filter(|s| s.item == ITEM_BEETROOT).map(|s| s.count).sum::<u8>();
        assert!(loot.iter().any(|s| s.item == ITEM_BEETROOT_SEEDS && (1..=4).contains(&s.count)));
        world.set_block_quiet(p, AIR);
        assert!(plant_crop(&mut world, p, ITEM_BEETROOT_SEEDS));
    }
    assert_eq!(roots, 6);
    assert!(!plant_crop(&mut world, IVec3::new(5,141,7), ITEM_BEETROOT_SEEDS));
    let mut grid = CraftingGrid::new(3, 3);
    for x in [0, 1, 2, 4, 6, 8] { grid.cells[x] = Some(ItemStack::new(&reg, ITEM_BEETROOT, 1)); }
    grid.cells[7] = Some(ItemStack::new(&reg, ITEM_BOWL, 1));
    let soup = grid.craft_once(&recipes(), &reg).ok_or("sem receita de sopa")?;
    assert_eq!((soup.item, soup.count), (ITEM_BEETROOT_SOUP, 1));
    survival.inventory.set_selected(2);
    survival.inventory.slots[2] = Some(soup);
    assert!(survival.eat_selected(&reg));
    assert_eq!(survival.hunger, 15.0);
    assert_eq!(survival.inventory.slots[2].unwrap().item, ITEM_BOWL);
    assert!((survival.saturation - 7.2).abs() < 1e-5);
    println!("QA beterraba: seis plantas renderam seis raízes, replantou 6/6; sopa elevou fome de 9 para 15 e devolveu 1 tigela.");
    Ok(())
}
