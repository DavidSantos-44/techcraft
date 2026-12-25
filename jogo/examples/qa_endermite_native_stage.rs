use jogo_voxel::{endermite_native as em,block::{AIR,STONE},chunk::{ChunkPos,WORLD_HEIGHT},generation::generate_chunk,
    math::{IVec3,Vec3},physics::Player,save::{self,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},
    item::{ItemRegistry,ItemStack,ItemName},world::World};
use std::{path::{Path,PathBuf},io::Write,collections::HashMap};
fn put(p:&Path,b:&[u8])->std::io::Result<()>{let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p)?;f.write_all(b)?;f.sync_all()}
fn prepare()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=PathBuf::from(args.next().ok_or("new absolute root required")?);
    let near_expiry=match args.next(){None=>false,Some(a) if a=="--proof-expiry"=>true,_=>return Err("unknown stage option".into())};
    if !root.is_absolute()||args.next().is_some(){return Err("new absolute root required".into());}
    std::fs::create_dir(&root)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(em::SEED);w.insert_chunk(generate_chunk(em::SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().unwrap()+2;
    if y+7>=WORLD_HEIGHT{return Err("stage height".into());}
    for x in 2..=13{for z in 2..=13{for dy in -1..=6{
        let wall=x==2||x==13||z==2||z==13;
        w.set_block_quiet(IVec3::new(x,y+dy,z),if dy<=0||dy==6||wall{STONE}else{AIR});
    }}}
    w.relight_positions(&[cp]);let body=em::prepared(Vec3::new(8.5,(y+1)as f32,8.5),near_expiry);
    let feet=Vec3::new(8.5,(y+1)as f32,10.5);let d=body.pos+Vec3::new(0.,0.15,0.)-Player::new(feet).eye();
    let yaw=(-d.x).atan2(-d.z);let pitch=d.y.atan2(d.x.hypot(d.z));
    let mut state=SurvivalState::new();
    let mut tag=ItemStack::new(&ItemRegistry::new(),jogo_voxel::masmorra::ETIQUETA,1);
    tag.name=ItemName::new("QA Endermite");state.inventory.slots[0]=Some(tag);
    let player=PlayerSave::new(feet,yaw,pitch,feet,state);
    let entry=create_world_entry(&root.join("mundos"),em::NAME,em::SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,em::SLUG);
    let base=save::game_to_bytes(&w,Some(&player),&HashMap::new());
    let bytes=em::seal(&base,Some(&body))?;assert!(em::open(&bytes)?.1.is_some());
    assert!(save::game_from_bytes(&bytes).is_err());
    put(&entry.save_path,&bytes)?;put(&root.join(em::ROOT_MARK),em::ROOT_BYTES)?;put(&entry.dir.join(em::ROOM_MARK),em::ROOM_BYTES)?;
    println!("ENDERMITE_NATIVE_STAGE_OK seed={} one_body=1 life_ticks={} named_tag=1 native_reopen=1 old_reader_refused=1 files=4",em::SEED,if near_expiry{2398}else{0});
    Ok(())
}
fn main()->Result<(),String>{std::thread::Builder::new().stack_size(8*1024*1024).spawn(||prepare().map_err(|e|e.to_string())).map_err(|e|e.to_string())?.join().map_err(|_|"stage panicked")?}
