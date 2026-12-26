//! OCC1: engine-active Overworld occupation, bound to the existing
//! NWC1 global clock. Empty known and unknown are not interchangeable.
use super::*;
use crate::{dimension::Dimension,chunk::ChunkPos,slime_population::{EngineOccupation,MAX_OCCUPIED_ROWS}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"OCC1");
const FOOT:&[u8;4]=b"OCCF";const HEADER:usize=1+8+4;
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut found=None;
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if let Some(s)=&w.engine_occupation{
            if w.dimension!=Dimension::Overworld||found.is_some(){return Vec::new();}
            let Some(clock)=w.native_clock else{return Vec::new();};
            let rows=s.records();
            if EngineOccupation::restore(clock,s.known(),s.sampled_ticks(),&rows).is_none(){return Vec::new();}
            found=Some((s.known(),s.sampled_ticks(),rows));
        }
    }
    let Some((known,sampled,rows))=found else{return base;};
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner!=native_clock_profile::VERSION{return Vec::new();}
    base.truncate(base.len()-4);base.push(u8::from(known));base.extend(sampled.to_le_bytes());
    base.extend((rows.len()as u32).to_le_bytes());
    for(p,t)in &rows{base.extend(p.x.to_le_bytes());base.extend(p.z.to_le_bytes());base.extend(t.to_le_bytes());}
    base.extend(((HEADER+rows.len()*16)as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<8+HEADER+16||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if !(HEADER..=HEADER+MAX_OCCUPIED_ROWS*16).contains(&n)||inner!=native_clock_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};
    let known=match r.u8()?{0=>false,1=>true,_=>return Err(err())};let sampled=r.u64()?;let count=r.u32()? as usize;
    if count>MAX_OCCUPIED_ROWS||n!=HEADER+count*16||(!known&&count!=0){return Err(err());}
    let mut rows=Vec::with_capacity(count);
    for _ in 0..count{let x=r.i32()?;let z=r.i32()?;let ticks=r.u64()?;rows.push((ChunkPos::new(x,z),ticks));}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    if g.world.engine_occupation.is_some()||g.others.iter().any(|o|o.world.engine_occupation.is_some()){return Err(err());}
    let w=if g.world.dimension==Dimension::Overworld{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?.world};
    let clock=w.native_clock.ok_or_else(err)?;w.engine_occupation=Some(EngineOccupation::restore(clock,known,sampled,&rows).ok_or_else(err)?);
    g.versao=VERSION;Ok(g)
}
#[test]
fn occupation_profile_exact_clock_known_unknown_and_inner(){
    use crate::native_world_clock::Clock;
    let mut w=World::new(81);let nether=World::new_dimension(81,Dimension::Infernal);
    let clock=Clock::from_parts(24_000,123,39,false).unwrap();w.native_clock=Some(clock);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let make=|o:&World|game_to_bytes_dimensions(81,&nether,None,&ex,&[(o,&ex)]);
    let prior=make(&w);assert_eq!(save_version_of(&prior),Some(native_clock_profile::VERSION));
    let rows=[(ChunkPos::new(-8,1),17),(ChunkPos::new(3,1),123)];
    let state=EngineOccupation::restore(clock,true,123,&rows).unwrap();w.engine_occupation=Some(state.clone());
    let bytes=make(&w);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.others[0].world.engine_occupation,Some(state));assert_eq!(make(&g.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let start=f-(HEADER+32);
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&native_clock_profile::VERSION.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,prior);
    for (at,patch) in [(start,vec![2]),(start+1,124u64.to_le_bytes().to_vec()),(start+9,u32::MAX.to_le_bytes().to_vec()),
        (start+HEADER+8,124u64.to_le_bytes().to_vec()),(start+HEADER+16,rows[0].0.x.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+patch.len()].copy_from_slice(&patch);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    w.engine_occupation=Some(EngineOccupation::restore(clock,false,123,&[]).unwrap());
    let unknown=game_from_bytes(&make(&w)).unwrap().others.pop().unwrap().world;
    assert!(!unknown.engine_occupation.unwrap().known());
    w.engine_occupation=None;assert_eq!(make(&w),prior);
    if let Some(path)=std::env::var_os("TECHCRAFT_OCCUPATION_WITNESS"){std::fs::write(path,bytes).unwrap();}
    println!("OCC1_PROFILE_OK inactive_overworld=1 known_unknown_distinct=1 row_order=1 exact_inner=1 corrupt=5");
}
