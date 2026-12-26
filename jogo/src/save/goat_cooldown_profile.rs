//! GRP1: goat ram cooldown only, bound to an existing saved native goat
//! and the exact completed overworld tick. No duplicated body or transient path.
use super::*;
use crate::{dimension::Dimension,mobs_restantes::goat_cooldown_archive::{self as codec,Record},farm_save::FarmExtra};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"GRP1");
const FOOT:&[u8;4]=b"GRPF";
const LIMIT:usize=10+256*19;
fn err()->SaveError{SaveError::CorruptChunk}
fn bound(w:&World,rows:&[Record])->bool{
    if w.dimension!=Dimension::Overworld||rows.is_empty(){return false;}
    let Some(clock)=w.native_clock else{return false;};
    let farm=w.farm_records();
    rows.iter().all(|r|r.last==clock.simulated_ticks()&&farm.iter().filter(|f|f.id==r.id).count()==1
        &&farm.iter().any(|f|f.id==r.id&&f.kind==MobKind::Goat&&f.health>0.
            &&matches!(f.extra,Some(FarmExtra::Goat{screaming,..}) if screaming==r.screaming)))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut found=None;
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if w.goat_cooldowns.is_empty(){continue;}
        if found.is_some()||!bound(w,&w.goat_cooldowns){return Vec::new();}
        found=Some(w.goat_cooldowns.as_slice());
    }
    let Some(rows)=found else{return base;};
    let Some(payload)=codec::encode(rows)else{return Vec::new();};
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());
    base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<34||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>LIMIT||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let rows=codec::decode(&bytes[start..f]).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if !g.world.goat_cooldowns.is_empty()||g.others.iter().any(|o|!o.world.goat_cooldowns.is_empty()){return Err(err());}
    let w=if g.world.dimension==Dimension::Overworld{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?.world};
    if !bound(w,&rows){return Err(err());}w.goat_cooldowns=rows;g.versao=VERSION;Ok(g)
}
#[cfg(test)]
#[test]
fn goat_cooldown_profile_existing_farm_exact_inner_and_cold_tick(){
    use crate::{math::Vec3,mobs::Mob,native_world_clock::Clock};
    let seed=740;let mut ow=World::new(seed);let nether=World::new_dimension(seed,Dimension::Infernal);
    ow.native_clock=Some(Clock::from_parts(6000,99,0,true).unwrap());
    let mut goat=Mob::new(MobKind::Goat,Vec3::new(3.,220.,5.),21);goat.farm_kept=true;
    let screaming=goat.goat_screaming();let farm=crate::farm_save::snapshot(&[goat],0);
    ow.set_farm_records(&farm).unwrap();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let enc=|w:&World,n:&World|game_to_bytes_dimensions(seed,n,None,&ex,&[(w,&ex)]);
    let old=enc(&ow,&nether);assert!(!old.is_empty());
    let record=Record{id:21,last:99,remaining:43,screaming};ow.goat_cooldowns=vec![record];
    let bytes=enc(&ow,&nether);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let got=game_from_bytes(&bytes).unwrap();
    assert_eq!(got.others[0].world.farm_records(),farm);
    assert_eq!(got.others[0].world.goat_cooldowns,vec![record]);assert_eq!(enc(&got.others[0].world,&got.world),bytes);
    let mut delay=got.others[0].world.goat_cooldowns[0].restore(21,99,screaming).unwrap();
    assert_eq!(delay.tick(100),Some(false));assert_eq!(delay.remaining(),42);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for bad in [Record{id:23,..record},Record{last:98,..record},Record{screaming:!screaming,..record}]{
        let mut corrupted=bytes.clone();let data=codec::encode(&[bad]).unwrap();corrupted[start..f].copy_from_slice(&data);
        let crc=crc32(&corrupted[..end]).to_le_bytes();corrupted[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&corrupted).is_err());ow.goat_cooldowns=vec![bad];assert!(enc(&ow,&nether).is_empty());
    }
    ow.goat_cooldowns=vec![record];ow.set_farm_records(&[]).unwrap();assert!(enc(&ow,&nether).is_empty());
    if let Some(p)=std::env::var_os("TECHCRAFT_GOAT_COOLDOWN_WITNESS"){std::fs::write(p,&bytes).unwrap();}
    println!("GOAT_COOLDOWN_PROFILE_OK native_farm_binding=1 inactive_overworld=1 inner_exact=1 cold_tick=1 malformed_crc_valid=3 missing_body_refused=1");
}
