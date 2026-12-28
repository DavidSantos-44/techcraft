//! Disposable visual gallery and a separate arena with a persistent Stray.
use jogo_voxel::{
    block::{AIR, STONE},
    chunk::ChunkPos,
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("Informe uma pasta nova")?);
    std::fs::create_dir(&root)?;
    let seed = 20261215;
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
    for live in [false, true] {
        let mut state = SurvivalState::new();
        let (name, pos) = if live {
            for x in 1..16 {
                for z in 1..16 {
                    for y in 141..=146 {
                        if x == 1
                            || x == 15
                            || z == 1
                            || z == 15
                            || y == 146
                            || (z == 8 && (7..=9).contains(&x) && y < 144)
                        {
                            w.set_block_quiet(IVec3::new(x, y, z), STONE);
                        }
                    }
                }
            }
            let mut mob = Mob::new(MobKind::Stray, Vec3::new(8.5, 141., 4.5), 10601);
            mob.yaw = std::f32::consts::PI;
            assert!(w.set_qa_strays(&[mob]));
            let items = ItemRegistry::new();
            state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BOW, 1));
            state.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_ARROW, 64));
            ("Marfim Arena", Vec3::new(8.5, 141., 12.5))
        } else {
            state.mode = GameMode::Creative;
            ("Astra Marfim", Vec3::new(8., 141., 14.))
        };
        let chunks: Vec<_> = (-1..=1)
            .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, z)))
            .collect();
        w.relight_positions(&chunks);
        let entry = create_world_entry(&root.join("mundos"), name, seed, state.mode.name())?;
        let player = PlayerSave::new(pos, 0., -0.08, pos, state);
        save_game(&w, &player, &HashMap::new(), &entry.save_path)?;
        let got = load_game(&entry.save_path)?;
        assert_eq!(got.world.qa_stray_count(), live as usize);
        assert_eq!(got.player, Some(player));
        println!("{}", entry.slug);
    }
    Ok(())
}
