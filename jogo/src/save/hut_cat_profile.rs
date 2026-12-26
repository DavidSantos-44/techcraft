//! HCT1: ordinary resident black cats, not signed arena cats.
//! Wraps the exact prior native bytes; empty set leaves them unchanged.
use super::*;
use crate::{alchemy::{EffectKind,EffectSet},dimension::Dimension,hut_cat_native::{self,Record},mobs::MobState};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"HCT1");
const FOOT:&[u8;4]=b"HCTF";
const CAP:usize=3*hut_cat_native::CAP;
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
    out.push(d);out.extend(r.id.to_le_bytes());out.extend(r.rng.to_le_bytes());out.push(state_id(r.state));
    if let Some(p)=r.home{out.push(1);for v in [p.x,p.y,p.z]{out.extend(v.to_le_bytes());}}else{out.push(0);}
    for f in r.floats{out.extend(f.to_le_bytes());}
    out.extend(r.effects.java_periodic_mask().to_le_bytes());out.push(r.effects.len()as u8);
    for e in r.effects.iter(){out.push(e.kind.id());out.push(e.amplifier);out.extend(e.remaining.to_le_bytes());out.extend(e.tick_accum.to_le_bytes());}
}
fn decode(r:&mut Reader<'_>)->Result<(u8,Record),SaveError>{
    let d=r.u8()?;let id=r.u64()?;let rng=r.u64()?;let state=state(r.u8()?)?;
    let home=match r.u8()?{0=>None,1=>Some(IVec3::new(r.i32()?,r.i32()?,r.i32()?)),_=>return Err(err())};
    let mut floats=[0.;18];for f in &mut floats{*f=r.f32()?;}
    let mask=r.u32()?;let n=r.u8()?;if n>17{return Err(err());}
    let mut effects=EffectSet::new();
    for _ in 0..n{
        let kind=EffectKind::from_id(r.u8()?).ok_or_else(err)?;let amp=r.u8()?;let dur=r.f32()?;let phase=r.f32()?;
        if kind.is_instant()||effects.has(kind)||!dur.is_finite()||dur<=0.||!phase.is_finite()||phase<0.{return Err(err());}
        effects.restore(kind,amp,dur,phase);
    }
    if !effects.restore_java_periodic_mask(mask){return Err(err());}
    Ok((d,Record{id,rng,home,state,effects,floats}))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut dims=[false;3];let mut rows=Vec::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        let d=w.dimension.id();if dims[d as usize]{return Vec::new();}dims[d as usize]=true;
        let local=w.hut_cat_records();if !hut_cat_native::valid(local){return Vec::new();}
        rows.extend(local.iter().map(|r|(d,r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.id));
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner)||rows.len()>CAP{return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.extend((rows.len()as u32).to_le_bytes());
    for(d,r)in rows{encode(d,r,&mut base);}
    let len=(base.len()-start)as u32;base.extend(len.to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>CAP*320+4||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    #[cfg(feature="qa-native-world-clock")]
    if inner==native_clock_profile::VERSION{return Err(err());}
    #[cfg(feature="qa-endermite-ordinary")]
    if inner==endermite_ordinary_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;
    if count==0||count>CAP{return Err(err());}
    let mut rows:[Vec<Record>;3]=std::array::from_fn(|_|Vec::new());
    let mut prior=None;
    for _ in 0..count{
        let(d,record)=decode(&mut r)?;
        let key=(d,record.id);if prior.is_some_and(|p|p>=key){return Err(err());}prior=Some(key);
        let side=rows.get_mut(d as usize).ok_or_else(err)?;side.push(record);
    }
    if r.at!=n||rows.iter().any(|v|!hut_cat_native::valid(v)){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut game=game_from_bytes(&base)?;
    if !game.world.hut_cat_records().is_empty()||game.others.iter().any(|o|!o.world.hut_cat_records().is_empty()){return Err(err());}
    for(d,record)in rows.into_iter().enumerate(){
        if record.is_empty(){continue;}
        let dim=Dimension::from_id(d as u8).ok_or_else(err)?;
        let w=if game.world.dimension==dim{&mut game.world}else{&mut game.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        if !w.set_hut_cat_records(&record){return Err(err());}
    }
    game.versao=VERSION;Ok(game)
}

#[cfg(test)]
#[test]
fn hut_cat_profile_native_two_dimensions_and_crc_guard(){
    use crate::{math::Vec3,mobs::{Mob,MobKind}};
    let mut world=World::new(191);let mut other=World::new_dimension(191,Dimension::Infernal);
    let f=HashMap::new();let c=HashMap::new();let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|w:&World,o:&World|game_to_bytes_dimensions(191,w,None,&ex,&[(o,&ex)]);
    let prior=encode(&world,&other);
    let mut cat=Mob::new(MobKind::Cat,Vec3::new(955.5,132.,-573.5),73);
    cat.home_center=Some(IVec3::new(955,128,-573));cat.state=MobState::Wander;
    let mut second=Mob::new(MobKind::Cat,Vec3::new(4.5,80.,6.5),404);second.health=6.;
    let a=hut_cat_native::snapshot(&[cat]);let b=hut_cat_native::snapshot(&[second]);
    assert!(world.set_hut_cat_records(&a));assert!(other.set_hut_cat_records(&b));
    let bytes=encode(&world,&other);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let loaded=game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.hut_cat_records(),&a);
    assert_eq!(loaded.others[0].world.hut_cat_records(),&b);
    assert_eq!(encode(&loaded.world,&loaded.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&inner.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());assert_eq!(prior,bare);
    for(offset,v)in [(start,0),(start+4,7),(start+4+1+16,255),(start+4+1+16+1,2)]{
        let mut bad=bytes.clone();bad[offset]=v;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"offset={offset}");
    }
    let mut tamper=bytes.clone();tamper[start+4+1..start+4+9].fill(0);let crc=crc32(&tamper[..end]).to_le_bytes();tamper[end..].copy_from_slice(&crc);assert!(game_from_bytes(&tamper).is_err());
    if let Some(path)=std::env::var_os("TECHCRAFT_HUT_CAT_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("HCT1_NATIVE_PROFILE_OK dimensions=2 native_inner_exact=1 reencode_exact=1 malformed_crc_valid=5");
}

#[cfg(all(test,feature="qa-common-hopper-oriented-app"))]
#[test]
fn hut_cat_profile_wraps_native_hpc1_without_losing_items(){
    use crate::{math::Vec3,mobs::{Mob,MobKind},common_hopper::HopperFacing,item::{ItemStack,ITEM_SEEDS},block::oriented_hopper};
    let seed=191;let mut w=World::new(seed);let p=IVec3::new(8,150,8);
    w.set_block_quiet(p,oriented_hopper(HopperFacing::East));
    let items=ItemRegistry::new();let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();assert!(node.claim_common_hopper(&items));
    let mut slots=[None;5];slots[4]=Some(ItemStack::new(&items,ITEM_SEEDS,13));
    assert!(node.replace_common_hopper_slots(slots,&items));node.hopper_cooldown=6;
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let prior=game_to_bytes_dimensions(seed,&w,None,&ex,&[]);assert_eq!(save_version_of(&prior),Some(u32::from_le_bytes(*b"HPC1")));
    let rows=hut_cat_native::snapshot(&[Mob::new(MobKind::Cat,Vec3::new(9.5,151.,8.5),73)]);assert!(w.set_hut_cat_records(&rows));
    let bytes=game_to_bytes_dimensions(seed,&w,None,&ex,&[]);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();
    assert_eq!(g.world.hut_cat_records(),&rows);assert_eq!(g.world.get_block(p),oriented_hopper(HopperFacing::East));
    assert_eq!(g.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));assert_eq!(g.tech.kinetic.nodes[&p].hopper_cooldown,6);
    let end=bytes.len()-4;let footer=end-12;let n=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-n;let mut inner=bytes[..start].to_vec();inner[4..8].copy_from_slice(b"HPC1");inner.extend(crc32(&inner).to_le_bytes());
    assert_eq!(inner,prior);
    println!("HCT1_HPC1_NATIVE_MIXED_OK slot5=13 cooldown6 inner_byte_exact=1");
}
