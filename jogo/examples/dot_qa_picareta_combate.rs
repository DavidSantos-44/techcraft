use std::{collections::HashMap, path::PathBuf};
use jogo_voxel::{
    block::{AIR, COBBLESTONE, GRASS, OAK_FENCE}, chunk::ChunkPos,
    farm_save::{restore, FarmRecord}, generation::generate_chunk,
    item::{attack_damage, ItemRegistry, ItemStack, ITEM_IRON_PICKAXE},
    math::{IVec3, Vec3}, mobs::{nearest_mob_hit, MobKind}, physics::Player,
    raycast::raycast, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{damage_held_on_melee_hit, damage_held_tool, GameMode, SurvivalState},
    world::World,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_picareta_combate <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::new(0, 0);
    let mut w = World::new(seed);
    w.insert_chunk(generate_chunk(seed, chunk));
    let floor = (5..=11).flat_map(|x| (5..=11).map(move |z| (x,z)))
        .map(|(x,z)| w.surface_height(x,z)).max().unwrap() + 3;
    for x in 5..=11 {
        for z in 5..=11 {
            w.set_block_quiet(IVec3::new(x,floor,z),GRASS);
            for y in floor+1..=floor+4 {
                let edge = x==5 || x==11 || z==5 || z==11;
                w.set_block_quiet(IVec3::new(x,y,z), if y==floor+1 && edge {OAK_FENCE} else {AIR});
            }
        }
    }
    w.set_block_quiet(IVec3::new(9,floor+1,8),COBBLESTONE);
    w.relight_positions(&[chunk]);
    let y = (floor+1) as f32;
    let cow = FarmRecord {
        id: (1<<63)|1, kind: MobKind::Cow, pos: Vec3::new(8.5,y,7.0), yaw: 0.,
        health: 10., juvenile_ticks: 0, cooldown_ticks: 0, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None,
        extra: None,
    };
    w.set_farm_records(&[cow]).unwrap();
    let registry = ItemRegistry::new();
    let mut s = SurvivalState::new();
    let mut p = ItemStack::new(&registry, ITEM_IRON_PICKAXE, 1);
    p.durability = Some(2);
    s.inventory.slots[0] = Some(p);
    s.inventory.slots[1] = Some(p);
    let camera = Vec3::new(8.5,y,8.55);
    let pitch = -0.37;
    let entry = create_world_entry(&out.join("mundos"),"QA picareta e durabilidade",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(camera,0.,pitch,camera,s),&HashMap::new(),&entry.save_path)?;
    let loaded = load_game(&entry.save_path)?;
    let mut mobs = Vec::new();
    restore(&mut mobs, &loaded.world.farm_records(), 0);
    let mut body = Player::new(camera);
    body.pitch = pitch;
    let (id,dist) = nearest_mob_hit(&mobs,body.eye(),body.look_dir(),3.8).ok_or("vaca não está na mira")?;
    assert!(raycast(&loaded.world,body.eye(),body.look_dir(),6.).is_none_or(|hit| hit.distance >= dist));
    let mut current = loaded.player.unwrap().survival;
    let mut legacy = current.clone();
    assert!(!damage_held_tool(&mut legacy,&registry));
    assert_eq!(legacy.inventory.slots[0].unwrap().durability,Some(1));
    let hp = mobs[id].health;
    mobs[id].hurt(attack_damage(current.inventory.held(),&registry),body.look_dir());
    assert!(mobs[id].health<hp);
    assert!(damage_held_on_melee_hit(&mut current,&registry));
    assert!(current.inventory.slots[0].is_none());
    current.inventory.selected = 1;
    assert!(!damage_held_tool(&mut current,&registry));
    assert_eq!(current.inventory.slots[1].unwrap().durability,Some(1));
    println!("Save reaberto: mira e golpe alcançam a vaca; picareta 2→quebra (legado 2→1); mineração preservada 2→1.");
    Ok(())
}
