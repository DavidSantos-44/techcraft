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
pub(super) struct Session{
    pub(super) omen:Omen,captain_claimed:bool,
    root:std::path::PathBuf,path:std::path::PathBuf,
    remainder:u32,valid:bool,pending:Option<Phase>,
}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(p)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,expected:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(expected)}
pub(super) fn open_authenticated(path:&Path,w:&World)->Option<Session>{open_for_root(crate::launch_root::authenticated_omen_root()?,path,w)}
fn signed_path(root:&Path,path:&Path)->bool{
    let worlds=root.join("mundos");let dir=worlds.join(SLUG);let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
    real(root,true)&&real(&worlds,true)&&real(&dir,true)&&real(path,false)&&real(&expected,false)
        &&path.canonicalize().is_ok_and(|p|expected.canonicalize().is_ok_and(|e|p==e))
        &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)
}
pub(super) fn open_for_root(root:&Path,path:&Path,w:&World)->Option<Session>{
    if !signed_path(root,path)||!signed_world(w)||w.camaras.pressagio||w.camaras.agouro!=0||w.cerco.pressagio!=0.{return None;}
    let saved=w.camaras.saved_omen;
    let omen=if let Some(saved)=saved{saved.restore(w)?}else{Omen::default()};
    Some(Session{omen,captain_claimed:saved.is_some_and(|r|r.captain_claimed),root:root.to_owned(),path:path.to_owned(),
        remainder:saved.map_or(0,|r|r.remainder),valid:true,pending:saved.filter(|r|r.pending()).map(|r|r.phase)})
}
impl Session{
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
        if q.phase_for_entry()!=before{return;}
        for _ in 0..ticks{self.tick_omen_app_once();}
    }
    fn tick_omen_app_once(&mut self){
        let Some(q)=self.omen_app.as_mut()else{return;};
        if q.pending.is_some(){return;}
        if self.world.dimension==Dimension::Overworld&&self.survival.mode==GameMode::Survival{
            if let Phase::Bad{..}=q.omen.phase(){
                if q.omen.try_trial(detected(&self.world,&self.player))||q.omen.try_raid(&self.world.cerco,&self.world,self.player.pos,self.settings.difficulty,&self.mobs){return;}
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
        if !q.matches(path,self.base_seed,&self.world)||!signed_path(&q.root,path){return Err("Sessão ou raiz QA inválida".into());}
        let record=q.snapshot();
        let surface=if self.world.dimension==Dimension::Overworld{&mut self.world}else{
            &mut self.inactive.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or("QA sem Overworld inativo")?.world
        };
        if !signed_world(surface)||surface.camaras.pressagio||surface.camaras.agouro!=0||surface.cerco.pressagio!=0.{return Err("Origem QA inválida".into());}
        surface.camaras.saved_omen=record;Ok(())
    }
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
