//! ASC1: signed countdown archive around exact old bytes. This initial
//! carrier only admits a single Overworld and existing Armadillo IDs.
//! It does not promote a normal multi-dimension carrier or enable App
//! loading; the App explicitly refuses until a signed room binds it.
use super::*;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"ASC1");
const FOOT:&[u8;4]=b"ASCF";
fn err()->SaveError{SaveError::CorruptChunk}
fn allowed_inner(v:u32)->bool{
    // Deliberately narrow: compatible armadillo/age, leash and clock
    // envelopes, not unrelated newly gated native body/archive wrappers.
    if matches!(v,SAVE_VERSION_ARMADILLOS|SAVE_VERSION_ARMADILLO_AGES|SAVE_VERSION_VELA_CORDA){return true;}
    #[cfg(feature="qa-native-world-clock")] if v==native_clock_profile::VERSION{return true;}
    #[cfg(feature="qa-slime-occupation-native")] if v==occupation_profile::VERSION{return true;}
    false
}
fn matching(w:&World,rows:&[crate::armadillo_scute::Record])->bool{
    w.dimension==Dimension::Overworld&&rows.iter().all(|r|
        w.armadillo_records().iter().filter(|a|a.id==r.id).count()==1)
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let rows=world.armadillo_scute_records();
    if others.iter().any(|(w,_)|!w.armadillo_scute_records().is_empty()){return Vec::new();}
    if rows.is_empty(){return base;}
    // The historical single-world writer always includes two empty
    // placeholder dimensions. Admit those exact placeholders, not
    // another populated dimension or another armadillo carrier.
    if others.iter().any(|(w,_)|w.chunk_count()!=0||!w.armadillo_records().is_empty())||!matching(world,rows){return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if !allowed_inner(inner){return Vec::new();}
    let Some(payload)=crate::armadillo_scute::encode(rows)else{return Vec::new();};
    base.truncate(base.len()-4);base.extend(&payload);
    base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>6+10*crate::armadillo::CAP||!allowed_inner(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let rows=crate::armadillo_scute::decode(&bytes[start..f]).ok_or_else(err)?;
    if rows.is_empty(){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut game=game_from_bytes(&base)?;
    if game.others.iter().any(|o|o.world.chunk_count()!=0||!o.world.armadillo_records().is_empty()||!o.world.armadillo_scute_records().is_empty())
        ||!game.world.armadillo_scute_records().is_empty()||!matching(&game.world,&rows)
        ||!game.world.set_armadillo_scute_records(&rows){return Err(err());}
    game.versao=VERSION;Ok(game)
}
#[test]
fn armadillo_scute_profile_exact_inner_cold_and_reject(){
    use crate::{armadillo::ArmadilloRecord,armadillo_scute::Record,math::Vec3};
    let mut w=World::new(120);
    let r=ArmadilloRecord{id:901,rng:11,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:12.,roll_left:2.,juvenile_ticks:0,cooldown_ticks:0};
    assert!(w.set_armadillo_records(&[r]));
    let old=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&old),Some(SAVE_VERSION_ARMADILLOS));
    assert!(!w.set_armadillo_scute_records(&[Record{id:999,remaining:1}]));
    assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    let rows=[Record{id:901,remaining:1}];assert!(w.set_armadillo_scute_records(&rows));
    let bytes=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    let mut game=game_from_bytes(&bytes).unwrap();
    assert_eq!(game.world.armadillo_records(),&[r]);assert_eq!(game.world.armadillo_scute_records(),&rows);
    assert_eq!(game.others.len(),2);assert!(game.others.iter().all(|o|o.world.chunk_count()==0));
    assert_eq!(game_to_bytes(&game.world,None,&HashMap::new()),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());
    assert_eq!(bare,old);
    for (pos,val) in [(start,0),(start+6,5),(start+14,0)]{
        let mut bad=bytes.clone();bad[pos]=val;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err(),"offset={pos}");
    }
    assert_eq!(game.world.take_armadillo_scute_records(),rows);
    assert_eq!(game_to_bytes(&game.world,None,&HashMap::new()),old);
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_SCUTE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("ARMADILLO_SCUTE_PROFILE_OK ASC1=1 inner_exact=1 pending_cold=1 reencode_exact=1 malformed=3 foreign_id_refused=1 removal_exact=1");
}
