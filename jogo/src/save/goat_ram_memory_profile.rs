//! Positive optional source ram integer: only a present memory has a
//! record. Zero is present; the next completed behavior stop erases it.
use super::*;
use crate::{dimension::Dimension,mobs_restantes::goat_ram_memory_archive::{self as codec,Record},farm_save::FarmExtra};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"GRM1");
const FOOT:&[u8;4]=b"GRMF";
const LIMIT:usize=10+256*18;
fn err()->SaveError{SaveError::CorruptChunk}
fn bound(w:&World,rows:&[Record])->bool{
    if w.dimension!=Dimension::Overworld||rows.is_empty(){return false;}
    let Some(clock)=w.native_clock else{return false;};let farm=w.farm_records();
    rows.iter().all(|r|r.last==clock.simulated_ticks()&&farm.iter().filter(|f|f.id==r.id).count()==1
        &&farm.iter().any(|f|f.id==r.id&&f.kind==MobKind::Goat&&f.health>0.&&matches!(f.extra,Some(FarmExtra::Goat{..}))))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut found=None;
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if w.goat_ram_memories.is_empty(){continue;}
        if found.is_some()||!bound(w,&w.goat_ram_memories){return Vec::new();}found=Some(w.goat_ram_memories.as_slice());
    }
    let Some(rows)=found else{return base;};let Some(payload)=codec::encode(rows)else{return Vec::new();};
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner)||payload.len()>LIMIT{return Vec::new();}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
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
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;let rows=codec::decode(&bytes[start..f]).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).any(|w|!w.goat_ram_memories.is_empty()||!w.goat_cooldowns.is_empty()){return Err(err());}
    let w=if g.world.dimension==Dimension::Overworld{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?.world};
    if !bound(w,&rows){return Err(err());}w.goat_ram_memories=rows;g.versao=VERSION;Ok(g)
}
#[cfg(test)]
#[test]
fn goat_ram_memory_profile_real_screamer_initial_range_zero_and_absent(){
    use crate::{math::Vec3,mobs::Mob,native_world_clock::Clock,mobs_restantes::goat_ram_memory::Event};
    let seed=73;let mut w=World::new(seed);
    w.native_clock=Some(Clock::from_parts(6000,700,0,false).unwrap());
    let mut a=Mob::new(MobKind::Goat,Vec3::new(5.,220.,5.),21);a.restore_goat(2,true);a.farm_kept=true;
    let mut b=Mob::new(MobKind::Goat,Vec3::new(6.,220.,5.),23);b.restore_goat(2,true);b.farm_kept=true;
    let farm=crate::farm_save::snapshot(&[a,b],0);w.set_farm_records(&farm).unwrap();
    let old=game_to_bytes(&w,None,&HashMap::new());assert!(!old.is_empty());
    let r1=Record{id:21,last:700,remaining:6000};let r2=Record{id:23,last:700,remaining:0};w.goat_ram_memories=vec![r1,r2];
    let bytes=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.world.farm_records(),farm);assert_eq!(got.world.goat_ram_memories,vec![r1,r2]);
    assert_eq!(game_to_bytes(&got.world,None,&HashMap::new()),bytes);
    let mut z=got.world.goat_ram_memories[1].restore(23,700).unwrap();assert!(!z.absent());assert_eq!(z.tick(701),Some(Event::Erased));
    let end=bytes.len()-4;let f=end-12;let len=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-len;
    let mut inner=bytes[..start].to_vec();inner[4..8].copy_from_slice(&bytes[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());assert_eq!(inner,old);
    w.goat_ram_memories.clear();assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    w.goat_ram_memories=vec![Record{id:25,..r1}];assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    w.goat_ram_memories=vec![r1];w.goat_cooldowns=vec![crate::mobs_restantes::goat_cooldown_archive::Record{id:23,last:700,remaining:20,screaming:true}];
    assert!(game_to_bytes(&w,None,&HashMap::new()).is_empty());
    println!("GOAT_RAM_MEMORY_PROFILE_OK real_farm_screamer6000=1 present_zero=1 absent_exact_inner=1 cold_erases=1 mixed_old_terminal_refused=1");
}
