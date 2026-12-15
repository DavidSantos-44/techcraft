//! Fornalha de teste e save descartável; sem acesso a partida pessoal.
use jogo_voxel::{
    block::{AIR, FURNACE, STONE}, chunk::ChunkPos,
    furnace::{FurnaceState, COOK_SECS}, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BAKED_POTATO, ITEM_BUCKET, ITEM_LAVA_BUCKET, ITEM_POTATO},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_forno_lava <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 4..=11 { for x in 4..=11 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=145 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    let pos = IVec3::new(8, 141, 7);
    world.set_block_quiet(pos, FURNACE);
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_POTATO, 4));
    state.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_LAVA_BUCKET, 1));
    let start = Vec3::new(8.5, 141.0, 10.0);
    let player = PlayerSave::new(start, 0.0, -0.24, start, state);
    let entry = create_world_entry(&out.join("mundos"), "QA fornalha com lava", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let mut furnace = FurnaceState::new();
    furnace.fuel = Some(ItemStack::new(&reg, ITEM_LAVA_BUCKET, 1));
    assert_eq!(furnace.tick(COOK_SECS, &reg), 0);
    assert_eq!(furnace.fuel.unwrap().item, ITEM_LAVA_BUCKET);
    furnace.input = Some(ItemStack::new(&reg, ITEM_POTATO, 64));
    assert_eq!(furnace.tick(COOK_SECS / 2.0, &reg), 0);
    assert_eq!(furnace.fuel, Some(ItemStack::new(&reg, ITEM_BUCKET, 1)));
    let partial = out.join("fornalha-qa.sav");
    save_game(&world, &player, &HashMap::from([(pos, furnace)]), &partial)?;
    let mut back = load_game(&partial)?;
    let furnace = back.furnaces.get_mut(&pos).ok_or("a fornalha não reabriu")?;
    assert_eq!(furnace.fuel.unwrap().item, ITEM_BUCKET);
    assert_eq!(furnace.tick(COOK_SECS * 63.5, &reg), 64);
    let first = furnace.output.take().unwrap();
    assert_eq!((first.item, first.count), (ITEM_BAKED_POTATO, 64));
    furnace.input = Some(ItemStack::new(&reg, ITEM_POTATO, 37));
    assert_eq!(furnace.tick(COOK_SECS * 37.0, &reg), 36);
    let last = furnace.output.unwrap();
    assert_eq!((last.item, last.count), (ITEM_BAKED_POTATO, 36));
    assert_eq!(furnace.input.unwrap().count, 1);
    assert_eq!(furnace.fuel.unwrap().item, ITEM_BUCKET);
    assert_eq!(furnace.burn_remaining, 0.0);
    println!("QA fornalha: sem entrada não gastou; após reabrir preservou o balde vazio; 1 carga assou 64+36, a 101ª ficou crua.");
    Ok(())
}
