// Bancada natural de interação, sem congelar IA e sem carregar mundos normais.
use jogo_voxel::{
    block::{gate_block, AIR, GLASS, GRASS, OAK_FENCE, PLANKS},
    chunk::ChunkPos,
    farm_save::FarmRecord,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_WHEAT},
    math::{IVec3, Vec3},
    mobs::MobKind,
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

pub const SEED: u64 = 20261212;
pub const NAME: &str = "QA reteste vacas e leite";
pub const ADULT: u64 = (1 << 63) | 5;

pub fn scene() -> (World, PlayerSave, IVec3) {
    let cp = ChunkPos::from_world(8, 8);
    let mut world = World::new(SEED);
    world.insert_chunk(generate_chunk(SEED, cp));
    let floor = (4..=12)
        .flat_map(|z| (4..=12).map(move |x| (x, z)))
        .map(|(x, z)| world.surface_height(x, z))
        .max()
        .unwrap()
        + 2;
    let gate = IVec3::new(8, floor + 1, 6);
    for z in 4..=12 {
        for x in 4..=12 {
            world.set_block_quiet(IVec3::new(x, floor, z), GRASS);
            for dy in 1..=4 {
                let id = match (x, z, dy) {
                    (8, 6, 1) => gate_block(false, 2),
                    (6 | 10, 6, 1 | 2) | (7..=9, 5, 1 | 2) => GLASS,
                    (7..=9, 7, 1) => OAK_FENCE,
                    // Plataforma alta para mirar por cima, não através do vidro.
                    (5..=11, 8..=10, 1) => PLANKS,
                    _ => AIR,
                };
                world.set_block_quiet(IVec3::new(x, floor + dy, z), id);
            }
        }
    }
    world.relight_positions(&[cp]);
    let cow = FarmRecord {
        id: ADULT,
        kind: MobKind::Cow,
        pos: Vec3::new(7.5, (floor + 1) as f32, 6.5),
        yaw: 0.,
        health: 10.,
        juvenile_ticks: 0,
        cooldown_ticks: 0,
        egg_seconds_left: None,
        sheared: false,
        wool_color: jogo_voxel::dye_palette::DyeColor::White,
        extra: None,
    };
    let other = FarmRecord {
        id: cow.id + 2,
        pos: Vec3::new(9.5, cow.pos.y, 6.5),
        ..cow
    };
    world.set_farm_records(&[cow, other]).unwrap();
    let feet = Vec3::new(8.5, (floor + 2) as f32, 8.35);
    let camera = Player::new(feet);
    let v = cow.pos + Vec3::new(0., 0.9, 0.) - camera.eye();
    let yaw = (-v.x).atan2(-v.z);
    let pitch = v.y.atan2((v.x * v.x + v.z * v.z).sqrt());
    let items = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BUCKET, 1));
    state.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_WHEAT, 8));
    state.inventory.slots[2] = Some(ItemStack::new(&items, ITEM_BUCKET, 3));
    (world, PlayerSave::new(feet, yaw, pitch, feet, state), gate)
}

#[allow(dead_code)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_vaca_reteste <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe apenas uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let worlds = out.join("mundos");
    let (world, player, gate) = scene();
    let entry = create_world_entry(&worlds, NAME, SEED, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let saved = load_game(&entry.save_path)?;
    assert_eq!(saved.player.as_ref(), Some(&player));
    assert_eq!(saved.world.farm_records(), world.farm_records());
    assert_eq!(saved.world.get_block(gate), gate_block(false, 2));
    assert_eq!(list_worlds(&worlds).len(), 1);
    println!("{NAME}: 2 vacas adultas em baias contíguas, portão central fechado, posição {:?}, slots balde/trigo/3 baldes, save reaberto",player.pos);
    Ok(())
}
