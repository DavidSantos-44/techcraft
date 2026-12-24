//! Bacia descartável para embarque, remada, obstáculo e save.
use jogo_voxel::{
    block::{fluid_block, FluidKind, AIR, STONE, WATER}, boat::BoatFleet,
    chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_OAK_BOAT}, math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_barco <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 1..=14 { for x in 1..=14 {
        world.set_block_quiet(IVec3::new(x, 139, z), STONE);
        for y in 140..=145 {
            let border = x == 1 || x == 14 || z <= 3 || z >= 12;
            let wall = y <= 142 && z == 3;
            let id = if wall || (y == 140 && border) { STONE }
                else if y == 140 { WATER } else { AIR };
            world.set_block_quiet(IVec3::new(x, y, z), id);
        }
    } }
    // Canal esquerdo pré-formado para sentir a corrente no próprio
    // mundo de teste, independente dos ticks de expansão do mapa.
    for level in 1..=4 {
        for x in [4, 5] {
            world.set_block_quiet(IVec3::new(x, 140, 10 - i32::from(level)),
                fluid_block(FluidKind::Water, level, false));
        }
    }
    world.relight_positions(&[chunk]);
    let mut fleet = BoatFleet::default();
    let id = fleet.place(&world, Vec3::new(8.5, 140.6, 9.5), 0.0).ok_or("barco inicial não coube")?;
    world.set_boat_records(&fleet.records().collect::<Vec<_>>())
        .map_err(|_| "registro de barco inválido")?;
    let reg = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_OAK_BOAT, 1));
    let start = Vec3::new(8.5, 141.0, 12.5);
    let player = PlayerSave::new(start, 0.0, -0.43, start, player);
    let entry = create_world_entry(&out.join("mundos"), "QA barco e correnteza", seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;

    let mut back = load_game(&entry.save_path)?;
    let mut fleet = BoatFleet::default();
    assert!(fleet.restore(&back.world.take_boat_records()));
    assert_eq!(fleet.boats()[0].record.id, id);
    let to_hull = Vec3::new(8.5, 141.05, 9.5);
    let eye = start + Vec3::new(0., 1.62, 0.);
    assert_eq!(fleet.target(&back.world, eye, to_hull - eye, 4.0), Some(id));
    assert!(fleet.board(&back.world, id, start));
    assert!(fleet.remove(id).is_none());
    let original = fleet.boats()[0].record.pos.z;
    for _ in 0..240 {
        let near = fleet.rider_position().ok_or("perdeu o assento")?;
        fleet.tick(&back.world, near, Vec3::new(0.0, 0.0, 1.0), 0.025);
    }
    let at_wall = fleet.boats()[0].record;
    assert!(at_wall.pos.z < original - 1.0);
    assert!(at_wall.pos.z >= 4.0 + jogo_voxel::boat::HALF_WIDTH - 0.025);
    assert!(fleet.disembark(&back.world).is_some());
    back.world.set_boat_records(&[at_wall]).map_err(|_| "registro após remar inválido")?;
    let partial = out.join("barco-qa.sav");
    save_game(&back.world, &player, &HashMap::new(), &partial)?;
    let mut reopened = load_game(&partial)?;
    assert!(fleet.restore(&reopened.world.take_boat_records()));
    assert_eq!(fleet.boats()[0].record, at_wall);
    assert_eq!(fleet.remove(id), Some(at_wall));
    assert!(fleet.remove(id).is_none());
    println!("QA barco: embarcou, remou {:.2} blocos, parou na parede, desembarcou; ID {} reabriu e saiu uma vez.", original - at_wall.pos.z, id);
    Ok(())
}
