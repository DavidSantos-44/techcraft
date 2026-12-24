//! Internal App proof only. No package enables qa-omen-app. One Omen,
//! advanced at the existing completed farm-loop tick, not a new clock.
use super::*;
use crate::{omen_qa::{Omen,Phase,Expired,SavedOmen,APP_SEED as SEED,APP_MARK as MARK,signed_world},camara_desafio as cd};
const SLUG:&str="qa-agouro-compartilhado";
const ROOT_MARKER:&str="qa-omen-app-root.txt";
const WORLD_MARKER:&str="qa-omen-app-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA OMEN APP WORLD 1\n";
const CAPTAIN_ID:u64=91015601;
#[derive(Default)]
pub(super) struct Session{pub(super) omen:Omen,captain_claimed:bool}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(p)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,expected:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(expected)}
pub(super) fn open_authenticated(path:&Path,w:&World)->Option<Session>{open_for_root(crate::launch_root::authenticated_general_root("T")?,path,w)}
pub(super) fn open_for_root(root:&Path,path:&Path,w:&World)->Option<Session>{
    let worlds=root.join("mundos");let dir=worlds.join(SLUG);let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
    if !real(root,true)||!real(&worlds,true)||!real(&dir,true)||!real(path,false)||!real(&expected,false)||!path.canonicalize().is_ok_and(|p|expected.canonicalize().is_ok_and(|e|p==e))
        ||!marker(&root.join(ROOT_MARKER),ROOT_MAGIC)||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)||!signed_world(w)
        ||w.camaras.pressagio||w.camaras.agouro!=0||w.cerco.pressagio!=0.{return None;}
    if let Some(saved)=w.camaras.saved_omen{
        return Some(Session{omen:saved.restore(w)?,captain_claimed:saved.captain_claimed});
    }
    Some(Session::default())
}
impl Session{
    pub(super) fn snapshot(&self)->Option<SavedOmen>{
        let phase=self.omen.phase();
        (phase!=Phase::None||self.captain_claimed).then_some(SavedOmen{phase,captain_claimed:self.captain_claimed})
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
    /// Called only from update's existing completed 20Hz farm loop.
    /// Conversion starts a full-duration phase; next tick decrements.
    pub(super) fn tick_omen_app_once(&mut self){
        let Some(session)=self.omen_app.as_mut()else{return;};
        if self.screen!=ShellScreen::Playing{return;}
        if self.survival.is_dead(){session.omen.clear();return;}
        if self.world.dimension!=Dimension::Overworld||self.survival.mode!=GameMode::Survival{return;}
        if let Phase::Bad{..}=session.omen.phase(){
            if session.omen.try_trial(detected(&self.world,&self.player))||session.omen.try_raid(&self.world.cerco,&self.world,self.player.pos,self.settings.difficulty,&self.mobs){return;}
        }
        if let Expired::Raid(event)=session.omen.tick(){
            let mut raid=std::mem::take(&mut self.world.cerco);
            let result=event.activate(&mut raid,&self.world,self.settings.difficulty,&self.mobs);
            self.world.cerco=raid;
            if result==crate::cerco::Evento::Comecou{self.audio.play(Sound::NoteBlock(crate::note_block::Instrument::Bell,3),1.);}
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::AIR,shell::Difficulty,chunk::{Chunk,ChunkPos},save::PlayerSave,village::{Profession,VillagerData,village_center},item::{ITEM_MILK_BUCKET,ITEM_BUCKET}};
    fn pos(c:IVec3,dx:f32)->Vec3{Vec3::new(c.x as f32+0.5+dx,c.y as f32+1.,c.z as f32+0.5)}
    #[test]
    fn omen_app_signed_real_drink_and_shared_clock(){
        let package=std::env::temp_dir().join(format!("tc-omen-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&package).unwrap();let root=package.join("qa-end-nativo");std::fs::create_dir(&root).unwrap();struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _cleanup=Cleanup(package.clone());
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA agouro compartilhado",SEED,GameMode::Survival.name()).unwrap();assert_eq!(entry.slug,SLUG);
        let control=crate::shell::create_world_entry(&root.join("mundos"),"Controle",SEED,GameMode::Survival.name()).unwrap();
        let c=village_center(SEED,(0,0)).unwrap();let cp=ChunkPos::from_world(c.x,c.z);let mut w=World::new(SEED);let mut chunks=Vec::new();
        for z in -2..=2{for x in -2..=2{let mut ch=Chunk::new(cp.offset(x,z));for a in 0..16{for b in 0..16{ch.set(a,c.y,b,STONE);}}ch.edited=true;chunks.push(ch);}}
        w.insert_chunks_batch(chunks);w.set_block_quiet(MARK,crate::block::GOLD_BLOCK);
        let far=pos(c,40.);w.set_block_quiet(IVec3::new(far.x.floor()as i32,c.y,far.z.floor()as i32),STONE);let player=PlayerSave::new(far,0.,0.,far,SurvivalState::new());
        save::save_game(&w,&player,&Default::default(),&entry.save_path).unwrap();save::save_game(&w,&player,&Default::default(),&control.save_path).unwrap();
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        assert!(open_for_root(&root,&control.save_path,&w).is_none());assert!(open_for_root(&root,&entry.save_path,&World::new(SEED)).is_none());
        assert!(open_for_root(&root,&entry.save_path,&w).is_some());assert!(open_authenticated(&entry.save_path,&w).is_none());
        let binding=crate::launch_root::omen_test_binding(&package,&root).unwrap();assert_eq!(binding.mode(),"T");assert_eq!(binding.root(),root.canonicalize().unwrap());
        let before=std::fs::read(&entry.save_path).unwrap();let ctrl=std::fs::read(&control.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);app.omen_test_root=Some(binding.root().to_owned());app.current_world=Some(entry.clone());app.load_save_from(&entry.save_path).unwrap();
        app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.survival.mode=GameMode::Survival;app.settings.difficulty=Difficulty::Normal;
        assert!(app.omen_app.is_some());app.mobs.clear();let mut villager=Mob::new(MobKind::Villager,pos(c,1.),781);villager.villager=Some(VillagerData::new(Some(Profession::Farmer),c,c,c,c));app.mobs.push(villager);
        app.player.pos=far;
        let mut captain=Mob::new(MobKind::Pillager,far,CAPTAIN_ID);captain.cerco.capitao=true;captain.health=0.;assert_eq!(captain.id,CAPTAIN_ID);
        app.mob_loot_attributed(MobKind::Pillager,far,Some(captain.clone()),true,true,true);
        app.mob_loot_attributed(MobKind::Pillager,far,Some(captain),true,true,true);
        let bottles:Vec<_>=app.drops.iter().filter(|d|d.stack.item==cd::PRESSAGIO).map(|d|d.stack).collect();assert_eq!(bottles.len(),1);assert_eq!(app.world.cerco.pressagio,0.);assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::None);
        // The fixture transfers the actual dropped bottle to the held slot;
        // the right-click/cancel/finish is the App's ordinary drink path.
        app.drops.clear();app.survival.inventory.slots[0]=Some(bottles[0]);app.survival.inventory.selected=0;app.mouse_right=true;app.use_right(true);
        assert!(app.drink.is_some());for _ in 0..10{app.drink_tick(0.05);}app.mouse_right=false;app.drink_tick(0.05);assert!(app.drink.is_none());assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),1);
        app.mouse_right=true;app.use_right(true);for _ in 0..31{app.drink_tick(0.05);}assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),1);app.drink_tick(0.05);
        assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),0);assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE),0);
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Bad{level:1,ticks:120000});
        // Real save+exit to title while Bad is active, no stuck menu.
        assert!(app.load_save_from(&control.save_path).is_err());app.travel_through_portal();assert_eq!(app.world.dimension,Dimension::Overworld);
        app.save_and_title();assert_eq!(app.screen,ShellScreen::Title);assert!(app.omen_app.is_none());
        let bad_bytes=std::fs::read(&entry.save_path).unwrap();assert_ne!(bad_bytes,before);
        let mut outsider=App::build(AudioEngine::silent_for_test);
        assert!(outsider.load_save_from(&entry.save_path).is_err());assert_eq!(std::fs::read(&entry.save_path).unwrap(),bad_bytes);
        app.omen_test_open_world(entry.clone());assert_eq!(app.screen,ShellScreen::Playing);app.eco=None;app.grabbed=true;
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Bad{level:1,ticks:120000});
        assert!(app.omen_app.as_ref().unwrap().captain_claimed);
        assert_eq!(app.survival.inventory.count_item(cd::PRESSAGIO),0);
        let acquired=pos(c,2.);app.player.pos=acquired;app.tick_omen_app_once();assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Raid{level:1,ticks:600,origin:acquired,center:c});
        // The same method is the sole completed tick owner. Advance some
        // explicit completed ticks, prove the actual App loop below, not
        // wall-clock equivalence for unconstrained frame times.
        app.player.pos=far;for _ in 0..598{app.tick_omen_app_once();}assert!(app.world.cerco.invasao.is_none());
        app.save_and_title();assert_eq!(app.screen,ShellScreen::Title);
        app.omen_test_open_world(entry.clone());assert_eq!(app.screen,ShellScreen::Playing);app.eco=None;
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Raid{level:1,ticks:2,origin:acquired,center:c});
        app.mouse_right=false;app.farm_acc=0.;app.update(0.025);assert!(matches!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Raid{ticks:2,..}));
        app.update(0.025);assert!(matches!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Raid{ticks:1,..}));assert!(app.world.cerco.invasao.is_none());
        app.update(0.05);assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::None);assert_eq!(app.world.cerco.invasao.unwrap().centro,c);
        app.tick_omen_app_once();assert_eq!(app.world.cerco.invasao.unwrap().centro,c);
        // Clearing only on completed real milk use (not partial use).
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,cd::PRESSAGIO,1));app.mouse_right=true;app.grabbed=true;app.use_right(true);for _ in 0..32{app.drink_tick(0.05);}
        assert!(matches!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Bad{..}));app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_MILK_BUCKET,1));app.use_right(true);
        for _ in 0..31{app.drink_tick(0.05);}assert!(matches!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Bad{..}));app.drink_tick(0.05);
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::None);assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        assert_eq!(app.world.camaras.agouro,0);assert!(!app.world.camaras.pressagio);assert_eq!(app.world.cerco.pressagio,0.);
        assert!(app.save_game());let mut reopened=App::build(AudioEngine::silent_for_test);reopened.omen_test_root=Some(binding.root().to_owned());reopened.current_world=Some(entry.clone());reopened.load_save_from(&entry.save_path).unwrap();
        assert!(reopened.omen_app.is_some());assert_eq!(reopened.omen_app.as_ref().unwrap().omen.phase(),Phase::None);assert_eq!(reopened.world.cerco.invasao.unwrap().centro,c);
        assert_eq!(std::fs::read(&control.save_path).unwrap(),ctrl);
        println!("OMN1_APP_RAID_OK captain1 direct0 cancel1 debit1 wait599 expiry600 actual_owner3 milk32 active_reopens2 empty_reopen1 outside_refused1 portal_refused1 control_unchanged1");
        // Actual shared chamber adapter in the same authenticated App.
        let(cp,y,mirror)=cd::plano(SEED,0,0);let mut ch=Chunk::new(cp);cd::gerar(SEED,&mut ch);ch.edited=true;
        app.world.insert_chunk(ch);let mat=IVec3::new(cp.x*16+if mirror{7}else{8},y+1,cp.z*16+5);
        app.player.pos=Vec3::new(mat.x as f32+0.5,mat.y as f32,mat.z as f32+2.5);
        assert!(detected(&app.world,&app.player));
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,cd::PRESSAGIO,1));app.mouse_right=true;app.grabbed=true;app.screen=ShellScreen::Playing;
        app.use_right(true);for _ in 0..32{app.drink_tick(0.05);}
        app.tick_omen_app_once();assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Trial{level:1,ticks:18000});
        app.mouse_right=false;app.farm_acc=0.;app.update(0.05);
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Trial{level:1,ticks:17999});
        assert!(app.world.camaras.salas[&(cp.x,cp.z)].sombrio);
        app.save_and_title();assert_eq!(app.screen,ShellScreen::Title);
        app.omen_test_open_world(entry.clone());assert_eq!(app.screen,ShellScreen::Playing);
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::Trial{level:1,ticks:17999});
        assert!(app.world.camaras.salas[&(cp.x,cp.z)].sombrio);assert_eq!(app.world.camaras.agouro,0);
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_MILK_BUCKET,1));app.mouse_right=true;app.grabbed=true;app.use_right(true);
        for _ in 0..32{app.drink_tick(0.05);}
        assert_eq!(app.omen_app.as_ref().unwrap().omen.phase(),Phase::None);assert_eq!(app.survival.inventory.held().unwrap().item,ITEM_BUCKET);
        assert!(app.save_game());assert_eq!(std::fs::read(&control.save_path).unwrap(),ctrl);
        println!("OMN1_APP_TRIAL_OK trial17999 preserved1 active_reopen1 milk32 legacy_clocks0 control_unchanged1");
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
