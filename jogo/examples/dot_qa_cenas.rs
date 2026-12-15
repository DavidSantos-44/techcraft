//! Gera mundos de teste originais, só num diretório de exportação novo.
use jogo_voxel::{
    block::AIR,
    chunk::{Chunk, ChunkPos, WORLD_HEIGHT},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_IRON_SWORD},
    math::Vec3,
    physics::EYE_HEIGHT,
    save::{game_from_bytes, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, env, fs, io, path::PathBuf};
#[derive(Clone, Copy)]
struct Scene {
    group: &'static str,
    name: &'static str,
    seed: u64,
    start: [i32; 2],
    look: [i32; 3],
    sword: bool,
}
const TAIGA: u64 = 10972397103727567392;
const SCENES: &[Scene] = &[
    Scene {
        group: "corrente",
        name: "QA corrente larga",
        seed: TAIGA,
        start: [-3592, -747],
        look: [-3592, 153, -753],
        sword: false,
    },
    Scene {
        group: "corrente",
        name: "QA corrente na neve",
        seed: TAIGA,
        start: [352, -209],
        look: [352, 142, -216],
        sword: false,
    },
    Scene {
        group: "vila",
        name: "QA vila e golem",
        seed: 20261212,
        start: [53, 66],
        look: [53, 148, 75],
        sword: true,
    },
    Scene {
        group: "rio",
        name: "QA cachoeira natural",
        seed: TAIGA,
        start: [377, -222],
        look: [379, 162, -231],
        sword: false,
    },
    Scene {
        group: "rio",
        name: "QA rio frio",
        seed: TAIGA,
        start: [352, -209],
        look: [352, 142, -216],
        sword: false,
    },
    Scene {
        group: "acacia",
        name: "QA copa de acacia",
        seed: TAIGA,
        start: [-38, -1435],
        look: [-32, 147, -1435],
        sword: false,
    },
    Scene {
        group: "frames",
        name: "QA percurso de frames",
        seed: TAIGA,
        start: [316, -246],
        look: [379, 157, -231],
        sword: false,
    },
];

fn safe_feet(scene: Scene, world: &World) -> Option<Vec3> {
    let [sx, sz] = scene.start;
    let mut chunks: HashMap<ChunkPos, Chunk> = HashMap::new();
    for r in 0i32..=8 {
        for dz in -r..=r {
            for dx in -r..=r {
                if r > 0 && dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let (x, z) = (sx + dx, sz + dz);
                let pos = ChunkPos::from_world(x, z);
                let ch = chunks
                    .entry(pos)
                    .or_insert_with(|| generate_chunk(scene.seed, pos));
                let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
                // Nasça sobre o primeiro piso sólido exposto, não em água/caverna.
                let Some(top) = (1..WORLD_HEIGHT - 2)
                    .rev()
                    .find(|&y| ch.get(lx, y, lz) != AIR)
                else {
                    continue;
                };
                if world.registry.get(ch.get(lx, top, lz)).solid
                    && ch.get(lx, top + 1, lz) == AIR
                    && ch.get(lx, top + 2, lz) == AIR
                {
                    return Some(Vec3::new(x as f32 + 0.5, top as f32 + 1.0, z as f32 + 0.5));
                }
            }
        }
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let dest = PathBuf::from(args.next().ok_or("use dot_qa_cenas <diretorio-novo>")?);
    let group = args
        .next()
        .map(|name| name.into_string().map_err(|_| "grupo precisa ser texto"))
        .transpose()?
        .unwrap_or_else(|| "todos".into());
    if args.next().is_some()
        || !["todos", "rio", "vila", "acacia", "frames", "corrente"].contains(&group.as_str())
    {
        return Err("use <diretorio-novo> [todos|rio|vila|acacia|frames|corrente]".into());
    }
    // create_dir falha se o destino já existe. Não abre os saves
    // do jogador nem altera a pasta padrão do jogo.
    fs::create_dir(&dest)?;
    let base = dest.join("mundos");
    let scenes = SCENES
        .iter()
        .copied()
        .filter(|c| group == "todos" || c.group == group)
        .collect::<Vec<_>>();
    for &scene in &scenes {
        let world = World::new(scene.seed);
        let feet = safe_feet(scene, &world).ok_or_else(|| io::Error::other(scene.name))?;
        let [x, y, z] = scene.look;
        let dir = Vec3::new(
            x as f32 + 0.5 - feet.x,
            y as f32 - feet.y - EYE_HEIGHT,
            z as f32 + 0.5 - feet.z,
        );
        let mut state = SurvivalState::new();
        state.mode = GameMode::Creative;
        if scene.sword {
            state.inventory.slots[0] =
                Some(ItemStack::new(&ItemRegistry::new(), ITEM_IRON_SWORD, 1));
        }
        let player = PlayerSave::new(
            feet,
            (-dir.x).atan2(-dir.z),
            dir.y.atan2(dir.x.hypot(dir.z)).clamp(-1.54, 1.54),
            feet,
            state,
        );
        let entry = create_world_entry(&base, scene.name, scene.seed, GameMode::Creative.name())?;
        save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
        let saved = fs::read(&entry.save_path)?;
        let read = game_from_bytes(&saved)?;
        assert_eq!(read.base_seed, scene.seed);
        assert_eq!(read.player, Some(player));
        assert_eq!(read.world.chunk_count(), 0);
        println!(
            "{} · {} B · X{:.1} Y{:.1} Z{:.1}",
            scene.name,
            saved.len(),
            feet.x,
            feet.y - 64.0,
            feet.z
        );
    }
    assert_eq!(list_worlds(&base).len(), scenes.len());
    Ok(())
}
