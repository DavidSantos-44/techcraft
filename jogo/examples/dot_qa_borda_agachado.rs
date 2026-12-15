use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{stairs_block, AIR, STONE, STONE_SLAB_BOTTOM},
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
            .ok_or("use dot_qa_borda_agachado <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = ChunkPos::new(0, 0);
    let mut w = World::new(seed);
    w.insert_chunk(generate_chunk(seed, cp));
    let floor = (3..=12)
        .flat_map(|x| (3..=13).map(move |z| (x, z)))
        .map(|(x, z)| w.surface_height(x, z))
        .max()
        .unwrap()
        + 2;
    let height = floor + 14;
    for z in 3..=13 {
        for x in 3..=12 {
            for y in floor..=height + 2 {
                let id = if y == floor || (y == height && z == 8 && (5..=10).contains(&x)) {
                    STONE
                } else if y == height && x == 8 && z == 9 {
                    stairs_block(true, 0)
                } else if y == height && x == 8 && (10..=11).contains(&z) {
                    STONE_SLAB_BOTTOM
                } else {
                    AIR
                };
                w.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    w.relight_positions(&[cp]);
    let start = Vec3::new(8.5, height as f32 + 1., 8.5);
    let spawn = Vec3::new(10.5, (floor + 1) as f32, 8.5);
    for (name, yaw, north) in [
        ("QA 1 - borda seca com Control", 0., true),
        (
            "QA 2 - descer laje com Control",
            std::f32::consts::PI,
            false,
        ),
    ] {
        let mut survival = SurvivalState::new();
        survival.hunger = 14.;
        survival.saturation = 0.;
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        save_game(
            &w,
            &PlayerSave::new(start, yaw, -0.4, spawn, survival),
            &HashMap::new(),
            &entry.save_path,
        )?;
        let loaded = load_game(&entry.save_path)?;
        let saved = loaded.player.unwrap();
        let mut p = Player::new(saved.pos);
        p.yaw = saved.yaw;
        p.pitch = saved.pitch;
        p.update(&loaded.world, Vec3::ZERO, false, false, 1. / 60.);
        assert!(p.on_ground);
        let wish = Vec3::new(0., 0., if north { -1. } else { 1. });
        p.sneaking = true;
        for _ in 0..240 {
            p.update(&loaded.world, wish, false, true, 1. / 60.);
        }
        assert!(p.on_ground);
        if north {
            assert_eq!(p.pos.y, start.y);
            assert!((7.7..=7.8).contains(&p.pos.z));
            println!(
                "{name}: quatro segundos segurando, na borda {:?}, dano zero.",
                p.pos
            );
            p.sneaking = false;
            let mut survival = saved.survival;
            for _ in 0..120 {
                p.update(&loaded.world, wish, false, false, 1. / 60.);
                if p.on_ground && p.pos.y < start.y {
                    survival.damage(fall_damage(start.y - p.pos.y));
                    break;
                }
            }
            assert_eq!(p.pos.y, (floor + 1) as f32);
            assert_eq!(survival.health, 9.);
            println!(
                "Soltar Control permite cair os 14 blocos como antes: {:.0}/20 HP.",
                survival.health
            );
        } else {
            assert_eq!(p.pos.y, height as f32 + 0.5);
            assert!((12.2..=12.3).contains(&p.pos.z));
            println!(
                "{name}: desceu meio bloco e parou na borda da laje: {:?}.",
                p.pos
            );
        }
    }
    Ok(())
}
