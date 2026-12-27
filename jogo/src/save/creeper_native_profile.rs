//! NCR1: positively admitted ordinary Creepers. Charged native bodies have
//! exactly one carrier; legacy BRS1 remains byte-exact when NCR1 is absent.
use super::*;
use crate::{creeper_native_archive as native,creeper_finalize::Traits,mobs::MobState};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"NCR1");
const FOOT:&[u8;4]=b"NCRF";
const CAP:usize=3*native::CAP;
fn err()->SaveError{SaveError::CorruptChunk}
fn state_id(s:MobState)->u8{match s{
    MobState::Idle=>0,MobState::Wander=>1,MobState::Graze=>2,MobState::Chase=>3,MobState::Work=>4,MobState::Home=>5,
    MobState::Sleep=>6,MobState::Flee=>7,MobState::FollowFood=>8,MobState::FollowOwner=>9,MobState::Courtship=>10,
}}
fn state(v:u8)->Result<MobState,SaveError>{Ok(match v{
    0=>MobState::Idle,1=>MobState::Wander,2=>MobState::Graze,3=>MobState::Chase,4=>MobState::Work,5=>MobState::Home,
    6=>MobState::Sleep,7=>MobState::Flee,8=>MobState::FollowFood,9=>MobState::FollowOwner,10=>MobState::Courtship,_=>return Err(err())
})}
fn flag(v:u8)->Result<bool,SaveError>{match v{0=>Ok(false),1=>Ok(true),_=>Err(err())}}
fn allowed_inner(v:u32)->bool{
    if v==VERSION||!supported_disk_version(v){return false;}
    #[cfg(feature="qa-creeper-ignite-archive")] if v==creeper_ignite_profile::VERSION{return false;}
    #[cfg(feature="qa-horse-life-native")] if v==horse_life_profile::VERSION{return false;}
    #[cfg(feature="qa-endermite-ordinary")] if v==endermite_ordinary_profile::VERSION{return false;}
    #[cfg(feature="qa-pearl-ordinary-archive")] if v==pearl_ordinary_profile::VERSION{return false;}
    #[cfg(feature="qa-pearl-end-transit-native")] if v==pearl_transit_profile::VERSION{return false;}
    true
}
pub(super) fn encode(d:u8,r:&native::Record,out:&mut Vec<u8>){
    // Existing ordinary NCR1 bytes stay exact. High state bit is only
    // the explicit direct-egg origin, and an old NCR1 reader refuses it.
    let tag=state_id(r.state);
    #[cfg(feature="qa-creeper-egg-direct")] let tag=tag|if r.egg{0x80}else{0};
    out.extend([d,tag,u8::from(r.charged),u8::from(r.traits.left_handed)]);
    out.extend(r.aggro.to_le_bytes());out.extend(r.traits.follow_modifier.to_le_bytes());
    crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
}
fn decode(r:&mut Reader<'_>)->Result<(u8,native::Record),SaveError>{
    let d=r.u8()?;let tag=r.u8()?;
    #[cfg(feature="qa-creeper-egg-direct")]
    let egg=tag&0x80!=0;
    #[cfg(feature="qa-creeper-egg-direct")]
    if egg&&!creeper_egg_profile::decoding_inner(){return Err(err());}
    #[cfg(feature="qa-creeper-egg-direct")] let tag=tag&0x7f;
    let state=state(tag)?;let charged=flag(r.u8()?)?;let left_handed=flag(r.u8()?)?;
    let aggro=r.f32()?;let follow_modifier=f64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};let v=body.records_for(20.)?;
    if v.len()!=1{return Err(err());}r.at+=body.at;
    Ok((d,native::Record{body:v[0],traits:Traits{follow_modifier,left_handed},charged,state,aggro,
        #[cfg(feature="qa-creeper-egg-direct")] egg,
    }))
}
pub(super) fn other_carrier(w:&World,id:u64)->bool{
    if w.farm_records().iter().any(|m|m.id==id)||w.squid_records().iter().any(|m|m.id==id)
        ||w.wolf_records().iter().any(|m|m.id==id)||w.armadillo_records().iter().any(|m|m.id==id)
        ||w.witch_records().iter().any(|m|m.id==id)||w.slime_records().iter().any(|m|m.id==id)
        ||w.husk_records().iter().any(|m|m.id==id)||w.cave_spider_records().iter().any(|m|m.id==id)
        ||w.stray_records().iter().any(|m|m.body.id==id){return true;}
    #[cfg(feature="qa-hut-cat-native")] if w.hut_cat_records().iter().any(|m|m.id==id){return true;}
    #[cfg(feature="qa-endermite-ordinary")] if w.ordinary_endermite_records().iter().any(|m|m.body.id==id){return true;}
    false
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut rows=Vec::new();let mut seen=std::collections::HashSet::new();
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        if !seen.insert(w.dimension.id()){return Vec::new();}
        let mobs=e.village.as_ref().map_or(&[][..],|v|v.mobs);
        let Some(v)=native::snapshot(w.dimension,mobs)else{return Vec::new();};
        if v.iter().any(|r|other_carrier(w,r.body.id)){return Vec::new();}
        #[cfg(feature="qa-creeper-egg-direct")]
        if v.iter().any(|r|r.egg)&&!creeper_egg_profile::decoding_inner(){return Vec::new();}
        rows.extend(v.into_iter().map(|r|(w.dimension.id(),r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.body.id));if rows.len()>CAP{return Vec::new();}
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
    if n>4+CAP*384||!allowed_inner(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()? as usize;if count==0||count>CAP{return Err(err());}
    let mut rows:[Vec<native::Record>;3]=std::array::from_fn(|_|Vec::new());let mut prior=None;
    for _ in 0..count{
        let(d,row)=decode(&mut r)?;let key=(d,row.body.id);
        if prior.is_some_and(|p|p>=key){return Err(err());}prior=Some(key);
        rows.get_mut(d as usize).ok_or_else(err)?.push(row);
    }
    if r.at!=n{return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    for(d,rs)in rows.into_iter().enumerate(){
        if rs.is_empty(){continue;}
        let dim=Dimension::from_id(d as u8).ok_or_else(err)?;
        let(w,mobs)=if g.world.dimension==dim{(&g.world,&mut g.village_mobs)}else{let o=g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?;(&o.world,&mut o.village_mobs)};
        if rs.iter().any(|r|other_carrier(w,r.body.id))||!native::restore(dim,mobs,&rs){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn creeper_native_profile_legacy_charge_single_carrier_exact_roundtrip(){
    use crate::{creeper_finalize,slime_spawn::SchedulerRandom,math::Vec3};
    let w=World::new(73);let n=World::new_dimension(73,Dimension::Infernal);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let state=crate::village::VillageState::default();
    let encode=|w:&World,n:&World,a_mobs:&[Mob],n_mobs:&[Mob]|{
        let extra=|mobs|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(73,w,None,&extra(a_mobs),&[(n,&extra(n_mobs))])
    };
    let mut legacy=Mob::new(MobKind::Creeper,Vec3::new(1.,90.,2.),707);legacy.creeper_charged=true;
    let old=encode(&w,&n,&[legacy],&[]);assert_eq!(save_version_of(&old),Some(brasa::VERSION));
    let mut a=Mob::new(MobKind::Creeper,Vec3::new(3.,93.,5.),709);let mut b=Mob::new(MobKind::Creeper,Vec3::new(-4.,95.,2.),711);
    let mut rng=SchedulerRandom::direct_reference_seed(999);
    assert!(creeper_finalize::apply(&mut a,&mut rng)&&creeper_finalize::apply(&mut b,&mut rng));
    a.positive_ordinary_spawn();b.positive_ordinary_spawn();a.creeper_charged=true;a.health=13.;b.state=MobState::Chase;b.aggro_timer=2.;
    let active=[legacy,a];let inactive=[b];let bytes=encode(&w,&n,&active,&inactive);
    assert_eq!(save_version_of(&bytes),Some(VERSION));let g=game_from_bytes(&bytes).unwrap();let o=&g.others[0];
    assert_eq!(g.village_mobs.len(),2);assert_eq!(o.village_mobs.len(),1);
    assert_eq!(native::snapshot(Dimension::Overworld,&g.village_mobs),native::snapshot(Dimension::Overworld,&active));
    assert_eq!(native::snapshot(Dimension::Infernal,&o.village_mobs),native::snapshot(Dimension::Infernal,&inactive));
    assert_eq!(encode(&g.world,&o.world,&g.village_mobs,&o.village_mobs),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for(pos,value)in[(start+4,7u8),(start+5,255),(start+6,2),(start+7,2)]{
        let mut bad=bytes.clone();bad[pos]=value;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_CREEPER_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("CREEPER_NATIVE_PROFILE_OK NCR1=1 BRS1=1 dimensions=2 native_charged_single=1 legacy_exact=1 reencode=1 malformed=4");
}
