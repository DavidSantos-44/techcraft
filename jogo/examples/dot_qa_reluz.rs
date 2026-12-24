use jogo_voxel::{
    block::{AIR, GLOWSTONE, GOLD_BLOCK, STONE},
    chunk::{Chunk, ChunkPos},
    item::{ItemRegistry, ItemStack, ITEM_GLOWSTONE, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3},
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_reluz <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe apenas uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let seed = 17;
    let mut w = World::new(seed);
    for cx in [2, 3] {
        w.insert_chunk(Chunk::new(ChunkPos::new(cx, 0)));
    }
    for x in 42..=54 {
        for z in 2..=12 {
            for y in 244..=250 {
                if y == 244 || y == 250 || x == 42 || x == 54 || z == 2 || z == 12 {
                    w.set_block_quiet(IVec3::new(x, y, z), STONE);
                }
            }
        }
    }
    w.set_block_quiet(IVec3::new(47, 244, 6), GOLD_BLOCK);
    let lamp = IVec3::new(47, 246, 6);
    w.set_block(lamp, GLOWSTONE);
    let east = IVec3::new(48, 246, 6);
    assert_eq!(w.get_light(east), (0, 14));

    let p = Vec3::new(44.5, 245.0, 6.5);
    let eye = p + Vec3::new(0.0, 1.62, 0.0);
    let dir = Vec3::new(47.5, 246.5, 6.5) - eye;
    assert_eq!(raycast(&w, eye, dir.normalized(), 5.).unwrap().block, lamp);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let registry = ItemRegistry::new();
    state.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_GLOWSTONE, 16));
    state.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_WATER_BUCKET, 1));
    let player = PlayerSave::new(
        p,
        -std::f32::consts::FRAC_PI_2,
        dir.y.atan2(dir.x),
        p,
        state,
    );
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA luz na borda",
        seed,
        GameMode::Creative.name(),
    )?;
    save_game(&w, &player, &HashMap::new(), &entry.save_path)?;
    let mut read = load_game(&entry.save_path)?;
    assert_eq!(read.player, Some(player));
    for cx in [2, 3] {
        read.world.relight_chunk(ChunkPos::new(cx, 0));
    }
    assert_eq!(read.world.get_light(east), (0, 14));
    read.world.set_block(lamp, AIR);
    assert_eq!(read.world.get_light(east), (0, 0));
    println!("QA luz na borda: lâmpada em X47, vizinho X48. Luz do céu=0; luz de bloco=14→0.");
    Ok(())
}
