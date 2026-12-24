use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, GLOWSTONE, STONE, WATER},
    chunk::ChunkPos,
    generation::generate_chunk,
    item::ItemRegistry,
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};

fn advance(w: &World, p: &mut Player, s: &mut SurvivalState, r: &ItemRegistry, jump: bool) -> f32 {
    p.update(w, Vec3::ZERO, jump, false, 0.05);
    s.tick_environment(0.05, p.in_water, p.head_in_water, p.in_lava, r)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("use dot_qa_folego <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, cp));
    for z in 4..=12 {
        for x in 4..=12 {
            for y in 145..=154 {
                let edge = x == 4 || x == 12 || z == 4 || z == 12;
                let id = match y {
                    145 if (x + z) % 7 == 0 => GLOWSTONE,
                    145 => STONE,
                    146..=149 if edge => STONE,
                    146..=149 => WATER,
                    _ => AIR,
                };
                world.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    world.relight_positions(&[cp]);
    let start = Vec3::new(8.5, 146., 8.5);
    let r = ItemRegistry::new();
    for (name, air, recover) in [
        ("QA 1 - folego ao emergir", 5., true),
        ("QA 2 - dano sem ar", 1.5, false),
    ] {
        let mut s = SurvivalState::new();
        // Evita regen de fome cheia mascarando o coração perdido.
        s.hunger = 14.;
        s.saturation = 0.;
        s.air_timer = air;
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        let respawn = Vec3::new(4.5, 150., 8.5);
        save_game(
            &world,
            &PlayerSave::new(start, 0., 0., respawn, s),
            &HashMap::new(),
            &entry.save_path,
        )?;
        let loaded = load_game(&entry.save_path)?;
        let saved = loaded.player.unwrap();
        let mut p = Player::new(saved.pos);
        let mut s = saved.survival;
        if recover {
            let mut emerged = false;
            for _ in 0..50 {
                assert_eq!(advance(&loaded.world, &mut p, &mut s, &r, true), 0.);
                if !p.head_in_water {
                    emerged = true;
                    break;
                }
            }
            assert!(emerged);
            let reached_air = s.air_timer;
            let mut immersed = false;
            for _ in 0..50 {
                assert_eq!(advance(&loaded.world, &mut p, &mut s, &r, false), 0.);
                if p.head_in_water {
                    immersed = true;
                    break;
                }
            }
            assert!(immersed);
            assert!(reached_air < 6. && s.air_timer < 12.);
            println!("{name}: primeiro frame na superfície {:.2}s, voltou ao fundo com {:.2}s, vida {:.0}.",reached_air,s.air_timer,s.health);
        } else {
            let mut hits = Vec::new();
            for frame in 1..=72 {
                let damage = advance(&loaded.world, &mut p, &mut s, &r, false);
                assert!(p.head_in_water);
                if damage > 0. {
                    hits.push(frame);
                }
            }
            assert_eq!(hits.len(), 2);
            assert!(50u32.abs_diff(hits[0]) <= 1 && 70u32.abs_diff(hits[1]) <= 1);
            assert_eq!(s.health, 16.);
            assert!(s.air_timer <= 0.0);
            println!(
                "{name}: 2 HP nos frames {hits:?}, sem bolhas novas; {:.0} HP.",
                s.health
            );
            // Cópia técnica para o teste com leitor anterior, não
            // incluída no roteiro nem para o jogador abrir.
            let mut p = Player::new(start);
            let mut phase = SurvivalState::new();
            phase.air_timer = 0.25;
            for _ in 0..16 {
                assert_eq!(advance(&loaded.world, &mut p, &mut phase, &r, false), 0.);
            }
            assert!((-0.551..=-0.549).contains(&phase.air_timer));
            save_game(
                &world,
                &PlayerSave::new(start, 0., 0., respawn, phase),
                &HashMap::new(),
                &out.join("compat-negativo.dvxl"),
            )?;
        }
    }
    Ok(())
}
