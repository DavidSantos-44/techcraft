use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, GLOWSTONE, STONE, WATER},
    boat::BoatFleet,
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
            .ok_or("use dot_qa_barco_margem <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = ChunkPos::new(0, 0);
    for (name, roof) in [
        ("QA 1 barco cais diagonal", false),
        ("QA 2 barco cais com teto", true),
    ] {
        let mut world = World::new(seed);
        world.insert_chunk(generate_chunk(seed, cp));
        for z in 2..14 {
            for x in 2..14 {
                for y in 148..=157 {
                    let outer = x == 2 || x == 13 || z == 2 || z == 13;
                    let id = match y {
                        148 => STONE,
                        149..=151 if outer || (x == 6 && z == 6) => STONE,
                        151 if x == 9 && z == 9 => GLOWSTONE,
                        153 if roof && x == 9 && z == 9 => STONE,
                        149..=151 => WATER,
                        _ => AIR,
                    };
                    world.set_block_quiet(IVec3::new(x, y, z), id);
                }
            }
        }
        world.relight_positions(&[cp]);
        let mut fleet = BoatFleet::default();
        let boat = fleet
            .place(&world, Vec3::new(8.08, 151.7, 8.08), 0.)
            .ok_or("barco")?;
        world
            .set_boat_records(&fleet.records().collect::<Vec<_>>())
            .unwrap();
        let start = Vec3::new(6.5, 152., 6.5);
        let aim = fleet.boats()[0].record.pos + Vec3::new(0., 0.28, 0.) - Player::new(start).eye();
        let yaw = -3. * std::f32::consts::FRAC_PI_4;
        let pitch = aim.normalized().y.asin();
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        save_game(
            &world,
            &PlayerSave::new(start, yaw, pitch, start, SurvivalState::new()),
            &HashMap::new(),
            &entry.save_path,
        )?;
        let reopened = load_game(&entry.save_path)?;
        let saved = reopened.player.unwrap();
        let mut p = Player::new(saved.pos);
        p.yaw = saved.yaw;
        p.pitch = saved.pitch;
        assert!(fleet.restore(reopened.world.boat_records()));
        let before = fleet.boats()[0].record;
        assert_eq!(
            fleet.target(&reopened.world, p.eye(), p.look_dir(), 4.),
            Some(boat)
        );
        assert!(fleet.board(&reopened.world, boat, p.pos));
        let dest = fleet
            .disembark_facing(&reopened.world, p.yaw)
            .expect("saída livre");
        p.pos = dest;
        for _ in 0..75 {
            p.update(&reopened.world, Vec3::ZERO, false, false, 1. / 60.);
        }
        if roof {
            assert_ne!(dest.block_pos(), IVec3::new(9, 152, 9));
            // Pode escolher o apoio inicial atrás, em vez do mar, se estiver livre.
        } else {
            assert_eq!(dest.block_pos(), IVec3::new(9, 152, 9));
            assert!(!p.in_water && p.on_ground);
        }
        assert_eq!(fleet.boats()[0].record, before);
        assert!(fleet.ridden().is_none());
        println!(
            "{name}: mira e embarque confirmados, saída {dest:?}, pés {:?}, água {}",
            p.pos, p.in_water
        );
    }
    Ok(())
}
