//! Disposable creative gallery for the articulated family.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("Informe uma pasta nova")?);
    std::fs::create_dir(&root)?;
    let seed = 20261225;
    let mut w = World::new(seed);
    let cp = ChunkPos::new(0, 0);
    w.generate_area(cp, 1);
    for x in -8..25 {
        for z in -10..25 {
            for y in 140..151 {
                w.set_block_quiet(IVec3::new(x, y, z), if y == 140 { STONE } else { AIR });
            }
        }
    }
    {
        let mut state = SurvivalState::new();
        let (name, pos) = {
            state.mode = GameMode::Creative;
            ("Astra Marcha", Vec3::new(8., 141., 14.))
        };
        let chunks: Vec<_> = (-1..=1)
            .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, z)))
            .collect();
        w.relight_positions(&chunks);
        let entry = create_world_entry(&root.join("mundos"), name, seed, state.mode.name())?;
        let player = PlayerSave::new(pos, 0., -0.08, pos, state);
        save_game(&w, &player, &HashMap::new(), &entry.save_path)?;
        let got = load_game(&entry.save_path)?;
        assert_eq!(got.player, Some(player));
        println!("{}", entry.slug);
    }
    Ok(())
}
