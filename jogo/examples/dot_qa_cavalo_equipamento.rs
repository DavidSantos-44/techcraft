//! Validates and writes a disposable, already-tamed horse in a new folder.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    generation::generate_chunk,
    horse::{HorseArmor, HorseEquipmentSlot, HorseFleet, HorseRecord},
    item::{ItemRegistry, ItemStack, ITEM_DIAMOND_HORSE_ARMOR, ITEM_GOLDEN_HORSE_ARMOR},
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("informe uma pasta nova")?);
    if args.next().is_some() {
        return Err("informe apenas uma pasta nova".into());
    }
    std::fs::create_dir(&root)?;
    let seed = 7;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 1..15 {
        for z in 1..15 {
            world.set_block_quiet(IVec3::new(x, 140, z), STONE);
            for y in 141..147 {
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    world.relight_positions(&[chunk]);
    let horse = HorseRecord {
        id: 1,
        pos: Vec3::new(8.5, 141.0, 8.5),
        yaw: 0.0,
        temper: 100,
        tamed: true,
        saddled: true,
        health: 30.0,
        armor: Some(HorseArmor::Gold),
    };
    let registry = ItemRegistry::new();
    let mut state = SurvivalState::new();
    let diamond = ItemStack::new(&registry, ITEM_DIAMOND_HORSE_ARMOR, 1);
    state.inventory.slots[1] = Some(diamond);
    let pos = Vec3::new(8.5, 141.0, 11.25);
    let player = PlayerSave::new(pos, 0.0, -0.24, pos, state);
    assert!(world.set_horse_records(&[horse]));
    let entry = create_world_entry(
        &root.join("mundos"),
        "QA Equipamento do Cavalo",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.player, Some(player));
    let mut fleet = HorseFleet::new(seed);
    assert!(fleet.restore(back.world.horse_records()));
    assert_eq!(fleet.records(), &[horse]);
    let aim = jogo_voxel::physics::Player::new(pos).eye();
    let mut model = jogo_voxel::physics::Player::new(pos);
    model.pitch = -0.24;
    assert_eq!(
        fleet.target(&back.world, aim, model.look_dir(), 4.0),
        Some(1)
    );
    let mut cursor = Some(diamond);
    assert!(fleet.exchange_equipment(1, HorseEquipmentSlot::Armor, &mut cursor, &registry));
    assert_eq!(
        cursor,
        Some(ItemStack::new(&registry, ITEM_GOLDEN_HORSE_ARMOR, 1))
    );
    assert_eq!(fleet.records()[0].armor, Some(HorseArmor::Diamond));
    println!("Bancada: cavalo domado, sela e armadura de ouro; diamante na mochila. Alvo e troca verificados no save.");
    Ok(())
}
