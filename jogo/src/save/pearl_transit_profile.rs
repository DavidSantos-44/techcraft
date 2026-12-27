//! PXT1 global flight identity proof. PON1 inner bytes are unchanged.
//! Hot owner references and pending portal processor are transient.
use super::*;
use crate::{dimension::Dimension,pearl_ordinary_core::MAX_LIVE};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"PXT1");
const FOOT:&[u8;4]=b"PXTF";
const MAX:usize=1+3*(2+8*MAX_LIVE);
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut dims=Vec::new();let mut collisions=HashMap::<u64,usize>::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if let Some(s)=w.native_pearl_archive(){
            for r in s.flights.rows(){*collisions.entry(r.id).or_default()+=1;}
            if !s.flights.global_ids().is_empty(){dims.push((w.dimension,s.flights.global_ids()));}
        }
    }
    if dims.is_empty(){return base;}
    if save_version_of(&base)!=Some(pearl_ordinary_profile::VERSION){return Vec::new();}
    dims.sort_by_key(|(d,_)|d.id());
    if dims.len()>3||dims.windows(2).any(|w|w[0].0==w[1].0)||
        dims.iter().flat_map(|(_,ids)|ids.iter()).any(|id|collisions.get(id)!=Some(&1)){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.push(dims.len()as u8);
    for(dim,ids)in dims{base.push(dim.id());base.push(ids.len()as u8);for id in ids{base.extend(id.to_le_bytes());}}
    base.extend(((base.len()-start)as u32).to_le_bytes());base.extend(pearl_ordinary_profile::VERSION.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")] if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<8+11+16||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if !(11..=MAX).contains(&n)||inner!=pearl_ordinary_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?;if !(1..=3).contains(&count){return Err(err());}
    let mut rows=Vec::new();let mut prev_dim=None;let mut seen=std::collections::HashSet::new();
    for _ in 0..count{
        let dim=Dimension::from_id(r.u8()?).ok_or_else(err)?;
        if prev_dim.is_some_and(|d|d>=dim.id()){return Err(err());}prev_dim=Some(dim.id());
        let n=r.u8()?as usize;if !(1..=MAX_LIVE).contains(&n){return Err(err());}
        let mut ids=Vec::new();let mut prior=0;
        for _ in 0..n{let id=r.u64()?;if id<=prior||!seen.insert(id){return Err(err());}prior=id;ids.push(id);}
        rows.push((dim,ids));
    }
    if r.at!=r.data.len(){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    let mut collisions=HashMap::<u64,usize>::new();
    for w in std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)){
        if let Some(s)=w.native_pearl_archive(){
            if !s.flights.global_ids().is_empty(){return Err(err());}
            for row in s.flights.rows(){*collisions.entry(row.id).or_default()+=1;}
        }
    }
    for(dim,ids)in rows{
        if ids.iter().any(|id|collisions.get(id)!=Some(&1)){return Err(err());}
        let w=if g.world.dimension==dim{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        let mut s=w.take_native_pearl_archive().ok_or_else(err)?;
        if !s.flights.restore_global_ids(&ids)||!w.set_native_pearl_archive(Some(s)){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}

#[test]
fn pearl_transit_global_archive_exact_inner_and_stale_transfer(){
    use crate::{pearl_ordinary_core::{Clock,Collection,Snapshot,Row},pearl_kinematics::Flight};
    let mut w=World::new(73);let mut e=World::new_dimension(73,Dimension::Final);
    let (f,c,t,en,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&en,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let make=|w:&World,e:&World|game_to_bytes_dimensions(73,w,None,&ex,&[(e,&ex)]);
    let old_row=Row{id:3,flight:Flight::new([2.5,100.5,2.5],[1.,0.,0.]).unwrap()};
    let mut source=Collection::restore(Dimension::Overworld,3,&[old_row]).unwrap();
    let mut dest=Collection::restore(Dimension::Final,9,&[]).unwrap();
    assert!(!source.transfer_to_end(Dimension::Overworld,old_row,&mut dest,[48.5,162.,0.5]));
    let row=Row{id:10,flight:Flight::new([5.25,100.5,2.5],[1.25,-0.1,0.]).unwrap()};
    assert!(source.insert_global(Dimension::Overworld,row,9));
    // Later launch elsewhere increases the destination watermark,
    // but does not reuse the globally emitted active identity.
    let later=Row{id:11,flight:Flight::new([20.5,162.,0.5],[0.1,0.,0.]).unwrap()};
    assert!(dest.insert_global(Dimension::Final,later,10));
    assert!(source.transfer_to_end(Dimension::Overworld,row,&mut dest,[48.5,162.,0.5]));
    assert!(!source.transfer_to_end(Dimension::Overworld,row,&mut dest,[49.5,162.,0.5]));
    assert_eq!(source.rows(),&[old_row]);assert_eq!(dest.rows()[0].id,10);assert_eq!(dest.rows()[0].flight.motion,row.flight.motion);
    assert_eq!(dest.global_ids(),&[10,11]);assert_eq!(dest.highwater(),11);
    assert!(w.set_native_pearl_archive(Some(Snapshot{flights:source,clock:Clock::default()})));
    assert!(e.set_native_pearl_archive(Some(Snapshot{flights:dest,clock:Clock::default()})));
    let bytes=make(&w,&e);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.others[0].world.native_pearl_archive(),e.native_pearl_archive());
    assert_eq!(make(&g.world,&g.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let start=f-19;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&pearl_ordinary_profile::VERSION.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());
    let old=game_from_bytes(&bare).unwrap();assert!(old.others[0].world.native_pearl_archive().unwrap().flights.global_ids().is_empty());
    assert_eq!(make(&old.world,&old.others[0].world),bare);
    for(at,patch)in [(start+1,vec![9]),(start+2,vec![3]),(start+3,999u64.to_le_bytes().to_vec()),(start+11,10u64.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+patch.len()].copy_from_slice(&patch);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_PEARL_TRANSIT_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("PEARL_TRANSIT_ARCHIVE_OK global_id=1 transfer=1 motion=1 higher_dest_watermark=1 legacy_refused=1 exact_inner=1 corruption=4");
}
