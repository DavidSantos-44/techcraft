//! Isolated preview saves with cave spiders. No new world flags.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    item::ITEM_IRON_INGOT,
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW, ITEM_IRON_SWORD},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    save::VillageSave,
    save::{load_game, save_game_extras, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    village::VillageState,
    world::World,
};
use std::collections::HashMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root =
        std::path::PathBuf::from(std::env::args_os().nth(1).ok_or("Informe uma pasta nova")?);
    std::fs::create_dir(&root)?;
    let seed = 20261215;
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
    for x in 0..17 {
        for y in 105..110 {
            world.set_block_quiet(IVec3::new(x, y, -2), STONE);
        }
    }
    world.relight_positions(&chunks);
    let items = ItemRegistry::new();
    let village = VillageState::default();
    for (name, count) in [("Astra Trama", 1), ("Trama Campo", 10)] {
        let mode = if count == 1 {
            GameMode::Survival
        } else {
            GameMode::Creative
        };
        let mobs: Vec<_> = (0..count)
            .map(|i| {
                let pos = Vec3::new(
                    if count == 1 {
                        8.
                    } else {
                        2. + 3. * (i % 5) as f32
                    },
                    105.,
                    5. - 4. * (i / 5) as f32,
                );
                let mut m = Mob::new(MobKind::CaveSpider, pos, 8600 + i);
                m.id = 8600 + i;

                m.yaw = std::f32::consts::PI;
                m
            })
            .collect();
        assert!(world.set_qa_cave_spiders(&mobs));
        let mut state = SurvivalState::new();
        state.mode = mode;
        for (i, (item, n)) in [
            (ITEM_IRON_INGOT, 32),
            (ITEM_IRON_SWORD, 1),
            (ITEM_BOW, 1),
            (ITEM_ARROW, 32),
        ]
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
            village: Some(VillageSave {
                state: &village,
                mobs: &[],
            }),
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        save_game_extras(&world, &player, &extra, &entry.save_path)?;
        let loaded = load_game(&entry.save_path)?;
        assert_eq!(loaded.world.qa_cave_spider_count(), mobs.len());
        assert_eq!(loaded.player.unwrap().pos, pos);
        println!("{} v{}", entry.slug, loaded.versao);
    }
    Ok(())
}
