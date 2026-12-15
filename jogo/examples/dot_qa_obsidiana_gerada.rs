use jogo_voxel::{
    block::{is_water, AIR, GLASS, GLOWSTONE, OBSIDIAN, STONE},
    chunk::{ChunkPos, CHUNK_SIZE},
    generation::generate_chunk,
    math::{IVec3, Vec3},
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
            .ok_or("use dot_qa_obsidiana_gerada <pasta-nova>")?,
    );
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let seed = 17;
    let mut selected = None;
    'search: for cz in -2..=2 {
        for cx in -2..=2 {
            let chunk = generate_chunk(seed, ChunkPos::new(cx, cz));
            for z in 3..(CHUNK_SIZE - 3) {
                for x in 2..(CHUNK_SIZE - 6) {
                    if chunk.get(x, 9, z) == OBSIDIAN && is_water(chunk.get(x, 10, z)) {
                        let (ox, oz) = chunk.pos.origin();
                        selected = Some((chunk, ox + x, oz + z));
                        break 'search;
                    }
                }
            }
        }
    }
    let (chunk, x, z) = selected.ok_or("sem contato natural no recorte")?;
    let cp = chunk.pos;
    let mut world = World::new(seed);
    world.insert_chunks_batch(
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| cp.offset(dx, dz)))
            .filter(|&pos| pos != cp)
            .map(|pos| generate_chunk(seed, pos))
            .collect(),
    );
    world.insert_chunk(chunk);
    // Visor de QA: abre um compartimento ao lado, sem tocar no bloco
    // natural nem na água logo acima. A lâmpada só ilumina a cena.
    for px in x + 1..=x + 5 {
        for pz in z - 1..=z + 1 {
            world.set_block_quiet(IVec3::new(px, 8, pz), STONE);
            for y in 9..=12 {
                let id = if px == x + 1 {
                    GLASS
                } else if px == x + 5 || pz != z {
                    STONE
                } else if y == 12 {
                    GLOWSTONE
                } else {
                    AIR
                };
                world.set_block_quiet(IVec3::new(px, y, pz), id);
            }
        }
    }
    world.relight_chunk(cp);
    let q = IVec3::new(x, 9, z);
    assert_eq!(world.get_block(q), OBSIDIAN);
    assert!(is_water(world.get_block(q + IVec3::new(0, 1, 0))));
    let p = Vec3::new(x as f32 + 4.2, 9., z as f32 + 0.5);
    assert_eq!(world.get_block(IVec3::new(x + 4, 9, z)), AIR);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(p, std::f32::consts::FRAC_PI_2, -0.21, p, state);
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Obsidiana na caverna",
        seed,
        GameMode::Creative.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let again = load_game(&entry.save_path)?;
    assert_eq!(again.player, Some(player));
    assert_eq!(again.world.get_block(q), OBSIDIAN);
    assert!(is_water(again.world.get_block(q + IVec3::new(0, 1, 0))));
    println!("QA Obsidiana na caverna: seed {seed} X{x} Z{z}, obsidiana natural em Y-55 e água Y-54; visor de teste ao lado.");
    Ok(())
}
