//! Cena original: acionamento, alcance de energia e frenagem.
use jogo_voxel::{
    block::{AIR, LEVER_OFF, POWERED_RAIL_OFF, POWERED_RAIL_ON, RAIL, STONE},
    chunk::ChunkPos, generation::generate_chunk, item::{ItemRegistry, ItemStack, ITEM_MINECART, ITEM_POWERED_RAIL},
    math::{IVec3, Vec3}, minecart::CartFleet, redstone::Redstone,
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};
const Y: i32 = 141;
const Z: i32 = 8;
const LEVER: IVec3 = IVec3::new(12, Y, Z - 1);
fn p(x: i32) -> IVec3 { IVec3::new(x, Y, Z) }
fn settle(rs: &mut Redstone, world: &mut World, carts: &mut CartFleet) {
    for _ in 0..120 {
        for pos in rs.tick(world, 0.05) {
            if world.get_block(pos) == POWERED_RAIL_ON { carts.wake_powered_rail(pos); }
        }
        if rs.pending() == 0 { return; }
    }
    panic!("Sinal do trilho não estabilizou");
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_energizado <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunks = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    for c in chunks { world.insert_chunk(generate_chunk(seed, c)); }
    for x in 8..=28 {
        for z in 5..=13 {
            world.set_block_quiet(IVec3::new(x, Y-1, z), STONE);
            for y in Y..=Y+5 { world.set_block_quiet(IVec3::new(x,y,z), AIR); }
        }
    }
    world.set_block_quiet(p(11), STONE);
    for x in 12..=23 { world.set_block_quiet(p(x), POWERED_RAIL_OFF); }
    for x in 24..=27 { world.set_block_quiet(p(x), RAIL); }
    world.set_block_quiet(LEVER, LEVER_OFF);
    world.relight_positions(&chunks);
    let mut carts = CartFleet::default();
    let east = -std::f32::consts::FRAC_PI_2;
    assert!(carts.place(&world, p(12), east).is_some());
    assert!(world.set_cart_records(&carts.records().collect::<Vec<_>>()));
    let registry = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_MINECART, 1));
    player.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_POWERED_RAIL, 16));
    let pos = Vec3::new(11.2, 141.0, 6.2);
    let player = PlayerSave::new(pos, -2.45, -0.63, pos, player);
    let entry = create_world_entry(&out.join("mundos"), "QA trilho energizado", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?.world;
    assert!(carts.restore(&back.take_cart_records()));
    let mut redstone = Redstone::new();
    redstone.revalidate_loaded_powered_rails(&back);
    settle(&mut redstone, &mut back, &mut carts);
    assert_eq!(redstone.toggle_lever(&mut back, LEVER), Some(true));
    settle(&mut redstone, &mut back, &mut carts);
    assert!((12..=20).all(|x| back.get_block(p(x)) == POWERED_RAIL_ON));
    assert_eq!(back.get_block(p(21)), POWERED_RAIL_OFF);
    let mut peak = 0.0_f32;
    for _ in 0..450 {
        let near = carts.carts()[0].record.pos;
        carts.tick(&back, near, 0.0, 0.02);
        peak = peak.max(carts.carts()[0].speed.abs());
    }
    let stopped = carts.carts()[0];
    assert!(peak > 5.5 && stopped.speed == 0.0);
    assert!((21.0..24.0).contains(&stopped.record.pos.x), "{:?}", stopped);
    assert_eq!(redstone.toggle_lever(&mut back, LEVER), Some(false));
    settle(&mut redstone, &mut back, &mut carts);
    assert!((12..=23).all(|x| back.get_block(p(x)) == POWERED_RAIL_OFF));
    println!("QA trilho energizado: 9 ligados (direto + 8), velocidade de pico {peak:.2} blocos/s, freou em X={:.2}; desligou 12/12.", stopped.record.pos.x);
    Ok(())
}
