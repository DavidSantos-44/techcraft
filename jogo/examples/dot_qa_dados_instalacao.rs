//! Mundo novo para conferir os dados da instalação local, sem empacotar
//! jar, idioma ou recursos. A geração não depende de ter Minecraft.
use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, CRAFTING_TABLE, STONE},
    chunk::ChunkPos,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_PLANKS, ITEM_RAW_IRON, ITEM_STICK},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let output = PathBuf::from(args.next().ok_or("informe a pasta nova")?);
    if args.next().is_some() {
        return Err("informe só a pasta nova".into());
    }
    std::fs::create_dir(&output)?;
    let seed = 20261215;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 4..13 {
        for z in 4..13 {
            world.set_block_quiet(IVec3::new(x, 151, z), STONE);
            for y in 152..=156 {
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    let table = IVec3::new(8, 152, 7);
    world.set_block_quiet(table, CRAFTING_TABLE);
    world.relight_chunk(chunk);

    let mut state = SurvivalState::new();
    let items = ItemRegistry::new();
    for (slot, id, n) in [(0, ITEM_PLANKS, 8), (1, ITEM_STICK, 4), (2, ITEM_RAW_IRON, 3)] {
        state.inventory.slots[slot] = Some(ItemStack::new(&items, id, n));
    }
    let feet = Vec3::new(8.5, 152.0, 10.0);
    let mut camera = Player::new(feet);
    camera.pitch = -0.39;
    let player = PlayerSave::new(feet, camera.yaw, camera.pitch, feet, state);
    let dir = output.join("mundos");
    let entry = create_world_entry(&dir, "QA Dados do Minecraft", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let reopened = load_game(&entry.save_path)?;
    assert_eq!(reopened.player, Some(player));
    assert_eq!(raycast(&reopened.world, camera.eye(), camera.look_dir(), 5.0).unwrap().block, table);
    assert_eq!(list_worlds(&dir).into_iter().map(|w| w.name).collect::<Vec<_>>(), ["QA Dados do Minecraft"]);
    println!("QA Dados do Minecraft: bancada na mira e três recursos reabertos; nenhum arquivo Minecraft na cena.");
    Ok(())
}
