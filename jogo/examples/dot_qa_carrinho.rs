//! Trilha em L isolada para testar reta, curva, falha e save.
use jogo_voxel::{
    block::{AIR, RAIL, STONE}, chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_MINECART}, math::{IVec3, Vec3},
    minecart::CartFleet, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_carrinho <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 2..=14 { for x in 2..=14 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=145 { world.set_block_quiet(IVec3::new(x, y, z), AIR); }
    } }
    for z in 5..=11 { world.set_block_quiet(IVec3::new(6, 141, z), RAIL); }
    for x in 6..=12 { world.set_block_quiet(IVec3::new(x, 141, 5), RAIL); }
    world.set_block_quiet(IVec3::new(14, 141, 5), RAIL);
    world.relight_positions(&[chunk]);
    let mut carts = CartFleet::default();
    let id = carts.place(&world, IVec3::new(6, 141, 10), 0.0).ok_or("trilho inicial recusou carrinho")?;
    assert!(world.set_cart_records(&carts.records().collect::<Vec<_>>()));
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_MINECART, 1));
    let start = Vec3::new(6.5, 141.0, 13.0);
    let player = PlayerSave::new(start, 0., -0.46, start, state);
    let entry = create_world_entry(&out.join("mundos"), "QA carrinho e trilho em L", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;

    let mut back = load_game(&entry.save_path)?;
    assert!(carts.restore(&back.world.take_cart_records()));
    let source = start + Vec3::new(0., 1.62, 0.);
    let aim = carts.carts()[0].record.pos + Vec3::new(0.0, 0.25, 0.0);
    assert_eq!(carts.target(&back.world, source, aim - source, 4.0), Some(id));
    assert!(carts.board(&back.world, id, start));
    for _ in 0..360 {
        let near = carts.rider_position().ok_or("perdeu o assento")?;
        carts.tick(&back.world, near, 1.0, 0.02);
    }
    let stopped = carts.carts()[0];
    assert!(stopped.record.pos.x > 10.0 && stopped.record.pos.x < 13.0);
    assert!((stopped.record.pos.z - 5.5).abs() < 0.03);
    assert_eq!(stopped.speed, 0.0);
    assert!(carts.disembark(&back.world).is_some());
    assert!(back.world.set_cart_records(&[stopped.record]));
    let partial = out.join("trilho-qa.sav");
    save_game(&back.world, &player, &HashMap::new(), &partial)?;
    let mut reopened = load_game(&partial)?;
    assert!(carts.restore(&reopened.world.take_cart_records()));
    assert_eq!(carts.carts()[0].record, stopped.record);
    assert_eq!(carts.remove(id), Some(stopped.record));
    assert!(carts.remove(id).is_none());
    println!("QA carrinho: percorreu a reta, fez curva, parou em X={:.2} antes da falha; ID {id} reabriu e saiu uma vez.", stopped.record.pos.x);
    Ok(())
}
