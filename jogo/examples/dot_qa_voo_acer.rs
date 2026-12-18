//! Writes only an empty, signed-by-content disposable benchmark world.
use jogo_voxel::{
    perf::flight_trace::{pose, SEED, WORLD},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    updater::sha256_hex,
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let root = PathBuf::from(arguments.next().ok_or("informe uma pasta nova")?);
    if arguments.next().is_some() {
        return Err("informe só uma pasta".into());
    }
    std::fs::create_dir(&root)?;
    let entry = create_world_entry(&root.join("mundos"), WORLD, SEED, GameMode::Creative.name())?;
    assert_eq!(entry.slug, "qa-voo-bonito");
    let start = pose(0);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(
        start.position,
        start.yaw,
        start.pitch,
        start.position,
        state,
    );
    save_game(
        &World::new(SEED),
        &player,
        &HashMap::new(),
        &entry.save_path,
    )?;
    let reopened = load_game(&entry.save_path)?;
    assert_eq!(reopened.base_seed, SEED);
    assert_eq!(reopened.player, Some(player));
    assert_eq!(reopened.world.chunk_count(), 0);
    let hash = sha256_hex(&std::fs::read(&entry.save_path)?);
    std::fs::write(root.join("qa-voo.sha256"), &hash)?;
    println!("Mundo QA fechado e reaberto: {} {hash}", entry.slug);
    Ok(())
}
