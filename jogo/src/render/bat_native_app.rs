//! Authenticated scope, one native owner; no normal save reinterpretation.
use super::*;
use crate::bat_native as bat;
use std::io::{Read,Write};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn scoped(root:&Path,p:&Path)->bool{
    let worlds=root.join("mundos");let room=worlds.join(bat::SLUG);
    real(root,true)&&real(&worlds,true)&&real(&room,true)&&real(p,false)&&p.canonicalize().ok()==room.join("mundo.dvxl").canonicalize().ok()
        &&p.file_name().and_then(|s|s.to_str())==Some("mundo.dvxl")
        &&marker(&root.join(bat::ROOT_MARK),bat::ROOT_BYTES)&&marker(&room.join(bat::ROOM_MARK),bat::ROOM_BYTES)
}
fn read(p:&Path)->Result<Vec<u8>,String>{
    const LIMIT:u64=64*1024*1024+4096;
    let f=std::fs::File::open(p).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>LIMIT{return Err("BTQ1 grande".into());}
    let mut bytes=Vec::new();f.take(LIMIT+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()as u64>LIMIT{return Err("BTQ1 grande".into());}Ok(bytes)
}
pub(super) struct Session{root:std::path::PathBuf,path:std::path::PathBuf,sha:String}
impl Session{
    pub(super) fn persist(&mut self,p:&Path,base:&[u8],mobs:&[Mob])->Result<(),String>{
        if p!=self.path||!scoped(&self.root,p){return Err("BTQ1 scope changed".into());}
        let mut matches=mobs.iter().filter(|m|m.kind==MobKind::Bat);
        let body=matches.next();
        if matches.next().is_some()||mobs.iter().any(|m|m.id==bat::ID&&m.kind!=MobKind::Bat){return Err("BTQ1 duplicate identity".into());}
        let old=read(p)?;
        if crate::updater::sha256_hex(&old)!=self.sha{return Err("BTQ1 stale".into());}
        let bytes=bat::seal(base,body.filter(|m|m.health>0.))?;
        bat::open(&bytes)?;
        let tmp=p.with_extension("bat.tmp");
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(&tmp).map_err(|e|e.to_string())?;
        let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
        let result=result.map_err(|e|e.to_string()).and_then(|_|{
            if !scoped(&self.root,p)||read(p)?!=old{return Err("BTQ1 stale".into());}
            std::fs::rename(&tmp,p).map_err(|e|e.to_string())
        });
        if result.is_err(){let _=std::fs::remove_file(&tmp);}result?;
        self.sha=crate::updater::sha256_hex(&bytes);Ok(())
    }
}
impl App{
    pub(super) fn bat_open_if_room(&self,p:&Path)->Option<Result<(save::SaveGame,Session,Option<Mob>),String>>{
        if p.parent().and_then(|d|d.file_name()).and_then(|d|d.to_str())!=Some(bat::SLUG){return None;}
        let Some(root)=crate::launch_root::authenticated_bat_root()else{return Some(Err("BTQ1 requires signed T capability".into()));};
        if !scoped(root,p){return Some(Err("BTQ1 root invalid".into()));}
        if self.gfx.is_some()&&!self.gfx.as_ref().is_some_and(|g|g.bat_tile.is_some()){return Some(Err("BTQ1 precisa da folha local do morcego e espaço no atlas".into()));}
        Some(read(p).and_then(|raw|{let(g,m)=bat::open(&raw)?;Ok((g,Session{root:root.into(),path:p.into(),sha:crate::updater::sha256_hex(&raw)},m))}))
    }
    pub(super) fn bat_can_save(&self,new_city:bool)->bool{
        let Some(s)=self.bat_session.as_ref()else{return self.mobs.iter().all(|m|m.kind!=MobKind::Bat)&&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Bat));};
        !new_city&&self.world.dimension==Dimension::Overworld&&self.base_seed==bat::SEED&&self.world.seed==bat::SEED
            &&self.current_world.as_ref().is_some_and(|e|e.save_path==s.path&&scoped(&s.root,&s.path))
            &&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Bat))
    }
}

pub fn bat_native_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_bat_root().ok_or("BTQ1 requires signed T capability")?;
    if !marker(&root.join("qa-bat-process-copy.txt"),b"TECHCRAFT BAT QA PROCESS COPY 1\n"){return Err("probe requires disposable copy".into());}
    let path=root.join("mundos").join(bat::SLUG).join("mundo.dvxl");
    let raw=read(&path)?;
    let (_,b)=bat::open(&raw)?;let initial=b.ok_or("fresh native bat absent")?;
    assert!(initial.bat_roosting);assert!(save::game_from_bytes(&raw).is_err());
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("bat-probe-audio.cfg"))));
    fn load(a:&mut App)->Result<(),String>{
        a.refresh_worlds();
        let entry=a.worlds.iter().find(|e|e.slug==bat::SLUG).cloned().ok_or("missing room")?;
        a.start_loading("QA morcego",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing||a.bat_session.is_none(){return Err(a.error_message.clone());}
        a.eco=None;a.grabbed=true;Ok(())
    }
    load(&mut a)?;
    let body=|a:&App|a.mobs.iter().find(|m|m.kind==MobKind::Bat).copied().unwrap();
    assert_eq!(body(&a).id,bat::ID);assert_eq!(body(&a).pos,initial.pos);
    a.update(0.05);assert!(body(&a).bat_roosting);
    a.player.pos=initial.pos-Vec3::new(0.,2.,0.);a.update(0.05);
    assert!(!body(&a).bat_roosting);assert!(body(&a).pos.y<initial.pos.y);
    for _ in 0..20{a.update(0.05);let m=body(&a);assert!(!crate::vehicle::blocked(&a.world,m.aabb(),true));}
    let before=body(&a);assert_eq!(read(&path)?,raw);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.bat_session.is_none());
    assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Bat));let saved=read(&path)?;
    let (_,b)=bat::open(&saved)?;let b=b.unwrap();assert_eq!(b.id,before.id);assert_eq!(b.pos,before.pos);assert_eq!(b.bat_roosting,before.bat_roosting);
    load(&mut a)?;assert_eq!(body(&a).pos,before.pos);
    // Actual runtime hit/death cleanup, ambient bats have no XP/items.
    let d=a.drops.len();let xp=a.orbs.len();
    let target=body(&a).pos+Vec3::new(0.,0.45,0.);
    a.player.pos=target-Vec3::new(0.,2.5,0.);
    let dir=target-a.player.eye();a.player.yaw=(-dir.x).atan2(-dir.z);a.player.pitch=dir.y.atan2(dir.x.hypot(dir.z));
    a.survival.mode=GameMode::Creative;a.attack_cooldown=0.;
    assert!(a.attack_tick());a.survival.mode=GameMode::Survival;
    assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Bat));assert_eq!(a.drops.len(),d);assert_eq!(a.orbs.len(),xp);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(bat::open(&read(&path)?)?.1.is_none());
    load(&mut a)?;assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Bat));
    println!("BAT_NATIVE_ACTUAL_PROCESS_OK menu3=1 roost=1 wake=1 flight=1 collision=1 save_reopen=2 actual_melee=1 no_loot_xp=1 death_persisted=1 owner_cleanup=1 old_reader_refused=1");
    Ok(())
}
