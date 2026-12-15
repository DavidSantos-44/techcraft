//! Cena original de trilho detector e lâmpada, na borda de chunk.
use jogo_voxel::{
    block::{AIR, DETECTOR_RAIL_OFF, DETECTOR_RAIL_ON, RAIL, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, STONE},
    chunk::ChunkPos, generation::generate_chunk, item::{ItemRegistry, ItemStack, ITEM_DETECTOR_RAIL, ITEM_MINECART},
    math::{IVec3, Vec3}, minecart::CartFleet, redstone::Redstone,
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};
const Y: i32 = 141;
const Z: i32 = 8;
const DETECTOR: IVec3 = IVec3::new(15, Y, Z);
const LAMP: IVec3 = IVec3::new(15, Y, Z + 1);
fn p(x: i32) -> IVec3 { IVec3::new(x, Y, Z) }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_detector <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunks = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    for c in chunks { world.insert_chunk(generate_chunk(seed, c)); }
    for x in 9..=27 {
        for z in 5..=12 {
            world.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
            for y in Y..=Y + 5 { world.set_block_quiet(IVec3::new(x,y,z), AIR); }
        }
    }
    for x in 10..=25 { world.set_block_quiet(p(x), RAIL); }
    world.set_block_quiet(DETECTOR, DETECTOR_RAIL_OFF);
    world.set_block_quiet(LAMP, REDSTONE_LAMP_OFF);
    world.relight_positions(&chunks);
    let mut carts = CartFleet::default();
    let east = -std::f32::consts::FRAC_PI_2;
    let id = carts.place(&world, DETECTOR, east).ok_or("não colocou o carrinho")?;
    assert!(world.set_cart_records(&carts.records().collect::<Vec<_>>()));
    let registry = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_MINECART, 1));
    player.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_DETECTOR_RAIL, 6));
    let pos = Vec3::new(13.5, 141.0, 8.5);
    let player = PlayerSave::new(pos, east, -0.45, pos, player);
    let entry = create_world_entry(&out.join("mundos"), "QA trilho detector", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?.world;
    assert!(carts.restore(&back.take_cart_records()));
    let mut rs = Redstone::new();
    carts.refresh_loaded_detectors(&back);
    assert_eq!(rs.apply_detector_contacts(&mut back, carts.take_detector_events()), vec![DETECTOR]);
    for c in chunks { rs.revalidate_detector_chunk(&back, c); }
    rs.tick(&mut back, 0.0);
    assert_eq!(back.get_block(DETECTOR), DETECTOR_RAIL_ON);
    assert_eq!(back.get_block(LAMP), REDSTONE_LAMP_ON);
    assert!(carts.board(&back, id, pos));

    let mut crossed = false;
    for _ in 0..200 {
        let near = carts.rider_position().ok_or("perdeu assento")?;
        carts.tick(&back, near, 1.0, 0.02);
        let events = carts.take_detector_events();
        crossed |= events.iter().any(|event| event.cell.is_none());
        rs.apply_detector_contacts(&mut back, events);
        if crossed { break; }
        rs.tick(&mut back, 0.02);
    }
    assert!(crossed && carts.carts()[0].record.pos.x >= 16.0);
    for _ in 0..19 { rs.tick(&mut back, 0.05); }
    assert_eq!(back.get_block(LAMP), REDSTONE_LAMP_ON);
    rs.tick(&mut back, 0.05);
    assert_eq!(back.get_block(DETECTOR), DETECTOR_RAIL_OFF);
    assert_eq!(back.get_block(LAMP), REDSTONE_LAMP_OFF);
    println!("QA detector: carrinho parado ligou a lâmpada ao reabrir; cruzou X=16, sinal ligado até 19 ticks e desligado em 20.");
    Ok(())
}
