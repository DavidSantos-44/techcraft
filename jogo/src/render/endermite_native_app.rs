//! Authenticated scope, one native owner; no normal save reinterpretation.
use super::*;
use crate::endermite_native as endermite;
use std::io::{Read,Write};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn scoped(root:&Path,p:&Path)->bool{
    let worlds=root.join("mundos");let room=worlds.join(endermite::SLUG);
    real(root,true)&&real(&worlds,true)&&real(&room,true)&&real(p,false)&&p.canonicalize().ok()==room.join("mundo.dvxl").canonicalize().ok()
        &&p.file_name().and_then(|s|s.to_str())==Some("mundo.dvxl")
        &&marker(&root.join(endermite::ROOT_MARK),endermite::ROOT_BYTES)&&marker(&room.join(endermite::ROOM_MARK),endermite::ROOM_BYTES)
}
fn read(p:&Path)->Result<Vec<u8>,String>{
    const LIMIT:u64=64*1024*1024+4096;
    let f=std::fs::File::open(p).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>LIMIT{return Err("EMQ1 grande".into());}
    let mut bytes=Vec::new();f.take(LIMIT+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()as u64>LIMIT{return Err("EMQ1 grande".into());}Ok(bytes)
}
pub(super) struct Session{root:std::path::PathBuf,path:std::path::PathBuf,sha:String}
impl Session{
    pub(super) fn persist(&mut self,p:&Path,base:&[u8],mobs:&[Mob])->Result<(),String>{
        if p!=self.path||!scoped(&self.root,p){return Err("EMQ1 scope changed".into());}
        let mut matches=mobs.iter().filter(|m|m.kind==MobKind::Endermite);
        let body=matches.next();
        if matches.next().is_some()||mobs.iter().any(|m|m.id==endermite::ID&&m.kind!=MobKind::Endermite){return Err("EMQ1 duplicate identity".into());}
        let old=read(p)?;
        if crate::updater::sha256_hex(&old)!=self.sha{return Err("EMQ1 stale".into());}
        let bytes=endermite::seal(base,body.filter(|m|m.health>0.))?;
        endermite::open(&bytes)?;
        let tmp=p.with_extension("endermite.tmp");
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(&tmp).map_err(|e|e.to_string())?;
        let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
        let result=result.map_err(|e|e.to_string()).and_then(|_|{
            if !scoped(&self.root,p)||read(p)?!=old{return Err("EMQ1 stale".into());}
            std::fs::rename(&tmp,p).map_err(|e|e.to_string())
        });
        if result.is_err(){let _=std::fs::remove_file(&tmp);}result?;
        self.sha=crate::updater::sha256_hex(&bytes);Ok(())
    }
}
impl App{
    pub(super) fn endermite_open_if_room(&self,p:&Path)->Option<Result<(save::SaveGame,Session,Option<Mob>),String>>{
        if p.parent().and_then(|d|d.file_name()).and_then(|d|d.to_str())!=Some(endermite::SLUG){return None;}
        let Some(root)=crate::launch_root::authenticated_endermite_root()else{return Some(Err("EMQ1 requires signed T capability".into()));};
        if !scoped(root,p){return Some(Err("EMQ1 root invalid".into()));}
        #[cfg(not(feature="visual-endermite-astra"))]
        if self.gfx.is_some()&&!self.gfx.as_ref().is_some_and(|g|g.endermite_tile.is_some()){return Some(Err("EMQ1 precisa da folha local do endermite e espaço no atlas".into()));}
        Some(read(p).and_then(|raw|{let(g,m)=endermite::open(&raw)?;Ok((g,Session{root:root.into(),path:p.into(),sha:crate::updater::sha256_hex(&raw)},m))}))
    }
    pub(super) fn endermite_can_save(&self,new_city:bool)->bool{
        let Some(s)=self.endermite_session.as_ref()else{return self.mobs.iter().all(|m|m.kind!=MobKind::Endermite)&&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Endermite));};
        !new_city&&self.world.dimension==Dimension::Overworld&&self.base_seed==endermite::SEED&&self.world.seed==endermite::SEED
            &&self.current_world.as_ref().is_some_and(|e|e.save_path==s.path&&scoped(&s.root,&s.path))
            &&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Endermite))
    }
}

pub fn endermite_native_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_endermite_root().ok_or("EMQ1 requires signed T capability")?;
    if !marker(&root.join("qa-endermite-process-copy.txt"),b"TECHCRAFT ENDERMITE QA PROCESS COPY 1\n"){return Err("probe requires disposable copy".into());}
    let path=root.join("mundos").join(endermite::SLUG).join("mundo.dvxl");
    let raw=read(&path)?;
    let (_,b)=endermite::open(&raw)?;let initial=b.ok_or("fresh native endermite absent")?;
    assert_eq!(initial.endermite_lifetime.ticks,2398);assert!(save::game_from_bytes(&raw).is_err());
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("endermite-probe-audio.cfg"))));
    fn load(a:&mut App)->Result<(),String>{
        a.refresh_worlds();
        let entry=a.worlds.iter().find(|e|e.slug==endermite::SLUG).cloned().ok_or("missing room")?;
        a.start_loading("QA Endermite",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.endermite_session.is_none(){return Err(a.error_message.clone());}
        a.eco=None;a.grabbed=true;Ok(())
    }
    load(&mut a)?;
    let body=|a:&App|a.mobs.iter().find(|m|m.kind==MobKind::Endermite).copied().unwrap();
    assert_eq!(body(&a).id,endermite::ID);assert_eq!(body(&a).pos,initial.pos);
    let named=marker(&root.join("qa-endermite-name-case.txt"),b"TECHCRAFT ENDERMITE NAME CASE 1\n");
    if named{
        a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::masmorra::ETIQUETA),0);
        assert_eq!(body(&a).endermite_lifetime.name.unwrap().as_str(),"QA Endermite");
        for _ in 0..4{a.update(0.05);}
        assert_eq!(body(&a).endermite_lifetime.ticks,2398);
        let before=body(&a);a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.endermite_session.is_none());
        assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Endermite));
        load(&mut a)?;assert_eq!(body(&a).endermite_lifetime,before.endermite_lifetime);
        assert_eq!(a.survival.inventory.count_item(crate::masmorra::ETIQUETA),0);
        let p=body(&a).pos+Vec3::new(-3.5,0.,0.);let enemy=Mob::new(MobKind::Enderman,p,91016557);
        let enemy_id=enemy.id;a.mobs.push(enemy);a.update(0.05);
        assert!(a.mobs.iter().any(|m|m.id==enemy_id&&m.state==crate::mobs::MobState::Chase));
        a.mobs.retain(|m|m.id!=enemy_id); // disposable target witness only
        let target=body(&a).pos+Vec3::new(0.,0.15,0.);a.player.pos=target+Vec3::new(0.,-0.15,2.);
        let dir=target-a.player.eye();a.player.yaw=(-dir.x).atan2(-dir.z);a.player.pitch=dir.y.atan2(dir.x.hypot(dir.z));
        a.survival.mode=GameMode::Creative;a.attack_cooldown=0.;
        let drops=a.drops.len();assert!(a.attack_tick());a.survival.mode=GameMode::Survival;
        assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Endermite));assert_eq!(a.drops.len(),drops);
        a.save_and_title();assert!(endermite::open(&read(&path)?)?.1.is_none());
        load(&mut a)?;assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Endermite));
        println!("ENDERMITE_NATIVE_NAME_OK named_tag=1 debit=1 persistent=1 native_reopen=2 enderman_target=1 actual_melee=1 no_items=1 death_persisted=1");
    }else{
        a.update(0.02);assert_eq!(body(&a).endermite_lifetime.ticks,2398);
        let before=body(&a).endermite_lifetime;assert!(before.phase>0.);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.endermite_session.is_none());
        load(&mut a)?;assert_eq!(body(&a).endermite_lifetime,before);
        a.update(0.03);assert_eq!(body(&a).endermite_lifetime.ticks,2399);
        let d=a.drops.len();let xp=a.orbs.len();a.update(0.05);
        assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Endermite));assert_eq!(a.drops.len(),d);assert_eq!(a.orbs.len(),xp);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(endermite::open(&read(&path)?)?.1.is_none());
        load(&mut a)?;assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Endermite));
        println!("ENDERMITE_NATIVE_ACTUAL_PROCESS_OK menu3=1 exact2400=1 split_step=1 fractional_save=1 native_reopen=2 expired_no_loot_xp=1 cleanup=1 old_reader_refused=1");
    }
    Ok(())
}
