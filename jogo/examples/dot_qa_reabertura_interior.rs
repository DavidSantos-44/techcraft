use jogo_voxel::{
    block::{is_water, AIR, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("informe uma pasta nova")?);
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let base = out.join("mundos");
    let c = ChunkPos::new(0, 0);
    // Mesmo seed/estrutura nas duas: eixo leste, faixa elevada,
    // torre de observação seca ao lado.
    for (name, remove) in [("QA Recuo interior", true), ("QA Agua alimentada", false)] {
        let mut w = World::new(17);
        let mut chunk = Chunk::new(c);
        for x in 0..16 {
            for z in 6..=12 {
                chunk.set(x, 155, z, STONE);
                if z == 7 || z == 9 || x == 0 || x == 15 {
                    chunk.set(x, 156, z, STONE);
                }
            }
        }
        w.insert_chunk(chunk);
        let original_source = IVec3::new(3, 156, 8);
        let mut f = FluidSystem::new();
        w.set_block(original_source, WATER);
        f.notify(original_source);
        for _ in 0..70 {
            f.tick(&mut w, 0.05);
        }
        if remove {
            w.set_block(original_source, AIR);
            f.notify(original_source);
        }
        let feet = Vec3::new(4.5, 157.0, 9.5);
        let mut survival = SurvivalState::new();
        survival.mode = GameMode::Creative;
        let player = PlayerSave::new(feet, -std::f32::consts::FRAC_PI_4, -0.46, feet, survival);
        let entry = create_world_entry(&base, name, 17, GameMode::Creative.name())?;
        save_game(&w, &player, &HashMap::new(), &entry.save_path)?;
        let mut re = load_game(&entry.save_path)?.world;
        let mut rep = FluidSystem::new();
        assert!(rep.notify_reopened_chunk_interior(&re, c));
        let wet = |w: &World| {
            (1..15)
                .filter(|&x| is_water(w.get_block(IVec3::new(x, 156, 8))))
                .count()
        };
        let before = wet(&re);
        for _ in 0..160 {
            rep.tick(&mut re, 0.05);
            rep.process_light_units_for_mesh(&mut re, Some(c), 2);
        }
        let after = wet(&re);
        if remove {
            assert_eq!(after, 0);
        } else {
            assert_eq!(after, before);
        }
        println!(
            "{name}: {before}->{after} células molhadas após reabrir. Seed 17 · X4,5 Y93 Z9,5"
        );
    }
    Ok(())
}
