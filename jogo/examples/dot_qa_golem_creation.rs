// New private QA room only. Native initial save, no GQA1 before creation.
use jogo_voxel::{block::{AIR,STONE,IRON_BLOCK,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},
    generation::generate_chunk,golem_creation_native_qa::{QA_SEED,QA_SLUG,QA_NAME,QA_ROOT_MARKER,QA_WORLD_MARKER,QA_ROOT_MAGIC,QA_WORLD_MAGIC},
    item::{ItemRegistry,ItemStack,ITEM_CARVED_PUMPKIN,ITEM_STONE,ITEM_IRON_INGOT},math::{IVec3,Vec3},mobs::{Mob,MobKind},
    physics::Player,raycast::raycast,save::{self,PlayerSave,SaveExtras,VillageSave},
    shell::{create_world_entry,WorldEntry},survival::{GameMode,SurvivalState},village::VillageState,world::World};
use std::{collections::HashMap,path::{Path,PathBuf},io::Write};
pub const ORDINARY_ID:u64=91012500;
pub struct Prepared{pub entry:WorldEntry,pub head:IVec3,pub feet:Vec3,pub control:[IVec3;2],pub extra:IVec3}
fn create(path:&Path,bytes:&[u8])->std::io::Result<()>{
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;f.sync_all()
}
fn real_dir(p:&Path)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&m.is_dir()
}
pub fn prepare(root:&Path)->Result<Prepared,Box<dyn std::error::Error>>{
    if !root.is_absolute()||!root.parent().is_some_and(real_dir){return Err("pasta nova absoluta QA".into());}
    std::fs::create_dir(root)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(QA_SEED);w.insert_chunk(generate_chunk(QA_SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().unwrap()+2;
    if y+7>=WORLD_HEIGHT{return Err("altura fixture".into());}
    for x in 2..=13{for z in 2..=13{
        for dy in -2..=0{w.set_block_quiet(IVec3::new(x,y+dy,z),STONE);}
        for dy in 1..=6{
            let edge=x==2||x==13||z==2||z==13;
            w.set_block_quiet(IVec3::new(x,y+dy,z),if edge&&dy==1{OAK_FENCE}else{AIR});
        }
    }}
    let head=IVec3::new(8,y+3,8);
    for x in 7..=9{w.set_block_quiet(IVec3::new(x,y+2,8),IRON_BLOCK);}
    w.set_block_quiet(IVec3::new(8,y+1,8),IRON_BLOCK);
    // Safe elevated viewing/placement pedestal behind the T.
    for x in 7..=9{for z in 10..=12{for dy in 1..=3{w.set_block_quiet(IVec3::new(x,y+dy,z),STONE);}}}
    let control=[IVec3::new(4,y+1,5),IVec3::new(4,y+2,5)];
    for p in control{w.set_block_quiet(p,STONE);}
    let extra=IVec3::new(9,y+4,11);
    w.relight_positions(&[cp]);
    let feet=Vec3::new(8.5,(y+4)as f32,11.5);
    let d=Vec3::new(8.5,(y+3)as f32-0.02,8.5)-Player::new(feet).eye();
    let yaw=(-d.x).atan2(-d.z);let pitch=d.y.atan2(d.x.hypot(d.z));
    let mut camera=Player::new(feet);camera.yaw=yaw;camera.pitch=pitch;
    let hit=raycast(&w,camera.eye(),camera.look_dir(),6.).ok_or("T fora da mira")?;
    assert_eq!(hit.block,IVec3::new(8,y+2,8));assert_eq!(hit.normal,IVec3::new(0,1,0));
    let r=ItemRegistry::new();let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_CARVED_PUMPKIN,1));
    state.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_STONE,2));
    state.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_IRON_INGOT,4));
    let player=PlayerSave::new(feet,yaw,pitch,feet,state);
    let mut ordinary=Mob::new(MobKind::Golem,Vec3::new(4.5,(y+1)as f32,10.5),ORDINARY_ID);
    ordinary.id=ORDINARY_ID;ordinary.home_center=Some(ordinary.pos.block_pos());
    let v=VillageState::default();
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:Some(VillageSave{state:&v,mobs:&[ordinary]}),
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let entry=create_world_entry(&root.join("mundos"),QA_NAME,QA_SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,QA_SLUG);
    save::save_game_extras(&w,&player,&extras,&entry.save_path)?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(head),AIR);assert_eq!(loaded.village_mobs.len(),1);assert_eq!(loaded.village_mobs[0].id,ORDINARY_ID);
    assert_eq!(loaded.player.as_ref().unwrap().survival.inventory.count_item(ITEM_CARVED_PUMPKIN),1);
    assert_eq!(loaded.player.as_ref().unwrap().survival.inventory.count_item(ITEM_IRON_INGOT),4);
    create(&root.join(QA_ROOT_MARKER),QA_ROOT_MAGIC)?;
    create(&entry.dir.join(QA_WORLD_MARKER),QA_WORLD_MAGIC)?;
    println!("GOLEM_CREATION_PREPARE_OK seed={QA_SEED} T_iron=4 head_inventory=1 stone_inventory=2 ordinary_golem=1 markers=2 native_reopened=1 repair_iron4=1");
    Ok(Prepared{entry,head,feet,control,extra})
}
#[allow(dead_code)]
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=PathBuf::from(args.next().ok_or("use dot_qa_golem_creation <pasta-nova-absoluta>")?);
    if args.next().is_some(){return Err("informe uma pasta nova".into());}
    prepare(&root)?;Ok(())
}
