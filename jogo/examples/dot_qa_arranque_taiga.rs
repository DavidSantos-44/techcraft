use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::SPRUCE_LOG,
    chunk::ChunkPos,
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast_selection,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("use dot_qa_arranque_taiga <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 0;
    let trunk = IVec3::new(-90, 139, -2301);
    let cp = ChunkPos::from_world(trunk.x, trunk.z);
    let mut world = World::new(seed);
    world.generate_area(cp, 1);
    let start = Vec3::new(-89.5, 139., -2298.5);
    let target = Vec3::new(
        trunk.x as f32 + 0.5,
        trunk.y as f32 + 0.5,
        trunk.z as f32 + 0.5,
    );
    let look = (target - Player::new(start).eye()).normalized();
    let yaw = (-look.x).atan2(-look.z);
    let pitch = look.y.asin();
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA inicio de pinheiro na taiga",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(
        &world,
        &PlayerSave::new(start, yaw, pitch, start, SurvivalState::new()),
        &HashMap::new(),
        &entry.save_path,
    )?;
    let mut loaded = load_game(&entry.save_path)?;
    loaded.world.generate_area(cp, 1);
    let saved = loaded.player.unwrap();
    assert_eq!(saved.survival.mode, GameMode::Survival);
    assert!(saved.survival.inventory.slots.iter().all(Option::is_none));
    let mut p = Player::new(saved.pos);
    p.yaw = saved.yaw;
    p.pitch = saved.pitch;
    let hit =
        raycast_selection(&loaded.world, p.eye(), p.look_dir(), 4.).ok_or("mira na árvore")?;
    assert_eq!((hit.block, hit.id), (trunk, SPRUCE_LOG));
    for y in 1..=2 {
        assert_eq!(
            loaded.world.get_block(trunk + IVec3::new(0, y, 0)),
            SPRUCE_LOG
        );
    }
    println!("Mundo reaberto em Sobrevivência, inventário vazio, mira real no pinheiro natural {:?}, dois troncos logo acima.",hit.block);
    Ok(())
}
