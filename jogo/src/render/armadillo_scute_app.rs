//! Signed, disposable adult scute countdown. Completed world ticks
//! own the selected body clock; pause/inactive chunks do not consume it.
//! ASC1 stores the exact pending state; no normal world activation.
use super::*;
use std::io::Write;
use crate::{armadillo_scute::{Record,Tick},native_world_clock::{self,Clock},
    slime_spawn::SchedulerRandom,slime_population::EngineOccupation,
    shell::create_world_entry,save::PlayerSave};
const ROOT_FILE:&str="armadillo-scute-bancada.cfg";
const WORLD_FILE:&str="armadillo-scute-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT ARMADILLO SCUTE DISPOSABLE ROOT 1\n";
const ROOM_SIGN:&[u8]=b"TECHCRAFT ARMADILLO SCUTE DISPOSABLE ROOM 1\n";
pub(super) const NAME:&str="Tatu - escamas em tempo";
#[cfg(feature="qa-general64-stage")] pub(super) const BRUSH_NAME:&str="Tatu - pincel e escama";
#[cfg(feature="qa-general64-stage")] const BRUSH_SIGN:&[u8]=b"TECHCRAFT ARMADILLO BRUSH DISPOSABLE ROOM 1\n";
const SEED:u64=207;const ID:u64=901;const INITIAL:u16=30;
pub(super) const AT:Vec3=Vec3::new(8.5,250.,8.5);
pub(super) struct Scope{rows:Vec<Record>,last:u64,invalid:bool}
fn plain(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(path:&Path,bytes:&[u8])->bool{
    plain(path,false)&&path.metadata().is_ok_and(|m|m.len()==bytes.len()as u64)&&std::fs::read(path).ok().as_deref()==Some(bytes)
}
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("escamas: serialização vazia".into());}
    let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;
    file.write_all(bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())
}
fn scoped(path:&Path)->Result<bool,String>{
    let Some(parent)=path.parent()else{return Ok(false);};
    let mark=parent.join(WORLD_FILE);
    if matches!(mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){
        if save::armadillo_scute_header(path){return Err("ASC1 fora da bancada assinada; arquivo mantido.".into());}
        return Ok(false);
    }
    let root=crate::launch_root::ordinary_end_root().ok_or("raiz descartável requerida")?;
    let (name,sign)=(NAME,ROOM_SIGN);
    #[cfg(feature="qa-general64-stage")]
    let (name,sign)=if marker(&mark,BRUSH_SIGN){(BRUSH_NAME,BRUSH_SIGN)}else{(name,sign)};
    let slug=crate::shell::sanitize_world_name(name);
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!marker(&mark,sign)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path)
        ||parent.file_name().and_then(|n|n.to_str())!=Some(slug.as_str())
        ||path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok()
        ||["geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok()){
        return Err("bancada ASC1 inválida".into());
    }
    Ok(true)
}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !scoped(path)?{return Ok(false);}
    let loaded=save::load_game(path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=SEED||loaded.world.seed!=SEED||loaded.world.dimension!=Dimension::Overworld
        ||loaded.others.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty()||!o.world.armadillo_scute_records().is_empty())||loaded.world.native_clock.is_none()
        ||loaded.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival)
        ||!loaded.village_mobs.is_empty(){return Err("estado de escamas inválido".into());}
    let arms=loaded.world.armadillo_records();let rows=loaded.world.armadillo_scute_records();
    if arms.len()>1||arms.len()!=rows.len()||arms.iter().any(|r|r.id!=ID)
        ||rows.iter().any(|r|r.id!=ID){return Err("tatu/contador ausente ou duplicado".into());}
    Ok(true)
}
impl App{
    #[cfg(feature="qa-general63-stage")]
    pub(super) fn armadillo_scute_remaining(&self)->Option<u16>{self.armadillo_scute_room.as_ref()?.rows.first().map(|r|r.remaining)}
    pub(super) fn bind_armadillo_scute_room(&mut self)->Result<(),String>{
        let last=self.native_clock.ok_or("relógio ausente")?.simulated_ticks();
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld||self.inactive.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty()||!o.world.armadillo_scute_records().is_empty())
            ||self.survival.mode!=GameMode::Survival{return Err("estado da bancada inválido".into());}
        let rows=self.world.take_armadillo_scute_records();
        if self.mobs.len()!=rows.len()||rows.len()>1{return Err("corpo/contador inválido".into());}
        for record in &rows{
            let m=self.mobs.iter_mut().find(|m|m.id==record.id).ok_or("corpo ausente")?;
            if record.id!=ID||!m.select_armadillo_source_threat_qa(){return Err("tatu não admitido".into());}
        }
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        self.armadillo_scute_room=Some(Scope{rows,last,invalid:false});Ok(())
    }
    pub(super) fn complete_armadillo_scute_ticks(&mut self,before:u64,clock:Clock){
        let Some(mut scope)=self.armadillo_scute_room.take()else{return;};
        let end=clock.simulated_ticks();
        if scope.invalid||scope.last!=before||end<before||end-before>2||self.world.dimension!=Dimension::Overworld||self.inactive.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty()||!o.world.armadillo_scute_records().is_empty()){
            scope.invalid=true;self.armadillo_scute_room=Some(scope);return;
        }
        for tick in before.saturating_add(1)..=end{
            // These persistent bodies don't despawn at a chunk border.
            // If a body was removed after a death, discard only its
            // own clock and never produce a scute from a ghost.
            scope.rows.retain(|r|self.mobs.iter().any(|m|m.id==r.id&&m.health>0.));
            for row in &mut scope.rows{
                let m=self.mobs.iter().find(|m|m.id==row.id).unwrap();
                let p=m.pos.block_pos();let cp=ChunkPos::from_world(p.x,p.z);
                let active=self.world.is_resident(p)&&self.streamer.is_active(cp);
                let mut rng=SchedulerRandom::for_chunk(self.world.seed^row.id^0x7363757465,tick,cp);
                if row.tick(m,active,&self.items,&mut self.drops,&mut rng).is_none(){
                    // Storage capacity refusal leaves due state intact;
                    // no count loss or duplicate. Retry only on later
                    // completed active ticks.
                    crate::diag::warn("Escama: terminal pendente; arquivo de chão recusado.");
                }
            }
        }
        scope.last=end;self.armadillo_scute_room=Some(scope);
    }
    pub(super) fn archive_armadillo_scute_room(&mut self)->bool{
        let Some(scope)=self.armadillo_scute_room.as_mut()else{return self.world.armadillo_scute_records().is_empty();};
        if scope.invalid||self.world.dimension!=Dimension::Overworld||self.inactive.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty()||!o.world.armadillo_scute_records().is_empty())
            ||self.native_clock.is_none_or(|c|c.simulated_ticks()!=scope.last){return false;}
        scope.rows.retain(|r|self.mobs.iter().any(|m|m.id==r.id&&m.health>0.));
        if self.world.armadillo_records().len()!=scope.rows.len(){return false;}
        self.world.set_armadillo_scute_records(&scope.rows)
    }
}
pub(super) fn prepare_stage(root:&Path,delay:u16)->Result<crate::shell::WorldEntry,String>{
    prepare_stage_with_item(root,delay,false,NAME,ROOM_SIGN)
}
#[cfg(feature="qa-general64-stage")]
pub(super) fn prepare_brush_stage(root:&Path,delay:u16)->Result<crate::shell::WorldEntry,String>{
    prepare_stage_with_item(root,delay,true,BRUSH_NAME,BRUSH_SIGN)
}
fn prepare_stage_with_item(root:&Path,delay:u16,brush:bool,name:&str,sign:&[u8])->Result<crate::shell::WorldEntry,String>{
    write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    let mut world=World::new(SEED);world.generate_area(ChunkPos::new(0,0),2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        world.set_block_quiet(IVec3::new(x,y,z),if y==249{crate::block::GRASS}else{crate::block::AIR});
    }}}
    world.relight_area(ChunkPos::new(0,0));
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"clock stage")?;
    if !native_world_clock::prepare_ordinary_preview(&mut world,clock){return Err("clock refusado".into());}
    world.engine_occupation=EngineOccupation::new(clock);
    let arm=Mob::new(MobKind::Armadillo,AT,ID);
    // Disposable near-due snapshot; the interval itself is tested
    // independently at all 6000 possible draws.
    if !world.set_armadillo_records(&crate::armadillo::snapshot(&[arm],0))||
        !world.set_armadillo_scute_records(&[Record{id:ID,remaining:delay}]){return Err("archive stage refusado".into());}
    let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),if brush{crate::item::ITEM_BRUSH}else{crate::item::ITEM_STONE_SWORD},1));st.inventory.selected=if brush{0}else{8};
    let p=AT+Vec3::new(0.,0.,2.5);let player=PlayerSave::new(p,0.,-0.47,p,st);
    let entry=create_world_entry(&root.join("mundos"),name,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    write_new(&entry.save_path,&save::game_to_bytes(&world,Some(&player),&HashMap::new()))?;
    write_new(&entry.dir.join(WORLD_FILE),sign)?;
    assert!(save::armadillo_scute_header(&entry.save_path));Ok(entry)
}
pub fn armadillo_scute_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-armadillo-scute-proof.txt"),b"TECHCRAFT ARMADILLO SCUTE DISPOSABLE PROCESS 1\n")
        ||!std::fs::read_dir(root.join("mundos")).is_ok_and(|mut d|d.next().is_none()){return Err("disposable proof required".into());}
    let entry=prepare_stage(root,INITIAL)?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-scute-audio.cfg"))));
    let open=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
    };
    let clock=|a:&App|a.armadillo_scute_room.as_ref().unwrap().rows[0].remaining;
    let mut a=open()?;assert_eq!(clock(&a),INITIAL);assert!(a.mobs[0].armadillo_source_threat_selected());
    a.screen=ShellScreen::Paused;for _ in 0..5{a.advance_native_world_clock(0.1);}
    assert_eq!(clock(&a),INITIAL);a.screen=ShellScreen::Playing;
    for _ in 0..usize::from(INITIAL-1){a.advance_native_world_clock(0.05);}
    assert_eq!(clock(&a),1);assert!(a.drops.is_empty());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(clock(&a),1);assert!(a.drops.is_empty());
    a.advance_native_world_clock(0.05);
    assert!((6000..=11999).contains(&clock(&a)));assert_eq!(a.drops.len(),1);
    assert_eq!(a.drops[0].stack.item,crate::item::ITEM_ARMADILLO_SCUTE);assert_eq!(a.drops[0].stack.count,1);
    let remaining=clock(&a);let drops=a.drops.clone();
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(clock(&a),remaining);assert_eq!(a.drops,drops);assert!(a.mobs[0].armadillo_source_threat_selected());
    a.advance_native_world_clock(0.05);assert_eq!(clock(&a),remaining-1);assert_eq!(a.drops,drops);
    // An unmarked copy of the exact save must refuse before altering
    // the currently active signed room, and the copied file is unchanged.
    let foreign=root.join("mundos").join("foreign-scute");std::fs::create_dir(&foreign).map_err(|e|e.to_string())?;
    let foreign=foreign.join(crate::shell::WORLD_SAVE_FILE);let bytes=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    write_new(&foreign,&bytes)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).unwrap(),bytes);
    assert_eq!(clock(&a),remaining-1);
    println!("ARMADILLO_SCUTE_APP_OK signed=1 active_ticks=30 paused_no_tick=1 pending_cold=1 due_once=1 reset_cold=1 no_replay=1 foreign_refused=1");
    Ok(())
}

// Isolated actual signed brush + timed shedding transaction. The
// periodic counter is independent of the player-triggered brushing.
#[cfg(feature="qa-armadillo-brush-atomic")]
pub fn armadillo_brush_clock_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    if !marker(&root.join("qa-armadillo-brush-clock-proof.txt"),b"TECHCRAFT ARMADILLO BRUSH CLOCK DISPOSABLE PROCESS 1\n")
        ||!std::fs::read_dir(root.join("mundos")).is_ok_and(|mut d|d.next().is_none()){return Err("disposable proof required".into());}
    let entry=prepare_stage(root,INITIAL)?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-brush-clock-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;a.ui_open=false;
        a.reset_streaming_around_player();Ok(a)
    };
    let clock=|a:&App|a.armadillo_scute_room.as_ref().unwrap().rows[0].remaining;
    let mut a=open()?;
    for _ in 0..usize::from(INITIAL-1){a.advance_native_world_clock(0.05);}
    assert_eq!(clock(&a),1);assert!(a.drops.is_empty());
    let p=a.mobs[0].pos;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_BRUSH,1));
    a.use_right(true);
    assert_eq!(clock(&a),1);assert_eq!(a.held_stack().unwrap().durability,Some(48));
    assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_ARMADILLO_SCUTE);
    let brushed=a.drops.clone();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(clock(&a),1);assert_eq!(a.drops,brushed);assert_eq!(a.held_stack().unwrap().durability,Some(48));
    a.advance_native_world_clock(0.05);let reset=clock(&a);assert!((6000..=11999).contains(&reset));
    assert_eq!(a.drops.len(),2);assert_eq!(a.drops[0],brushed[0]);assert_eq!(a.drops[1].stack.item,crate::item::ITEM_ARMADILLO_SCUTE);
    assert_eq!(a.held_stack().unwrap().durability,Some(48));
    let both=a.drops.clone();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert_eq!(clock(&a),reset);assert_eq!(a.drops,both);
    a.advance_native_world_clock(0.05);assert_eq!(clock(&a),reset-1);assert_eq!(a.drops,both);
    println!("ARMADILLO_BRUSH_CLOCK_APP_OK real_brush=1 wear16=1 near_due_unchanged=1 brush_cold=1 subsequent_timed_scute=1 two_cold=1 replay_refused=1");
    Ok(())
}
