//! One disposable world for three supported animal foods. No player's save is read.
use jogo_voxel::{
    block::{gate_block,AIR,DIRT,GRASS,OAK_FENCE},
    chunk::{ChunkPos,WORLD_HEIGHT},dye_palette::{DANDELION_ITEM,DyeColor},
    farm_save::{FarmRecord,restore},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_POTATO,ITEM_BEETROOT,
        ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS},
    math::{IVec3,Vec3},mobs::{MobKind,mob_def,nearest_mob_hit},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
pub const NAME:&str="QA alimentos do curral";
pub const SLUG:&str="qa-alimentos-do-curral";
pub const SEED:u64=20261222;
pub const ID:u64=(1<<63)|201;
pub const KINDS:[MobKind;3]=[MobKind::Rabbit,MobKind::Pig,MobKind::Chicken];

pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(SEED);
    world.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=14).flat_map(|z|(2..=14).map(move|x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+6<WORLD_HEIGHT);
    for z in 2..=14{for x in 2..=14{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=5{
            let b=if dy!=1{AIR}
                else if z==8 && [4,8,12].contains(&x){gate_block(false,0)}
                else if z<=8&&([2,6,10,14].contains(&x)||z==2||z==8){OAK_FENCE}
                else {AIR};
            world.set_block_quiet(IVec3::new(x,y+dy,z),b);
        }
    }}
    world.relight_positions(&[cp]);
    let mut rows=Vec::new();
    for (pen,kind) in KINDS.into_iter().enumerate(){
        let cx=(4+pen*4)as f32+0.5;
        for (i,dx) in [-0.65,0.65].into_iter().enumerate(){
            rows.push(FarmRecord{id:ID+(pen*4+i*2)as u64,kind,pos:Vec3::new(cx+dx,(y+1)as f32,5.5),
                yaw:0.,health:mob_def(kind).max_health,juvenile_ticks:0,cooldown_ticks:0,sheared:false,
                wool_color:DyeColor::White,egg_seconds_left:None, extra:None,});
        }
    }
    world.set_farm_records(&rows).unwrap();
    let feet=Vec3::new(4.5,(y+1)as f32,10.5);
    let d=Vec3::new(4.5,feet.y+0.8,8.5)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;state.inventory.selected=8;
    for (i,item) in [DANDELION_ITEM,ITEM_POTATO,ITEM_BEETROOT,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_SEEDS,ITEM_MELON_SEEDS].into_iter().enumerate(){
        let slot=if i==8 {9}else{i};state.inventory.slots[slot]=Some(ItemStack::new(&items,item,8));
    }
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_alimentos_curral <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player)=scene();
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;let saved=loaded.player.unwrap();
    let mut mobs=Vec::new();restore(&mut mobs,&loaded.world.farm_records(),0);
    assert_eq!(mobs.len(),6);
    let mut world=loaded.world;
    for (pen,kind) in KINDS.into_iter().enumerate(){
        assert_eq!(mobs.iter().filter(|m|m.kind==kind).count(),2);
        let cx=(4+pen*4)as f32+0.5;
        let gate=IVec3::new(cx.floor()as i32,saved.pos.y as i32,8);
        assert_eq!(jogo_voxel::block::gate_info(world.get_block(gate)),Some((false,0)));
        world.set_block_quiet(gate,gate_block(true,0));
        let mut camera=Player::new(Vec3::new(cx,saved.pos.y,10.5));
        for _ in 0..60{
            if camera.pos.z<7.4{break;}
            camera.update(&world,Vec3::new(0.,0.,-1.),false,false,0.05);
        }
        assert!(camera.pos.z<7.4);
        for mob in mobs.iter().filter(|m|m.kind==kind){
            let d=mob.pos+Vec3::new(0.,mob.def().height/2.,0.)-camera.eye();
            camera.yaw=(-d.x).atan2(-d.z);camera.pitch=d.y.atan2(d.x.hypot(d.z));
            let (i,dist)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("sem mira no animal")?;
            assert_eq!(mobs[i].id,mob.id);
            assert!(raycast(&world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=dist));
        }
    }
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_FARM_FOODS_PREPARE_OK species=3 adults=6 gates=3 reach=6 reopened=1 source_unchanged=1");
    Ok(())
}
