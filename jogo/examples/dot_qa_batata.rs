//! Horta sintética com fornalha; não abre saves do jogador.
use jogo_voxel::{
    block::{crop_stage, AIR, FARMLAND, FURNACE, GRASS, POTATO_0, WATER},
    chunk::ChunkPos,
    farming::{apply_bone_meal, plant_crop, FarmRng},
    furnace::{FurnaceState, COOK_SECS},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BAKED_POTATO, ITEM_BONE_MEAL, ITEM_COAL, ITEM_POTATO},
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{block_drops, GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_batata <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 4..=13 { for x in 3..=12 {
        world.set_block_quiet(IVec3::new(x, 140, z), GRASS);
        for y in 141..=144 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    for x in 5..=8 { world.set_block_quiet(IVec3::new(x, 140, 8), FARMLAND); }
    world.set_block_quiet(IVec3::new(9, 140, 8), WATER);
    world.set_block_quiet(IVec3::new(9, 141, 9), FURNACE);
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.hunger = 7.0;
    player.saturation = 0.0;
    player.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_POTATO, 2));
    player.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_BONE_MEAL, 8));
    player.inventory.slots[2] = Some(ItemStack::new(&reg, ITEM_COAL, 1));
    let start = Vec3::new(7.5, 141.0, 11.5);
    let entry = create_world_entry(&out.join("mundos"), "QA batata e fornalha", seed, GameMode::Survival.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, -0.34, start, player), &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    let mut player = back.player.ok_or("sem jogador no save")?.survival;
    let mut world = back.world;
    let target = IVec3::new(7, 141, 8);
    assert!(plant_crop(&mut world, target, ITEM_POTATO));
    assert_eq!(world.get_block(target), POTATO_0);
    assert!(!plant_crop(&mut world, IVec3::new(7, 141, 11), ITEM_POTATO));
    let mut rng = FarmRng::new(seed);
    let mut used = 0;
    while crop_stage(world.get_block(target)).is_some_and(|(_, stage)| stage < 3) {
        used += 1;
        assert!(used <= 3);
        assert!(apply_bone_meal(&mut world, target, &mut rng).consumes());
    }
    assert_eq!(crop_stage(world.get_block(target)), Some((POTATO_0, 3)));
    assert!(!apply_bone_meal(&mut world, target, &mut rng).consumes());
    let crop = world.get_block(target);
    let drops = block_drops(crop, world.registry.get(crop), target, None, &reg, None, true);
    let count: u16 = drops.iter().filter(|s| s.item == ITEM_POTATO).map(|s| u16::from(s.count)).sum();
    assert!(count >= 2);
    world.set_block_quiet(target, AIR);
    assert!(plant_crop(&mut world, target, ITEM_POTATO));
    let mut furnace = FurnaceState::new();
    furnace.input = Some(ItemStack::new(&reg, ITEM_POTATO, 1));
    furnace.fuel = Some(ItemStack::new(&reg, ITEM_COAL, 1));
    for _ in 0..(COOK_SECS * 20.0) as u32+2 { furnace.tick(0.05, &reg); }
    let baked = furnace.output.ok_or("batata não assou")?;
    assert_eq!((baked.item, baked.count), (ITEM_BAKED_POTATO, 1));
    player.inventory.slots[0] = Some(baked);
    assert!(player.eat_selected(&reg));
    assert_eq!(player.hunger, 12.0);
    println!("QA batata: {used} adubações, {count} batatas colhidas, replantou, assou 1 e fome 7→12.");
    Ok(())
}
