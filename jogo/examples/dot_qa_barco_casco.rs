use jogo_voxel::{
    block::{AIR, STONE, WATER},
    boat::{BoatFleet, BoatHit},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os().nth(1).ok_or("use dot_qa_barco_casco <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 3..=12 {
        for z in 3..=13 {
            for y in 148..=156 {
                let id = if y == 148 || (z >= 10 && y <= 151) {
                    STONE
                } else if y <= 151 {
                    WATER
                } else {
                    AIR
                };
                world.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    world.relight_positions(&[chunk]);
    let mut fleet = BoatFleet::default();
    let boat = fleet.place(&world, Vec3::new(8.5, 151.8, 8.5), 0.).ok_or("barco")?;
    world.set_boat_records(&fleet.records().collect::<Vec<_>>()).unwrap();
    let start = Vec3::new(8.5, 152., 10.4);
    let eye = Player::new(start).eye();
    let look = fleet.boats()[0].record.pos + Vec3::new(0., 0.28, 0.) - eye;
    let pitch = look.normalized().y.asin();
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA casco do barco",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(
        &world,
        &PlayerSave::new(start, 0., pitch, start, SurvivalState::new()),
        &HashMap::new(),
        &entry.save_path,
    )?;
    let reopened = load_game(&entry.save_path)?;
    let player = reopened.player.unwrap();
    let mut body = Player::new(player.pos);
    body.pitch = player.pitch;
    assert!(fleet.restore(reopened.world.boat_records()));
    assert_eq!(fleet.target(&reopened.world, body.eye(), body.look_dir(), 3.8), Some(boat));
    let mut legacy = fleet.clone();
    assert!(legacy.remove(boat).is_some() && legacy.boats().is_empty());
    assert_eq!(fleet.hit(boat, 1., false), BoatHit::Hit);
    assert_eq!(fleet.boats().len(), 1);
    for strike in 2..=8 {
        for _ in 0..5 {
            fleet.tick(&reopened.world, body.pos, Vec3::ZERO, 0.05);
        }
        assert_eq!(fleet.target(&reopened.world, body.eye(), body.look_dir(), 3.8), Some(boat));
        assert!(match fleet.hit(boat, 1., false) {
            BoatHit::Hit => strike < 8,
            BoatHit::Broken(removed) => strike == 8 && removed.id == boat,
            _ => false,
        });
    }
    assert_eq!(fleet.hit(boat, 1., false), BoatHit::Ignored);
    println!("Save reabriu no cais, casco ao alcance: legado remove no primeiro; candidato remove no 8º a 250 ms, nenhuma remoção repetida.");
    Ok(())
}
