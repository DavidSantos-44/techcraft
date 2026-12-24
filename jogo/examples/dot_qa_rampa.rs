//! Rampa leste na fronteira X=16 entre dois chunks.
use jogo_voxel::{
    block::{rail_shape_at, AIR, RAIL, STONE, RailShape}, chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_MINECART}, math::{IVec3, Vec3},
    minecart::CartFleet, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_rampa <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = [ChunkPos::new(0, 0), ChunkPos::new(1, 0)];
    let mut world = World::new(seed);
    for chunk in cp { world.insert_chunk(generate_chunk(seed, chunk)); }
    for z in 5..=11 { for x in 9..=24 {
        world.set_block_quiet(IVec3::new(x, 140, z), STONE);
        for y in 141..=146 {
            world.set_block_quiet(IVec3::new(x, y, z), if y == 141 && x >= 16 { STONE } else { AIR });
        }
    } }
    for x in 10..=15 { world.set_block_quiet(IVec3::new(x, 141, 8), RAIL); }
    for x in 16..=21 { world.set_block_quiet(IVec3::new(x, 142, 8), RAIL); }
    world.set_block_quiet(IVec3::new(23, 142, 8), RAIL); // lacuna em X=22
    world.relight_positions(&cp);
    let [x, y, z] = [15, 141, 8];
    let shape = rail_shape_at(|[a,b,c]| world.get_block(IVec3::new(a,b,c)), [x,y,z]);
    assert_eq!(shape, RailShape::Ascending(2));
    assert_eq!(shape.edge_height(2), 1);
    let mut carts = CartFleet::default();
    let east = -std::f32::consts::FRAC_PI_2;
    let id = carts.place(&world, IVec3::new(12, 141, 8), east).ok_or("não colocou na linha baixa")?;
    assert!(world.set_cart_records(&carts.records().collect::<Vec<_>>()));
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_MINECART, 1));
    let pos = Vec3::new(10.5, 141.0, 8.5);
    let player = PlayerSave::new(pos, east, -0.41, pos, player);
    let entry = create_world_entry(&out.join("mundos"), "QA carrinho na rampa", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    assert!(carts.restore(&back.world.take_cart_records()));
    assert!(carts.board(&back.world, id, pos));

    let mut raised = false;
    let mut saved_grade = false;
    let mut y_prev = carts.carts()[0].record.pos.y;
    let mut vertical_step = 0.0_f32;
    for _ in 0..450 {
        let near = carts.rider_position().ok_or("perdeu assento na subida")?;
        carts.tick(&back.world, near, 1.0, 0.02);
        let p = carts.carts()[0].record.pos;
        vertical_step = vertical_step.max((p.y - y_prev).abs());
        y_prev = p.y;
        if !saved_grade && (141.43..141.91).contains(&p.y) && p.x < 16.0 {
            assert_eq!(carts.carts()[0].visual_pitch(), std::f32::consts::FRAC_PI_4);
            let saved = carts.carts()[0].record;
            assert!(back.world.set_cart_records(&[saved]));
            let checkpoint = out.join("rampa-qa.sav");
            save_game(&back.world, &player, &HashMap::new(), &checkpoint)?;
            back = load_game(&checkpoint)?;
            assert!(carts.restore(&back.world.take_cart_records()));
            assert_eq!(carts.carts()[0].record, saved);
            // O registro reabre sem piloto; o piloto pode embarcar de novo.
            assert!(carts.board(&back.world, id, p + Vec3::new(-0.3, 0.02, 0.0)));
            saved_grade = true;
        }
        raised |= p.y > 142.0 && p.x > 16.0;
    }
    let above = carts.carts()[0];
    assert!(saved_grade && raised && above.record.pos.x > 20.0 && above.record.pos.x < 22.0);
    assert_eq!(above.visual_pitch(), 0.0);
    assert!(vertical_step < 0.15);
    for _ in 0..300 {
        let near = carts.rider_position().ok_or("perdeu assento na descida")?;
        carts.tick(&back.world, near, -1.0, 0.02);
    }
    assert!(carts.carts()[0].record.pos.x < 15.0 && carts.carts()[0].record.pos.y < 141.1);
    println!("QA rampa: subiu na costura X=16, reabriu no meio, parou antes da falha e desceu de volta; maior passo vertical {vertical_step:.3} bloco.");
    Ok(())
}
