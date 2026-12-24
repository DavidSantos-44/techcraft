//! Curral original para conferir a tesoura, sem ler mundos pessoais.
use jogo_voxel::{
    block::{AIR, DIRT, GLASS, GRASS, OAK_FENCE, PLANKS},
    chunk::ChunkPos,
    farm_save::{restore, snapshot, FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_SHEARS, ITEM_WOOL},
    math::{IVec3, Vec3},
    mobs::{nearest_mob_hit, update_mobs, MobKind},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shearing::{apply_graze, shear_held},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let target = PathBuf::from(args.next().ok_or("use dot_qa_tesoura <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&target)?;
    let seed = 20261212;
    let cp = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, cp));
    let y = (4..=11).flat_map(|z| (4..=11).map(move |x| (x, z)))
        .map(|(x, z)| world.surface_height(x, z)).max().ok_or("sem chão")? + 2;
    for z in 4..=11 {
        for x in 4..=11 {
            let pen = (6..=9).contains(&x) && (5..=9).contains(&z);
            let edge = pen && (x == 6 || x == 9 || z == 5 || z == 9);
            let outer = x == 4 || x == 11 || z == 4 || z == 11;
            world.set_block_quiet(IVec3::new(x,y,z), if pen { GRASS } else { PLANKS });
            world.set_block_quiet(IVec3::new(x,y+1,z), if edge { GLASS } else if outer { OAK_FENCE } else { AIR });
            world.set_block_quiet(IVec3::new(x,y+2,z), if edge { GLASS } else { AIR });
            world.set_block_quiet(IVec3::new(x,y+3,z), AIR);
        }
    }
    world.relight_positions(&[cp]);
    let a = FarmRecord {
        id: (1<<63)|1, kind: MobKind::Sheep,
        pos: Vec3::new(8.0,(y+1) as f32,7.05), yaw: 3.14,
        health: 8., juvenile_ticks: 0, cooldown_ticks: 0, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None,
        extra: None,
    };
    world.set_farm_records(&[a]).map_err(|e| format!("curral: {e:?}"))?;
    let mut camera = Player::new(Vec3::new(8.0,a.pos.y,8.35));
    camera.pitch = -0.38;
    let items = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&items,ITEM_SHEARS,1));
    let data = PlayerSave::new(camera.pos,camera.yaw,camera.pitch,camera.pos,state.clone());
    let entry = create_world_entry(&target.join("mundos"),"QA tesoura e lã",seed,GameMode::Survival.name())?;
    save_game(&world,&data,&HashMap::new(),&entry.save_path)?;

    let mut reloaded = load_game(&entry.save_path)?;
    let mut mobs = Vec::new();
    restore(&mut mobs,&reloaded.world.farm_records(),0);
    let (index,dist) = nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("ovelha não fica na mira")?;
    assert!(raycast(&reloaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|hit| hit.distance >= dist));
    let cut = shear_held(&mut mobs[index],&mut state,&items).ok_or("tesoura não colheu lã")?;
    assert_eq!(cut.wool.item,ITEM_WOOL);
    assert!((1..=3).contains(&cut.wool.count));
    assert_eq!(state.inventory.held().unwrap().durability,Some(237));
    assert!(shear_held(&mut mobs[index],&mut state,&items).is_none());
    reloaded.world.set_farm_records(&snapshot(&mobs,0)).map_err(|e| format!("curral: {e:?}"))?;
    let mut check = jogo_voxel::save::game_from_bytes(&jogo_voxel::save::world_to_bytes(&reloaded.world))?;
    let mut reopened = Vec::new();
    restore(&mut reopened,&check.world.farm_records(),0);
    assert!(reopened[0].is_sheared());
    let (mut requests, mut grass_ticks, mut graze_ticks) = (0,0,0);
    let grazed = (1..=2400).find_map(|tick| {
        let out = update_mobs(&mut reopened,&check.world,camera.pos,true,0.5,0.05);
        requests += out.wool_grazes.len();
        let m = &reopened[0];
        grass_ticks += usize::from(check.world.get_block(m.pos.block_pos() + IVec3::new(0,-1,0)) == GRASS);
        graze_ticks += usize::from(m.state == jogo_voxel::mobs::MobState::Graze);
        if tick == 1 || tick % 400 == 0 {
            eprintln!("{tick}: sheep {:?} ground {:?} requests {requests}, {graze_ticks} graze and {grass_ticks} grass ticks",m.pos,check.world.get_block(m.pos.block_pos() + IVec3::new(0,-1,0)));
        }
        out.wool_grazes.into_iter()
            .find_map(|req| apply_graze(&mut reopened,&mut check.world,req))
            .map(|pos| (tick,pos))
    });
    let (tick,dirt)=grazed.ok_or("a ovelha não pastou no curral em 2 min simulados")?;
    assert_eq!(check.world.get_block(dirt),DIRT);
    assert!(!reopened[0].is_sheared());
    let recut = shear_held(&mut reopened[0],&mut state,&items).ok_or("lã não voltou após pastejo")?;
    assert_eq!(state.inventory.held().unwrap().durability,Some(236));
    println!("QA tesoura e lã: {} lã(s), 238→237 usos; 237 após tentativa repetida; sem lã ao reabrir; pastou em {tick} ticks; {} lã(s) na segunda colheita, 236 usos",cut.wool.count,recut.wool.count);
    Ok(())
}
