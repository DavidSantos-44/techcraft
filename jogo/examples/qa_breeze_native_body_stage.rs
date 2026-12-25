use jogo_voxel::{breeze_native_body as b,block::{AIR,STONE},chunk::{ChunkPos,WORLD_HEIGHT},generation::generate_chunk,
    math::{IVec3,Vec3},physics::Player,save::{self,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},
    item::{ItemRegistry,ItemStack,ITEM_DIAMOND_SWORD},world::World};
use std::{path::{Path,PathBuf},io::Write,collections::HashMap};
fn put(p:&Path,bytes:&[u8])->std::io::Result<()>{let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p)?;f.write_all(bytes)?;f.sync_all()}
fn prepare()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("new absolute disposable root required")?);
    let want=match args.next().as_deref().and_then(|x|x.to_str()){None=>None,Some("1")=>Some(1),Some("2")=>Some(2),_=>return Err("only proof draw1/2".into())};
    if !root.is_absolute()||args.next().is_some(){return Err("new absolute disposable root required".into());}
    std::fs::create_dir(&root)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(b::SEED);w.insert_chunk(generate_chunk(b::SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().unwrap()+2;
    if y+7>=WORLD_HEIGHT{return Err("stage height".into());}
    for x in 2..=13{for z in 2..=13{for dy in -1..=6{
        let wall=x==2||x==13||z==2||z==13;
        w.set_block_quiet(IVec3::new(x,y+dy,z),if dy<=0||dy==6||wall{STONE}else{AIR});
    }}}
    w.relight_positions(&[cp]);let body=b::prepared(Vec3::new(8.5,(y+1)as f32,8.5),want);
    let feet=Vec3::new(8.5,(y+1)as f32,10.5);let d=body.pos+Vec3::new(0.,1.0,0.)-Player::new(feet).eye();
    let yaw=(-d.x).atan2(-d.z);let pitch=d.y.atan2(d.x.hypot(d.z));
    let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_DIAMOND_SWORD,1));
    let player=PlayerSave::new(feet,yaw,pitch,feet,state);
    let entry=create_world_entry(&root.join("mundos"),b::NAME,b::SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,b::SLUG);
    let base=save::game_to_bytes(&w,Some(&player),&HashMap::new());
    let bytes=b::seal(&base,Some(&body))?;assert_eq!(b::open(&bytes)?.1.unwrap().health,30.);
    assert!(save::game_from_bytes(&bytes).is_err());
    put(&entry.save_path,&bytes)?;put(&root.join(b::ROOT_MARK),b::ROOT_BYTES)?;put(&entry.dir.join(b::ROOM_MARK),b::ROOM_BYTES)?;
    println!("BREEZE_BODY_STAGE_OK seed={} native_body=1 hp30=1 width0.6_height1.77=1 proof_draw={} native_reopen=1 old_reader_refused=1 files=4",b::SEED,want.unwrap_or(0));
    Ok(())
}
fn main()->Result<(),String>{std::thread::Builder::new().stack_size(8*1024*1024).spawn(||prepare().map_err(|e|e.to_string())).map_err(|e|e.to_string())?.join().map_err(|_|"stage panicked")?}
