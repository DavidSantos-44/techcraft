//! Disposable horse lineup. The preview uses the regular save path.
use jogo_voxel::{
    block::{AIR, GRASS},
    chunk::ChunkPos,
    horse::{HorseArmor, HorseRecord},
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
    let seed = 7;
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::new(0, 0), 1);
    for x in -15..31 {
        for z in -15..31 {
            for y in 139..150 {
                world.set_block_quiet(IVec3::new(x, y, z), if y <= 140 { GRASS } else { AIR });
            }
        }
    }
    let chunks: Vec<_> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, z)))
        .collect();
    world.relight_positions(&chunks);
    let mut rows = Vec::new();
    for i in 0..11u32 {
        let equipped = i >= 7;
        let base = ((i % 5) << 12) + 7;
        let id = base + (i % 7 + 7 - base % 7) % 7 + if equipped { 7 } else { 0 };
        rows.push(HorseRecord {
            id,
            pos: if equipped {
                Vec3::new(3.5 + (i - 7) as f32 * 3., 141., -2.)
            } else {
                Vec3::new(0.5 + i as f32 * 2.5, 141., 6.)
            },
            yaw: std::f32::consts::PI,
            temper: 100,
            tamed: true,
            saddled: equipped,
            health: 30.,
            armor: if equipped {
                HorseArmor::from_code((i - 6) as u8)
            } else {
                None
            },
        });
    }
    // Visual juvenile in the preview. The base game has no horse age field.
    rows.push(HorseRecord {
        id: 0xF0A1_0001,
        pos: Vec3::new(18., 141., 6.),
        tamed: false,
        temper: 0,
        ..rows[0]
    });
    assert!(world.set_horse_records(&rows));
    let pos = Vec3::new(8., 141., 14.);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(pos, 0., -0.10, pos, state);
    let entry = create_world_entry(
        &root.join("mundos"),
        "Astra Cavalos",
        seed,
        GameMode::Creative.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.world.horse_records(), rows);
    assert_eq!(back.player, Some(player));
    println!("{} cavalos restaurados", rows.len());
    Ok(())
}
