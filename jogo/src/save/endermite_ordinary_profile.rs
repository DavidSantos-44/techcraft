//! EMD1: ordered ordinary endermite bodies across dimensions; no EMQ1
//! carrier. Empty snapshot preserves the complete previous save byte-for-byte.
use super::*;
use crate::{dimension::Dimension,endermite_ordinary::{self,Record},endermite_native::Life,item::{ItemName,ITEM_NAME_BYTES},mobs::MobState};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"EMD1");
const FOOT:&[u8;4]=b"EMDF";
const CAP:usize=3*endermite_ordinary::CAP;
fn err()->SaveError{SaveError::CorruptChunk}
fn state_id(s:MobState)->u8{match s{
    MobState::Idle=>0,MobState::Wander=>1,MobState::Graze=>2,MobState::Chase=>3,MobState::Work=>4,MobState::Home=>5,
    MobState::Sleep=>6,MobState::Flee=>7,MobState::FollowFood=>8,MobState::FollowOwner=>9,MobState::Courtship=>10,
}}
fn state(v:u8)->Result<MobState,SaveError>{Ok(match v{
    0=>MobState::Idle,1=>MobState::Wander,2=>MobState::Graze,3=>MobState::Chase,4=>MobState::Work,5=>MobState::Home,
    6=>MobState::Sleep,7=>MobState::Flee,8=>MobState::FollowFood,9=>MobState::FollowOwner,10=>MobState::Courtship,_=>return Err(err())
})}
fn encode(d:u8,r:&Record,out:&mut Vec<u8>){
    out.push(d);out.push(state_id(r.state));out.extend(r.aggro.to_le_bytes());
    out.extend(r.life.ticks.to_le_bytes());out.extend(r.life.phase.to_le_bytes());
    let mut row=[0u8;ITEM_NAME_BYTES];let mut n=0;
    if let Some(name)=r.life.name{let b=name.as_str().as_bytes();n=b.len();row[..n].copy_from_slice(b);}
    out.push(n as u8);out.extend(row);
    crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
}
fn decode(r:&mut Reader<'_>)->Result<(u8,Record),SaveError>{
    let d=r.u8()?;let state=state(r.u8()?)?;let aggro=r.f32()?;let ticks=r.u16()?;
    let phase=f64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let n=r.u8()? as usize;let name=r.take(ITEM_NAME_BYTES)?;
    if n>ITEM_NAME_BYTES||name[n..].iter().any(|b|*b!=0){return Err(err());}
    let name=if n==0{None}else{let s=std::str::from_utf8(&name[..n]).map_err(|_|err())?;Some(ItemName::new(s).filter(|n|n.as_str()==s).ok_or_else(err)?)};
    let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};
    let v=body.records_for(8.)?;if v.len()!=1{return Err(err());}
    r.at+=body.at;Ok((d,Record{body:v[0],life:Life{ticks,phase,name},state,aggro}))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut seen=[false;3];let mut rows=Vec::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        let d=w.dimension.id();if seen[d as usize]{return Vec::new();}seen[d as usize]=true;
        let v=w.ordinary_endermite_records();if !endermite_ordinary::valid(w.dimension,v){return Vec::new();}
        rows.extend(v.iter().map(|r|(d,r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.body.id));
    let mut ids=std::collections::HashSet::new();if rows.iter().any(|(_,r)|!ids.insert(r.body.id)){return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner)||rows.len()>CAP{return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.extend((rows.len()as u32).to_le_bytes());
    for(d,r)in rows{encode(d,r,&mut base);}
    let n=(base.len()-start)as u32;base.extend(n.to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>CAP*384+4||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    #[cfg(feature="qa-pearl-ordinary-archive")] if inner==pearl_ordinary_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;if count==0||count>CAP{return Err(err());}
    let mut rows:[Vec<Record>;3]=std::array::from_fn(|_|Vec::new());let mut prior=None;let mut ids=std::collections::HashSet::new();
    for _ in 0..count{
        let(d,record)=decode(&mut r)?;let key=(d,record.body.id);if prior.is_some_and(|p|p>=key)||!ids.insert(record.body.id){return Err(err());}prior=Some(key);
        rows.get_mut(d as usize).ok_or_else(err)?.push(record);
    }
    if r.at!=n{return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if !g.world.ordinary_endermite_records().is_empty()||g.others.iter().any(|o|!o.world.ordinary_endermite_records().is_empty()){return Err(err());}
    for(d,rs)in rows.into_iter().enumerate(){
        if rs.is_empty(){continue;}
        let dim=Dimension::from_id(d as u8).ok_or_else(err)?;
        let(w,mobs)=if g.world.dimension==dim{(&mut g.world,&g.village_mobs)}else{let o=g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?;(&mut o.world,&o.village_mobs)};
        if rs.iter().any(|r|{let id=r.body.id;mobs.iter().any(|m|m.id==id)||w.farm_records().iter().any(|m|m.id==id)
            ||w.squid_records().iter().any(|m|m.id==id)||w.wolf_records().iter().any(|m|m.id==id)
            ||w.armadillo_records().iter().any(|m|m.id==id)||w.witch_records().iter().any(|m|m.id==id)
            ||w.slime_records().iter().any(|m|m.id==id)||w.husk_records().iter().any(|m|m.id==id)
            ||w.cave_spider_records().iter().any(|m|m.id==id)||w.stray_records().iter().any(|m|m.body.id==id)}){return Err(err());}
        #[cfg(feature="qa-hut-cat-native")]
        if rs.iter().any(|r|w.hut_cat_records().iter().any(|m|m.id==r.body.id)){return Err(err());}
        if !w.set_ordinary_endermite_records(&rs){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn endermite_ordinary_profile_two_dimensions_exact_and_malformed(){
    use crate::{math::Vec3,mobs::{Mob,MobKind}};
    let mut ov=World::new(199);let mut nether=World::new_dimension(199,Dimension::Infernal);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode_world=|w:&World,o:&World|game_to_bytes_dimensions(199,w,None,&ex,&[(o,&ex)]);
    let old=encode_world(&ov,&nether);
    let mut body=Mob::new(MobKind::Endermite,Vec3::new(-4.5,150.,2.),555);body.endermite_lifetime=Life{ticks:2398,phase:0.012,name:ItemName::new("Vivo")};
    let a=endermite_ordinary::snapshot(&[body]);let b=endermite_ordinary::snapshot(&[Mob::new(MobKind::Endermite,Vec3::new(1.,80.,-4.),557)]);
    assert!(ov.set_ordinary_endermite_records(&a));assert!(nether.set_ordinary_endermite_records(&b));
    let bytes=encode_world(&ov,&nether);assert_eq!(save_version_of(&bytes),Some(VERSION));let g=game_from_bytes(&bytes).unwrap();
    assert_eq!(g.world.ordinary_endermite_records(),&a);assert_eq!(g.others[0].world.ordinary_endermite_records(),&b);assert_eq!(encode_world(&g.world,&g.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for(pos,value)in[(start+4,7u8),(start+5,255),(start+4+1+1+4+2+8,25)]{
        let mut bad=bytes.clone();bad[pos]=value;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_ENDERMITE_NATIVE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("ENDERMITE_ORDINARY_PROFILE_OK dimensions=2 exact_inner=1 reencode=1 crc_valid_malformed=3");
}
