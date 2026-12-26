//! NHC1: explicitly marked Zombie/Skeleton bodies, outside existing
//! native archives. An unmarked game keeps its exact prior bytes.
use super::*;
use crate::{contact_hostile_archive as native,mobs::MobState};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"NHC1");
const FOOT:&[u8;4]=b"NHCF";
fn err()->SaveError{SaveError::CorruptChunk}
fn state_id(s:MobState)->u8{match s{
    MobState::Idle=>0,MobState::Wander=>1,MobState::Graze=>2,MobState::Chase=>3,MobState::Work=>4,MobState::Home=>5,
    MobState::Sleep=>6,MobState::Flee=>7,MobState::FollowFood=>8,MobState::FollowOwner=>9,MobState::Courtship=>10,
}}
fn state(v:u8)->Result<MobState,SaveError>{Ok(match v{
    0=>MobState::Idle,1=>MobState::Wander,2=>MobState::Graze,3=>MobState::Chase,4=>MobState::Work,5=>MobState::Home,
    6=>MobState::Sleep,7=>MobState::Flee,8=>MobState::FollowFood,9=>MobState::FollowOwner,10=>MobState::Courtship,_=>return Err(err())
})}
fn allowed_inner(v:u32)->bool{v!=VERSION&&supported_disk_version(v)}
fn encode(d:u8,r:&native::Record,out:&mut Vec<u8>){
    out.extend([d,match r.kind{MobKind::Zombie=>0,MobKind::Skeleton=>1,_=>unreachable!()},state_id(r.state)]);
    out.extend(r.aggro.to_le_bytes());out.extend(r.shoot.to_le_bytes());
    crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
}
fn decode(r:&mut Reader<'_>)->Result<(u8,native::Record),SaveError>{
    let d=r.u8()?;let kind=match r.u8()?{0=>MobKind::Zombie,1=>MobKind::Skeleton,_=>return Err(err())};let state=state(r.u8()?)?;
    let aggro=r.f32()?;let shoot=r.f32()?;
    let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};let v=body.records_for(20.)?;
    if v.len()!=1{return Err(err());}r.at+=body.at;
    Ok((d,native::Record{body:v[0],kind,state,aggro,shoot}))
}
fn other_carrier(w:&World,id:u64)->bool{
    super::creeper_native_profile::other_carrier(w,id)
        ||w.horse_records().iter().any(|m|u64::from(m.id)==id)
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut rows=Vec::new();let mut seen=std::collections::HashSet::new();
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        if !seen.insert(w.dimension.id()){return Vec::new();}
        let mobs=e.village.as_ref().map_or(&[][..],|v|v.mobs);
        let Some(v)=native::snapshot(w.dimension,mobs)else{return Vec::new();};
        if v.iter().any(|r|other_carrier(w,r.body.id)){return Vec::new();}
        rows.extend(v.into_iter().map(|r|(w.dimension.id(),r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.body.id));if rows.len()>native::CAP{return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};if !allowed_inner(inner){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.extend((rows.len()as u32).to_le_bytes());
    for(d,r)in rows{encode(d,&r,&mut base);}
    base.extend(((base.len()-start)as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>4+native::CAP*384||!allowed_inner(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()? as usize;if count==0||count>native::CAP{return Err(err());}
    let mut rows=Vec::with_capacity(count);let mut prior=None;
    for _ in 0..count{
        let(d,row)=decode(&mut r)?;
        if d!=Dimension::Overworld.id()||prior.is_some_and(|p|p>=row.body.id){return Err(err());}prior=Some(row.body.id);
        rows.push(row);
    }
    if r.at!=n||!native::valid(Dimension::Overworld,&rows){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    let(w,mobs)=if g.world.dimension==Dimension::Overworld{(&g.world,&mut g.village_mobs)}
        else{let o=g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?;(&o.world,&mut o.village_mobs)};
    if rows.iter().any(|r|other_carrier(w,r.body.id))||!native::restore(Dimension::Overworld,mobs,&rows){return Err(err());}
    g.versao=VERSION;Ok(g)
}
#[test]
fn contact_hostile_profile_exact_native_inner_and_reopen(){
    use crate::{creeper_finalize,slime_spawn::SchedulerRandom,math::Vec3};
    let w=World::new(73);let n=World::new_dimension(73,Dimension::Infernal);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let state=crate::village::VillageState::default();
    let encode=|w:&World,n:&World,a_mobs:&[Mob],n_mobs:&[Mob]|{
        let extra=|mobs|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(73,w,None,&extra(a_mobs),&[(n,&extra(n_mobs))])
    };
    let mut creeper=Mob::new(MobKind::Creeper,Vec3::new(1.,90.,2.),931);
    let mut rng=SchedulerRandom::direct_reference_seed(999);assert!(creeper_finalize::apply(&mut creeper,&mut rng));creeper.positive_ordinary_spawn();
    let mut zombie=Mob::new(MobKind::Zombie,Vec3::new(3.,93.,5.),111);
    let mut skeleton=Mob::new(MobKind::Skeleton,Vec3::new(-4.,95.,2.),113);
    let old=encode(&w,&n,&[creeper],&[]);
    assert_eq!(encode(&w,&n,&[creeper,zombie,skeleton],&[]),old);
    assert!(zombie.mark_contact_hostile_archive()&&skeleton.mark_contact_hostile_archive());
    zombie.health=13.;zombie.burn_timer=2.;skeleton.health=17.;skeleton.shoot_cooldown=1.45;
    let active=[creeper,zombie,skeleton];let bytes=encode(&w,&n,&active,&[]);
    assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();let o=&g.others[0];
    assert_eq!(g.village_mobs.len(),3);assert_eq!(o.village_mobs.len(),0);
    assert_eq!(native::snapshot(Dimension::Overworld,&g.village_mobs),native::snapshot(Dimension::Overworld,&active));
    assert_eq!(encode(&g.world,&o.world,&g.village_mobs,&o.village_mobs),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for(pos,value)in[(start+4,7u8),(start+5,255),(start+6,255)]{
        let mut bad=bytes.clone();bad[pos]=value;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_CONTACT_BODY_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("CONTACT_HOSTILE_PROFILE_OK NHC1=1 actual_native_inner=1 legacy_exact=1 reencode_exact=1 malformed=3");
}
