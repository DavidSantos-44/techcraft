//! A bancada de QA contém quatro caldeirões com níveis visíveis.
use jogo_voxel::{
    block::{cauldron_block, cauldron_level, AIR, STONE},
    bucket::{use_selected, BucketAction}, chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_GLASS_BOTTLE, ITEM_WATER_BOTTLE, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_caldeirao <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 2..=13 { for x in 2..=13 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=145 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    for level in 0..=3 {
        let pos = IVec3::new(3 + 3 * i32::from(level), 141, 7);
        world.set_block_quiet(pos, cauldron_block(level).ok_or("nível não registrado")?);
    }
    world.relight_positions(&[chunk]);
    let reg = ItemRegistry::new();
    let mode = GameMode::Survival;
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_GLASS_BOTTLE, 3));
    state.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_BUCKET, 1));
    state.inventory.slots[2] = Some(ItemStack::new(&reg, ITEM_WATER_BUCKET, 1));
    let start = Vec3::new(7.5, 141.0, 10.3);
    let entry = create_world_entry(&out.join("mundos"), "QA caldeirão por níveis", seed, mode.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, -0.29, start, state), &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    let mut state = back.player.take().ok_or("sem jogador")?.survival;
    let full = IVec3::new(12, 141, 7);
    let read_level = |w: &World| cauldron_level(w.get_block(full)).ok_or("caldeirão ausente");
    assert_eq!(read_level(&back.world)?, 3);
    for expected in (0..3).rev() {
        let r = use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::FillBottle(full))
            .ok_or("o nível não forneceu uma garrafa")?;
        assert_eq!(r.changed, Some(full));
        assert_eq!(read_level(&back.world)?, expected);
    }
    assert_eq!(state.inventory.count_item(ITEM_WATER_BOTTLE), 3);
    let poured_slot = state.inventory.slots.iter().position(|s| s.is_some_and(|s| s.item == ITEM_WATER_BOTTLE)).ok_or("sem garrafa cheia")?;
    state.inventory.set_selected(poured_slot);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::PourBottle(full)).is_some());
    assert_eq!(read_level(&back.world)?, 1);
    state.inventory.set_selected(1);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Collect(full)).is_none());
    assert_eq!(read_level(&back.world)?, 1);
    state.inventory.set_selected(2);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Pour(full)).is_some());
    assert_eq!(read_level(&back.world)?, 3);
    state.inventory.set_selected(1);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Collect(full)).is_some());
    assert_eq!(read_level(&back.world)?, 0);
    assert_eq!(state.inventory.slots[1].unwrap().item, ITEM_WATER_BUCKET);
    println!("QA caldeirão: três garrafas fizeram 3→2→1→0; uma devolveu nível 1; balde só recolheu quando cheio.");
    Ok(())
}
