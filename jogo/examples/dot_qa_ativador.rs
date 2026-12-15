//! Cena original: trilho ativador desligado ou energizado pela alavanca.
use jogo_voxel::{
    block::{ACTIVATOR_RAIL_OFF, ACTIVATOR_RAIL_ON, AIR, LEVER_OFF, RAIL, STONE},
    chunk::ChunkPos, generation::generate_chunk, item::{ItemRegistry, ItemStack, ITEM_ACTIVATOR_RAIL, ITEM_MINECART},
    math::{IVec3, Vec3}, minecart::CartFleet, redstone::Redstone,
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};
const Y: i32 = 141;
const Z: i32 = 8;
const SENSOR: IVec3 = IVec3::new(15, Y, Z);
const LEVER: IVec3 = IVec3::new(15, Y, Z - 1);
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_ativador <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunks = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    for c in chunks { world.insert_chunk(generate_chunk(seed, c)); }
    for x in 9..=27 {
        for z in 4..=13 {
            world.set_block_quiet(IVec3::new(x, Y-1, z), STONE);
            for y in Y..=Y+5 { world.set_block_quiet(IVec3::new(x,y,z), AIR); }
        }
    }
    for x in 10..=25 { world.set_block_quiet(IVec3::new(x,Y,Z), RAIL); }
    world.set_block_quiet(SENSOR, ACTIVATOR_RAIL_OFF);
    world.set_block_quiet(LEVER, LEVER_OFF);
    world.relight_positions(&chunks);
    let mut carts = CartFleet::default();
    let east = -std::f32::consts::FRAC_PI_2;
    let id = carts.place(&world, IVec3::new(13,Y,Z), east).ok_or("não colocou o carrinho")?;
    assert!(world.set_cart_records(&carts.records().collect::<Vec<_>>()));
    let registry = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_MINECART, 1));
    player.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_ACTIVATOR_RAIL, 6));
    let pos = Vec3::new(12.2, 141.0, 8.5);
    let player = PlayerSave::new(pos, east, -0.43, pos, player);
    let entry = create_world_entry(&out.join("mundos"), "QA trilho ativador", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?.world;
    let rows = back.take_cart_records();
    let mut rs = Redstone::new();
    assert!(carts.restore(&rows) && carts.board(&back, id, pos));
    for _ in 0..150 {
        let near = carts.rider_position().ok_or("desmontou em trilho desligado")?;
        carts.tick(&back, near, 1.0, 0.02);
        assert!(carts.take_safe_ejection().is_none());
    }
    assert!(carts.carts()[0].record.pos.x > 16.0);
    assert_eq!(rs.toggle_lever(&mut back, LEVER), Some(true));
    rs.tick(&mut back, 0.05);
    assert_eq!(back.get_block(SENSOR), ACTIVATOR_RAIL_ON);
    assert!(carts.restore(&rows) && carts.board(&back, id, pos));
    let mut landed = None;
    for _ in 0..150 {
        let near = carts.rider_position().ok_or("perdeu o assento sem destino")?;
        carts.tick(&back, near, 1.0, 0.02);
        if let Some(exit) = carts.take_safe_ejection() {
            assert!(carts.ridden().is_none());
            assert!(back.is_solid(IVec3::new(exit.x.floor() as i32, exit.y.floor() as i32 - 1, exit.z.floor() as i32)));
            landed = Some(exit);
            break;
        }
    }
    let p = landed.ok_or("sem ejeção sobre trilho ligado")?;
    assert!(carts.take_safe_ejection().is_none());
    println!("QA ativador: desligado manteve o assento após X=16; ligado ejetou uma vez com piso em X={:.2} Z={:.2}.", p.x, p.z);
    Ok(())
}
