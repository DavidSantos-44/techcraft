//! Dedicated authenticated QA room. The native GQA1 envelope is never
//! accepted by the generic DVXL reader or other profiles.
use super::*;
use crate::golem_creation_native_qa::{self as native,CreatedGolem,QA_SEED,QA_SLUG as SLUG,
    QA_ROOT_MARKER as ROOT_MARKER,QA_WORLD_MARKER as WORLD_MARKER,QA_ROOT_MAGIC as ROOT_MAGIC,QA_WORLD_MAGIC as WORLD_MAGIC};
const MAX_BYTES:u64=64*1024*1024+4096;
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,magic:&[u8])->bool{
    real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(magic)
}
fn is_room_path(root:&Path,path:&Path)->bool{
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){return false;}
    let Some(dir)=path.parent()else{return false;};
    if dir.file_name().and_then(|n|n.to_str())!=Some(SLUG){return false;}
    dir.parent().and_then(|p|p.canonicalize().ok()).zip(root.join("mundos").canonicalize().ok()).is_some_and(|(a,b)|a==b)
}
fn matches_path(root:&Path,path:&Path)->bool{
    let worlds=root.join("mundos");let room=worlds.join(SLUG);
    is_room_path(root,path)&&real(root,true)&&real(&worlds,true)&&real(&room,true)&&real(path,false)
        &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&room.join(WORLD_MARKER),WORLD_MAGIC)
        &&path.canonicalize().ok().zip(room.join(crate::shell::WORLD_SAVE_FILE).canonicalize().ok()).is_some_and(|(a,b)|a==b)
}
fn read(path:&Path)->Result<Vec<u8>,String>{
    use std::io::Read;
    let f=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>MAX_BYTES{return Err("Snapshot GQA1 grande".into());}
    let mut bytes=Vec::new();f.take(MAX_BYTES+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()as u64>MAX_BYTES{return Err("Snapshot GQA1 grande".into());}Ok(bytes)
}
pub(super) struct Session{
    root:std::path::PathBuf,path:std::path::PathBuf,
    created:Vec<CreatedGolem>,last_sha:String,
    #[cfg(feature="qa-golem-created-live")] live_ids:Vec<u64>,
    #[cfg(feature="qa-golem-created-live")] live_poisoned:bool,
}
impl Session{
    fn open(root:&Path,path:&Path)->Result<(save::SaveGame,Self),String>{
        if !matches_path(root,path){return Err("Raiz/sala GQA1 não autenticada".into());}
        let raw=read(path)?;let snapshot=native::open(&raw).map_err(|e|format!("GQA1: {e:?}"))?;
        let game=native::scoped_game(&snapshot).map_err(|e|format!("GQA1: {e:?}"))?;
        Ok((game,Self{root:root.to_owned(),path:path.to_owned(),created:snapshot.created,last_sha:crate::updater::sha256_hex(&raw),
            #[cfg(feature="qa-golem-created-live")] live_ids:Vec::new(),
            #[cfg(feature="qa-golem-created-live")] live_poisoned:false,
        }))
    }
    pub(super)fn created(&self)->&[CreatedGolem]{&self.created}
    fn matches(&self,path:&Path,w:&World)->bool{
        #[cfg(feature="qa-golem-created-live")]
        if !self.live_ids.is_empty()||self.live_poisoned{return false;}
        self.path==path&&w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&matches_path(&self.root,path)
    }
    /// Move owned bodies into the *same* normal step, no cloned Mob, no
    /// second scheduler, no filesystem work in the step. A save while
    /// transferred is refused, and the ordinary writer never sees them.
    #[cfg(feature="qa-golem-created-live")]
    fn begin_live(&mut self,mobs:&mut Vec<Mob>)->bool{
        if self.live_poisoned||!self.live_ids.is_empty()||self.created.is_empty()
            ||mobs.iter().any(|m|m.golem_live_origin.is_some()||self.created.iter().any(|g|g.id()==m.id))
            ||mobs.try_reserve(self.created.len()).is_err()
            ||self.live_ids.try_reserve(self.created.len()).is_err(){return false;}
        for g in self.created.drain(..){
            self.live_ids.push(g.id());mobs.push(g.into_live());
        }
        true
    }
    #[cfg(feature="qa-golem-created-live")]
    fn finish_live(&mut self,mobs:&mut Vec<Mob>){
        // extract_if transfers ownership without reordering other mobs.
        // Existing death handling may legitimately remove a body first.
        for m in mobs.extract_if(..,|m|m.golem_live_origin.is_some()){
            if !self.live_ids.contains(&m.id)||m.kind!=MobKind::Golem||self.created.iter().any(|g|g.id()==m.id){
                self.live_poisoned=true;
            }
            if let Some(g)=CreatedGolem::from_live(m){self.created.push(g);}
        }
        if mobs.iter().any(|m|self.live_ids.contains(&m.id)){self.live_poisoned=true;}
        self.live_ids.clear();
    }
    #[cfg(all(test,feature="qa-golem-created-live"))]
    pub(super)fn fixture_created_mut(&mut self)->&mut [CreatedGolem]{&mut self.created}
    fn create(&mut self,w:&mut World,ordinary:&[Mob],placed:IVec3,previous:BlockId,new:BlockId)->Result<[IVec3;9],native::Error>{
        // A private QA identity sequence; never reserve or reinterpret
        // an ordinary mob's ID, never claim Java UUID sequence.
        let id=(91012501..91013501).find(|&id|!ordinary.iter().any(|m|m.id==id)&&!self.created.iter().any(|m|m.id()==id))
            .ok_or(native::Error::Capacity)?;
        native::create_in_world(w,ordinary,&mut self.created,placed,previous,new,id)
    }
    pub(super)fn persist(&mut self,path:&Path,base:&[u8])->Result<(),String>{
        use std::io::Write;
        #[cfg(feature="qa-golem-created-live")]
        if self.live_poisoned||!self.live_ids.is_empty(){return Err("GQA1 em passo vivo ou inconsistente".into());}
        if self.path!=path||!matches_path(&self.root,path){return Err("Raiz/sala GQA1 não autenticada".into());}
        let old=read(path)?;
        if crate::updater::sha256_hex(&old)!=self.last_sha{return Err("Snapshot GQA1 anterior mudou".into());}
        let prior=native::open(&old).map_err(|e|format!("GQA1 anterior: {e:?}"))?;
        native::scoped_game(&prior).map_err(|e|format!("GQA1 anterior: {e:?}"))?;
        let bytes=native::seal(base,&self.created).map_err(|e|format!("GQA1: {e:?}"))?;
        let round=native::open(&bytes).map_err(|e|format!("GQA1: {e:?}"))?;
        native::scoped_game(&round).map_err(|e|format!("GQA1: {e:?}"))?;
        if native::seal(&round.base,&round.created).map_err(|e|format!("GQA1: {e:?}"))?!=bytes{return Err("GQA1 não reabre exatamente".into());}
        let tmp=path.with_extension("golem-create-qa.tmp");
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
        let written=file.write_all(&bytes).and_then(|_|file.sync_all());drop(file);
        let result=written.map_err(|e|e.to_string()).and_then(|_|{
            if !matches_path(&self.root,path)||read(path)?!=old{return Err("Snapshot GQA1 anterior mudou".into());}
            std::fs::rename(&tmp,path).map_err(|e|e.to_string())
        });
        if result.is_err(){let _=std::fs::remove_file(&tmp);}
        result?;self.last_sha=crate::updater::sha256_hex(&bytes);Ok(())
    }
}
impl App{
    fn golem_creation_root(&self)->Option<&Path>{
        #[cfg(test)]if let Some(root)=self.golem_creation_test_root.as_deref(){return Some(root);}
        crate::launch_root::authenticated_golem_creation_root()
    }
    pub(super)fn golem_creation_open_if_room(&self,path:&Path)->Option<Result<(save::SaveGame,Session),String>>{
        let Some(root)=self.golem_creation_root()else{
            if crate::launch_root::authenticated_general_root("T").is_some_and(|r|is_room_path(r,path)){
                return Some(Err("GQA1 exige capability Geral37/38 criação exclusiva".into()));
            }
            return None;
        };
        if !is_room_path(root,path){return None;}Some(Session::open(root,path))
    }
    fn golem_creation_other_owner(&self)->bool{
        if self.grindstone_qa_open(){return true;}
        if self.eco.is_some()||self.city_profile.is_some()||self.shulker_session.is_some()
            ||self.phantom_timing.is_some()||self.phantom_qa.is_some()||self.phantom_clock_trial.is_some()
            ||self.advancement_session.is_some()||self.magic_qa.is_some(){return true;}
        #[cfg(feature="qa-cat-arena")]
        if self.cat_qa.is_some(){return true;}
        #[cfg(feature="qa-omen-app")]
        if self.omen_app.is_some(){return true;}
        #[cfg(feature="qa-regional-clock-prototype")]
        if self.regional_clock_session.is_some(){return true;}
        #[cfg(feature="qa-player-snowball-runtime")]
        if self.snowball_trial.is_some(){return true;}
        #[cfg(feature="qa-feather-runtime-room")]
        if self.feather_room_active{return true;}
        #[cfg(feature="qa-husk-fresh-evidence")]
        if self.husk_fresh_trial.is_some(){return true;}
        #[cfg(any(all(test,feature="qa-pearl-kinematics"),feature="qa-pearl-runtime"))]
        if self.pearl_test.is_some(){return true;}
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){return true;}
        false
    }
    pub(super)fn golem_creation_save_compatible(&self)->bool{
        let (Some(session),Some(entry))=(self.golem_creation_session.as_ref(),self.current_world.as_ref())else{return false;};
        self.base_seed==QA_SEED&&!self.golem_creation_other_owner()&&session.matches(&entry.save_path,&self.world)
    }
    #[cfg(feature="qa-golem-created-live")]
    pub(super)fn begin_golem_live_tick(&mut self)->bool{
        // Authentication was checked at open; path/seed/profile binding
        // is in-memory in each frame. Every save/placement revalidates
        // the root markers; the disposable room cannot switch dimension.
        if self.screen!=ShellScreen::Playing||self.survival.is_dead()||self.base_seed!=QA_SEED
            ||self.world.seed!=QA_SEED||self.world.dimension!=Dimension::Overworld
            ||self.golem_creation_other_owner(){return false;}
        let (Some(session),Some(entry))=(self.golem_creation_session.as_mut(),self.current_world.as_ref())else{return false;};
        if session.path!=entry.save_path||entry.slug!=SLUG{return false;}
        session.begin_live(&mut self.mobs)
    }
    #[cfg(feature="qa-golem-created-live")]
    pub(super)fn end_golem_live_tick(&mut self){
        if let Some(session)=self.golem_creation_session.as_mut(){session.finish_live(&mut self.mobs);}
    }
    #[cfg(feature="qa-golem-created-repair")]
    pub(super)fn golem_live_repair_body(&self,index:usize)->bool{
        let (Some(session),Some(mob),Some(entry))=(self.golem_creation_session.as_ref(),self.mobs.get(index),self.current_world.as_ref())else{return false;};
        use crate::golem_creation_plan::Origin;
        // Only the exact body borrowed after the fresh signed-scope check
        // in use_right, never an ordinary golem in the same room.
        !session.live_poisoned&&session.path==entry.save_path&&entry.slug==SLUG
            &&mob.kind==MobKind::Golem&&mob.golem_live_origin==Some(Origin::PlayerCreated)&&session.live_ids.contains(&mob.id)
    }
    pub(super)fn try_golem_creation(&mut self,placed:IVec3,previous:BlockId,new:BlockId){
        if crate::pumpkin::face(new).is_none()||!self.golem_creation_save_compatible(){return;}
        let Some(session)=self.golem_creation_session.as_mut()else{return;};
        let Ok(cells)=session.create(&mut self.world,&self.mobs,placed,previous,new)else{return;};
        for at in cells{self.queue_affected(at);self.redstone.notify(at);self.fluids.notify(at);}
    }
}

/// Actual game process verification, exclusively on a disposable copy.
/// Never accepts a pristine shipped room without the harness-only marker.
#[cfg(feature="qa-golem-created-repair")]
pub fn golem_creation_process_probe()->Result<(),String>{
    use crate::{block::{AIR,IRON_BLOCK},item::{ITEM_CARVED_PUMPKIN,ITEM_IRON_INGOT,ITEM_STONE},golem_creation_plan::Origin};
    let root=crate::launch_root::authenticated_golem_creation_root().ok_or("Golem creation requires explicit Geral37/38 T capability")?;
    if !marker(&root.join("golem-creation-process-only.txt"),b"TECHCRAFT GOLEM CREATION PROCESS COPY 1\n"){return Err("Golem creation process proof requires disposable copy marker".into());}
    let path=root.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE);
    let control=root.join("mundos/qa-reparo-golem/mundo.dvxl");
    let original=read(&path)?;let control_bytes=read(&control)?;
    assert!(save::game_from_bytes(&original).is_ok());
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("golem-create-probe-audio.cfg"))));
    fn open(a:&mut App)->Result<(),String>{
        a.refresh_worlds();
        let entry=a.worlds.iter().find(|e|e.slug==SLUG).ok_or("Missing created golem room")?.clone();
        a.start_loading("Abrir Criacao Golem",PendingAction::Open(entry));
        for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.golem_creation_session.is_none(){return Err(a.error_message.clone());}
        a.eco=None;a.grabbed=true;Ok(())
    }
    open(&mut a)?;
    assert!(a.golem_creation_session.as_ref().unwrap().created().is_empty());
    assert_eq!(a.survival.inventory.count_item(ITEM_CARVED_PUMPKIN),1);
    assert_eq!(a.survival.inventory.count_item(ITEM_IRON_INGOT),4);
    assert_eq!(a.survival.inventory.count_item(ITEM_STONE),2);
    let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).ok_or("Prepared T is not aimed")?;
    assert_eq!(hit.normal,IVec3::new(0,1,0));assert_eq!(a.world.get_block(hit.block),IRON_BLOCK);
    let head=hit.block+hit.normal;
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_CARVED_PUMPKIN),0);
    for y in head.y-2..=head.y{for x in head.x-1..=head.x+1{assert_eq!(a.world.get_block(IVec3::new(x,y,head.z)),AIR);}}
    let g=a.golem_creation_session.as_ref().unwrap().created()[0];
    let id=g.id();assert_eq!(g.origin(),Origin::PlayerCreated);assert_eq!(g.health(),100.);
    assert!(a.mobs.iter().any(|m|m.id==91012500)&&a.mobs.iter().all(|m|m.id!=id));
    a.update(0.05);
    assert_eq!(a.golem_creation_session.as_ref().unwrap().created()[0].id(),id);
    assert!(a.mobs.iter().all(|m|m.id!=id&&m.golem_live_origin.is_none()));
    assert_eq!(read(&path)?,original);
    a.save_and_title();if a.screen!=ShellScreen::Title||a.golem_creation_session.is_some(){return Err(a.error_message.clone());}
    let bytes=read(&path)?;assert!(save::game_from_bytes(&bytes).is_err());
    let archived=native::open(&bytes).map_err(|e|format!("GQA1 {e:?}"))?;
    assert_eq!(archived.created.len(),1);assert_eq!(archived.created[0].id(),id);
    let base=save::game_from_bytes(&archived.base).unwrap();assert!(base.village_mobs.iter().all(|m|m.id!=id));
    open(&mut a)?;assert_eq!(a.golem_creation_session.as_ref().unwrap().created()[0].id(),id);
    assert_eq!(a.survival.inventory.count_item(ITEM_IRON_INGOT),4);
    assert_eq!(read(&control)?,control_bytes);
    #[cfg(feature="qa-grindstone-runtime")]
    if crate::launch_root::authenticated_grindstone_root().is_some(){
        let grind=root.join("mundos/qa-rebolo/mundo.dvxl");
        let initial=read(&grind)?;
        // Same process, same App and worlds list: successful save releases
        // private created-golem owner before the other native room opens.
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.golem_creation_session.is_none());
        let saved=read(&path)?;
        let entry=a.worlds.iter().find(|e|e.slug=="qa-rebolo").cloned().ok_or("Grindstone room missing")?;
        a.start_loading("Abrir QA Rebolo",PendingAction::Open(entry));
        for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing);assert!(a.golem_creation_session.is_none());
        assert!(a.grindstone_scope(IVec3::new(8,150,8)));
        assert_eq!(read(&grind)?,initial);assert_eq!(read(&path)?,saved);
        assert_eq!(read(&control)?,control_bytes);
        println!("GOLEM_G38_SHARED_ROOM_SWITCH_OK same_app=1 golem_released=1 grindstone_active=1 both_native_unchanged=1");
    }
    println!("GOLEM_G38_ACTUAL_PROCESS_OK T=1 menu2=1 head=1 debit=1 materials5=1 origin=1 live_tick=1 ordinary_preserved=1 native_reopen=1 old_reader_refused=1 repair_kit4=1 neighbor_unchanged=1");
    Ok(())
}
