//! Signed disposable growth and brushing previews. No ordinary-world
//! selection is persisted. The package contains only these two rooms.
use super::*;
use crate::{breeding::{age,AnimalAge},native_world_clock::{self,Clock},
    slime_population::EngineOccupation,shell::create_world_entry,save::PlayerSave};
use std::io::Write;
const ROOT_FILE:&str="armadillo-growth-bancada.cfg";
const WORLD_FILE:&str="armadillo-growth-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT ARMADILLO GROWTH DISPOSABLE ROOT 1\n";
const ROOM_SIGN:&[u8]=b"TECHCRAFT ARMADILLO GROWTH DISPOSABLE ROOM 1\n";
const GROWTH:&str="Tatu - filhotes e alimento";
const SEED:u64=208;
const DELAY:u16=600;
const AGE:u64=800;
const ID_A:u64=901;
const ID_B:u64=903;
const AT_A:Vec3=Vec3::new(5.5,250.,8.5);
const AT_B:Vec3=Vec3::new(11.5,250.,8.5);
fn plain(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(path:&Path,bytes:&[u8])->bool{
    plain(path,false)&&path.metadata().is_ok_and(|m|m.len()==bytes.len() as u64)&&std::fs::read(path).ok().as_deref()==Some(bytes)
}
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serialização vazia".into());}
    let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    let Some(parent)=path.parent()else{return Ok(false);};
    let mark=parent.join(WORLD_FILE);
    if matches!(mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(false);}
    let root=crate::launch_root::ordinary_end_root().ok_or("raiz descartável requerida")?;
    let slug=crate::shell::sanitize_world_name(GROWTH);
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!marker(&mark,ROOM_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||parent.file_name().and_then(|n|n.to_str())!=Some(slug.as_str())
        ||path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok()
        ||["geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok()){
        return Err("bancada de filhotes inválida".into());
    }
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=SEED||loaded.world.seed!=SEED||loaded.world.dimension!=Dimension::Overworld
        ||loaded.others.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty())
        ||loaded.world.native_clock.is_none()||!loaded.world.armadillo_scute_records().is_empty()
        ||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)||!loaded.village_mobs.is_empty(){
        return Err("estado de filhotes inválido".into());
    }
    let arms=loaded.world.armadillo_records();
    if arms.len()>2||arms.iter().any(|r|r.id!=ID_A&&r.id!=ID_B){return Err("corpos de filhotes inválidos".into());}
    Ok(true)
}
impl App{
    pub(super) fn bind_armadillo_growth_room(&mut self)->Result<(),String>{
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival||self.mobs.len()>2{
            return Err("bancada de filhotes inválida".into());
        }
        for m in self.mobs.iter_mut(){
            if (m.id!=ID_A&&m.id!=ID_B)||!m.select_armadillo_source_threat_qa(){return Err("corpo de filhote inválido".into());}
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;Ok(())
    }
}
fn growth_room(root:&Path)->Result<(),String>{
    write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    let mut w=World::new(SEED);w.generate_area(ChunkPos::new(0,0),2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        let b=if y==249{crate::block::GRASS}else if (y==250||y==251)&&(x==1||x==14||z==3||z==13||x==8){crate::block::GLASS}else{crate::block::AIR};
        w.set_block_quiet(IVec3::new(x,y,z),b);
    }}}
    w.relight_area(ChunkPos::new(0,0));
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    if w.engine_occupation.is_none(){return Err("ocupação recusada".into());}
    let mut a=Mob::new(MobKind::Armadillo,AT_A,ID_A);
    let mut b=Mob::new(MobKind::Armadillo,AT_B,ID_B);
    a.breeding=AnimalAge::Juvenile{until:AGE};b.breeding=AnimalAge::Juvenile{until:AGE};
    if !w.set_armadillo_records(&crate::armadillo::snapshot(&[a,b],0)){return Err("arquivo de filhotes recusado".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),crate::item::ITEM_SPIDER_EYE,24));st.inventory.selected=0;
    let p=AT_A+Vec3::new(0.,0.,2.5);let player=PlayerSave::new(p,0.,-0.55,p,st);
    let entry=create_world_entry(&root.join("mundos"),GROWTH,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes(&w,Some(&player),&HashMap::new()))?;
    write_new(&entry.dir.join(WORLD_FILE),ROOM_SIGN)?;
    Ok(())
}
pub fn prepare_general64_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    armadillo_scute_app::prepare_brush_stage(root,DELAY)?;
    growth_room(root)?;
    println!("GENERAL64_STAGE_OK worlds=2 brush_near_due=600 two_juveniles_age800=1 no_assets=1");Ok(())
}
pub fn general64_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-general64-open-proof.txt"),b"TECHCRAFT GENERAL64 DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    if worlds.len()!=2{return Err("unexpected worlds".into());}
    let brush=worlds.iter().find(|e|e.name==armadillo_scute_app::BRUSH_NAME).ok_or("brush absent")?.clone();
    let growth=worlds.iter().find(|e|e.name==GROWTH).ok_or("growth absent")?.clone();
    let open=|entry:&crate::shell::WorldEntry|->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g64-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.reset_streaming_around_player();Ok(a)
    };
    let mut a=open(&brush)?;
    assert_eq!(a.armadillo_scute_remaining(),Some(DELAY));
    for _ in 0..DELAY-1{a.advance_native_world_clock(0.05);}
    assert_eq!(a.armadillo_scute_remaining(),Some(1));assert!(a.drops.is_empty());
    let p=a.mobs[0].pos;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    assert_eq!(a.held_stack().unwrap().item,crate::item::ITEM_BRUSH);a.use_right(true);
    assert_eq!(a.armadillo_scute_remaining(),Some(1));assert_eq!(a.held_stack().unwrap().durability,Some(48));
    assert_eq!(a.drops.len(),1);let brushed=a.drops.clone();
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open(&brush)?;assert_eq!(a.armadillo_scute_remaining(),Some(1));assert_eq!(a.drops,brushed);
    a.advance_native_world_clock(0.05);let reset=a.armadillo_scute_remaining().unwrap();
    assert!((6000..=11999).contains(&reset));assert_eq!(a.drops.len(),2);
    assert_eq!(a.drops[0],brushed[0]);assert!(a.drops.iter().all(|d|d.stack.item==crate::item::ITEM_ARMADILLO_SCUTE));
    let both=a.drops.clone();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open(&brush)?;assert_eq!(a.armadillo_scute_remaining(),Some(reset));assert_eq!(a.drops,both);drop(a);
    let remaining=|a:&App,id:u64|->u64{
        let m=a.mobs.iter().find(|m|m.id==id).expect("fixture body");
        match age(m,a.farm_clock){AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>0}
    };
    let mut a=open(&growth)?;
    assert!(a.armadillo_scute_room.is_none());assert_eq!(a.mobs.len(),2);
    assert!(a.mobs.iter().all(|m|m.armadillo_source_threat_selected()));
    assert_eq!(remaining(&a,ID_A),AGE);assert_eq!(remaining(&a,ID_B),AGE);
    let p=a.mobs.iter().find(|m|m.id==ID_A).unwrap().pos;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.2,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,23);assert_eq!(remaining(&a,ID_A),720);assert_eq!(remaining(&a,ID_B),AGE);
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,22);assert_eq!(remaining(&a,ID_A),660);assert_eq!(remaining(&a,ID_B),AGE);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open(&growth)?;assert_eq!(remaining(&a,ID_A),660);assert_eq!(remaining(&a,ID_B),AGE);
    assert!(a.mobs.iter().all(|m|m.armadillo_source_threat_selected()));assert_eq!(a.held_stack().unwrap().count,22);
    println!("GENERAL64_OPEN_OK worlds=2 brush_wear16=1 timer_unchanged=1 brush_cold=1 timed_independent=1 reset_cold=1 juvenile_input=2 age800_720_660=1 control800=1 juvenile_cold=1 scoped_reselection=1");Ok(())
}
