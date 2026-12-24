use jogo_voxel::{
    block::{is_water, BlockId},
    chunk::ChunkPos,
    generation::generate_chunk,
    geography::river_at,
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_rio_corrente <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe apenas uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    for (name, seed, x, y, z) in [(
        "QA corrente na neve",
        10972397103727567392u64,
        -3603,
        150,
        -754,
    )] {
        let mut w = World::new(seed);
        let cp = ChunkPos::from_world(x, z);
        w.insert_chunks_batch(
            (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| cp.offset(dx, dz)))
                .map(|p| generate_chunk(seed, p))
                .collect(),
        );
        let loc = IVec3::new(x, y, z);
        let mut directions = 0;
        for dz in -4..=4 {
            for dx in -4..=4 {
                let (wx, wz) = (x + dx, z + dz);
                let chunk = w.chunk(ChunkPos::from_world(wx, wz)).unwrap();
                for wy in y - 8..=y + 8 {
                    let code =
                        chunk.river_surface_current(wx.rem_euclid(16), wy, wz.rem_euclid(16));
                    if code > 0 {
                        assert!(code <= 8 && is_water(w.get_block(IVec3::new(wx, wy, wz))));
                        directions += 1;
                    }
                }
            }
        }
        assert!(is_water(w.get_block(loc)) && river_at(seed, x, z).is_some() && directions > 0);
        let mut viewpoint = None;
        let safe = |id: BlockId| !w.registry.get(id).solid && !is_water(id);
        'p: for radius in 2..=12_i32 {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dz.abs()) != radius {
                        continue;
                    }
                    let (px, pz) = (x + dx, z + dz);
                    for py in (y.saturating_sub(3)..=(y + 10).min(250)).rev() {
                        let foot = IVec3::new(px, py, pz);
                        if w.is_resident(foot)
                            && w.is_solid(IVec3::new(px, py - 1, pz))
                            && safe(w.get_block(foot))
                            && safe(w.get_block(IVec3::new(px, py + 1, pz)))
                        {
                            viewpoint =
                                Some(Vec3::new(px as f32 + 0.5, py as f32, pz as f32 + 0.5));
                            break 'p;
                        }
                    }
                }
            }
        }
        let p = viewpoint.ok_or("sem ponto seguro perto da queda")?;
        let delta = Vec3::new(x as f32 + 0.5, y as f32 + 0.4, z as f32 + 0.5)
            - p
            - Vec3::new(0.0, 1.62, 0.0);
        let yaw = (-delta.x).atan2(-delta.z);
        let pitch = delta
            .y
            .atan2((delta.x * delta.x + delta.z * delta.z).sqrt())
            .clamp(-1.3, 1.3);
        let mut state = SurvivalState::new();
        state.mode = GameMode::Creative;
        let save = PlayerSave::new(p, yaw, pitch, p, state);
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Creative.name())?;
        save_game(&w, &save, &HashMap::new(), &entry.save_path)?;
        assert_eq!(load_game(&entry.save_path)?.player, Some(save));
        println!(
            "{name}: seed {seed}, X{x} Y{y} Z{z}; {directions} colunas próximas com corrente."
        );
    }
    Ok(())
}
