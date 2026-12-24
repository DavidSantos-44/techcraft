//! Cria cenas originais somente numa pasta nova; nenhum chunk é salvo.
use jogo_voxel::{
    block::{AIR, WATER},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height, SEA_LEVEL},
    geography::find_spawn,
    math::Vec3,
    save::{game_from_bytes, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, env, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("use dot_qa_aquiferos <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe somente a pasta nova".into());
    }
    fs::create_dir(&path)?;
    let base = path.join("mundos");
    let mut dry = None;
    let mut wet = None;
    'search: for seed in [0u64, 5, 7, 1, 11, 2, 4, 6] {
        let world = World::new(seed);
        let (x, z) = find_spawn(seed);
        let cp = ChunkPos::from_world(x, z);
        let chunks: HashMap<_, _> = (-2..=2)
            .flat_map(|dz| (-2..=2).map(move |dx| cp.offset(dx, dz)))
            .map(|p| (p, generate_chunk(seed, p)))
            .collect();
        let get = |x: i32, y: i32, z: i32| {
            chunks
                .get(&ChunkPos::from_world(x, z))
                .map(|c| c.get(x.rem_euclid(16), y, z.rem_euclid(16)))
        };
        let (ox, oz) = cp.offset(-2, -2).origin();
        for y in 20..48 {
            for z in oz + 1..oz + 79 {
                for x in ox + 1..ox + 79 {
                    if get(x, y, z) != Some(AIR)
                        || get(x, y + 1, z) != Some(AIR)
                        || get(x, y - 1, z).is_none_or(|b| !world.registry.get(b).solid)
                    {
                        continue;
                    }
                    let h = terrain_height(seed, x, z);
                    if h <= SEA_LEVEL || y + 8 >= h {
                        continue;
                    }
                    let neighbors = [(0, -1), (0, 1), (-1, 0), (1, 0)];
                    let open = neighbors
                        .into_iter()
                        .filter(|&(dx, dz)| {
                            get(x + dx, y, z + dz) == Some(AIR)
                                && get(x + dx, y + 1, z + dz) == Some(AIR)
                        })
                        .count();
                    if dry.is_none() && open >= 2 {
                        dry = Some((seed, x, y, z, 0.0));
                    }
                    if wet.is_none() && open >= 1 {
                        if let Some((dx, dz)) = neighbors
                            .into_iter()
                            .find(|&(dx, dz)| get(x + dx, y, z + dz) == Some(WATER))
                        {
                            wet = Some((seed, x, y, z, (-(dx as f32)).atan2(-(dz as f32))));
                        }
                    }
                    if dry.is_some() && wet.is_some() {
                        break 'search;
                    }
                }
            }
        }
    }
    // Água oceânica como controle do mesmo port. Câmera na praia, com
    // chão sólido e cápsula seca, apontada para o mar real.
    let mut coast = None;
    let mut submerged = None;
    for (seed, x, z) in [(7u64, -127, 111), (15519864123447623592, -359, -303)] {
        let world = World::new(seed);
        let cp = ChunkPos::from_world(x, z);
        let chunks: HashMap<_, _> = (-2..=2)
            .flat_map(|dz| (-2..=2).map(move |dx| cp.offset(dx, dz)))
            .map(|p| (p, generate_chunk(seed, p)))
            .collect();
        let get = |x: i32, y: i32, z: i32| {
            chunks
                .get(&ChunkPos::from_world(x, z))
                .map(|c| c.get(x.rem_euclid(16), y, z.rem_euclid(16)))
        };
        let (ox, oz) = cp.offset(-2, -2).origin();
        'site: for z in oz + 8..oz + 72 {
            for x in ox + 8..ox + 72 {
                let y = terrain_height(seed, x, z) + 1;
                if !(SEA_LEVEL + 1..=SEA_LEVEL + 4).contains(&y)
                    || get(x, y, z) != Some(AIR)
                    || get(x, y + 1, z) != Some(AIR)
                    || get(x, y - 1, z).is_none_or(|b| !world.registry.get(b).solid)
                {
                    continue;
                }
                for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                    if !(3..=7).all(|d| {
                        get(x + d * dx, SEA_LEVEL, z + d * dz) == Some(WATER)
                            && terrain_height(seed, x + d * dx, z + d * dz) < SEA_LEVEL
                    }) {
                        continue;
                    }
                    let nx = x + 5 * dx;
                    let nz = z + 5 * dz;
                    let depth = terrain_height(seed, nx, nz);
                    assert!((depth + 1..=SEA_LEVEL).all(|ny| get(nx, ny, nz) == Some(WATER)));
                    coast = Some((seed, x, y, z, (-(dx as f32)).atan2(-(dz as f32))));
                    println!(
                        "Controle oceânico: X{nx} Z{nz} coluna Y{}..{} cheia",
                        depth + 1 - 64,
                        SEA_LEVEL - 64
                    );
                    break 'site;
                }
            }
        }
        'underwater: for z in oz + 8..oz + 72 {
            for x in ox + 8..ox + 72 {
                let h = terrain_height(seed, x, z);
                if h >= SEA_LEVEL - 1
                    || ![(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .into_iter()
                        .any(|(dx, dz)| terrain_height(seed, x + 8 * dx, z + 8 * dz) > SEA_LEVEL)
                {
                    continue;
                }
                for y in 11..h - 5 {
                    if get(x, y, z) != Some(WATER)
                        || get(x, y + 1, z) != Some(WATER)
                        || get(x, y - 1, z).is_none_or(|b| !world.registry.get(b).solid)
                    {
                        continue;
                    }
                    for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                        if !(1..=3).all(|d| {
                            [y, y + 1]
                                .into_iter()
                                .all(|ny| get(x + d * dx, ny, z + d * dz) == Some(WATER))
                        }) {
                            continue;
                        }
                        submerged = Some((seed, x, y, z, (-(dx as f32)).atan2(-(dz as f32))));
                        break 'underwater;
                    }
                }
            }
        }
        if coast.is_some() && submerged.is_some() {
            break;
        }
    }
    for (name, sample) in [
        ("QA caverna com ar", dry),
        ("QA agua subterranea", wet),
        ("QA costa preservada", coast),
        ("QA caverna costeira", submerged),
    ] {
        let (seed, x, y, z, yaw) = sample.ok_or_else(|| std::io::Error::other(name))?;
        let feet = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let mut state = SurvivalState::new();
        state.mode = GameMode::Creative;
        let saved_player = PlayerSave::new(feet, yaw, 0.0, feet, state);
        let entry = create_world_entry(&base, name, seed, GameMode::Creative.name())?;
        save_game(
            &World::new(seed),
            &saved_player,
            &HashMap::new(),
            &entry.save_path,
        )?;
        let bytes = fs::read(&entry.save_path)?;
        let back = game_from_bytes(&bytes)?;
        assert_eq!(back.player, Some(saved_player));
        assert_eq!(back.world.chunk_count(), 0);
        println!(
            "{name}: seed {seed} · X{x} Y{} Z{z} · {} B",
            y - 64,
            bytes.len()
        );
    }
    assert_eq!(list_worlds(&base).len(), 4);
    Ok(())
}
