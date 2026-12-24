//! Cenas novas para garrafa e balde; nenhum save pessoal é aberto.
use jogo_voxel::{
    block::{fluid_block, AIR, CAULDRON, CAULDRON_WATER, FluidKind, LAVA, STONE, WATER},
    bucket::{source_in_sight, use_selected, BucketAction},
    chunk::ChunkPos, dimension::Dimension, generation::generate_chunk_for,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_GLASS_BOTTLE, ITEM_LAVA_BUCKET, ITEM_WATER_BOTTLE, ITEM_WATER_BUCKET},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave},
    shell::create_world_entry, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 20261215;
const POS: Vec3 = Vec3::new(5.5, 65.0, 10.5);
const LAVA_POS: IVec3 = IVec3::new(5, 65, 6);
const WATER_POS: IVec3 = IVec3::new(10, 65, 6);
const NETHER_GROUND: IVec3 = IVec3::new(6, 65, 8);
const CAULDRON_POS: IVec3 = IVec3::new(9, 65, 8);

fn scene(dim: Dimension) -> World {
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new_dimension(SEED, dim);
    world.insert_chunk(generate_chunk_for(dim, SEED, chunk));
    for z in 2..=13 { for x in 2..=13 { for y in 63..=70 {
        let wall = x == 2 || x == 13 || z == 2 || z == 13;
        world.set_block_quiet(IVec3::new(x, y, z), if wall || y <= 64 || y == 70 { STONE } else { AIR });
    } } }
    if dim == Dimension::Overworld {
        for x in 4..=11 {
            if x != LAVA_POS.x && x != WATER_POS.x {
                world.set_block_quiet(IVec3::new(x, 65, 6), STONE);
            }
        }
        world.set_block_quiet(LAVA_POS, LAVA);
        world.set_block_quiet(WATER_POS, WATER);
        world.set_block_quiet(IVec3::new(5, 65, 7), fluid_block(FluidKind::Lava, 2, false));
    } else {
        world.set_block_quiet(CAULDRON_POS, CAULDRON);
    }
    world.relight_positions(&[chunk]);
    world
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_recipientes <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let mode = GameMode::Survival;
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_GLASS_BOTTLE, 1));
    state.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_BUCKET, 1));
    let entry = create_world_entry(&out.join("mundos"), "QA garrafa água e lava", SEED, mode.name())?;
    save_game(&scene(Dimension::Overworld), &PlayerSave::new(POS, 0.0, -0.33, POS, state), &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    let mut state = back.player.take().ok_or("sem jogador")?.survival;
    let hit = source_in_sight(&back.world, Vec3::new(5.5, 65.55, 10.5), Vec3::new(0.0, 0.0, -1.0))
        .ok_or("lava atrás do fluxo não foi localizada")?;
    assert_eq!(hit.pos, LAVA_POS);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::FillBottle(hit.pos)).is_none());
    assert_eq!(state.inventory.slots[0].unwrap().item, ITEM_GLASS_BOTTLE);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::FillBottle(WATER_POS)).is_some());
    assert_eq!(state.inventory.slots[0].unwrap().item, ITEM_WATER_BOTTLE);
    assert_eq!(back.world.get_block(WATER_POS), WATER);
    state.inventory.set_selected(1);
    assert!(use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Collect(LAVA_POS)).is_some());
    assert_eq!(state.inventory.slots[1].unwrap().item, ITEM_LAVA_BUCKET);
    assert_eq!(back.world.get_block(LAVA_POS), AIR);

    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_WATER_BUCKET, 1));
    state.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_WATER_BUCKET, 1));
    let entry = create_world_entry(&out.join("mundos"), "QA balde no Nether", SEED, mode.name())?;
    save_game(&scene(Dimension::Infernal), &PlayerSave::new(POS, 0.0, -0.37, POS, state), &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    assert_eq!(back.world.dimension, Dimension::Infernal);
    let mut state = back.player.take().ok_or("sem jogador no Nether")?.survival;
    let result = use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Pour(NETHER_GROUND))
        .ok_or("balde não esvaziou no Nether")?;
    assert!(result.evaporated && result.changed.is_none());
    assert_eq!(state.inventory.slots[0].unwrap().item, ITEM_BUCKET);
    assert_eq!(back.world.get_block(NETHER_GROUND), AIR);
    state.inventory.set_selected(1);
    let result = use_selected(&mut back.world, &mut state.inventory, &reg, mode, BucketAction::Pour(CAULDRON_POS))
        .ok_or("caldeirão recusou água no Nether")?;
    assert!(!result.evaporated && result.changed == Some(CAULDRON_POS));
    assert_eq!(state.inventory.slots[1].unwrap().item, ITEM_BUCKET);
    assert_eq!(back.world.get_block(CAULDRON_POS), CAULDRON_WATER);
    println!("QA recipientes: garrafa rejeitou lava, aceitou água e preservou a fonte; no Nether, água só ficou no caldeirão.");
    Ok(())
}
