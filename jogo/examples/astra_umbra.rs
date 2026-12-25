//! Generates only the disposable stage. The three actors are transient.
use jogo_voxel::{
    block::{AIR, OAK_FENCE, STONE},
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
    let seed = 430032;
    let mut world = World::new(seed);
    let cp = ChunkPos::from_world(8, 8);
    world.insert_chunk(generate_chunk(seed, cp));
    for z in 0..16 {
        for x in 0..16 {
            for h in 148..160 {
                let railing = h == 150
                    && (x == 0
                        || z == 0
                        || x == 15
                        || z == 15
                        || ((10..=14).contains(&x) && (z == 7 || z == 3))
                        || ((x == 10 || x == 14) && (3..=7).contains(&z)));
                world.set_block_quiet(
                    IVec3::new(x, h, z),
                    if h < 150 {
                        STONE
                    } else if railing {
                        OAK_FENCE
                    } else {
                        AIR
                    },
                );
            }
        }
    }
    world.relight_positions(&[cp]);
    let pos = Vec3::new(8., 150., 12.);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    let player = PlayerSave::new(pos, 0., -0.06, pos, state);
    let e = create_world_entry(
        &folder.join("mundos"),
        "Astra Umbra",
        seed,
        GameMode::Survival.name(),
    )?;
    assert_eq!(e.slug, "astra-umbra");
    save_game(&world, &player, &Default::default(), &e.save_path)?;
    let loaded = load_game(&e.save_path)?;
    assert_eq!(loaded.player.unwrap().pos, pos);
    println!("{} v{}", e.save_path.display(), loaded.versao);
    Ok(())
}
