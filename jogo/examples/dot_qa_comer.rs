//! Cenário descartável de fome e consumo segurado.
use jogo_voxel::{
    block::{AIR, STONE}, chunk::ChunkPos, eating::EatingUse,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BOWL, ITEM_BREAD, ITEM_MUSHROOM_STEW, ITEM_STICK},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_comer <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 5..=11 { for x in 5..=11 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=145 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.hunger = 7.0;
    player.saturation = 0.0;
    player.inventory.slots.fill(Some(ItemStack::new(&reg, ITEM_STICK, 64)));
    player.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_BREAD, 2));
    player.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_MUSHROOM_STEW, 1));
    let start = Vec3::new(8.5, 141.0, 8.5);
    let entry = create_world_entry(&out.join("mundos"), "QA comer segurando", seed, GameMode::Survival.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, 0.0, start, player), &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    let mut player = back.player.ok_or("sem jogador")?.survival;
    let mut eating = EatingUse::default();
    assert!(eating.begin(&player, &reg));
    for _ in 0..10 { assert!(eating.advance(0.05, true, &mut player, &reg).is_none()); }
    assert!(eating.advance(0.05, false, &mut player, &reg).is_none());
    assert_eq!((player.hunger, player.inventory.slots[0].unwrap().count), (7.0, 2));
    assert!(eating.begin(&player, &reg));
    for _ in 0..31 { assert!(eating.advance(0.05, true, &mut player, &reg).is_none()); }
    assert_eq!(player.hunger, 7.0);
    let eaten = eating.advance(0.05, true, &mut player, &reg).ok_or("não comeu no tick 32")?;
    assert_eq!(eaten.item, ITEM_BREAD);
    assert_eq!((player.hunger, player.inventory.slots[0].unwrap().count), (12.0, 1));
    assert!(eating.advance(0.05, true, &mut player, &reg).is_none());
    player.inventory.set_selected(1);
    assert!(eating.begin(&player, &reg));
    for _ in 0..31 { assert!(eating.advance(0.05, true, &mut player, &reg).is_none()); }
    assert!(eating.advance(0.05, true, &mut player, &reg).is_some());
    assert_eq!(player.hunger, 18.0);
    assert_eq!(player.inventory.slots[1], Some(ItemStack::new(&reg, ITEM_BOWL, 1)));
    assert!(player.inventory.slots.iter().all(Option::is_some));
    println!("QA comer: soltura no tick 10 preservou a comida; consumo só no tick 32; fome 7→12→18 e tigela preservada.");
    Ok(())
}
