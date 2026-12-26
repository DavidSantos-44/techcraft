//! NCI1 stores only the manual latch of existing positive native Creeper
//! bodies in NCR1. No duplicate body, no transient proximity progress,
//! no changed default saves, no old reader silently dropping ignition.
use super::*;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"NCI1");
const FOOT:&[u8;4]=b"NCIF";
const CAP:usize=3*crate::creeper_native_archive::CAP;
const ROW:usize=9;
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut rows=Vec::new();
    for(w,e)in std::iter::once((w,e)).chain(others.iter().copied()){
        if let Some(v)=&e.village{
            for m in v.mobs{
                if m.health<=0.{continue;}
                let Some(p)=m.native_creeper_fuse_state()else{return Vec::new();};
                if !p.ignited{continue;}
                if !crate::creeper_native_archive::confirmed(m)||!m.health.is_finite()
                    ||m.id==0||v.mobs.iter().filter(|o|o.id==m.id).count()!=1{return Vec::new();}
                rows.push((w.dimension.id(),m.id));
            }
        }
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable();if rows.len()>CAP||rows.windows(2).any(|r|r[0]==r[1])
        ||save_version_of(&base)!=Some(creeper_native_profile::VERSION){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.extend((rows.len()as u32).to_le_bytes());
    for(d,id)in rows{base.push(d);base.extend(id.to_le_bytes());}
    base.extend(((base.len()-start)as u32).to_le_bytes());base.extend(creeper_native_profile::VERSION.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")] if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>4+CAP*ROW||inner!=creeper_native_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;
    if count==0||count>CAP||n!=4+count*ROW{return Err(err());}
    let mut rows=Vec::with_capacity(count);let mut prior=None;
    for _ in 0..count{
        let d=r.u8()?;let id=r.u64()?;let key=(d,id);
        if id==0||Dimension::from_id(d).is_none()||prior.is_some_and(|p|p>=key){return Err(err());}prior=Some(key);rows.push(key);
    }
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    for(d,id)in rows{
        let dim=Dimension::from_id(d).ok_or_else(err)?;
        let mobs=if g.dimension==dim{&mut g.village_mobs}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.village_mobs};
        let m=mobs.iter_mut().find(|m|m.id==id).ok_or_else(err)?;
        if m.native_creeper_fuse_state().is_none_or(|s|s.ignited)||!m.ignite_native_creeper(){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}

#[test]
fn creeper_ignition_profile_only_latch_actual_native_and_cold(){
    use crate::{creeper_finalize,slime_spawn::SchedulerRandom,math::Vec3};
    let w=World::new(73);let n=World::new_dimension(73,Dimension::Infernal);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let state=crate::village::VillageState::default();
    let encode=|w:&World,n:&World,mobs:&[Mob],other:&[Mob]|{
        let ex=|mobs|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(73,w,None,&ex(mobs),&[(n,&ex(other))])
    };
    let mut a=Mob::new(MobKind::Creeper,Vec3::new(1.,95.,3.),811);
    let mut b=Mob::new(MobKind::Creeper,Vec3::new(3.,95.,4.),813);
    let mut old=Mob::new(MobKind::Creeper,Vec3::new(8.,95.,4.),815);old.creeper_charged=true;
    let mut rng=SchedulerRandom::direct_reference_seed(17);
    assert!(creeper_finalize::apply(&mut a,&mut rng)&&creeper_finalize::apply(&mut b,&mut rng));
    assert!(!a.ignite_native_creeper());assert!(!old.ignite_native_creeper());
    a.positive_ordinary_spawn();b.positive_ordinary_spawn();a.creeper_charged=true;
    let baseline=encode(&w,&n,&[old,a],&[b]);assert_eq!(save_version_of(&baseline),Some(creeper_native_profile::VERSION));
    assert!(a.ignite_native_creeper()&&b.ignite_native_creeper());for i in 1..=8{assert_eq!(a.native_creeper_fuse_probe(),i);}
    for i in 1..=4{assert_eq!(b.native_creeper_fuse_probe(),i);}
    let bytes=encode(&w,&n,&[old,a],&[b]);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let mut g=game_from_bytes(&bytes).unwrap();let o=&mut g.others[0];assert_eq!(g.village_mobs.len(),2);assert_eq!(o.village_mobs.len(),1);
    let owner=g.village_mobs.iter_mut().find(|m|m.id==a.id).unwrap();assert!(owner.native_creeper_fuse_state().unwrap().ignited);
    assert!(owner.creeper_charged);assert_eq!(owner.native_creeper_fuse_probe(),1);
    assert_eq!(o.village_mobs[0].id,b.id);assert!(o.village_mobs[0].native_creeper_fuse_state().unwrap().ignited);
    assert_eq!(o.village_mobs[0].native_creeper_fuse_probe(),1);
    assert_eq!(encode(&g.world,&o.world,&g.village_mobs,&o.village_mobs),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,baseline);
    for (pos,patch) in [(start+4,vec![7]),(start+5,0u64.to_le_bytes().to_vec()),(start+5,old.id.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[pos..pos+patch.len()].copy_from_slice(&patch);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_CREEPER_IGNITION_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("CREEPER_IGNITION_PROFILE_OK NCI1=1 NCR1=1 BRS1=1 dimensions=2 exact_inner=1 cold_latch=1 progress_reset=1 malformed=3");
}
