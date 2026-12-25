//! Galeria descartável. Os manequins existem apenas no renderizador.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder =
        std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("Informe uma pasta nova")?);
    std::fs::create_dir(&folder)?;
    let seed = 430077;
    let mut world = World::new(seed);
    let mut chunks = Vec::new();
    for z in [-32, -16, 0] {
        for x in [-16, 0, 16] {
            let cp = ChunkPos::from_world(x, z);
            world.insert_chunk(generate_chunk(seed, cp));
            chunks.push(cp);
        }
    }
    for x in -6..23 {
        for z in -27..16 {
            for h in 148..160 {
                world.set_block_quiet(IVec3::new(x, h, z), if h < 150 { STONE } else { AIR });
            }
        }
    }
    world.relight_positions(&chunks);
    let pos = Vec3::new(8., 150., 12.);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(pos, 0., -0.06, pos, state);
    let e = create_world_entry(
        &folder.join("mundos"),
        "Astra Linho",
        seed,
        GameMode::Creative.name(),
    )?;
    assert_eq!(e.slug, "astra-linho");
    save_game(&world, &player, &Default::default(), &e.save_path)?;
    let loaded = load_game(&e.save_path)?;
    assert_eq!(loaded.player.unwrap().pos, pos);
    println!("{} v{}", e.save_path.display(), loaded.versao);
    Ok(())
}
