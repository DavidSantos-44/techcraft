//! Prepara um save novo e descartável. Nunca lê mundos do jogador.
use jogo_voxel::{
    block::{GLOWSTONE, STONE},
    cat_arena as arena,
    chunk::ChunkPos,
    item::{ItemRegistry, ItemStack, ITEM_COD},
    math::IVec3,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let folder = args.next().ok_or("uso: dot_qa_gato_arena <pasta nova>")?;
    if args.next().is_some() {
        return Err("informe somente uma pasta nova".into());
    }
    let root = Path::new(&folder);
    std::fs::create_dir(root)?;
    let root = root.canonicalize()?;
    let mut world = World::new(arena::SEED);
    for x in -4_i32..=20 {
        for z in -4_i32..=20 {
            let floor = if x.rem_euclid(4) == 0 && z.rem_euclid(4) == 0 {
                GLOWSTONE
            } else {
                STONE
            };
            world.set_block_quiet(IVec3::new(x, arena::FLOOR_Y, z), floor);
        }
    }
    assert!(arena::stamp(&mut world));
    world.relight_area(ChunkPos::new(0, 0));
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_COD, 2));
    let pitch = -1.25_f32.atan2(3.);
    let player = PlayerSave::new(arena::FEET, 0., pitch, arena::FEET, survival);
    let entry = create_world_entry(
        &root.join("mundos"),
        arena::NAME,
        arena::SEED,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    assert!(arena::scoped(&entry.save_path, &root));
    assert_eq!(
        arena::pose(&load_game(&entry.save_path)?.world),
        Some(arena::Pose::Wild)
    );
    println!("CAT_ARENA_PREPARED");
    Ok(())
}
