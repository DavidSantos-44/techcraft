//! Isolated preview saves with a real boss. No new world flags.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    cidade_ancestral::guardiao::Guardiao,
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW, ITEM_IRON_SWORD},
    math::{IVec3, Vec3},
    save::{load_game, save_game_extras, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::collections::HashMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root =
        std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("Informe uma pasta nova")?);
    std::fs::create_dir(&root)?;
    let seed = 430111;
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::new(0, 0), 1);
    for x in -9..26 {
        for z in -10..26 {
            for y in 103..126 {
                world.set_block_quiet(IVec3::new(x, y, z), if y <= 104 { STONE } else { AIR });
            }
        }
    }
    let chunks: Vec<_> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, z)))
        .collect();
    world.relight_positions(&chunks);
    let items = ItemRegistry::new();
    for (name, mode) in [
        ("Astra Eco", GameMode::Creative),
        ("Eco Combate", GameMode::Survival),
    ] {
        let mut boss = Guardiao::nascer(&world, IVec3::new(6, 105, 5)).unwrap();
        boss.yaw = std::f32::consts::PI;
        if mode == GameMode::Survival {
            boss.emergindo = 0;
            boss.espera = 45;
            boss.irritar(1, Vec3::new(8., 105., 13.), 100);
        }
        world.cidade.guardiao = Some(boss);
        let mut state = SurvivalState::new();
        state.mode = mode;
        for (i, (item, n)) in [(ITEM_IRON_SWORD, 1), (ITEM_BOW, 1), (ITEM_ARROW, 32)]
            .into_iter()
            .enumerate()
        {
            state.inventory.slots[i] = Some(ItemStack::new(&items, item, n));
        }
        let pos = Vec3::new(8., 105., 13.);
        let player = PlayerSave::new(pos, 0., -0.05, pos, state);
        let entry = create_world_entry(&root.join("mundos"), name, seed, mode.name())?;
        let extra = SaveExtras {
            furnaces: &HashMap::new(),
            chests: &HashMap::new(),
            button_timers: &HashMap::new(),
            enchanting: &HashMap::new(),
            anvils: &HashMap::new(),
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        save_game_extras(&world, &player, &extra, &entry.save_path)?;
        let loaded = load_game(&entry.save_path)?;
        assert_eq!(loaded.world.cidade.guardiao, world.cidade.guardiao);
        assert_eq!(loaded.player.unwrap().pos, pos);
        println!("{} v{}", entry.slug, loaded.versao);
    }
    Ok(())
}
