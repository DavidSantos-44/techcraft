//! Marcadores para testar o alvo do mundo e o comportamento fora do principal.
use jogo_voxel::{
    block::{AIR, GOLD_BLOCK, NETHERRACK, STONE},
    chunk::ChunkPos,
    compass::frame, dimension::Dimension, generation::{find_dry_spawn, generate_chunk},
    item::{ItemRegistry, ItemStack, ITEM_COMPASS}, math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_bussola <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let (sx, sy, sz) = find_dry_spawn(seed).ok_or("sem spawn original seco")?;
    let origin = Vec3::new(sx as f32 + 0.5, sy as f32, sz as f32 + 0.5);
    let mut world = World::new(seed);
    let mut chunks = Vec::new();
    for z in sz - 3..=sz + 9 { for x in sx - 5..=sx + 8 {
        let cp = ChunkPos::from_world(x, z);
        if !chunks.contains(&cp) {
            chunks.push(cp);
            world.insert_chunk(generate_chunk(seed, cp));
        }
        world.set_block_quiet(IVec3::new(x, sy + 3, z), STONE);
        for y in sy + 4..=sy + 7 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    let floor = (sy + 4) as f32;
    for y in sy + 4..=sy + 6 {
        world.set_block_quiet(IVec3::new(sx, y, sz), NETHERRACK);
        world.set_block_quiet(IVec3::new(sx + 6, y, sz + 4), GOLD_BLOCK);
    }
    world.relight_positions(&chunks);
    let pos = Vec3::new(origin.x, floor, origin.z + 6.0);
    let saved_respawn = Vec3::new(origin.x + 6.0, floor, origin.z + 5.0);
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_COMPASS, 1));
    let entry = create_world_entry(&out.join("mundos"), "QA bússola e spawn", seed, GameMode::Survival.name())?;
    save_game(&world, &PlayerSave::new(pos, 0.0, 0.03, saved_respawn, state), &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    let state = back.player.take().ok_or("sem jogador")?;
    assert_eq!(state.spawn, saved_respawn);
    assert_eq!(state.survival.inventory.slots[0].unwrap().item, ITEM_COMPASS);
    let north = Vec3::new(0.0, 0.0, -1.0);
    assert_eq!(frame(Dimension::Overworld, state.pos, north, origin, seed, 0), 0);
    assert_eq!(frame(Dimension::Overworld, state.pos, north * -1.0, origin, seed, 0), 16);
    assert_eq!(frame(Dimension::Overworld, origin + Vec3::new(-4.0, 8.0, 0.0), north, origin, seed, 0), 8);
    let states: std::collections::BTreeSet<_> = (0..100).map(|t| frame(Dimension::Infernal, pos, north, origin, seed, t)).collect();
    assert!(states.len() > 8);
    println!("QA bússola: frente/direita/trás = 0/8/16; alvo foi o spawn original, não o salvo de renascimento; Nether oscilou.");
    Ok(())
}
