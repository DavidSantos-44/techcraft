use jogo_voxel::{
    block::{AIR, GLOWSTONE, STONE},
    building::place_ladder,
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    physics::{Player, LADDER_DOWN_SPEED},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_escada_celula <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 4..=12 {
        for z in 4..=13 {
            for y in 148..=164 {
                let id = if y == 148
                    || ((6..=10).contains(&x) && (9..=12).contains(&z) && y == 158)
                    || ((7..=9).contains(&x) && (6..=7).contains(&z) && y <= 156)
                {
                    STONE
                } else {
                    AIR
                };
                world.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    for y in 149..=156 {
        place_ladder(&mut world, IVec3::new(8, y, 7), IVec3::new(0, 0, 1))
            .ok_or("falhou ao fixar degrau")?;
    }
    world.set_block_quiet(IVec3::new(8, 159, 10), GLOWSTONE);
    world.relight_positions(&[chunk]);
    let start = Vec3::new(8.5, 159., 9.4);
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA escada célula inteira",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(
        &world,
        &PlayerSave::new(start, 0., 0., start, SurvivalState::new()),
        &HashMap::new(),
        &entry.save_path,
    )?;
    let reopened = load_game(&entry.save_path)?;
    let world = reopened.world;
    assert_eq!(reopened.player.unwrap().pos, start);
    let mut body = Player::new(start);
    let forward = Vec3::new(0., 0., -1.);
    for _ in 0..4 {
        body.update(&world, forward, false, false, 0.05);
    }
    assert!((8.4..8.8).contains(&body.pos.z), "{:?}", body.pos);
    let entering_z = body.pos.z;
    for _ in 0..30 {
        body.update(&world, Vec3::ZERO, false, false, 0.05);
        if body.on_ladder {
            break;
        }
    }
    assert!(body.on_ladder);
    assert_eq!(body.vel.y, -LADDER_DOWN_SPEED);
    let catch = body.pos.y;
    for _ in 0..20 {
        body.update(&world, Vec3::ZERO, false, true, 0.05);
    }
    assert_eq!(body.pos.y, catch);
    for _ in 0..20 {
        if body.pos.y >= 157. && body.pos.z < 8.0 {
            break;
        }
        body.update(&world, forward, true, false, 0.05);
    }
    assert!(body.pos.y >= 157. && body.pos.z < 8.0, "{:?}", body.pos);
    println!("Reabriu em {:?}; W saiu da plataforma até Z={entering_z:.3}; escada freou em Y={catch:.3}, Control manteve a altura por 1s; W+espaço levou ao topo em {:?}", start, body.pos);
    Ok(())
}
