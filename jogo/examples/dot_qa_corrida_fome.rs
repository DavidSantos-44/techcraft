use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, GLOWSTONE, SANDSTONE, STONE},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("use dot_qa_corrida_fome <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let mut w = World::new(seed);
    let chunks: Vec<_> = (0..=5).map(|x| ChunkPos::new(x, 0)).collect();
    for &cp in &chunks {
        w.insert_chunk(generate_chunk(seed, cp));
    }
    let floor = (4..=83)
        .flat_map(|x| (6..=10).map(move |z| (x, z)))
        .map(|(x, z)| w.surface_height(x, z))
        .max()
        .unwrap()
        + 3;
    for z in 6..=10 {
        for x in 4..=83 {
            for y in floor..=floor + 5 {
                let id = if y == floor {
                    match x {
                        48 => GLOWSTONE,
                        64..=68 => SANDSTONE,
                        _ => STONE,
                    }
                } else if z == 6 || z == 10 || x == 4 || x == 83 {
                    if y <= floor + 3 {
                        STONE
                    } else {
                        AIR
                    }
                } else {
                    AIR
                };
                w.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    w.relight_positions(&chunks);
    let start = Vec3::new(8.5, (floor + 1) as f32, 8.5);
    for (name, jump) in [
        ("QA 1 - corrida no chao", false),
        ("QA 2 - corrida com pulos", true),
    ] {
        let mut s = SurvivalState::new();
        s.hunger = 7.;
        s.saturation = 0.;
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        save_game(
            &w,
            &PlayerSave::new(start, -std::f32::consts::FRAC_PI_2, -0.12, start, s),
            &HashMap::new(),
            &entry.save_path,
        )?;
        let loaded = load_game(&entry.save_path)?;
        let saved = loaded.player.ok_or("sem jogador salvo")?;
        let mut p = Player::new(saved.pos);
        let mut s = saved.survival;
        let dt = 1. / 60.;
        p.update(&loaded.world, Vec3::ZERO, false, false, dt);
        assert!(p.on_ground);
        let mut jumps = 0;
        for _ in 0..1500 {
            p.sprinting = s.can_sprint();
            let before = p.pos;
            let launched =
                p.update_with_jump_event(&loaded.world, Vec3::new(1., 0., 0.), jump, false, dt);
            jumps += u32::from(launched);
            s.record_land_movement((p.pos - before).x.abs(), p.sprinting, p.on_ground, launched);
            s.tick(dt);
            if !s.can_sprint() {
                break;
            }
        }
        assert_eq!((s.hunger, s.saturation, s.health), (6., 0., 20.));
        if jump {
            assert!(
                (64.0..=69.0).contains(&p.pos.x),
                "{:?}, {jumps} pulos",
                p.pos
            );
        } else {
            assert!((48.0..=49.0).contains(&p.pos.x));
        }
        let tired = (s.hunger, s.exhaustion);
        p.sprinting = false;
        for _ in 0..240 {
            let launched = p.update_with_jump_event(&loaded.world, Vec3::ZERO, false, false, dt);
            s.record_land_movement(0., p.sprinting, p.on_ground, launched);
            s.tick(dt);
        }
        assert_eq!((s.hunger, s.exhaustion), tired);
        println!(
            "{name}: perdeu um ponto após {:.2}m (X {:.2}), {jumps} pulos, descanso sem gasto.",
            p.pos.x - start.x,
            p.pos.x
        );
    }
    Ok(())
}
