// Cena descartável de coguvacas, sem geração natural nem mundos pessoais.
use jogo_voxel::{block::{AIR,GRASS,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},dye_palette::DyeColor,
    farm_save::{FarmRecord,restore},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BOWL,ITEM_BUCKET,ITEM_SHEARS,ITEM_WHEAT},
    math::{IVec3,Vec3},mobs::{MobKind,nearest_mob_hit},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave,SAVE_VERSION_MOOSHROOM},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};

pub const NAME:&str="QA coguvacas e ensopado";
pub const SLUG:&str="qa-coguvacas-e-ensopado";
pub const SEED:u64=20261212;
pub const RED:u64=(1<<63)|201;
pub const BROWN:u64=RED+2;
pub const COW:u64=RED+4;
pub fn scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(SEED);world.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move |x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+4<WORLD_HEIGHT);
    for z in 2..=13{for x in 2..=13{
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=4{
            let edge=x==2||x==13||z==2||z==13;
            world.set_block_quiet(IVec3::new(x,y+dy,z),if dy==1&&edge{OAK_FENCE}else{AIR});
        }
    }}
    world.relight_positions(&[cp]);
    let red=FarmRecord{id:RED,kind:MobKind::MooshroomRed,pos:Vec3::new(4.5,(y+1)as f32,7.5),yaw:0.,health:8.,
        juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None,extra:None};
    let brown=FarmRecord{id:BROWN,kind:MobKind::MooshroomBrown,pos:Vec3::new(8.5,red.pos.y,7.5),..red};
    let cow=FarmRecord{id:COW,kind:MobKind::Cow,pos:Vec3::new(11.5,red.pos.y,7.5),..red};
    world.set_farm_records(&[red,brown,cow]).unwrap();
    let feet=Vec3::new(4.5,red.pos.y,10.);
    let camera=Player::new(feet);let d=red.pos+Vec3::new(0.,0.8,0.)-camera.eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    for (i,(item,count)) in [(ITEM_BOWL,3),(ITEM_BUCKET,3),(ITEM_SHEARS,1),(ITEM_WHEAT,8)].into_iter().enumerate(){
        state.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}

#[allow(dead_code)]
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_coguvaca <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player)=scene();let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,SAVE_VERSION_MOOSHROOM);
    let mut mobs=Vec::new();restore(&mut mobs,&loaded.world.farm_records(),0);
    assert_eq!(mobs.iter().map(|m|(m.id,m.kind)).collect::<Vec<_>>(),vec![(RED,MobKind::MooshroomRed),(BROWN,MobKind::MooshroomBrown),(COW,MobKind::Cow)]);
    let camera=|pos:Vec3|{let mut p=Player::new(pos);p.yaw=player.yaw;p.pitch=player.pitch;p};
    for m in &mobs{
        let p=camera(Vec3::new(m.pos.x,m.pos.y,10.));
        let (i,d)=nearest_mob_hit(&mobs,p.eye(),p.look_dir(),4.).ok_or("coguvaca fora da mira")?;
        assert_eq!(mobs[i].id,m.id);
        assert!(raycast(&loaded.world,p.eye(),p.look_dir(),6.).is_none_or(|h|h.distance>=d));
    }
    println!("MOOSHROOM_PREPARE_OK red=1 brown=1 cow=1 reach=3 version=66");
    Ok(())
}
