//! Authenticated scope, one native owner; no normal save reinterpretation.
use super::*;
use crate::breeze_native_body as breeze;
use std::io::{Read,Write};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn scoped(root:&Path,p:&Path)->bool{
    let worlds=root.join("mundos");let room=worlds.join(breeze::SLUG);
    real(root,true)&&real(&worlds,true)&&real(&room,true)&&real(p,false)&&p.canonicalize().ok()==room.join("mundo.dvxl").canonicalize().ok()
        &&p.file_name().and_then(|s|s.to_str())==Some("mundo.dvxl")
        &&marker(&root.join(breeze::ROOT_MARK),breeze::ROOT_BYTES)&&marker(&room.join(breeze::ROOM_MARK),breeze::ROOM_BYTES)
}
fn read(p:&Path)->Result<Vec<u8>,String>{
    const LIMIT:u64=64*1024*1024+4096;
    let f=std::fs::File::open(p).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>LIMIT{return Err("BRQ1 grande".into());}
    let mut bytes=Vec::new();f.take(LIMIT+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()as u64>LIMIT{return Err("BRQ1 grande".into());}Ok(bytes)
}
pub(super) struct Session{root:std::path::PathBuf,path:std::path::PathBuf,sha:String,
    #[cfg(feature="qa-breeze-native-phase")] pub(super) phase:Option<super::breeze_body_phase::Clock>,
    #[cfg(feature="qa-breeze-native-wind-launch")] pub(super) wind:Option<super::breeze_wind_launch::Launch>,
    #[cfg(feature="qa-breeze-native-wind-launch")] pub(super) wind_plan:Option<super::breeze_wind_launch::Plan>,
    #[cfg(feature="qa-breeze-native-flight")] pub(super) flight:Option<super::breeze_native_flight::Flight>,
    #[cfg(feature="qa-breeze-native-flight")] pub(super) flight_plan:Option<super::breeze_wind_launch::Plan>,
    #[cfg(feature="qa-breeze-native-burst")] pub(super) burst_enabled:bool,
    #[cfg(feature="qa-breeze-native-burst")] pub(super) burst:Option<super::breeze_native_burst::Receipt>,
    #[cfg(feature="qa-breeze-native-burst")] pub(super) burst_motion:Option<super::breeze_native_burst::Motion>,
    #[cfg(feature="qa-breeze-owner-burst")] pub(super) owner_burst_enabled:bool,
    #[cfg(feature="qa-breeze-owner-burst")] pub(super) owner_burst:Option<super::breeze_owner_burst::Receipt>,
    #[cfg(feature="qa-breeze-native-trigger")] pub(super) trigger_enabled:bool,
    #[cfg(feature="qa-breeze-native-trigger")] pub(super) trigger_plan:Option<super::breeze_native_trigger::Plan>,
    #[cfg(feature="qa-breeze-native-trigger")] pub(super) trigger:Option<super::breeze_native_trigger::Receipt>,
}
impl Session{
    #[cfg(feature="qa-breeze-native-burst")]
    pub(super) fn burst_scope(&self)->bool{
        use super::breeze_native_burst as burst;
        scoped(&self.root,&self.path)&&marker(&self.root.join(burst::MARK),burst::MARK_BYTES)
            &&marker(&self.root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES)
    }
    #[cfg(feature="qa-breeze-owner-burst")]
    pub(super) fn owner_burst_scope(&self)->bool{
        use super::breeze_owner_burst as owner;
        self.burst_scope()&&marker(&self.root.join(owner::MARK),owner::MARK_BYTES)
    }
    #[cfg(feature="qa-breeze-native-trigger")]
    pub(super) fn trigger_scope(&self)->bool{
        use super::breeze_native_trigger as trigger;
        self.owner_burst_scope()&&marker(&self.root.join(trigger::MARK),trigger::MARK_BYTES)
    }
    pub(super) fn persist(&mut self,p:&Path,base:&[u8],mobs:&[Mob],#[cfg(feature="qa-breeze-native-burst")] motion:super::breeze_native_burst::Motion)->Result<(),String>{
        if p!=self.path||!scoped(&self.root,p){return Err("BRQ1 scope changed".into());}
        let mut matches=mobs.iter().filter(|m|m.kind==MobKind::Breeze);
        let body=matches.next();
        if matches.next().is_some()||mobs.iter().any(|m|m.id==breeze::ID&&m.kind!=MobKind::Breeze){return Err("BRQ1 duplicate identity".into());}
        let old=read(p)?;
        if crate::updater::sha256_hex(&old)!=self.sha{return Err("BRQ1 stale".into());}
        let bytes=breeze::seal(base,body.filter(|m|m.health>0.))?;
        breeze::open(&bytes)?;
        #[cfg(feature="qa-breeze-native-wind-launch")]
        let bytes=if let Some(l)=self.wind{
            use super::breeze_wind_launch as wind;
            if !marker(&self.root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope changed".into());}
            let wrapped=wind::seal(&bytes,l)?;wind::open(&wrapped)?;wrapped
        }else{bytes};
        #[cfg(feature="qa-breeze-native-flight")]
        let bytes=if let Some(f)=self.flight{
            use super::breeze_native_flight as flight;
            if self.wind.is_some()||!marker(&self.root.join(flight::MARK),flight::MARK_BYTES){return Err("BWF1 scope changed".into());}
            let wrapped=flight::seal(&bytes,f)?;flight::open(&wrapped)?;wrapped
        }else{bytes};
        #[cfg(feature="qa-breeze-native-burst")]
        let bytes=if let Some(r)=self.burst{
            use super::breeze_native_burst as burst;
            if !self.burst_scope(){return Err("BWB1 scope changed".into());}
            let wrapped=burst::seal(&bytes,r,motion)?;burst::open(&wrapped)?;wrapped
        }else{bytes};
        #[cfg(feature="qa-breeze-owner-burst")]
        let bytes=if let Some(r)=self.owner_burst{
            use super::breeze_owner_burst as owner;
            if !self.owner_burst_scope(){return Err("BWO1 scope changed".into());}
            let wrapped=owner::seal(&bytes,r)?;owner::open(&wrapped)?;wrapped
        }else{bytes};
        #[cfg(feature="qa-breeze-native-trigger")]
        let bytes=if let Some(r)=self.trigger{
            use super::breeze_native_trigger as trigger;
            if !self.trigger_scope(){return Err("BWT1 scope changed".into());}
            let wrapped=trigger::seal(&bytes,r)?;trigger::open(&wrapped)?;wrapped
        }else{bytes};
        let tmp=p.with_extension("breeze-body.tmp");
        let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(&tmp).map_err(|e|e.to_string())?;
        let result=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
        let result=result.map_err(|e|e.to_string()).and_then(|_|{
            if !scoped(&self.root,p)||read(p)?!=old{return Err("BRQ1 stale".into());}
            std::fs::rename(&tmp,p).map_err(|e|e.to_string())
        });
        if result.is_err(){let _=std::fs::remove_file(&tmp);}result?;
        self.sha=crate::updater::sha256_hex(&bytes);Ok(())
    }
}
impl App{
    pub(super) fn breeze_body_open_if_room(&self,p:&Path)->Option<Result<(save::SaveGame,Session,Option<Mob>),String>>{
        if p.parent().and_then(|d|d.file_name()).and_then(|d|d.to_str())!=Some(breeze::SLUG){return None;}
        let Some(root)=crate::launch_root::authenticated_breeze_body_root()else{return Some(Err("BRQ1 requires signed T capability".into()));};
        if !scoped(root,p){return Some(Err("BRQ1 root invalid".into()));}
        if self.gfx.is_some()||!marker(&root.join("qa-breeze-body-process-copy.txt"),b"TECHCRAFT BREEZE BODY PROCESS COPY 1\n"){
            return Some(Err("BRQ1: modelo/Brain ainda não comprovados; somente prova nativa descartável".into()));
        }
        Some(read(p).and_then(|raw|{
            #[cfg(feature="qa-breeze-native-trigger")]
            let (g,m,wind,flight,burst,burst_motion,owner_burst,trigger)=if super::breeze_native_trigger::is_archive(&raw){
                use super::breeze_native_trigger as trigger;
                if !marker(&root.join(trigger::MARK),trigger::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_owner_burst::MARK),super::breeze_owner_burst::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_burst::MARK),super::breeze_native_burst::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWT1 scope invalid".into());}
                let((g,m,f,r,motion,o),t)=trigger::open(&raw)?;(g,m,None,Some(f),r,motion,o,Some(t))
            }else if super::breeze_owner_burst::is_archive(&raw){
                use super::breeze_owner_burst as owner;
                if !marker(&root.join(owner::MARK),owner::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_burst::MARK),super::breeze_native_burst::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWO1 scope invalid".into());}
                let((g,m,f,r,motion),o)=owner::open(&raw)?;(g,m,None,Some(f),r,motion,Some(o),None)
            }else if super::breeze_native_burst::is_archive(&raw){
                use super::breeze_native_burst as burst;
                if !marker(&root.join(burst::MARK),burst::MARK_BYTES)||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWB1 scope invalid".into());}
                let(g,m,f,r,motion)=burst::open(&raw)?;(g,m,None,Some(f),Some(r),Some(motion),None,None)
            }else if super::breeze_native_flight::is_archive(&raw){
                use super::breeze_native_flight as flight;
                if !marker(&root.join(flight::MARK),flight::MARK_BYTES){return Err("BWF1 scope invalid".into());}
                let(g,m,f)=flight::open(&raw)?;(g,m,None,Some(f),None,None,None,None)
            }else if super::breeze_wind_launch::is_archive(&raw){
                use super::breeze_wind_launch as wind;
                if !marker(&root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope invalid".into());}
                let(g,m,l)=wind::open(&raw)?;(g,m,Some(l),None,None,None,None,None)
            }else{let(g,m)=breeze::open(&raw)?;(g,m,None,None,None,None,None,None)};
            #[cfg(all(feature="qa-breeze-owner-burst",not(feature="qa-breeze-native-trigger")))]
            let (g,m,wind,flight,burst,burst_motion,owner_burst)=if super::breeze_owner_burst::is_archive(&raw){
                use super::breeze_owner_burst as owner;
                if !marker(&root.join(owner::MARK),owner::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_burst::MARK),super::breeze_native_burst::MARK_BYTES)
                    ||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWO1 scope invalid".into());}
                let((g,m,f,r,motion),o)=owner::open(&raw)?;(g,m,None,Some(f),r,motion,Some(o))
            }else if super::breeze_native_burst::is_archive(&raw){
                use super::breeze_native_burst as burst;
                if !marker(&root.join(burst::MARK),burst::MARK_BYTES)||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWB1 scope invalid".into());}
                let(g,m,f,r,motion)=burst::open(&raw)?;(g,m,None,Some(f),Some(r),Some(motion),None)
            }else if super::breeze_native_flight::is_archive(&raw){
                use super::breeze_native_flight as flight;
                if !marker(&root.join(flight::MARK),flight::MARK_BYTES){return Err("BWF1 scope invalid".into());}
                let(g,m,f)=flight::open(&raw)?;(g,m,None,Some(f),None,None,None)
            }else if super::breeze_wind_launch::is_archive(&raw){
                use super::breeze_wind_launch as wind;
                if !marker(&root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope invalid".into());}
                let(g,m,l)=wind::open(&raw)?;(g,m,Some(l),None,None,None,None)
            }else{let(g,m)=breeze::open(&raw)?;(g,m,None,None,None,None,None)};
            #[cfg(all(feature="qa-breeze-native-burst",not(feature="qa-breeze-owner-burst")))]
            let (g,m,wind,flight,burst,burst_motion)=if super::breeze_native_burst::is_archive(&raw){
                use super::breeze_native_burst as burst;
                if !marker(&root.join(burst::MARK),burst::MARK_BYTES)||!marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){return Err("BWB1 scope invalid".into());}
                let(g,m,f,r,motion)=burst::open(&raw)?;(g,m,None,Some(f),Some(r),Some(motion))
            }else if super::breeze_native_flight::is_archive(&raw){
                use super::breeze_native_flight as flight;
                if !marker(&root.join(flight::MARK),flight::MARK_BYTES){return Err("BWF1 scope invalid".into());}
                let(g,m,f)=flight::open(&raw)?;(g,m,None,Some(f),None,None)
            }else if super::breeze_wind_launch::is_archive(&raw){
                use super::breeze_wind_launch as wind;
                if !marker(&root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope invalid".into());}
                let(g,m,l)=wind::open(&raw)?;(g,m,Some(l),None,None,None)
            }else{let(g,m)=breeze::open(&raw)?;(g,m,None,None,None,None)};
            #[cfg(feature="qa-breeze-native-burst")]
            let burst_enabled=marker(&root.join(super::breeze_native_burst::MARK),super::breeze_native_burst::MARK_BYTES)
                &&marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES)
                &&burst.is_none()&&wind.is_none()&&flight.as_ref().is_none_or(|f|f.active());
            #[cfg(feature="qa-breeze-owner-burst")]
            let owner_burst_enabled=burst_enabled&&owner_burst.is_none()
                &&marker(&root.join(super::breeze_owner_burst::MARK),super::breeze_owner_burst::MARK_BYTES);
            #[cfg(feature="qa-breeze-native-trigger")]
            let trigger_enabled=owner_burst_enabled&&trigger.is_none()&&marker(&root.join(super::breeze_native_trigger::MARK),super::breeze_native_trigger::MARK_BYTES);
            #[cfg(all(feature="qa-breeze-native-flight",not(feature="qa-breeze-native-burst")))]
            let (g,m,wind,flight)=if super::breeze_native_flight::is_archive(&raw){
                use super::breeze_native_flight as flight;
                if !marker(&root.join(flight::MARK),flight::MARK_BYTES){return Err("BWF1 scope invalid".into());}
                let(g,m,f)=flight::open(&raw)?;(g,m,None,Some(f))
            }else if super::breeze_wind_launch::is_archive(&raw){
                use super::breeze_wind_launch as wind;
                if !marker(&root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope invalid".into());}
                let(g,m,l)=wind::open(&raw)?;(g,m,Some(l),None)
            }else{let(g,m)=breeze::open(&raw)?;(g,m,None,None)};
            #[cfg(all(feature="qa-breeze-native-wind-launch",not(feature="qa-breeze-native-flight")))]
            let (g,m,wind)=if super::breeze_wind_launch::is_archive(&raw){
                use super::breeze_wind_launch as wind;
                if !marker(&root.join(wind::MARK),wind::MARK_BYTES){return Err("BWL1 scope invalid".into());}
                let(g,m,l)=wind::open(&raw)?;(g,m,Some(l))
            }else{let(g,m)=breeze::open(&raw)?;(g,m,None)};
            #[cfg(not(feature="qa-breeze-native-wind-launch"))] let(g,m)=breeze::open(&raw)?;
            Ok((g,Session{root:root.into(),path:p.into(),sha:crate::updater::sha256_hex(&raw),
            #[cfg(feature="qa-breeze-native-phase")] phase:None,
            #[cfg(feature="qa-breeze-native-wind-launch")] wind,
            #[cfg(feature="qa-breeze-native-wind-launch")] wind_plan:None,
            #[cfg(feature="qa-breeze-native-flight")] flight,
            #[cfg(feature="qa-breeze-native-flight")] flight_plan:None,
            #[cfg(feature="qa-breeze-native-burst")] burst_enabled,
            #[cfg(feature="qa-breeze-native-burst")] burst,
            #[cfg(feature="qa-breeze-native-burst")] burst_motion,
            #[cfg(feature="qa-breeze-owner-burst")] owner_burst_enabled,
            #[cfg(feature="qa-breeze-owner-burst")] owner_burst,
            #[cfg(feature="qa-breeze-native-trigger")] trigger_enabled,
            #[cfg(feature="qa-breeze-native-trigger")] trigger_plan:None,
            #[cfg(feature="qa-breeze-native-trigger")] trigger,
        },m))}))
    }
    pub(super) fn breeze_body_can_save(&self,new_city:bool)->bool{
        let Some(s)=self.breeze_body_session.as_ref()else{return self.mobs.iter().all(|m|m.kind!=MobKind::Breeze)&&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Breeze));};
        #[cfg(feature="qa-breeze-native-phase")]
        if s.phase.as_ref().is_some_and(|c|!c.settled()){return false;}
        #[cfg(feature="qa-breeze-native-wind-launch")]
        if s.wind_plan.is_some()||s.wind.is_some()&&(!marker(&s.root.join(super::breeze_wind_launch::MARK),super::breeze_wind_launch::MARK_BYTES)
            ||!self.mobs.iter().any(|m|m.id==breeze::ID&&m.kind==MobKind::Breeze&&m.health>0.)){return false;}
        #[cfg(feature="qa-breeze-native-flight")]
        if s.flight_plan.is_some()||s.flight.is_some()&&(!marker(&s.root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES)||s.wind.is_some()){return false;}
        #[cfg(feature="qa-breeze-native-burst")]
        if s.burst.is_some()&&!s.burst_scope(){return false;}
        #[cfg(feature="qa-breeze-owner-burst")]
        if s.owner_burst.is_some()&&!s.owner_burst_scope(){return false;}
        #[cfg(feature="qa-breeze-native-trigger")]
        if s.trigger_plan.is_some()||s.trigger.is_some()&&!s.trigger_scope(){return false;}
        !new_city&&self.world.dimension==Dimension::Overworld&&self.base_seed==breeze::SEED&&self.world.seed==breeze::SEED
            &&self.current_world.as_ref().is_some_and(|e|e.save_path==s.path&&scoped(&s.root,&s.path))
            &&self.inactive.iter().all(|d|d.mobs.iter().all(|m|m.kind!=MobKind::Breeze))
    }
}


pub fn breeze_body_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_breeze_body_root().ok_or("BRQ1 requires signed T capability")?;
    if !marker(&root.join("qa-breeze-body-process-copy.txt"),b"TECHCRAFT BREEZE BODY PROCESS COPY 1\n"){return Err("probe requires disposable copy".into());}
    let path=root.join("mundos").join(breeze::SLUG).join("mundo.dvxl");
    let raw=read(&path)?;
    let (_,body)=breeze::open(&raw)?;let initial=body.ok_or("fresh native Breeze absent")?;
    assert_eq!(initial.kind,MobKind::Breeze);assert_eq!(initial.health,breeze::MAX_HEALTH);assert!(save::game_from_bytes(&raw).is_err());
    let env_case=marker(&root.join("qa-breeze-body-env-case.txt"),b"TECHCRAFT BREEZE BODY ENVIRONMENT 1\n");
    let expected=if marker(&root.join("qa-breeze-body-rod2-case.txt"),b"TECHCRAFT BREEZE BODY ROD 2\n"){2}else{1};
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("breeze-body-probe-audio.cfg"))));
    fn open(a:&mut App,slug:&str)->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==slug).cloned().ok_or("missing room")?;
        a.start_loading("QA native Breeze body",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing{return Err(a.error_message.clone());}
        a.eco=None;a.grabbed=true;Ok(())
    }
    open(&mut a,breeze::SLUG)?;assert!(a.breeze_body_session.is_some());
    #[cfg(feature="qa-breeze-native-trigger")]
    if marker(&root.join(super::breeze_native_trigger::MARK),super::breeze_native_trigger::MARK_BYTES){
        let case=std::fs::read_to_string(root.join("qa-breeze-trigger-case.txt")).map_err(|e|e.to_string())?;
        return super::breeze_native_trigger::verify(&mut a,case.trim());
    }
    #[cfg(feature="qa-breeze-owner-burst")]
    if marker(&root.join(super::breeze_owner_burst::MARK),super::breeze_owner_burst::MARK_BYTES){
        let case=std::fs::read_to_string(root.join("qa-breeze-owner-burst-case.txt")).map_err(|e|e.to_string())?;
        return super::breeze_owner_burst::verify(&mut a,case.trim());
    }
    #[cfg(feature="qa-breeze-native-burst")]
    if marker(&root.join(super::breeze_native_burst::MARK),super::breeze_native_burst::MARK_BYTES){
        let case=std::fs::read_to_string(root.join("qa-breeze-burst-case.txt")).map_err(|e|e.to_string())?;
        return super::breeze_native_burst::verify(&mut a,case.trim());
    }
    #[cfg(feature="qa-breeze-native-flight")]
    if marker(&root.join(super::breeze_native_flight::MARK),super::breeze_native_flight::MARK_BYTES){
        let case=std::fs::read_to_string(root.join("qa-breeze-flight-case.txt")).map_err(|e|e.to_string())?;
        return super::breeze_native_flight::verify(&mut a,case.trim());
    }
    #[cfg(feature="qa-breeze-native-wind-launch")]
    if marker(&root.join(super::breeze_wind_launch::MARK),super::breeze_wind_launch::MARK_BYTES){return super::breeze_wind_launch::verify(&mut a);}
    #[cfg(feature="qa-breeze-native-phase")]
    if marker(&root.join("qa-breeze-phase-process.txt"),b"TECHCRAFT BREEZE PHASE PROCESS 1\n"){return super::breeze_body_phase::verify(&mut a);}
    let get=|a:&App|a.mobs.iter().find(|m|m.kind==MobKind::Breeze).copied().unwrap();
    let m=get(&a);assert_eq!(m.id,breeze::ID);assert_eq!(m.health,30.);
    let bb=m.aabb();let size=bb.max-bb.min;
    assert!((size.x-breeze::WIDTH).abs()<1e-4&&(size.z-breeze::WIDTH).abs()<1e-4&&(size.y-breeze::HEIGHT).abs()<1e-4);
    assert_eq!(m.def().aggro_range,breeze::FOLLOW_RANGE);assert_eq!(m.def().damage,breeze::ATTACK_ATTRIBUTE);
    assert_eq!(breeze::EYE_HEIGHT,1.3452);assert_eq!(breeze::MOVE_ATTRIBUTE,0.63);
    // A standing native carrier must not inherit a spider melee/jump
    // or silently emit legacy wind charges before Brain proof.
    let hp=a.survival.health;let pos=m.pos;let shots=a.endgame.projectiles.len();
    a.update(0.05);assert_eq!(get(&a).pos,pos);assert_eq!(a.survival.health,hp);assert_eq!(a.endgame.projectiles.len(),shots);
    assert_eq!(get(&a).breeze_rng(),initial.breeze_rng());
    let drops=a.drops.len();let xp=a.orbs.iter().map(|o|o.amount).sum::<u32>();
    if env_case{
        let index=a.mobs.iter().position(|m|m.kind==MobKind::Breeze).unwrap();
        a.mobs[index].hurt(100.,Vec3::ZERO);a.update(0.05);
        assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Breeze));assert_eq!(a.drops.len(),drops);
        assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp);
    }else{
        // Exact actual App melee (not an invented outcome), partial
        // damage survives native reopen with identity, RNG and velocity.
        assert!(a.attack_tick());let before=get(&a);
        assert!(before.health>0.&&before.health<30.);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.breeze_body_session.is_none());
        open(&mut a,breeze::SLUG)?;let m=get(&a);assert_eq!(m.id,before.id);assert_eq!(m.health,before.health);
        assert_eq!(m.vel,before.vel);assert_eq!(m.breeze_rng(),before.breeze_rng());assert_eq!(m.hurt_timer,before.hurt_timer);
        for _ in 0..9{a.update(0.05);}
        a.survival.mode=GameMode::Creative;a.attack_cooldown=0.;assert!(a.attack_tick());a.survival.mode=GameMode::Survival;
        assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Breeze));
        assert_eq!(a.drops.len(),drops+1);let rod=a.drops.last().unwrap().stack;
        assert_eq!((rod.item,rod.count),(crate::item::ITEM_BREEZE_ROD,expected));
        assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp+breeze::XP);
    }
    let after_drops=a.drops.len();let after_xp=a.orbs.iter().map(|o|o.amount).sum::<u32>();
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.breeze_body_session.is_none());
    assert!(breeze::open(&read(&path)?)?.1.is_none());
    open(&mut a,breeze::SLUG)?;assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Breeze));assert_eq!(a.drops.len(),after_drops);
    assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),after_xp);
    a.save_and_title();assert!(a.breeze_body_session.is_none());let saved=read(&path)?;
    let trial_path=root.join("mundos/qa-camara-da-patina/mundo.dvxl");let trial_before=read(&trial_path)?;
    open(&mut a,"qa-camara-da-patina")?;assert!(a.breeze_body_session.is_none());
    // Existing chamber owner must still produce native Bogged and
    // legacy Vento/Spider; this candidate has not replaced that path.
    let (cp,y,_)=crate::camara_desafio::plano(7,0,0);a.player.pos=Vec3::new((cp.x*16+8)as f32+0.5,(y+3)as f32,(cp.z*16+12)as f32+0.5);
    a.survival.health=20.;
    for _ in 0..48{a.update(0.05);}
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::Bogged));
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::Spider&&a.world.camaras.perfil(m.id).is_some()));
    assert!(a.mobs.iter().all(|m|m.kind!=MobKind::Breeze));assert_eq!(read(&trial_path)?,trial_before);assert_eq!(read(&path)?,saved);
    println!("BREEZE_BODY_ACTUAL_PROCESS_OK hp30=1 hitbox=1 attrs=1 no_spider_ai=1 rods={} xp={} native_reopen=1 death_persisted=1 same_app_trial=1 bogged=1 legacy_vento=1 prior_unchanged=1",if env_case{0}else{expected},if env_case{0}else{10});
    Ok(())
}
