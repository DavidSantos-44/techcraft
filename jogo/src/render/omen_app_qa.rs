//! Dedicated authenticated QA App. Ordinary package executables do not enable qa-omen-app. One Omen,
//! driven solely by the regional v3 completed-frame authority.
use super::*;
use crate::{omen_qa::{Omen,Phase,Expired,SavedOmen,APP_SEED as SEED,APP_MARK as MARK,signed_world},camara_desafio as cd};
const SLUG:&str="qa-agouro-compartilhado";
const ROOT_MARKER:&str="qa-omen-app-root.txt";
const WORLD_MARKER:&str="qa-omen-app-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP WORLD 1\n";
const CAPTAIN_ID:u64=91015601;
#[cfg(feature="qa-omen-visual14")]
const VISUAL_SLUG:&str="qa-agouro-visual-14";
#[cfg(feature="qa-omen-visual14")]
const VISUAL_ROOT_MARKER:&str="qa-omen-visual14-root.txt";
#[cfg(feature="qa-omen-visual14")]
const VISUAL_WORLD_MARKER:&str="qa-omen-visual14-world.txt";
#[cfg(feature="qa-omen-visual14")]
const VISUAL_ROOT_MAGIC:&[u8]=b"TECHCRAFT QA OMEN VISUAL14 ROOT 1
";
#[cfg(feature="qa-omen-visual14")]
const VISUAL_WORLD_MAGIC:&[u8]=b"TECHCRAFT QA OMEN VISUAL14 WORLD 1
";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum RoomScope {Adjacent,#[cfg(feature="qa-omen-visual14")] Visual14}
pub(super) struct Session{
    pub(super) omen:Omen,captain_claimed:bool,
    root:std::path::PathBuf,path:std::path::PathBuf,scope:RoomScope,
    #[cfg(feature="qa-omen-visual14")]
    visual_target:Option<(IVec3,crate::chunk::ChunkPos)>,
    remainder:u32,valid:bool,pending:Option<Phase>,
}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(p)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,expected:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(expected)}
pub(super) fn open_authenticated(path:&Path,w:&World)->Option<Session>{
    if claims_visual14_world(w)||claims_visual14_path(path){
        #[cfg(feature="qa-trial-vault-origin")]
        {return open_for_root(crate::launch_root::authenticated_trial_visual_root()?,path,w).filter(|q|q.scope==RoomScope::Visual14);}
        #[cfg(not(feature="qa-trial-vault-origin"))]
        {return None;}
    }
    open_for_root(crate::launch_root::authenticated_omen_root()?,path,w).filter(|q|q.scope==RoomScope::Adjacent)
}
fn matches_path(root:&Path,path:&Path,slug:&str,root_marker:&str,root_magic:&[u8],world_marker:&str,world_magic:&[u8])->bool{
    let worlds=root.join("mundos");let dir=worlds.join(slug);let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
    real(root,true)&&real(&worlds,true)&&real(&dir,true)&&real(path,false)&&real(&expected,false)
        &&path.canonicalize().is_ok_and(|p|expected.canonicalize().is_ok_and(|e|p==e))
        &&marker(&root.join(root_marker),root_magic)&&marker(&dir.join(world_marker),world_magic)
}
fn signed_scope(root:&Path,path:&Path)->Option<RoomScope>{
    if matches_path(root,path,SLUG,ROOT_MARKER,ROOT_MAGIC,WORLD_MARKER,WORLD_MAGIC){return Some(RoomScope::Adjacent);}
    #[cfg(feature="qa-omen-visual14")]
    if matches_path(root,path,VISUAL_SLUG,VISUAL_ROOT_MARKER,VISUAL_ROOT_MAGIC,VISUAL_WORLD_MARKER,VISUAL_WORLD_MAGIC){return Some(RoomScope::Visual14);}
    None
}
/// Both native world markers, including the second exclusive room
/// marker, identify a VISUAL14 claim even before it has consumed a bottle.
pub(super) fn claims_visual14_path(path:&Path)->bool{
    path.parent().and_then(|p|p.file_name()).is_some_and(|name|name=="qa-agouro-visual-14")
}
pub(super) fn claims_visual14_world(w:&World)->bool{
    let mark=crate::omen_qa::VISUAL14_MARK;
    signed_world(w)&&w.is_resident(mark)&&w.get_block(mark)==crate::block::DIAMOND_BLOCK
}
fn signed_scope_world(scope:RoomScope,w:&World)->bool{
    if !signed_world(w){return false;}
    match scope{
        RoomScope::Adjacent=>!claims_visual14_world(w),
        #[cfg(feature="qa-omen-visual14")]
        RoomScope::Visual14=>claims_visual14_world(w),
    }
}
pub(super) fn open_for_root(root:&Path,path:&Path,w:&World)->Option<Session>{
    let scope=signed_scope(root,path)?;
    if !signed_scope_world(scope,w)||w.camaras.pressagio||w.camaras.agouro!=0||w.cerco.pressagio!=0.{return None;}
    #[cfg(feature="qa-omen-visual14")]
    let visual_target=if scope==RoomScope::Visual14{
        // One deterministic lookup at open; never plan or scan rooms in the frame.
        let l=crate::omen_stage_qa::layout().ok()?;Some((l.matrix,l.chamber))
    }else{None};
    let saved=w.camaras.saved_omen;
    let omen=if let Some(saved)=saved{saved.restore(w)?}else{Omen::default()};
    Some(Session{omen,captain_claimed:saved.is_some_and(|r|r.captain_claimed),root:root.to_owned(),path:path.to_owned(),scope,
        #[cfg(feature="qa-omen-visual14")] visual_target,
        remainder:saved.map_or(0,|r|r.remainder),valid:true,pending:saved.filter(|r|r.pending()).map(|r|r.phase)})
}
impl Session{
    #[cfg(feature="qa-omen-visual14")]
    pub(super) fn is_visual14(&self)->bool{self.scope==RoomScope::Visual14}
    /// CAM1 has exactly one claim per generated room and vault kind.
    /// It cannot represent arbitrary placed vault identities. Refuse other
    /// coordinates in the exclusive signed room rather than debit its claim.
    #[cfg(feature="qa-trial-vault-origin")]
    pub(super) fn permits_vault_hit(&self,w:&World,p:&Player,hit:IVec3,ominous:bool)->bool{
        let Some((mat,room))=self.visual_target else{return false;};
        if !cd::local(w,p.pos).is_some_and(|(cp,_)|cp==room){return false;}
        let mirrored=mat.x.rem_euclid(16)==7;
        let x=room.x*16+if mirrored^ominous{13}else{2};
        let expected=IVec3::new(x,mat.y+2,room.z*16+13);
        hit==expected&&w.is_resident(hit)&&w.get_block(hit)==if ominous{cd::ECLIPSE}else{cd::COFRE}
    }
    pub(super) fn detect_trial(&self,w:&World,p:&Player)->bool{
        #[cfg(feature="qa-omen-visual14")]
        if let Some((mat,room))=self.visual_target{return detected_visual14(w,p,mat,room).0;}
        detected(w,p)
    }
    pub(super) fn snapshot(&self)->Option<SavedOmen>{
        let phase=self.pending.unwrap_or_else(||self.omen.phase());
        (phase!=Phase::None||self.captain_claimed||self.remainder!=0).then_some(SavedOmen{phase,captain_claimed:self.captain_claimed,remainder:self.remainder})
    }
    pub(super) fn phase_for_entry(&self)->Phase{self.pending.unwrap_or_else(||self.omen.phase())}
    pub(super) fn can_drink(&self)->bool{self.valid&&self.pending.is_none()&&self.omen.phase()==Phase::None}
    fn matches(&self,path:&Path,base_seed:u64,w:&World)->bool{
        self.valid&&self.path==path&&base_seed==SEED&&w.seed==w.dimension.seed_for(SEED)
    }
    fn completed_frame(&mut self,dt:f32)->Option<u8>{
        if !self.valid{return None;}
        match crate::regional_clock_qa::plan_completed_frame(self.remainder,dt){
            Ok((ticks,rest))=>{self.remainder=rest;Some(ticks)},Err(_)=>{self.valid=false;None}
        }
    }
    /// Only the prepared level-I captain, never a natural RNG roll.
    pub(super) fn captain_drop(&mut self,m:&Mob,raid:&crate::cerco::Estado,r:&ItemRegistry)->Option<ItemStack>{
        if m.id!=CAPTAIN_ID||self.captain_claimed{return None;}
        let stack=self.omen.captain_bottle_level_one(m,raid,r)?;self.captain_claimed=true;Some(stack)
    }
}
/// Strict proven subset of Java's detection (within 14 and line of
/// sight): resident actual chamber matrix, player adjacent within 2.5,
/// clear collision ray, ordinary ready spawner. No whole-room detection,
/// cooldown/second spawner state or general POI parity is claimed.
pub(super) fn detected(w:&World,p:&Player)->bool{
    let Some((cp,y))=cd::local(w,p.pos)else{return false;};
    let mx=if cd::plano(w.seed,cp.x.div_euclid(16),cp.z.div_euclid(16)).2{7}else{8};
    let mat=IVec3::new(cp.x*16+mx,y+1,cp.z*16+5);
    if !w.is_resident(mat)||w.get_block(mat)!=cd::MATRIZ{return false;}
    if w.camaras.salas.get(&(cp.x,cp.z)).is_some_and(|c|c.sombrio||c.recarga_em(w.camaras.tick)!=0){return false;}
    let eye=p.eye();let center=Vec3::new(mat.x as f32+0.5,mat.y as f32+0.5,mat.z as f32+0.5);let delta=center-eye;let dist=delta.length();
    if !(0.1..=2.5).contains(&dist){return false;}
    crate::raycast::raycast_collision(w,eye,delta*(1./dist),dist+0.01).is_some_and(|h|h.block==mat)
}
/// Exclusive fixed matrix and ordinary-ready subset. Source Java uses
/// integer BlockPos closerThan(14) strictly <196, not eye distance.
/// No scan of neighboring rooms, no natural activation, no cadence claim.
#[cfg(feature="qa-omen-visual14")]
fn detected_visual14(w:&World,p:&Player,mat:IVec3,room:crate::chunk::ChunkPos)->(bool,u16){
    if w.dimension!=Dimension::Overworld||!crate::vehicle::finite(p.pos)||!w.is_resident(mat)
        ||w.get_block(mat)!=cd::MATRIZ{return (false,0);}
    let feet=p.pos.block_pos();
    let d=[i64::from(feet.x)-i64::from(mat.x),i64::from(feet.y)-i64::from(mat.y),i64::from(feet.z)-i64::from(mat.z)];
    if d.iter().any(|v|v.abs()>=14)||d.iter().map(|v|v*v).sum::<i64>()>=196{return (false,0);}
    if w.camaras.salas.get(&(room.x,room.z)).is_some_and(|c|c.sombrio||c.recarga_em(w.camaras.tick)!=0){return (false,0);}
    let (hit,count)=crate::raycast::trial_visual_known_ray(w,p.eye(),mat);
    (hit==crate::raycast::TrialVisualHit::Matrix,count)
}
impl App{
    pub(super) fn omen_clock_frame_ready(&self)->bool{
        self.screen==ShellScreen::Playing&&!self.survival.is_dead()&&self.loading.is_none()&&self.advancement_screen.is_none()
            &&self.world.is_resident(self.player.pos.block_pos())
            &&self.omen_app.as_ref().zip(self.current_world.as_ref()).is_some_and(|(q,entry)|q.matches(&entry.save_path,self.base_seed,&self.world))
    }
    /// The v3 dispatcher calls this once after the completed frame. A phase
    /// born by finished drinking during this frame has its entire duration;
    /// the already-completed ticks belong to the prior phase.
    pub(super) fn complete_omen_frame(&mut self,dt:f32,before:Phase){
        let Some(q)=self.omen_app.as_mut()else{return;};
        let Some(ticks)=q.completed_frame(dt)else{return;};
        let changed=q.phase_for_entry()!=before;
        #[cfg(feature="qa-trial-shared-clock")]
        let direct=q.is_visual14();
        for _ in 0..ticks{
            #[cfg(feature="qa-trial-shared-clock")]
            if direct{
                // A phase born mid-frame must not inherit elapsed Omen
                // ticks. The chamber consumes those completed ticks under
                // the previously observed phase, without a second clock.
                let phase=if changed{before}else{self.omen_app.as_ref().unwrap().phase_for_entry()};
                self.tick_visual_chamber_shared_once(phase);
            }
            if !changed{self.tick_omen_app_once();}
        }
    }
    #[cfg(feature="qa-trial-shared-clock")]
    fn tick_visual_chamber_shared_once(&mut self,phase:Phase){
        if self.world.dimension!=Dimension::Overworld||self.survival.mode!=GameMode::Survival||self.survival.is_dead(){return;}
        let Some(session)=self.omen_app.as_ref().filter(|s|s.is_visual14())else{return;};
        let edits=cd::combate::advance_visual_omen_once(&mut self.world,&mut self.player,
            &mut self.survival,&mut self.mobs,&mut self.redstone,
            matches!(phase,Phase::Bad{..}),matches!(phase,Phase::Trial{..}),&|w,p|session.detect_trial(w,p));
        if !edits.is_empty(){self.fluids.notify_external_voxel_light(&mut self.world,&edits);self.queue_affected_many(&edits);}
    }
    fn tick_omen_app_once(&mut self){
        let Some(q)=self.omen_app.as_mut()else{return;};
        if q.pending.is_some(){return;}
        if self.world.dimension==Dimension::Overworld&&self.survival.mode==GameMode::Survival{
            if let Phase::Bad{..}=q.omen.phase(){
                let visible=q.detect_trial(&self.world,&self.player);
                if q.omen.try_trial(visible)||q.omen.try_raid(&self.world.cerco,&self.world,self.player.pos,self.settings.difficulty,&self.mobs){return;}
            }
        }
        if let Expired::Raid(event)=q.omen.tick(){
            if self.world.dimension!=Dimension::Overworld{
                // Cross-dimension Java expiry is not proven. Preserve the
                // expired anchor in quarantine, NEVER create a raid here.
                q.pending=Some(Phase::Raid{level:event.level(),ticks:0,origin:event.origin(),center:event.center()});
                return;
            }
            let mut raid=std::mem::take(&mut self.world.cerco);
            let result=event.activate(&mut raid,&self.world,self.settings.difficulty,&self.mobs);
            self.world.cerco=raid;
            if result==crate::cerco::Evento::Comecou{self.audio.play(Sound::NoteBlock(crate::note_block::Instrument::Bell,3),1.);}
        }
    }
    /// Only at the native-save boundary, never in the frame loop. OMN2 lives
    /// with the authenticated Overworld even if the player is elsewhere.
    pub(super) fn prepare_omen_save(&mut self)->Result<(),String>{
        let Some(q)=self.omen_app.as_ref()else{return Ok(());};
        if self.regional_clock_session.is_some(){return Err("Dois proprietários de relógio QA".into());}
        let path=&self.current_world.as_ref().ok_or("QA agouro sem mundo atual")?.save_path;
        if !q.matches(path,self.base_seed,&self.world)||signed_scope(&q.root,path)!=Some(q.scope){return Err("Sessão ou raiz QA inválida".into());}
        let record=q.snapshot();
        let surface=if self.world.dimension==Dimension::Overworld{&mut self.world}else{
            &mut self.inactive.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or("QA sem Overworld inativo")?.world
        };
        if !signed_scope_world(q.scope,surface)||surface.camaras.pressagio||surface.camaras.agouro!=0||surface.cerco.pressagio!=0.{return Err("Origem QA inválida".into());}
        surface.camaras.saved_omen=record;Ok(())
    }
}

/// Actual executable probe on a disposable copy of a packaged, hashed T room.
/// Uses the same menu/load/save/gameplay methods as the interactive App.
#[cfg(feature="qa-trial-vault-origin")]
pub fn trial_visual_process_probe()->Result<(),String>{
    use crate::omen_stage_qa as stage;
    let root=crate::launch_root::authenticated_trial_visual_root().ok_or("Visual14 requires explicit Geral32 T capability")?;
    // Diagnostic executable must never mutate even a fresh shipped QA room.
    // The harness alone creates this exact extra file in its disposable copy.
    if !marker(&root.join("trial-visual-process-only.txt"),b"TECHCRAFT TRIAL VISUAL PROCESS COPY 1\n"){return Err("Visual14 process proof requires disposable copy marker".into());}
    let source=root.join("mundos").join(VISUAL_SLUG).join(crate::shell::WORLD_SAVE_FILE);
    let adjacent=root.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE);
    let manifest=root.join("trial-visual-manifest.sha256");
    let control=std::fs::read(&adjacent).map_err(|e|e.to_string())?;
    let static_manifest=std::fs::read(&manifest).map_err(|e|e.to_string())?;
    let original=std::fs::read(&source).map_err(|e|e.to_string())?;
    let l=stage::layout().map_err(|e|e.to_owned())?;
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("trial-visual-probe-audio.cfg"))));
    fn open(a:&mut App)->Result<(),String>{
        a.refresh_worlds();
        let entry=a.worlds.iter().find(|e|e.slug==VISUAL_SLUG).ok_or("Missing Visual14 world")?.clone();
        a.start_loading("Abrir Camaras Visual14",PendingAction::Open(entry));
        for _ in 0..5{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||!a.omen_app.as_ref().is_some_and(Session::is_visual14){return Err(a.error_message.clone());}
        a.eco=None;a.grabbed=true;a.settings.difficulty=crate::shell::Difficulty::Normal;
        if !a.omen_clock_frame_ready(){return Err("Visual14 frame owner unavailable".into());}
        Ok(())
    }
    fn phase(a:&App)->Phase{a.omen_app.as_ref().unwrap().phase_for_entry()}
    fn frames(a:&mut App,n:usize){for _ in 0..n{a.update(0.05);assert!(a.omen_app.as_ref().unwrap().valid);}}
    open(&mut app)?;
    assert_eq!(phase(&app),Phase::None);assert_eq!(app.player.pos,stage::feet(l.landing));
    for (id,n) in [(crate::item::ITEM_STONE,16),(crate::item::ITEM_GLASS,16),(crate::item::ITEM_IRON_PICKAXE,1),(cd::CHAVE,2),(cd::SOMBRIA,2)]{
        assert_eq!(app.survival.inventory.count_item(id),n);
    }
    app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);frames(&mut app,32);app.mouse_right=false;
    assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});frames(&mut app,1);assert!(matches!(phase(&app),Phase::Bad{..}));
    // Diagnostic fixture position/edit, not a claim of player placement or navigation.
    let target=l.matrix+IVec3::new(0,0,6);app.player=Player::new(stage::feet(target));app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;
    let wall=l.matrix+IVec3::new(0,1,3);for p in [wall,wall+IVec3::new(0,-1,0)]{app.world.set_block(p,STONE);}
    frames(&mut app,1);assert!(matches!(phase(&app),Phase::Bad{..}));
    for p in [wall,wall+IVec3::new(0,-1,0)]{app.world.set_block(p,crate::block::GLASS);}
    frames(&mut app,1);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:18000});frames(&mut app,1);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});
    app.save_and_title();if app.screen!=ShellScreen::Title||app.omen_app.is_some(){return Err(app.error_message.clone());}
    open(&mut app)?;assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});
    assert_eq!(app.survival.inventory.count_item(cd::CHAVE),2);assert_eq!(app.survival.inventory.count_item(cd::SOMBRIA),2);
    assert_ne!(std::fs::read(&source).map_err(|e|e.to_string())?,original);
    assert_eq!(std::fs::read(&adjacent).map_err(|e|e.to_string())?,control);
    assert_eq!(std::fs::read(&manifest).map_err(|e|e.to_string())?,static_manifest);
    println!("TRIAL_VISUAL_G32_ACTUAL_PROCESS_OK T=1 native_kit5=1 actual_menu2=1 drink32=1 landing_blocked=1 stone_refused=1 glass_convert=1 trial17999=1 native_reopen1=1 fixture_edits=2 adjacent_unchanged=1 manifest_unchanged=1");
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::AIR,shell::Difficulty,chunk::{Chunk,ChunkPos},save::PlayerSave,village::{Profession,VillagerData,village_center},item::{ITEM_MILK_BUCKET,ITEM_BUCKET}};
    fn pos(c:IVec3,dx:f32)->Vec3{Vec3::new(c.x as f32+0.5+dx,c.y as f32+1.,c.z as f32+0.5)}
    fn phase(a:&App)->Phase{a.omen_app.as_ref().unwrap().phase_for_entry()}
    fn frac(a:&App)->u32{a.omen_app.as_ref().unwrap().remainder}
    fn ready(a:&mut App){a.eco=None;a.loading=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Survival;assert!(a.regional_clock_session.is_none());assert!(a.omen_clock_frame_ready());}
    fn resident_box(a:&mut App){
        let base=a.player.pos.block_pos();let c=IVec3::new(base.x,(base.y+10).min(220).max(4),base.z);
        for x in -3..=3{for z in -3..=3{a.world.set_block_quiet(c+IVec3::new(x,-1,z),STONE);for y in 0..=4{a.world.set_block_quiet(c+IVec3::new(x,y,z),AIR);}}}
        a.player=Player::new(Vec3::new(c.x as f32+0.5,c.y as f32,c.z as f32+0.5));
        a.mobs.clear();a.settings.difficulty=Difficulty::Peaceful;ready(a);
    }
    fn frames(a:&mut App,n:usize,dt:f32){for _ in 0..n{a.update(dt);assert!(a.omen_app.as_ref().unwrap().valid);}}
    fn reopen_title(a:&mut App,entry:&WorldEntry){a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);assert!(a.omen_app.is_none());a.omen_test_open_world(entry.clone());assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);ready(a);}
    fn signed_package(package:&Path)->(std::path::PathBuf,WorldEntry){
        std::fs::create_dir(package).unwrap();let root=package.join("qa-end-nativo");std::fs::create_dir(&root).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA agouro compartilhado",SEED,GameMode::Survival.name()).unwrap();assert_eq!(entry.slug,SLUG);
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        (root,entry)
    }
    fn fixture_binding(package:&Path,root:&Path)->std::path::PathBuf{
        let binding=crate::launch_root::omen_test_binding(package,root).unwrap();assert_eq!(binding.mode(),"T");assert_eq!(binding.root(),root.canonicalize().unwrap());binding.root().to_owned()
    }
    #[test]
    fn omen_app_signed_real_drink_and_shared_clock(){
        let package=std::env::temp_dir().join(format!("tc-omen-clock-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let(root,entry)=signed_package(&package);struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        let control=crate::shell::create_world_entry(&root.join("mundos"),"Controle",SEED,GameMode::Survival.name()).unwrap();
        let c=village_center(SEED,(0,0)).unwrap();let cp=ChunkPos::from_world(c.x,c.z);let mut w=World::new(SEED);let mut chunks=Vec::new();
        for z in -2..=2{for x in -2..=2{let mut ch=Chunk::new(cp.offset(x,z));for a in 0..16{for b in 0..16{ch.set(a,c.y,b,STONE);}}ch.edited=true;chunks.push(ch);}}
        w.insert_chunks_batch(chunks);w.set_block_quiet(MARK,crate::block::GOLD_BLOCK);
        let far=pos(c,40.);let far_cell=far.block_pos();for x in -3..=3{for z in -3..=3{w.set_block_quiet(far_cell+IVec3::new(x,-1,z),STONE);for y in 0..=4{w.set_block_quiet(far_cell+IVec3::new(x,y,z),AIR);}}}
        let player=PlayerSave::new(far,0.,0.,far,SurvivalState::new());
        save::save_game(&w,&player,&Default::default(),&entry.save_path).unwrap();save::save_game(&w,&player,&Default::default(),&control.save_path).unwrap();
        assert!(open_for_root(&root,&control.save_path,&w).is_none());assert!(open_for_root(&root,&entry.save_path,&World::new(SEED)).is_none());assert!(open_authenticated(&entry.save_path,&w).is_none());
        let signed=fixture_binding(&package,&root);let ctrl=std::fs::read(&control.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);app.omen_test_root=Some(signed.clone());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();ready(&mut app);
        app.settings.difficulty=Difficulty::Normal;app.mobs.clear();let mut villager=Mob::new(MobKind::Villager,pos(c,1.),781);villager.villager=Some(VillagerData::new(Some(Profession::Farmer),c,c,c,c));app.mobs.push(villager);app.player=Player::new(far);
        let mut captain=Mob::new(MobKind::Pillager,far,CAPTAIN_ID);captain.cerco.capitao=true;captain.health=0.;assert_eq!(captain.id,CAPTAIN_ID);
        app.mob_loot_attributed(MobKind::Pillager,far,Some(captain.clone()),true,true,true);app.mob_loot_attributed(MobKind::Pillager,far,Some(captain),true,true,true);
        let bottles:Vec<_>=app.drops.iter().filter(|d|d.stack.item==cd::PRESSAGIO).map(|d|d.stack).collect();assert_eq!(bottles.len(),1);assert_eq!(app.world.cerco.pressagio,0.);assert_eq!(phase(&app),Phase::None);
        app.drops.clear();app.survival.inventory.slots[0]=Some(bottles[0]);app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);
        assert!(app.drink.is_some());frames(&mut app,10,0.05);app.mouse_right=false;frames(&mut app,1,0.05);assert!(app.drink.is_none());assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),1);
        app.mouse_right=true;app.use_right(true);frames(&mut app,31,0.05);assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),1);frames(&mut app,1,0.05);app.mouse_right=false;
        assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),0);assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE),0);
        assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(frac(&app),0);
        // Actual sub-tick and pause. No simulation while paused/menu/loading.
        frames(&mut app,1,0.025);let half=frac(&app);assert_eq!(half,500000007);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});
        for screen in [ShellScreen::Paused,ShellScreen::Title,ShellScreen::Loading]{app.screen=screen;app.update(0.05);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(frac(&app),half);}
        app.screen=ShellScreen::Playing;
        assert!(app.load_save_from(&control.save_path).is_err());reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(frac(&app),half);
        let mut outsider=App::build(AudioEngine::silent_for_test);let saved=std::fs::read(&entry.save_path).unwrap();assert!(outsider.load_save_from(&entry.save_path).is_err());assert_eq!(std::fs::read(&entry.save_path).unwrap(),saved);
        app.settings.difficulty=Difficulty::Normal;frames(&mut app,1,0.025);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119999});assert_eq!(frac(&app),0);
        // Actual v3 partitions, while other dimension cannot convert Bad.
        app.swap_to_dimension(Dimension::Infernal);resident_box(&mut app);frames(&mut app,20,0.05);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119979});assert_eq!(frac(&app),0);
        frames(&mut app,60,1.0/60.0);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119959});assert_eq!(frac(&app),0);
        frames(&mut app,1,0.025);reopen_title(&mut app,&entry);assert_eq!(app.world.dimension,Dimension::Infernal);assert_eq!(frac(&app),half);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119959});
        frames(&mut app,1,0.025);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119958});
        app.swap_to_dimension(Dimension::Final);resident_box(&mut app);frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:119957});
        app.swap_to_dimension(Dimension::Overworld);app.player=Player::new(pos(c,2.));app.settings.difficulty=Difficulty::Normal;ready(&mut app);frames(&mut app,1,0.05);
        let Phase::Raid{level:1,ticks:600,origin:acquired,center}=phase(&app)else{panic!("raid conversion {:?}",phase(&app));};assert_eq!(center,c);
        // All 598 ticks come through the real completed-frame dispatcher:
        // one in End, 119 batches of five and two more in Nether.
        app.swap_to_dimension(Dimension::Final);resident_box(&mut app);frames(&mut app,1,0.05);
        assert_eq!(phase(&app),Phase::Raid{level:1,ticks:599,origin:acquired,center:c});app.screen=ShellScreen::Paused;app.update(0.25);assert_eq!(phase(&app),Phase::Raid{level:1,ticks:599,origin:acquired,center:c});app.screen=ShellScreen::Playing;
        app.swap_to_dimension(Dimension::Infernal);resident_box(&mut app);frames(&mut app,119,0.25);frames(&mut app,1,0.1);
        assert_eq!(phase(&app),Phase::Raid{level:1,ticks:2,origin:acquired,center:c});assert_eq!(frac(&app),0);
        frames(&mut app,1,0.025);reopen_title(&mut app,&entry);assert_eq!(app.world.dimension,Dimension::Infernal);assert_eq!(frac(&app),half);assert_eq!(phase(&app),Phase::Raid{level:1,ticks:2,origin:acquired,center:c});
        // Fork the disposable signed fixture to prove ambiguous expiry remains
        // quarantined on disk even after returning to the surface.
        let fork=package.join("pending-fork");let(fr,fe)=signed_package(&fork);std::fs::write(&fe.save_path,std::fs::read(&entry.save_path).unwrap()).unwrap();
        let mut pending=App::build(AudioEngine::silent_for_test);pending.omen_test_root=Some(fixture_binding(&fork,&fr));pending.current_world=Some(fe.clone());pending.load_save_from(&fe.save_path).unwrap();ready(&mut pending);
        frames(&mut pending,1,0.025);frames(&mut pending,1,0.05);assert_eq!(phase(&pending),Phase::Raid{level:1,ticks:0,origin:acquired,center:c});assert_eq!(pending.omen_app.as_ref().unwrap().omen.phase(),Phase::None);
        reopen_title(&mut pending,&fe);assert_eq!(phase(&pending),Phase::Raid{level:1,ticks:0,origin:acquired,center:c});pending.swap_to_dimension(Dimension::Overworld);pending.player=Player::new(far);ready(&mut pending);frames(&mut pending,1,0.05);assert!(pending.world.cerco.invasao.is_none());assert_eq!(phase(&pending),Phase::Raid{level:1,ticks:0,origin:acquired,center:c});
        println!("OMEN_GRAFT_PENDING_OK outside_expiry_quarantined=1 reopen=1 surface_no_raid=1");
        // Exact known expiry: return to original dimension before tick600.
        frames(&mut app,1,0.025);assert_eq!(phase(&app),Phase::Raid{level:1,ticks:1,origin:acquired,center:c});
        app.swap_to_dimension(Dimension::Overworld);app.player=Player::new(far);app.settings.difficulty=Difficulty::Normal;ready(&mut app);frames(&mut app,1,0.05);
        assert_eq!(phase(&app),Phase::None);assert_eq!(app.world.cerco.invasao.unwrap().centro,c);
        // Trial: actual bottle finishes while in safe Nether, conversion
        // only in the resident matrix on return to Overworld.
        app.swap_to_dimension(Dimension::Infernal);resident_box(&mut app);app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,cd::PRESSAGIO,1));app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;
        assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});
        app.swap_to_dimension(Dimension::Overworld);let(cp,y,mirror)=cd::plano(SEED,0,0);let mut ch=Chunk::new(cp);cd::gerar(SEED,&mut ch);ch.edited=true;app.world.insert_chunk(ch);
        let mat=IVec3::new(cp.x*16+if mirror{7}else{8},y+1,cp.z*16+5);app.player=Player::new(Vec3::new(mat.x as f32+0.5,mat.y as f32,mat.z as f32+2.5));ready(&mut app);assert!(detected(&app.world,&app.player));
        frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:18000});frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});assert!(app.world.camaras.salas[&(cp.x,cp.z)].sombrio);
        app.swap_to_dimension(Dimension::Infernal);resident_box(&mut app);frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17998});app.screen=ShellScreen::Paused;app.update(0.25);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17998});app.screen=ShellScreen::Playing;
        app.swap_to_dimension(Dimension::Final);resident_box(&mut app);frames(&mut app,1,0.025);reopen_title(&mut app,&entry);assert_eq!(app.world.dimension,Dimension::Final);assert_eq!(frac(&app),half);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17998});
        frames(&mut app,1,0.025);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17997});assert_eq!(app.world.camaras.agouro,0);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_MILK_BUCKET,1));app.mouse_right=true;app.use_right(true);frames(&mut app,31,0.05);assert!(matches!(phase(&app),Phase::Trial{..}));frames(&mut app,1,0.05);app.mouse_right=false;
        assert_eq!(phase(&app),Phase::None);assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::None);
        assert_eq!(std::fs::read(&control.save_path).unwrap(),ctrl);
        println!("OMEN_GRAFT_APP_OK owner=1 frame20=20 frame60=20 half_reopens=4 pause=5 dimensions_each=3 active_reopens=4 captain=1 direct=0 drink32=1 wait599=1 expiry600=1 trial18000=1 milk32=1 control_unchanged=1");
    }
    #[test]
    fn omen_mns1_native_active_om2_real_reopen(){
        use crate::omen_stage_qa as stage;
        let package=std::env::temp_dir().join(format!("tc-omen-mns1-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let(root,entry)=signed_package(&package);
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        let fixture=stage::build().unwrap();std::fs::write(&entry.save_path,&fixture.bytes).unwrap();
        let layout=fixture.layout;let c=layout.village;let far_pos=pos(c,40.);let far=far_pos.block_pos();
        let plan=crate::mansao::plan_near(SEED,far.x,far.z).expect("verified nearby natural mansion seed1000");
        let signed=fixture_binding(&package,&root);
        let mut app=App::build(AudioEngine::silent_for_test);app.omen_test_root=Some(signed);app.current_world=Some(entry.clone());
        app.load_save_from(&entry.save_path).unwrap();ready(&mut app);
        let cp=ChunkPos::from_world(plan.center.x,plan.center.z);
        for dz in -3..=3{for dx in -3..=3{app.world.ensure_chunk(cp.offset(dx,dz));}}
        // Keep the verified activation origin: at plan.center the broad
        // historical search can pick a neighboring plan (the save defect).
        app.player=Player::new(far_pos);let(c,m)=app.activate_mansion_tick();
        assert!(m>0&&c>0,"native mansion not activated: chests={c} mobs={m}");
        let id=app.mobs.iter().find(|mob|mob.mansion_post.is_some()).unwrap().id;
        app.mobs.iter_mut().find(|mob|mob.id==id).unwrap().health=7.5;
        app.player=Player::new(stage::feet(layout.neutral));ready(&mut app);app.settings.difficulty=Difficulty::Normal;
        app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;
        assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});
        frames(&mut app,1,0.025);let remainder=frac(&app);assert_ne!(remainder,0);
        let before=app.mobs.iter().filter_map(crate::mansao::snapshot_morador).collect::<Vec<_>>();
        assert!(before.iter().any(|r|r.id==id));
        let count=before.len();assert!(count>0);
        reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(frac(&app),remainder);
        for rec in before{
            let mob=app.mobs.iter().find(|mob|mob.id==rec.id).expect("MNS1 living resident lost in OMN2 roundtrip");
            assert_eq!(crate::mansao::snapshot_morador(mob),Some(rec));
        }
        assert_eq!(app.mobs.iter().filter(|m|m.mansion_post.is_some()&&m.health>0.).count(),count);
        let delivered=app.structures.delivered.clone();
        for dz in -3..=3{for dx in -3..=3{app.world.ensure_chunk(cp.offset(dx,dz));}}
        app.player=Player::new(far_pos);
        assert_eq!(app.activate_mansion_tick(),(0,0));assert_eq!(app.structures.delivered,delivered);
        assert_eq!(app.mobs.iter().filter(|m|m.mansion_post.is_some()&&m.health>0.).count(),count);
        println!("OMEN_MNS1_NATIVE_OK residents={count} bad120000=1 fractional=1 native_reopen=1 no_duplicate=1");
    }
    #[cfg(feature="qa-omen-visual14")]
    fn visual_package(package:&Path)->(std::path::PathBuf,WorldEntry){
        std::fs::create_dir(package).unwrap();let root=package.join("qa-end-nativo");std::fs::create_dir(&root).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA agouro visual 14",SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,VISUAL_SLUG);std::fs::write(root.join(VISUAL_ROOT_MARKER),VISUAL_ROOT_MAGIC).unwrap();
        std::fs::write(entry.dir.join(VISUAL_WORLD_MARKER),VISUAL_WORLD_MAGIC).unwrap();(root,entry)
    }
    #[cfg(feature="qa-omen-visual14")]
    #[test]
    fn omen_visual14_signed_real_app_glass_stone_and_clear(){
        use crate::{omen_stage_qa as stage,block::{GLASS,STONE_SLAB_BOTTOM},raycast::TrialVisualHit};
        let fixture=stage::build_visual14().unwrap();let l=fixture.layout;let mat=l.matrix;let room=l.chamber;
        let saved=save::game_from_bytes(&fixture.bytes).unwrap();assert!(signed_scope_world(RoomScope::Visual14,&saved.world));
        assert!(!signed_scope_world(RoomScope::Adjacent,&saved.world));
        let ordinary=stage::build().unwrap();let old=save::game_from_bytes(&ordinary.bytes).unwrap();
        assert!(signed_scope_world(RoomScope::Adjacent,&old.world));assert!(!signed_scope_world(RoomScope::Visual14,&old.world));
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let mut visits=0u16;let mut samples=Vec::new();
        for glass in [false,true]{
            let package=std::env::temp_dir().join(format!("tc-omen-visual14-{}-{}-{glass}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            let(root,entry)=visual_package(&package);let _cleanup=Cleanup(package.clone());
            std::fs::write(&entry.save_path,&fixture.bytes).unwrap();
            let control=crate::shell::create_world_entry(&root.join("mundos"),"QA agouro compartilhado",SEED,GameMode::Survival.name()).unwrap();
            std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(control.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
            std::fs::write(&control.save_path,&fixture.bytes).unwrap();let control_before=std::fs::read(&control.save_path).unwrap();
            assert!(open_for_root(&root,&control.save_path,&saved.world).is_none());
            assert!(open_for_root(&root,&entry.save_path,&old.world).is_none());
            let marker=entry.dir.join(VISUAL_WORLD_MARKER);std::fs::write(&marker,b"wrong
").unwrap();
            assert!(open_for_root(&root,&entry.save_path,&saved.world).is_none());
            std::fs::write(&marker,VISUAL_WORLD_MAGIC).unwrap();
            let root_marker=root.join(VISUAL_ROOT_MARKER);std::fs::write(&root_marker,b"wrong
").unwrap();
            assert!(open_for_root(&root,&entry.save_path,&saved.world).is_none());
            std::fs::write(&root_marker,VISUAL_ROOT_MAGIC).unwrap();
            assert!(open_authenticated(&entry.save_path,&saved.world).is_none()); // no production T binding installed
            let signed=fixture_binding(&package,&root);
            let mut denied=App::build(AudioEngine::silent_for_test);denied.omen_test_root=Some(signed.clone());denied.current_world=Some(control.clone());
            assert!(denied.load_save_from(&control.save_path).is_err());
            assert_eq!(std::fs::read(&control.save_path).unwrap(),control_before);
            let mut app=App::build(AudioEngine::silent_for_test);app.omen_test_root=Some(signed);app.current_world=Some(entry.clone());
            app.load_save_from(&entry.save_path).unwrap();ready(&mut app);app.settings.difficulty=Difficulty::Normal;
            assert_eq!(app.omen_app.as_ref().unwrap().scope,RoomScope::Visual14);
            assert_eq!(app.omen_app.as_ref().unwrap().visual_target,Some((mat,room)));
            assert_eq!(app.player.pos,stage::feet(l.landing));
            assert_eq!(crate::raycast::trial_visual_known_ray(&app.world,app.player.eye(),mat).0,TrialVisualHit::Obstructed);
            assert!(!app.omen_app.as_ref().unwrap().detect_trial(&app.world,&app.player));
            app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;
            assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),2);
            let mut remaining=120000u32;let key=(room.x,room.z);
            let not_admitted=|a:&App|a.world.camaras.salas.get(&key).is_none_or(|c|c.participantes.is_empty()&&c.restantes+c.vivos==0);
            frames(&mut app,1,0.05);remaining-=1;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:remaining});
            // Integer exactly-14 is EXCLUDED by Java Vec3i.closerThan.
            app.player=Player::new(stage::feet(mat+IVec3::new(0,0,14)));
            // Deliberate test-fixture relocation, equivalent to a new
            // arrival's fall tracker; otherwise the 9-block teleport is
            // incorrectly treated as a real fall by the test harness.
            app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;ready(&mut app);
            assert_eq!(detected_visual14(&app.world,&app.player,mat,room),(false,0));
            frames(&mut app,1,0.05);remaining-=1;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:remaining});
            let distant=mat+IVec3::new(0,0,6);app.player=Player::new(stage::feet(distant));
            app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;ready(&mut app);
            let center=Vec3::new(mat.x as f32+0.5,mat.y as f32+0.5,mat.z as f32+0.5);
            assert!((center-app.player.eye()).length()>2.5);assert!(!detected(&app.world,&app.player));
            let wall=mat+IVec3::new(0,1,3);let lower=wall+IVec3::new(0,-1,0);
            // Unknown partial and opaque known stone both deny conversion
            // through actual App frames rather than merely query booleans.
            app.world.set_block(wall,STONE_SLAB_BOTTOM);
            assert_eq!(crate::raycast::trial_visual_known_ray(&app.world,app.player.eye(),mat).0,TrialVisualHit::Unknown);
            frames(&mut app,1,0.05);remaining-=1;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:remaining});assert!(not_admitted(&app));
            for p in [wall,lower]{app.world.set_block(p,STONE);}
            assert_eq!(crate::raycast::trial_visual_known_ray(&app.world,app.player.eye(),mat).0,TrialVisualHit::Obstructed);
            frames(&mut app,1,0.05);remaining-=1;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:remaining});assert!(not_admitted(&app));
            for p in [wall,lower]{app.world.set_block(p,if glass{GLASS}else{AIR});}
            assert_eq!(crate::raycast::trial_visual_known_ray(&app.world,app.player.eye(),mat).0,TrialVisualHit::Matrix);
            if glass{
                let delta=center-app.player.eye();
                assert!([wall,lower].contains(&crate::raycast::raycast_collision(&app.world,app.player.eye(),delta,delta.length()).unwrap().block));
            }
            // Other mode cannot convert despite resident visible matrix.
            app.survival.mode=GameMode::Creative;frames(&mut app,1,0.05);remaining-=1;
            assert_eq!(phase(&app),Phase::Bad{level:1,ticks:remaining});ready(&mut app);
            let (yes,n)=detected_visual14(&app.world,&app.player,mat,room);assert!(yes&&n>0&&n<=24);visits=visits.max(n);
            // Per-query CPU proxy from actual world, no layout rebuild or
            // scans in the timed loop. Hardware-dependent, not Acer FPS.
            for _ in 0..32{
                let t=std::time::Instant::now();
                for _ in 0..1024{
                    assert!(std::hint::black_box(detected_visual14(std::hint::black_box(&app.world),std::hint::black_box(&app.player),mat,room).0));
                }
                samples.push(t.elapsed().as_nanos() as f64/1024.);
            }
            assert!(not_admitted(&app));
            frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:18000});assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),2);
            assert!(not_admitted(&app)); // no premature ordinary registration
            frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});
            let c=&app.world.camaras.salas[&key];assert!(c.sombrio);assert_eq!(c.participantes.len(),1);
            assert_eq!(c.restantes+c.vivos,8); // fresh ominous registration exactly once
            let total=c.restantes+c.vivos;
            frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17998});
            assert_eq!(app.world.camaras.salas[&key].restantes+app.world.camaras.salas[&key].vivos,total);
            reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17998});
            assert_eq!(app.omen_app.as_ref().unwrap().scope,RoomScope::Visual14);
            let c=&app.world.camaras.salas[&key];assert!(c.sombrio);assert_eq!(c.participantes.len(),1);assert_eq!(c.restantes+c.vivos,total);
            assert_eq!(std::fs::read(&control.save_path).unwrap(),control_before);
            assert_eq!(std::fs::read(&marker).unwrap(),VISUAL_WORLD_MAGIC);
            assert_eq!(app.world.get_block(crate::omen_qa::VISUAL14_MARK),crate::block::DIAMOND_BLOCK);
        }
        samples.sort_by(f64::total_cmp);
        println!("TRIAL_VISUAL14_QUERY_CPU samples={} iterations_per_sample=1024 max_cells={visits} p50_ns={:.2} p95_ns={:.2}",samples.len(),samples[samples.len()/2],samples[(samples.len()*95/100).min(samples.len()-1)]);
        println!("TRIAL_VISUAL14_SIGNED_APP_OK landing_blocked=2 strict14_refused=2 partial_refused=2 stone_refused=2 creative_refused=2 clear_convert=1 glass_convert=1 legacy_distant_refused=2 one_conversion=2 no_duplicate=2 native_reopens=2 cross_scope_refused=4 actual_wrong_path_refused=2 marker_refused=4 source_unchanged=2");
        println!("TRIAL_VISUAL14_INITIAL_OMINOUS_OK blocked_participant0=4 deferred_before_conversion=2 fresh_ominous_total8=2 duplicate0=2");
    }

    #[cfg(feature="qa-omen-visual14")]
    #[test]
    fn visual14_ordinary_first_admission_real_app(){
        use crate::omen_stage_qa as stage;
        let f=stage::build_visual14().unwrap();let l=f.layout;let mat=l.matrix;let key=(l.chamber.x,l.chamber.z);
        let package=std::env::temp_dir().join(format!("tc-visual14-ordinary-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let(root,entry)=visual_package(&package);struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        std::fs::write(&entry.save_path,&f.bytes).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
        app.omen_test_root=Some(fixture_binding(&package,&root));app.current_world=Some(entry.clone());
        app.load_save_from(&entry.save_path).unwrap();ready(&mut app);app.settings.difficulty=Difficulty::Normal;
        app.player=Player::new(stage::feet(mat+IVec3::new(0,0,6)));app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;ready(&mut app);
        let wall=mat+IVec3::new(0,1,3);let lower=wall+IVec3::new(0,-1,0);
        for p in [wall,lower]{app.world.set_block(p,STONE);}
        frames(&mut app,2,0.05);assert_eq!(phase(&app),Phase::None);
        assert!(app.world.camaras.salas.get(&key).is_none_or(|c|c.participantes.is_empty()&&c.restantes+c.vivos==0));
        for p in [wall,lower]{app.world.set_block(p,crate::block::GLASS);}
        frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::None);
        let c=&app.world.camaras.salas[&key];assert!(!c.sombrio);assert_eq!(c.participantes.len(),1);assert_eq!(c.restantes+c.vivos,6);
        // Existing registered player does not duplicate or reset on a
        // momentary obstruction; the scoped gate is first-admission only.
        for p in [wall,lower]{app.world.set_block(p,STONE);}
        frames(&mut app,1,0.05);let c=&app.world.camaras.salas[&key];assert_eq!(c.participantes.len(),1);assert_eq!(c.restantes+c.vivos,6);assert!(!c.sombrio);
        reopen_title(&mut app,&entry);let c=&app.world.camaras.salas[&key];assert_eq!(c.participantes.len(),1);assert_eq!(c.restantes+c.vivos,6);assert!(!c.sombrio);assert_eq!(phase(&app),Phase::None);
        println!("TRIAL_VISUAL14_INITIAL_ORDINARY_OK stone_no_admission=1 glass_register1=1 total6=1 later_block_retains1=1 duplicate0=1 native_reopen1=1 no_omen=1");
    }

    #[cfg(feature="qa-trial-shared-clock")]
    #[test]
    fn visual14_shared_chamber_completed_tick_frame_rates_and_reopen(){
        use crate::omen_stage_qa as stage;
        let f=stage::build_visual14().unwrap();let l=f.layout;let mat=l.matrix;let key=(l.chamber.x,l.chamber.z);
        let mut outcomes=Vec::new();
        for (frames_per_second,dt) in [(10,0.1),(20,0.05),(60,1./60.)]{
            let package=std::env::temp_dir().join(format!("tc-trial-shared-{}-{}-{frames_per_second}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            let(root,entry)=visual_package(&package);
            struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
            std::fs::write(&entry.save_path,&f.bytes).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
            app.omen_test_root=Some(fixture_binding(&package,&root));app.current_world=Some(entry.clone());
            app.load_save_from(&entry.save_path).unwrap();ready(&mut app);app.settings.difficulty=Difficulty::Normal;
            app.player=Player::new(stage::feet(mat+IVec3::new(0,0,6)));app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;ready(&mut app);
            let before=app.world.camaras.tick;
            frames(&mut app,frames_per_second,dt);
            assert_eq!(app.world.camaras.tick-before,20,"frame rate {frames_per_second}");
            let c=&app.world.camaras.salas[&key];assert_eq!(c.participantes.len(),1);assert!(!c.sombrio);
            outcomes.push((c.restantes+c.vivos,c.vivos,c.pausa,phase(&app)));
            let before=app.world.camaras.tick;let pause=c.pausa;
            app.screen=ShellScreen::Paused;app.update(0.25);assert_eq!(app.world.camaras.tick,before);assert_eq!(app.world.camaras.salas[&key].pausa,pause);
            app.screen=ShellScreen::Playing;
            // A half tick is serialized by the existing OMN2 owner, not a
            // second chamber accumulator. Native transient mobs return to
            // the legacy queue on reopen; remaining population is unchanged.
            let rem_before=frac(&app);
            frames(&mut app,1,0.025);assert_eq!(app.world.camaras.tick,before);
            let rem=frac(&app);assert_ne!(rem,0);assert_ne!(rem,rem_before);
            let total=app.world.camaras.salas[&key].restantes+app.world.camaras.salas[&key].vivos;
            reopen_title(&mut app,&entry);assert_eq!(frac(&app),rem);
            let c=&app.world.camaras.salas[&key];assert_eq!(c.restantes+c.vivos,total);assert_eq!(c.pausa,pause);
            let before=app.world.camaras.tick;frames(&mut app,1,0.025);
            assert_eq!(app.world.camaras.tick,before+1);assert_eq!(app.world.camaras.salas[&key].pausa,pause-1);
        }
        assert_eq!(outcomes.len(),3);assert_eq!(outcomes[0],outcomes[1]);assert_eq!(outcomes[0],outcomes[2]);
        println!("TRIAL_SHARED_FRAME_CLOCK_OK fps10_ticks20=1 fps20_ticks20=1 fps60_ticks20=1 same_population_pause=3 paused_frozen=3 fractional_native_reopens=3 next_half_tick_once=3");
    }

    #[cfg(feature="qa-trial-vault-origin")]
    #[test]
    fn visual14_vault_native_hit_key_claim_real_app(){
        use crate::omen_stage_qa as stage;
        let f=stage::build_visual14().unwrap();let l=f.layout;let key=(l.chamber.x,l.chamber.z);
        let package=std::env::temp_dir().join(format!("tc-trial-vault-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let(root,entry)=visual_package(&package);struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        std::fs::write(&entry.save_path,&f.bytes).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
        app.omen_test_root=Some(fixture_binding(&package,&root));app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();ready(&mut app);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,cd::CHAVE,2));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,cd::SOMBRIA,2));
        let mirrored=l.matrix.x.rem_euclid(16)==7;
        let ordinary=IVec3::new(l.chamber.x*16+if mirrored{13}else{2},l.matrix.y+2,l.chamber.z*16+13);
        let ominous=IVec3::new(l.chamber.x*16+if mirrored{2}else{13},ordinary.y,ordinary.z);
        assert_eq!(app.world.get_block(ordinary),cd::COFRE);assert_eq!(app.world.get_block(ominous),cd::ECLIPSE);
        fn click(a:&mut App,at:IVec3,slot:usize){
            a.player=Player::new(stage::feet(at+IVec3::new(0,0,-1)));a.fall_peak_y=a.player.pos.y;a.was_on_ground=false;
            let target=Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5);let delta=target-a.player.eye();
            a.player.yaw=(-delta.x).atan2(-delta.z);a.player.pitch=delta.y.atan2((delta.x*delta.x+delta.z*delta.z).sqrt());
            assert_eq!(crate::raycast::raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).unwrap().block,at);
            a.survival.inventory.selected=slot;a.use_right(true);
        }
        // Remove only test approach obstruction, no vault moved.
        let fake=[ordinary+IVec3::new(if mirrored{-2}else{2},0,0),ominous+IVec3::new(if mirrored{2}else{-2},0,0)];
        for (i,at) in [ordinary,ominous,fake[0],fake[1]].into_iter().enumerate(){
            for q in [at+IVec3::new(0,0,-1),at+IVec3::new(0,1,-1),at+IVec3::new(0,1,0)]{app.world.set_block(q,AIR);}
            if i>=2{app.world.set_block(at,if i==2{cd::COFRE}else{cd::ECLIPSE});}
        }
        let counts=|a:&App|(a.survival.inventory.count_item(cd::CHAVE),a.survival.inventory.count_item(cd::SOMBRIA));
        let initial_drops=app.drops.len();assert!(app.world.camaras.salas.get(&key).is_none());
        click(&mut app,ordinary,1);click(&mut app,ominous,0);click(&mut app,fake[0],0);click(&mut app,fake[1],1);
        assert_eq!(counts(&app),(2,2));assert_eq!(app.drops.len(),initial_drops);assert!(app.world.camaras.salas.get(&key).is_none());
        click(&mut app,ordinary,0);assert_eq!(counts(&app),(1,2));
        click(&mut app,ominous,1);assert_eq!(counts(&app),(1,1));
        assert_eq!(app.world.camaras.salas[&key].abertos.len(),2);
        assert_eq!(app.drops.len(),initial_drops+4);
        let drops=app.drops.iter().map(|d|(d.stack.item,d.stack.count)).collect::<Vec<_>>();
        assert!(drops.contains(&(cd::NUCLEO,1))&&drops.contains(&(cd::PRESSAGIO,1)));
        click(&mut app,ordinary,0);click(&mut app,ominous,1);assert_eq!(counts(&app),(1,1));assert_eq!(app.drops.len(),initial_drops+4);
        reopen_title(&mut app,&entry);
        assert_eq!(counts(&app),(1,1));assert_eq!(app.world.camaras.salas[&key].abertos.len(),2);assert_eq!(app.drops.len(),initial_drops+4);
        assert_eq!(app.drops.iter().map(|d|(d.stack.item,d.stack.count)).collect::<Vec<_>>(),drops);
        click(&mut app,ordinary,0);click(&mut app,ominous,1);assert_eq!(counts(&app),(1,1));assert_eq!(app.drops.len(),initial_drops+4);
        println!("TRIAL_VAULT_NATIVE_KEY_CLAIM_OK wrong_key2 placed_wrong_origin2 debit2 independent_claims2 native_reopen1 legacy_reward_stacks4 repeat_before2 repeat_after2 duplicate0");
    }

    #[cfg(feature="qa-trial-vault-origin")]
    #[test]
    fn trial_visual_prepared_native_g31_app_kit(){
        use crate::omen_stage_qa as stage;
        let Some(source)=std::env::var_os("TECHCRAFT_TEST_TRIAL_VISUAL_NATIVE")else{return;};
        let source=std::path::PathBuf::from(source);assert!(source.is_absolute());
        let raw=std::fs::read(&source).unwrap();let loaded=save::game_from_bytes(&raw).unwrap();
        let l=stage::layout().unwrap();assert!(signed_scope_world(RoomScope::Visual14,&loaded.world));assert_eq!(loaded.player.as_ref().unwrap().pos,stage::feet(l.landing));
        // G31 does not have the new explicit process capability. The
        // staged native world MUST stay rejected on the production path.
        assert!(open_authenticated(&source,&loaded.world).is_none());
        let package=std::env::temp_dir().join(format!("tc-trial-g31-kit-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let(root,entry)=visual_package(&package);struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        std::fs::write(&entry.save_path,&raw).unwrap();let mut app=App::build(AudioEngine::silent_for_test);
        app.omen_test_root=Some(fixture_binding(&package,&root));app.current_world=Some(entry.clone());
        app.load_save_from(&entry.save_path).unwrap();ready(&mut app);app.settings.difficulty=Difficulty::Normal;
        for (id,n) in [(crate::item::ITEM_STONE,16),(crate::item::ITEM_GLASS,16),(crate::item::ITEM_IRON_PICKAXE,1),(cd::CHAVE,2),(cd::SOMBRIA,2)]{
            assert_eq!(app.survival.inventory.count_item(id),n);
        }
        app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;
        assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});frames(&mut app,1,0.05);assert!(matches!(phase(&app),Phase::Bad{..}));
        let target=l.matrix+IVec3::new(0,0,6);app.player=Player::new(stage::feet(target));app.fall_peak_y=app.player.pos.y;app.was_on_ground=false;ready(&mut app);
        let wall=l.matrix+IVec3::new(0,1,3);for p in [wall,wall+IVec3::new(0,-1,0)]{app.world.set_block(p,STONE);}
        frames(&mut app,1,0.05);assert!(matches!(phase(&app),Phase::Bad{..}));
        for p in [wall,wall+IVec3::new(0,-1,0)]{app.world.set_block(p,crate::block::GLASS);}
        frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:18000});
        frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});
        reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});
        assert_eq!(app.survival.inventory.count_item(cd::CHAVE),2);assert_eq!(app.survival.inventory.count_item(cd::SOMBRIA),2);
        assert_eq!(std::fs::read(&source).unwrap(),raw);
        println!("TRIAL_VISUAL_G31_PREPARED_APP_OK native_kit5=1 yellow_blocked1 stone_blocked1 glass_convert1 trial_reopen1 keys_preserved2 G31_production_refused1 source_unchanged1");
    }

    #[cfg(not(feature="qa-omen-visual14"))]
    #[test]
    fn omen_visual14_feature_off_refuses_fresh_native_marker_world(){
        let package=std::env::temp_dir().join(format!("tc-visual14-off-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&package).unwrap();let _cleanup=Cleanup(package.clone());
        let root=package.join("qa-end-nativo");std::fs::create_dir(&root).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA agouro visual 14",SEED,GameMode::Survival.name()).unwrap();
        std::fs::write(root.join("qa-omen-visual14-root.txt"),b"TECHCRAFT QA OMEN VISUAL14 ROOT 1
").unwrap();
        std::fs::write(entry.dir.join("qa-omen-visual14-world.txt"),b"TECHCRAFT QA OMEN VISUAL14 WORLD 1
").unwrap();
        let mut w=World::new(SEED);w.set_block_quiet(MARK,crate::block::GOLD_BLOCK);w.set_block_quiet(crate::omen_qa::VISUAL14_MARK,crate::block::DIAMOND_BLOCK);
        let feet=Vec3::new(1.5,141.,1.5);let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
        save::save_game(&w,&player,&Default::default(),&entry.save_path).unwrap();
        let original=std::fs::read(&entry.save_path).unwrap();assert!(claims_visual14_world(&save::game_from_bytes(&original).unwrap().world));
        let mut app=App::build(AudioEngine::silent_for_test);app.omen_test_root=Some(fixture_binding(&package,&root));app.current_world=Some(entry.clone());
        assert!(open_for_root(&root,&entry.save_path,&w).is_none());
        assert!(app.load_save_from(&entry.save_path).is_err());assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        println!("TRIAL_VISUAL14_FEATURE_OFF_OK fresh_native_refused=1 source_unchanged=1");
    }

    #[test]
    fn omen_prepared_stage_real_process(){
        if std::env::var_os("TECHCRAFT_TEST_OMEN_STAGE_PROCESS").as_deref()!=Some(std::ffi::OsStr::new("1")){return;}
        use crate::omen_stage_qa as stage;
        // No test-root injection: validate the actual child executable hash,
        // manifest, cwd, T flags and root with the same production selector.
        let binding=crate::launch_root::select_process().expect("actual T process binding");assert_eq!(binding.mode(),"T");
        let root=binding.root().to_owned();assert_eq!(std::fs::read(root.join("omen-stage-process-only.txt")).unwrap(),b"TECHCRAFT OMEN PROCESS QA 1\n");
        crate::launch_root::install_process_binding(&binding).unwrap();assert_eq!(crate::launch_root::authenticated_general_root("T"),Some(root.as_path()));assert_eq!(crate::launch_root::authenticated_omen_root(),Some(root.as_path()));
        let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug==stage::SLUG).expect("prepared scene");
        let l=stage::layout().unwrap();let raw=std::fs::read(&entry.save_path).unwrap();let loaded=save::game_from_bytes(&raw).unwrap();
        assert!(stage::verify_route(&loaded.world,&l));assert_eq!(loaded.player.as_ref().unwrap().pos,stage::feet(l.neutral));
        let control=root.join("mundos/qa-omen-wrong-path");std::fs::create_dir(&control).unwrap();let wrong=control.join(crate::shell::WORLD_SAVE_FILE);std::fs::write(&wrong,&raw).unwrap();
        assert!(open_authenticated(&wrong,&loaded.world).is_none());
        let marker=entry.dir.join(stage::WORLD_MARKER);let original=std::fs::read(&marker).unwrap();std::fs::write(&marker,b"wrong\n").unwrap();assert!(open_authenticated(&entry.save_path,&loaded.world).is_none());std::fs::write(&marker,&original).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();ready(&mut app);app.settings.difficulty=Difficulty::Normal;
        assert!(app.omen_test_root.is_none());assert_eq!(phase(&app),Phase::None);assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),u32::from(stage::BOTTLES));assert_eq!(app.survival.inventory.count_item(ITEM_MILK_BUCKET),u32::from(stage::MILK));
        assert!(app.mobs.iter().any(|m|m.kind==MobKind::Villager&&m.health>0.&&m.home_center==Some(l.village)));
        app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),2);
        // Move fixture player to the real red-route endpoint (no fake
        // conversion), then actual App tick and menu roundtrip.
        app.player=Player::new(stage::feet(l.raid));ready(&mut app);frames(&mut app,1,0.05);
        let Phase::Raid{level:1,ticks:600,origin,center}=phase(&app)else{panic!("prepared Raid conversion {:?}",phase(&app));};assert_eq!(center,l.village);
        reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Raid{level:1,ticks:600,origin,center});
        app.survival.inventory.selected=1;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;assert_eq!(phase(&app),Phase::None);assert!(app.world.cerco.invasao.is_none());
        // Yellow landing outside room detection/nearby village. The same
        // bottle is consumed here, then the real resident matrix detects.
        app.player=Player::new(stage::feet(l.landing));ready(&mut app);assert!(!detected(&app.world,&app.player));app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;assert_eq!(phase(&app),Phase::Bad{level:1,ticks:120000});
        app.player=Player::new(stage::feet(l.trial));ready(&mut app);assert!(detected(&app.world,&app.player));frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:18000});frames(&mut app,1,0.05);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});assert!(app.world.camaras.salas[&(l.chamber.x,l.chamber.z)].sombrio);
        reopen_title(&mut app,&entry);assert_eq!(phase(&app),Phase::Trial{level:1,ticks:17999});app.survival.inventory.selected=2;app.mouse_right=true;app.use_right(true);frames(&mut app,32,0.05);app.mouse_right=false;assert_eq!(phase(&app),Phase::None);assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),1);assert_eq!(app.survival.inventory.count_item(ITEM_MILK_BUCKET),1);
        assert!(app.save_game());assert_eq!(std::fs::read(wrong).unwrap(),raw);assert_eq!(std::fs::read(marker).unwrap(),original);
        println!("OMEN_PREPARED_PROCESS_OK production_T=1 path_refused=1 marker_refused=1 safe_route=1 bad120000=1 raid600=1 trial18000=1 drink32=2 milk32=2 active_reopens=2 control_unchanged=1");
    }
    #[test]
    fn omen_app_trial_requires_resident_clear_adjacent_matrix(){
        let mut w=World::new(SEED);let(cp,y,mirror)=cd::plano(SEED,0,0);let mut ch=Chunk::new(cp);cd::gerar(SEED,&mut ch);w.insert_chunk(ch);
        let mat=IVec3::new(cp.x*16+if mirror{7}else{8},y+1,cp.z*16+5);assert_eq!(w.get_block(mat),cd::MATRIZ);
        let mut p=Player::new(Vec3::new(mat.x as f32+0.5,mat.y as f32,mat.z as f32+2.5));
        assert!(detected(&w,&p));let blocked=IVec3::new(mat.x,mat.y+1,mat.z+1);w.set_block_quiet(blocked,STONE);assert!(!detected(&w,&p));w.set_block_quiet(blocked,AIR);
        let clear=p.pos;p.pos.z+=8.;assert!(!detected(&w,&p));p.pos=clear;
        let mut o=Omen::default();assert!(o.grant_verified_bad(1));assert!(o.try_trial(detected(&w,&p)));assert_eq!(o.phase(),Phase::Trial{level:1,ticks:18000});
        let mut survival=SurvivalState::new();let mut mobs=vec![];let mut r=Redstone::new();cd::combate::tick_with_omen(&mut w,&mut p,&mut survival,&mut mobs,&mut r,0.05,Some(o.trial_active()));
        assert!(w.camaras.salas[&(cp.x,cp.z)].sombrio);assert_eq!(w.camaras.agouro,0);assert!(!w.camaras.pressagio);assert!(!detected(&w,&p));assert_eq!(o.phase(),Phase::Trial{level:1,ticks:18000});
        assert_eq!(o.tick(),Expired::None);assert_eq!(o.phase(),Phase::Trial{level:1,ticks:17999});
        println!("OMEN_APP_TRIAL_OK matrix1 wall_refused1 distant_refused1 shared18000 legacy_clocks0");
    }
}
