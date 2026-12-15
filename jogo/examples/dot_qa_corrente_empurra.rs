use jogo_voxel::{
    block::{AIR, WATER},
    chunk::ChunkPos,
    fluid::flow_push,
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
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("use dot_qa_corrente_empurra <pasta-nova>")?,
    );
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let seed = 10972397103727567392;
    let cp = ChunkPos::from_world(-3592, -753);
    let make_world = || {
        let mut world = World::new(seed);
        world.insert_chunks_batch(
            (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| cp.offset(dx, dz)))
                .map(|pos| generate_chunk(seed, pos))
                .collect(),
        );
        world
    };
    let mut world = make_world();
    let mut control = make_world();
    let mut sample = None;
    'sample: for pos in [cp, cp.offset(-1, 0), cp.offset(0, -1)] {
        let (ox, oz) = pos.origin();
        for z in 0..16 {
            for x in 0..16 {
                for y in 64..200 {
                    let q = IVec3::new(ox + x, y, oz + z);
                    let p = Vec3::new(q.x as f32 + 0.5, y as f32, q.z as f32 + 0.5);
                    if world.get_block(q) != WATER
                        || world.chunk(pos).unwrap().river_surface_current(x, y, z) == 0
                    {
                        continue;
                    }
                    let direction = flow_push(&world, p);
                    if direction.length() > 1.0 {
                        control.set_block_quiet(q, AIR);
                        control.set_block_quiet(q, WATER);
                        if flow_push(&control, p) == Vec3::ZERO {
                            sample = Some((q, p, direction.normalized()));
                            break 'sample;
                        }
                    }
                }
            }
        }
    }
    let (q, p, direction) = sample.ok_or("não achou patamar com corrente")?;
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(p, (-direction.x).atan2(-direction.z), -0.21, p, state);
    for (name, active) in [("QA Corrente empurra", true), ("QA Água colocada", false)] {
        if !active {
            world.set_block(q, AIR);
            world.set_block(q, WATER);
        }
        let mut actor = Player::new(p);
        actor.update(&world, Vec3::ZERO, false, false, 0.05);
        let moved = (actor.pos - p).dot(direction);
        if active {
            assert!(moved > 0.04);
        } else {
            assert!(moved.abs() < 0.0001);
        }
        let e = create_world_entry(&out.join("mundos"), name, seed, GameMode::Creative.name())?;
        save_game(&world, &player, &HashMap::new(), &e.save_path)?;
        assert_eq!(load_game(&e.save_path)?.player, Some(player.clone()));
        println!(
            "{name}: X{} Y{} Z{}; movimento sem comando {:.3} bloco por passo de 50 ms.",
            q.x, q.y, q.z, moved
        );
    }
    Ok(())
}
