//! Disposable Java pig mount QA scene. The original world is never read.
use jogo_voxel::{
    block::{AIR,DIRT,GRASS,OAK_FENCE,STONE},chunk::{ChunkPos,WORLD_HEIGHT},
    dye_palette::DyeColor,farm_save::{FarmRecord,restore},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_SADDLE,ITEM_CARROT_ON_A_STICK,ITEM_DIAMOND_SWORD},
    math::{IVec3,Vec3},mobs::{MobKind,nearest_mob_hit},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
pub const NAME:&str="QA montaria de porco";
pub const SLUG:&str="qa-montaria-de-porco";
pub const SEED:u64=20261223;
pub const PIG_ID:u64=(1<<63)|301;

pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);let mut world=World::new(SEED);
    world.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=14).flat_map(|z|(2..=14).map(move |x|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+6<WORLD_HEIGHT);
    for z in 2..=14{for x in 2..=14{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=5{
            let b=if x==12&&(3..=13).contains(&z)&&dy<=4{STONE}
                else if dy==1&&(x==2||x==14||z==2||z==14){OAK_FENCE}
                else{AIR};
            world.set_block_quiet(IVec3::new(x,y+dy,z),b);
        }
    }}
    world.relight_positions(&[cp]);
    let pig=FarmRecord{id:PIG_ID,kind:MobKind::Pig,pos:Vec3::new(8.5,(y+1)as f32,8.5),
        yaw:0.,health:10.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None, extra:None,};
    world.set_farm_records(&[pig]).unwrap();
    let feet=pig.pos+Vec3::new(0.,0.,2.5);let d=pig.pos+Vec3::new(0.,0.4,0.)-Player::new(feet).eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    for (i,item) in [ITEM_SADDLE,ITEM_CARROT_ON_A_STICK,ITEM_SADDLE,ITEM_DIAMOND_SWORD].into_iter().enumerate(){
        state.inventory.slots[i]=Some(ItemStack::new(&items,item,1));
    }
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_porco_montaria <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player)=scene();
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let original=std::fs::read(&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;let player=loaded.player.unwrap();
    assert!(loaded.world.pig_saddle_ids().is_empty());
    assert_eq!(player.survival.inventory.count_item(ITEM_SADDLE),2);
    assert_eq!(player.survival.inventory.count_item(ITEM_CARROT_ON_A_STICK),1);
    let mut mobs=Vec::new();restore(&mut mobs,&loaded.world.farm_records(),0);
    assert_eq!(mobs.len(),1);assert!(!mobs[0].pig_saddled());
    let mut camera=Player::new(player.pos);camera.yaw=player.yaw;camera.pitch=player.pitch;
    let (i,d)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("porco fora da mira")?;
    assert_eq!(mobs[i].id,PIG_ID);assert!(raycast(&loaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=d));
    assert_eq!(loaded.world.get_block(IVec3::new(12,player.pos.y as i32,8)),STONE);
    assert_eq!(std::fs::read(entry.save_path)?,original);
    println!("GENERAL_PIG_PREPARE_OK adult=1 saddles=2 rod=1 wall=1 reopened=1 source_unchanged=1");
    Ok(())
}
