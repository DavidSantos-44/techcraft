use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, GLOWSTONE, STONE, STONE_SLAB_BOTTOM, WATER},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{fall_damage, GameMode, SurvivalState},
    world::World,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("use dot_qa_queda_agua <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = ChunkPos::new(0, 0);
    for (name, wet, expected) in [
        ("QA 1 - queda com borda de agua", true, 20.),
        ("QA 2 - queda seca de controle", false, 8.),
    ] {
        let mut world = World::new(seed);
        world.insert_chunk(generate_chunk(seed, cp));
        let floor = (6..=11)
            .flat_map(|x| (6..=10).map(move |z| (x, z)))
            .map(|(x, z)| world.surface_height(x, z))
            .max()
            .unwrap()
            + 3;
        for z in 6..=10 {
            for x in 6..=11 {
                for dy in 0..=18 {
                    let id = match dy {
                        0 => STONE,
                        1..=17 if z == 7 && (x == 8 || x == 9) => STONE,
                        15 if z == 9 && (x == 8 || x == 9) => STONE,
                        1 if x == 8 && z == 8 => {
                            if wet {
                                WATER
                            } else {
                                AIR
                            }
                        }
                        1 if x == 9 && z == 8 => STONE_SLAB_BOTTOM,
                        1 if (x - 8i32).abs() + (z - 8i32).abs() == 1 => STONE,
                        1 if x == 10 && z == 8 => GLOWSTONE,
                        _ => AIR,
                    };
                    world.set_block_quiet(IVec3::new(x, floor + dy, z), id);
                }
            }
        }
        world.relight_positions(&[cp]);
        // Xa = 9,19: o centro e os olhos ficam fora da água. Somente
        // uma borda da caixa cruza x=9 ao cair na laje junto da fonte.
        let start = Vec3::new(9.19, (floor + 16) as f32, 9.55);
        let respawn = Vec3::new(10.5, (floor + 2) as f32, 8.5);
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        save_game(
            &world,
            &PlayerSave::new(start, 0., -0.4, respawn, SurvivalState::new()),
            &HashMap::new(),
            &entry.save_path,
        )?;
        let reopened = load_game(&entry.save_path)?;
        for dt in [0.05, 1. / 60., 1. / 165.] {
            let saved = reopened.player.as_ref().unwrap();
            let mut p = Player::new(saved.pos);
            let mut s = saved.survival.clone();
            let mut peak = p.pos.y;
            for _ in 0..360 {
                p.update(&reopened.world, Vec3::new(0.0, 0.0, -1.0), false, false, dt);
                if p.water_cushions_fall(&reopened.world, peak - p.pos.y) {
                    peak = p.pos.y;
                }
                if p.on_ground && p.pos.y < (floor + 15) as f32 {
                    let amount = fall_damage(peak - p.pos.y);
                    if amount > 0. {
                        s.damage(amount);
                    }
                    break;
                }
                peak = if p.on_ground {
                    p.pos.y
                } else {
                    peak.max(p.pos.y)
                };
            }
            assert!(
                p.on_ground && p.pos.y >= floor as f32 + 1.0 && p.pos.y <= floor as f32 + 1.5,
                "{name}: {:?}",
                p.pos
            );
            assert!(!p.head_in_water);
            assert!(
                (s.health - expected).abs() <= if wet { 0.0 } else { 1.0 },
                "{name}: {:?} com vida {}",
                p.pos,
                s.health
            );
            println!(
                "{name}: {:.0} Hz, pouso Y={:.1}, olhos secos, {:.0}/20 HP.",
                1. / dt,
                p.pos.y,
                s.health
            );
        }
    }
    Ok(())
}
