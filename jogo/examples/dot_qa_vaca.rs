//! Cena original de ordenha, sem abrir saves normais.
use jogo_voxel::{
    alchemy::EffectKind,
    block::{AIR, GLASS, GRASS, OAK_FENCE, PLANKS},
    breeding::{advance, feed, COURTSHIP_TICKS},
    chunk::ChunkPos,
    farm_save::{restore, snapshot, FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_MILK_BUCKET, ITEM_WHEAT},
    math::{IVec3, Vec3},
    milk::{collect, finish_drinking, BucketUse},
    mobs::{nearest_mob_hit, MobKind},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let target = PathBuf::from(args.next().ok_or("use dot_qa_vaca <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&target)?;
    let seed = 20261212;
    let cp = ChunkPos::from_world(8,8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed,cp));
    let y = (4..=11).flat_map(|z| (4..=11).map(move |x| (x,z)))
        .map(|(x,z)| world.surface_height(x,z)).max().ok_or("sem chão")? + 2;
    for z in 4..=11 {
        for x in 4..=11 {
            let pen = (6..=10).contains(&x) && (5..=9).contains(&z);
            let edge = pen && (x==6 || x==10 || z==5 || z==9);
            let outer = x==4 || x==11 || z==4 || z==11;
            world.set_block_quiet(IVec3::new(x,y,z),if pen { GRASS } else { PLANKS });
            world.set_block_quiet(IVec3::new(x,y+1,z),if edge { GLASS } else if outer { OAK_FENCE } else { AIR });
            world.set_block_quiet(IVec3::new(x,y+2,z),if edge { GLASS } else { AIR });
            world.set_block_quiet(IVec3::new(x,y+3,z),AIR);
        }
    }
    world.relight_positions(&[cp]);
    let cow = FarmRecord { id:(1<<63)|5, kind:MobKind::Cow, pos:Vec3::new(8.5,(y+1) as f32,6.7), yaw:0., health:10., juvenile_ticks:0, cooldown_ticks:0, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None, extra:None, };
    let other = FarmRecord { id:cow.id+2, pos:Vec3::new(9.3,cow.pos.y,7.55), ..cow };
    world.set_farm_records(&[cow,other]).map_err(|e|format!("{e:?}"))?;
    let mut camera = Player::new(Vec3::new(8.5,cow.pos.y,8.55));
    camera.pitch = -0.29;
    let items = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    state.inventory.slots[0] = Some(ItemStack::new(&items,ITEM_BUCKET,1));
    state.inventory.slots[1] = Some(ItemStack::new(&items,ITEM_WHEAT,8));
    state.effects.apply(EffectKind::Speed,0,120.);
    state.effects.apply(EffectKind::Poison,0,120.);
    let player = PlayerSave::new(camera.pos,camera.yaw,camera.pitch,camera.pos,state);
    let entry = create_world_entry(&target.join("mundos"),"QA vacas e leite",seed,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut loaded=back.player.ok_or("jogador não persistiu")?.survival;
    let mut mobs=Vec::new();
    restore(&mut mobs,&back.world.farm_records(),0);
    assert_eq!(mobs.len(),2);
    let (index,dist)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("vaca fora da mira")?;
    assert_eq!(mobs[index].kind,MobKind::Cow);
    assert!(raycast(&back.world,camera.eye(),camera.look_dir(),6.).is_none_or(|hit|hit.distance>=dist));
    assert_eq!(collect(&mut loaded,&items),BucketUse::Applied);
    assert_eq!(loaded.inventory.held().unwrap().item,ITEM_MILK_BUCKET);
    assert_eq!(loaded.effects.iter().count(),2);
    assert_eq!(finish_drinking(&mut loaded,&items),BucketUse::Applied);
    assert_eq!(loaded.inventory.held().unwrap().item,ITEM_BUCKET);
    assert!(loaded.effects.iter().next().is_none());
    for mob in &mut mobs { assert!(feed(mob,ITEM_WHEAT,0)); }
    for t in 1..=COURTSHIP_TICKS { assert!(advance(&mut mobs,&back.world,t,true)); }
    assert_eq!(mobs.len(),3);
    assert!(mobs[2].is_juvenile());
    back.world.set_farm_records(&snapshot(&mobs,COURTSHIP_TICKS)).map_err(|e|format!("{e:?}"))?;
    let check=jogo_voxel::save::game_from_bytes(&jogo_voxel::save::world_to_bytes(&back.world))?;
    assert_eq!(check.world.farm_records().len(),3);
    println!("QA vacas e leite: balde vazio → cheio → vazio; 2 efeitos → 0; 1 bezerro, 3 bovinos no save.");
    Ok(())
}
