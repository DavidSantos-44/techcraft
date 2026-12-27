//! SOP1 attaches positive ordinary-slime provenance to exact native V100
//! rows. It never rewrites a legacy row or promotes a generic constructor.
use super::*;
use crate::{dimension::Dimension,mobs::MobKind};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"SOP1");
const FOOT:&[u8;4]=b"SOPF";
const MAX:usize=1+3*(1+2+256*16);
fn err()->SaveError{SaveError::CorruptChunk}

pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut dims=Vec::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if !crate::slime::valid(w.slime_records()){return Vec::new();}
        let mut keys:Vec<_>=w.slime_records().iter().filter(|r|r.ordinary).map(|r|(r.id,r.rng)).collect();
        if keys.is_empty(){continue;} keys.sort_unstable();
        dims.push((w.dimension,keys));
    }
    if dims.is_empty(){return base;}
    dims.sort_by_key(|(d,_)|d.id());
    if dims.len()>3||dims.windows(2).any(|w|w[0].0==w[1].0){return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.push(dims.len()as u8);
    for (dim,keys) in dims{
        base.push(dim.id());base.extend((keys.len()as u16).to_le_bytes());
        for(id,rng)in keys{base.extend(id.to_le_bytes());base.extend(rng.to_le_bytes());}
    }
    base.extend(((base.len()-start)as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")] if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<8+20+16||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if !(20..=MAX).contains(&n)||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?;
    if !(1..=3).contains(&count){return Err(err());}
    let mut rows=Vec::with_capacity(count as usize);let mut prev=None;
    for _ in 0..count{
        let dim=Dimension::from_id(r.u8()?).ok_or_else(err)?;
        if prev.is_some_and(|d|d>=dim.id()){return Err(err());}prev=Some(dim.id());
        let n=r.u16()? as usize;if !(1..=256).contains(&n){return Err(err());}
        let mut keys=Vec::with_capacity(n);let mut p=0;
        for _ in 0..n{
            let id=r.u64()?;let rng=r.u64()?;
            if id<=p||rng==0{return Err(err());}p=id;keys.push((id,rng));
        }
        rows.push((dim,keys));
    }
    if r.at!=r.data.len(){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    if g.world.slime_records().iter().any(|r|r.ordinary)||g.others.iter().any(|d|d.world.slime_records().iter().any(|r|r.ordinary)){return Err(err());}
    for(dim,keys)in rows{
        let w=if g.world.dimension==dim{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        let mut records=w.slime_records().to_vec();
        for (id,rng) in keys{
            let row=records.iter_mut().find(|r|r.id==id&&r.rng==rng&&r.kind==MobKind::Slime).ok_or_else(err)?;
            if row.ordinary{return Err(err());}row.ordinary=true;
        }
        if !w.set_slime_records(&records){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}

#[test]
fn slime_origin_exact_archive_known_and_legacy_split(){
    use crate::{mobs::Mob,math::Vec3,native_world_clock::Clock,slime_population::{EngineOccupation,Persistence}};
    let mut w=World::new(73);let n=World::new_dimension(73,Dimension::Infernal);
    let clock=Clock::fresh();w.native_clock=Some(clock);w.engine_occupation=EngineOccupation::new(clock);
    let p=Vec3::new(4.5,100.,5.5);
    let mut ordinary=Mob::new_slime(MobKind::Slime,p,333,4).unwrap();ordinary.positive_ordinary_spawn();
    let legacy=Mob::new_slime(MobKind::Slime,p+Vec3::new(5.,0.,0.),339,2).unwrap();
    assert_eq!(ordinary.native_census_persistence(),Persistence::No);
    assert_eq!(legacy.native_census_persistence(),Persistence::Unknown);
    let mut records=crate::slime::snapshot(&[ordinary,legacy]);records[0].ordinary=false;
    assert!(w.set_slime_records(&records));
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let make=|w:&World|game_to_bytes_dimensions(73,&n,None,&ex,&[(w,&ex)]);
    let prior=make(&w);assert_eq!(save_version_of(&prior),Some(occupation_profile::VERSION));
    records[0].ordinary=true;assert!(w.set_slime_records(&records));
    let bytes=make(&w);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();let ow=&g.others[0].world;
    assert_eq!(ow.dimension,Dimension::Overworld);assert_eq!(ow.slime_records(),records);assert_eq!(make(ow),bytes);
    assert!(ow.engine_occupation.as_ref().unwrap().known());assert_eq!(ow.native_clock,Some(clock));
    let mut restored=Vec::new();assert!(crate::slime::restore(&mut restored,ow.slime_records()));
    assert_eq!(restored[0].native_census_persistence(),Persistence::No);
    assert_eq!(restored[1].native_census_persistence(),Persistence::Unknown);
    restored[0].health=0.;let children=restored[0].split_slime(&[]);
    assert!((2..=4).contains(&children.len()));assert!(children.iter().all(|m|m.slime_origin_known()&&m.slime_size()==Some(2)));
    restored[1].health=0.;assert!(restored[1].split_slime(&[]).iter().all(|m|!m.slime_origin_known()));
    let ghost=Mob::dead_slime(MobKind::Slime,p,333,4,records[0].rng,true).unwrap();
    let mut ghost=ghost;assert!(ghost.split_slime(&[]).iter().all(Mob::slime_origin_known));
    let end=bytes.len()-4;let f=end-12;let start=f-20;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,prior);
    for(at,patch)in [(start,vec![0]),(start+1,vec![9]),(start+2,2u16.to_le_bytes().to_vec()),(start+4,999u64.to_le_bytes().to_vec()),(start+12,0u64.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+patch.len()].copy_from_slice(&patch);let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_SLIME_ORIGIN_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("SLIME_ORIGIN_ARCHIVE_OK native_restore=1 legacy_unknown=1 split=1 ghost=1 occ_preserved=1 exact_inner=1 corrupt=5");
}
