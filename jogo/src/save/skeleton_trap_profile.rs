//! STQ1: native skeleton trap clocks and actual rider body records.
//! No weather, gear, invulnerability or normal-world enablement in this layer.
use super::*;
use crate::{horse::{ArmedRecord,TrapArchive,TrapRiderRecord,TrapMotionRecord,CAP},mobs::MobState};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"STQ1");
const FOOT:&[u8;4]=b"STQF";
const MAX:usize=6+CAP*(16+28)+256*384;
fn err()->SaveError{SaveError::CorruptChunk}
fn state_id(s:MobState)->u8{match s{
    MobState::Idle=>0,MobState::Wander=>1,MobState::Graze=>2,MobState::Chase=>3,MobState::Work=>4,MobState::Home=>5,
    MobState::Sleep=>6,MobState::Flee=>7,MobState::FollowFood=>8,MobState::FollowOwner=>9,MobState::Courtship=>10,
}}
fn state(v:u8)->Result<MobState,SaveError>{Ok(match v{
    0=>MobState::Idle,1=>MobState::Wander,2=>MobState::Graze,3=>MobState::Chase,4=>MobState::Work,5=>MobState::Home,
    6=>MobState::Sleep,7=>MobState::Flee,8=>MobState::FollowFood,9=>MobState::FollowOwner,10=>MobState::Courtship,_=>return Err(err())
})}
fn other_carrier(w:&World,id:u64)->bool{
    w.farm_records().iter().any(|m|m.id==id)||w.squid_records().iter().any(|m|m.id==id)
        ||w.wolf_records().iter().any(|m|m.id==id)||w.armadillo_records().iter().any(|m|m.id==id)
        ||w.witch_records().iter().any(|m|m.id==id)||w.slime_records().iter().any(|m|m.id==id)
        ||w.husk_records().iter().any(|m|m.id==id)||w.cave_spider_records().iter().any(|m|m.id==id)
        ||w.stray_records().iter().any(|m|m.body.id==id)
}
fn valid(w:&World,a:&TrapArchive)->bool{
    w.dimension==Dimension::Overworld&&a.valid(w.horse_records(),w.equine_archive())&&!a.riders.iter().any(|r|other_carrier(w,r.body.id))
}
fn allowed_inner(v:u32)->bool{v!=VERSION&&supported_disk_version(v)}
fn encode(a:&TrapArchive,out:&mut Vec<u8>){
    out.extend((a.armed.len()as u16).to_le_bytes());
    out.extend((a.riders.len()as u16).to_le_bytes());
    out.extend((a.motion.len()as u16).to_le_bytes());
    for r in &a.armed{out.extend(r.horse.to_le_bytes());out.extend(r.elapsed.to_le_bytes());out.extend(r.last.to_le_bytes());}
    for m in &a.motion{out.extend(m.horse.to_le_bytes());for v in m.velocity{out.extend(v.to_bits().to_le_bytes());}}
    for r in &a.riders{
        out.extend(r.mount.unwrap_or(0).to_le_bytes());out.push(state_id(r.state));
        out.extend(r.aggro.to_le_bytes());out.extend(r.shoot.to_le_bytes());
        crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
    }
}
fn decode(bytes:&[u8])->Result<TrapArchive,SaveError>{
    let mut r=Reader{data:bytes,at:0};let armed=r.u16()?as usize;let riders=r.u16()?as usize;let motion=r.u16()?as usize;
    if armed>CAP||riders>256||motion>CAP||armed+riders+motion==0{return Err(err());}
    let mut a=TrapArchive{armed:Vec::with_capacity(armed),riders:Vec::with_capacity(riders),motion:Vec::with_capacity(motion)};
    for _ in 0..armed{a.armed.push(ArmedRecord{horse:r.u32()?,elapsed:r.u32()?,last:r.u64()?});}
    for _ in 0..motion{let horse=r.u32()?;let mut velocity=[0.;3];for v in &mut velocity{*v=f64::from_bits(r.u64()?);}a.motion.push(TrapMotionRecord{horse,velocity});}
    for _ in 0..riders{
        let mount=r.u32()?;let state=state(r.u8()?)?;let aggro=r.f32()?;let shoot=r.f32()?;
        let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};let rows=body.records_for(20.)?;
        if rows.len()!=1{return Err(err())}r.at+=body.at;
        a.riders.push(TrapRiderRecord{body:rows[0],mount:(mount!=0).then_some(mount),state,aggro,shoot});
    }
    if r.at!=bytes.len(){return Err(err())}
    let mut canonical=Vec::with_capacity(bytes.len());encode(&a,&mut canonical);
    if canonical!=bytes{return Err(err())}
    Ok(a)
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut chosen=None;
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let a=w.skeleton_trap_archive();let mobs=e.village.as_ref().map_or(&[][..],|v|v.mobs);
        #[cfg(all(feature="qa-skeleton-trap-gear-native",not(feature="qa-skeleton-trap-gear-profile")))]
        if mobs.iter().any(|m|m.trap_equipment.is_some()){return Vec::new();}
        #[cfg(feature="qa-skeleton-trap-gear-profile")]
        if mobs.iter().any(|m|m.trap_rider||m.trap_equipment.is_some())&&crate::horse::skeleton_equipment::gear_records(mobs,&crate::item::ItemRegistry::new()).as_deref()!=Some(w.skeleton_gear_archive()){return Vec::new();}
        if mobs.iter().filter(|m|m.trap_rider).any(|m|!a.riders.iter().any(|r|r.body==m.registro_corpo()&&r.mount==m.trap_mount&&r.state==m.state&&r.aggro==m.aggro_timer&&r.shoot==m.shoot_cooldown)){return Vec::new()}
        if a.is_empty(){continue}
        if chosen.is_some()||!valid(w,a)||mobs.iter().any(|m|!m.trap_rider&&a.riders.iter().any(|r|r.body.id==m.id)){return Vec::new()}
        chosen=Some(a);
    }
    let Some(a)=chosen else{return base};
    let Some(inner)=save_version_of(&base)else{return Vec::new()};
    if !allowed_inner(inner)||(!a.armed.is_empty()||!a.motion.is_empty()||a.riders.iter().any(|r|r.mount.is_some()))&&inner!=equine_cargo_profile::VERSION{return Vec::new()}
    base.truncate(base.len()-4);let start=base.len();encode(a,&mut base);
    let n=base.len()-start;if n>MAX{return Vec::new()}
    base.extend((n as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX||!allowed_inner(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let a=decode(&bytes[start..f])?;
    if (!a.armed.is_empty()||!a.motion.is_empty()||a.riders.iter().any(|r|r.mount.is_some()))&&inner!=equine_cargo_profile::VERSION{return Err(err())}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    let(w,mobs)=if g.world.dimension==Dimension::Overworld{(&mut g.world,&g.village_mobs)}
        else{let d=g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?;(&mut d.world,&d.village_mobs)};
    if !w.skeleton_trap_archive().is_empty()||!valid(w,&a)||mobs.iter().any(|m|a.riders.iter().any(|r|r.body.id==m.id))||!w.set_skeleton_trap_archive(a){return Err(err())}
    g.versao=VERSION;Ok(g)
}
#[test]
fn skeleton_trap_profile_actual_native_cold_armed_mounted_detached(){
    use crate::{horse::{HorseFleet,TrapTick},horse_breeding::{Record,Life,Phenotype,Attributes},item::ItemRegistry,mobs::{Mob, MobKind},math::{Vec3,IVec3}};
    let r=ItemRegistry::new();let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
    let other=p+Vec3::new(1.,0.,1.);
    for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
    let record=|id|Record{id,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
    let mut f=HorseFleet::new(11);let mut arm=f.arm_selected_skeleton_trap(81,p,record(81),0).unwrap();let second=f.arm_selected_skeleton_trap(82,other,record(82),0).unwrap();let mut mobs=Vec::new();
    assert_eq!(arm.complete(1,true,true,||f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).is_some()),TrapTick::Triggered);
    let receipt=f.skeleton_trap_archive(&[arm,second],&mobs,&r).unwrap();
    let dead_mount=receipt.riders[1].mount.unwrap();assert!(f.hurt(dead_mount,100.,true).is_some());f.collect_equine_dead_cargo(dead_mount,&r).unwrap();f.sync_selected_skeleton_mounts(&mut mobs);
    mobs[1].shoot_cooldown=1.5;mobs[1].health=14.;mobs[1].state=MobState::Chase;
    let a=f.skeleton_trap_archive(&[arm,second],&mobs,&r).unwrap();assert_eq!(a.armed.len(),1);assert_eq!(a.riders.iter().filter(|v|v.mount.is_some()).count(),3);
    assert!(w.replace_equine_fleet_archives(f.records(),f.native_archive(),&f.equine_archive(&r).unwrap(),&r));
    let old=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&old),Some(equine_cargo_profile::VERSION));
    assert!(w.set_skeleton_trap_archive(a.clone()));
    assert!(!w.set_horse_records(&[]));assert!(!w.set_skeleton_trap_archive(TrapArchive{armed:a.armed.clone(),riders:vec![a.riders[0],a.riders[0]],motion:Vec::new()}));
    let bytes=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.world.skeleton_trap_archive(),&a);
    assert_eq!(game_to_bytes(&loaded.world,None,&HashMap::new()),bytes);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for(at,val)in [(start,255),(start+6,0),(start+6+7,255),(start+6+16+4,255)]{
        let mut bad=bytes.clone();bad[at]=val;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"corrupt offset {at}");
    }
    let mut restored=HorseFleet::new(11);
    assert!(restored.restore(loaded.world.horse_records()));assert!(restored.restore_native(loaded.world.horse_life_archive().cloned()));assert!(restored.restore_equine_archive(loaded.world.equine_archive(),&r));
    let mut bodies=Vec::new();let mut clocks=restored.restore_skeleton_trap_archive(&mut bodies,&a,&r).unwrap();
    assert_eq!(restored.skeleton_trap_archive(&clocks,&bodies,&r),Some(a.clone()));assert_eq!(bodies.len(),4);
    assert!(restored.restore_skeleton_trap_archive(&mut bodies,&a,&r).is_none());
    assert_eq!(clocks[0].complete(1,false,true,||panic!("remote")),TrapTick::Remote);
    assert!(bodies.iter().any(|m|m.trap_mount.is_none()&&m.trap_rider&&m.kind==MobKind::Skeleton&&m.health==14.&&m.shoot_cooldown==1.5));
    let mut wrong=HorseFleet::new(11);assert!(wrong.restore(loaded.world.horse_records()));assert!(wrong.restore_native(loaded.world.horse_life_archive().cloned()));assert!(wrong.restore_equine_archive(loaded.world.equine_archive(),&r));
    let mut foreign=vec![Mob::new(MobKind::Zombie,p,a.riders[0].body.id)];assert!(wrong.restore_skeleton_trap_archive(&mut foreign,&a,&r).is_none());assert_eq!(foreign.len(),1);
    if let Some(path)=std::env::var_os("TECHCRAFT_STQ_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("SKELETON_TRAP_PROFILE_OK STQ1=1 EQC1_inner_exact=1 native_armed=1 mounted=3 detached=1 cold=1 exact_reencode=1 malformed=4 foreign=1");
}
