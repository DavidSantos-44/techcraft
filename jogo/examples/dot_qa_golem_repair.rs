// New disposable stage only; never overwrites or modifies an existing directory.
use jogo_voxel::{block::{AIR,STONE,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},
    generation::generate_chunk,golem_repair::{SEED,SLUG,NAME,ROOT_MARKER,WORLD_MARKER,ROOT_MAGIC,WORLD_MAGIC},
    item::{ItemRegistry,ItemStack,ITEM_IRON_INGOT},math::{IVec3,Vec3},mobs::{Mob,MobKind,nearest_mob_hit},
    physics::Player,save::{self,PlayerSave,SaveExtras,VillageSave},shell::{create_world_entry,WorldEntry},
    survival::{GameMode,SurvivalState},village::VillageState,world::World,raycast::raycast};
use std::{collections::HashMap,path::{Path,PathBuf},io::Write};
pub const ID:u64=91012301;
fn create(path:&Path,bytes:&[u8])->std::io::Result<()>{
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;file.sync_all()
}
fn real(path:&Path)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&m.is_dir()
}
pub fn prepare(target:&Path)->Result<WorldEntry,Box<dyn std::error::Error>>{
    if !target.is_absolute()||!target.parent().is_some_and(real){return Err("stage QA sem pai real/absoluto".into());}
    std::fs::create_dir(target)?; // no takeover, even empty existing directory
    let cp=ChunkPos::new(0,0);let mut w=World::new(SEED);w.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().unwrap()+2;
    if y+5>=WORLD_HEIGHT{return Err("altura fixture".into());}
    for x in 2..=13{for z in 2..=13{
        for dy in -3..=0{w.set_block_quiet(IVec3::new(x,y+dy,z),STONE);}
        for dy in 1..=4{
            let edge=x==2||x==13||z==2||z==13;
            w.set_block_quiet(IVec3::new(x,y+dy,z),if edge&&dy==1{OAK_FENCE}else{AIR});
        }
    }}
    w.relight_positions(&[cp]);
    let pos=Vec3::new(8.5,(y+1)as f32,7.5);let feet=Vec3::new(8.5,pos.y,10.5);
    let mut g=Mob::new(MobKind::Golem,pos,ID);g.id=ID;g.health=40.;g.home_center=Some(pos.block_pos());
    let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_IRON_INGOT,4));
    let d=pos+Vec3::new(0.,1.2,0.)-Player::new(feet).eye();let p=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state);
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);
    let village=VillageState::default();
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:Some(VillageSave{state:&village,mobs:&[g]}),
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    save::save_game_extras(&w,&p,&extras,&entry.save_path)?;
    let loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.base_seed,SEED);assert_eq!(loaded.village_mobs.len(),1);
    let g=&loaded.village_mobs[0];assert_eq!((g.id,g.health),(ID,40.));
    let mut camera=Player::new(p.pos);camera.yaw=p.yaw;camera.pitch=p.pitch;
    let (i,t)=nearest_mob_hit(&loaded.village_mobs,camera.eye(),camera.look_dir(),4.).ok_or("golem fora da mira")?;
    assert_eq!(i,0);assert!(t<3.);assert!(raycast(&loaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=t));
    assert_eq!(loaded.player.unwrap().survival.inventory.held().unwrap().count,4);
    create(&target.join(ROOT_MARKER),ROOT_MAGIC)?;
    create(&entry.dir.join(WORLD_MARKER),WORLD_MAGIC)?;
    println!("GOLEM_REPAIR_STAGE_OK seed={SEED} golem=1 health=40 iron=4 signed_root=1 signed_world=1 reopened=1 files=4");
    Ok(entry)
}
#[allow(dead_code)]
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_golem_repair <pasta-nova-absoluta>")?);
    if args.next().is_some(){return Err("informe uma pasta nova".into());}
    prepare(&target)?;Ok(())
}
