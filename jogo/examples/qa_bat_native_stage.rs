use jogo_voxel::{bat_native as bat,block::{AIR,STONE},chunk::{ChunkPos,WORLD_HEIGHT},generation::generate_chunk,
    math::{IVec3,Vec3},physics::Player,save::{self,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::{Path,PathBuf},io::Write,collections::HashMap};
fn put(p:&Path,b:&[u8])->std::io::Result<()>{let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p)?;f.write_all(b)?;f.sync_all()}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("new absolute root required")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("new absolute root required".into());}
    std::fs::create_dir(&root)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(bat::SEED);w.insert_chunk(generate_chunk(bat::SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().unwrap()+2;
    if y+7>=WORLD_HEIGHT{return Err("stage height".into());}
    for x in 2..=13{for z in 2..=13{for dy in -1..=6{
        let wall=x==2||x==13||z==2||z==13;
        w.set_block_quiet(IVec3::new(x,y+dy,z),if dy<=0||dy==6||wall{STONE}else{AIR});
    }}}
    let anchor=IVec3::new(10,y+6,10);let body=bat::roost(&w,anchor).ok_or("invalid roost")?;
    w.relight_positions(&[cp]);
    let feet=Vec3::new(3.5,(y+1)as f32,3.5);let d=body.pos-Player::new(feet).eye();
    let yaw=(-d.x).atan2(-d.z);let pitch=d.y.atan2(d.x.hypot(d.z));
    let player=PlayerSave::new(feet,yaw,pitch,feet,SurvivalState::new());
    let entry=create_world_entry(&root.join("mundos"),bat::NAME,bat::SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,bat::SLUG);
    let base=save::game_to_bytes(&w,Some(&player),&HashMap::new());
    let bytes=bat::seal(&base,Some(&body))?;assert!(bat::open(&bytes)?.1.is_some());
    assert!(save::game_from_bytes(&bytes).is_err());
    put(&entry.save_path,&bytes)?;put(&root.join(bat::ROOT_MARK),bat::ROOT_BYTES)?;put(&entry.dir.join(bat::ROOM_MARK),bat::ROOM_BYTES)?;
    println!("BAT_NATIVE_STAGE_OK seed={} one_body=1 roost=1 native_reopen=1 old_reader_refused=1 files=4",bat::SEED);
    Ok(())
}
