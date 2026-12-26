//! NWC1 native ordinary clock. No clock in legacy data means no wrapper.
use super::*;
use crate::{dimension::Dimension,native_world_clock::Clock};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"NWC1");
const FOOT:&[u8;4]=b"NWCF";
const LEN:usize=21;
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut found=None;
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        if let Some(clock)=w.native_clock{
            if w.dimension!=Dimension::Overworld||found.is_some(){return Vec::new();}
            if Clock::from_parts(clock.day_ticks(),clock.simulated_ticks(),clock.remainder(),clock.daylight()).is_err(){return Vec::new();}
            found=Some(clock);
        }
    }
    let Some(clock)=found else{return base;};
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);base.extend(clock.day_ticks().to_le_bytes());base.extend(clock.simulated_ticks().to_le_bytes());
    base.extend(clock.remainder().to_le_bytes());base.push(u8::from(clock.daylight()));
    base.extend((LEN as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|c|c.get())||bytes.len()<8+LEN+16||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n!=LEN||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    #[cfg(feature="qa-endermite-ordinary")]
    if inner==endermite_ordinary_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let day=r.u64()?;let ticks=r.u64()?;let rem=r.u32()?;
    let enabled=match r.u8()?{0=>false,1=>true,_=>return Err(err())};
    let clock=Clock::from_parts(day,ticks,rem,enabled).map_err(|_|err())?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut game=game_from_bytes(&base)?;
    if game.world.native_clock.is_some()||game.others.iter().any(|o|o.world.native_clock.is_some()){return Err(err());}
    let w=if game.world.dimension==Dimension::Overworld{&mut game.world}else{&mut game.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?.world};
    w.native_clock=Some(clock);game.versao=VERSION;Ok(game)
}
#[cfg(test)]
#[test]
fn native_world_clock_profile_exact_inner_and_inactive_overworld(){
    let seed=191;let mut overworld=World::new(seed);let nether=World::new_dimension(seed,Dimension::Infernal);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|o:&World|game_to_bytes_dimensions(seed,&nether,None,&ex,&[(o,&ex)]);
    let old=encode(&overworld);
    let clock=Clock::from_parts(96_000+8,24_077,321_234_567,false).unwrap();overworld.native_clock=Some(clock);
    let bytes=encode(&overworld);assert_eq!(save_version_of(&bytes),Some(VERSION));let g=game_from_bytes(&bytes).unwrap();
    assert!(g.world.native_clock.is_none());assert_eq!(g.others[0].world.native_clock,Some(clock));assert_eq!(encode(&g.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let start=f-LEN;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&inner.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for (at,v) in [(start+16, u32::MAX.to_le_bytes().to_vec()),(start+20,vec![2]),(f,22u32.to_le_bytes().to_vec()),(f+4,VERSION.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+v.len()].copy_from_slice(&v);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_CLOCK_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("NWC1_NATIVE_PROFILE_OK inactive_overworld=1 inner_exact=1 fractional_exact=1 crc_valid_malformed=4");
}

#[cfg(all(test,feature="qa-common-hopper-native"))]
#[test]
fn native_world_clock_hpc1_exact_coexistence(){
    use crate::{block::HOPPER,item::ITEM_BONE_MEAL,tech::TechState};
    let seed=191;let mut w=World::new(seed);let n=World::new_dimension(seed,Dimension::Infernal);
    let p=IVec3::new(5,149,8);w.set_block_quiet(p,HOPPER);
    let items=ItemRegistry::new();let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();assert!(node.claim_common_hopper(&items));
    let slots=[None,None,None,None,Some(ItemStack::new(&items,ITEM_BONE_MEAL,13))];
    assert!(node.replace_common_hopper_slots(slots,&items));node.hopper_cooldown=6;
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let empty=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|w:&World|game_to_bytes_dimensions(seed,&n,None,&empty,&[(w,&ex)]);
    let old=encode(&w);assert_eq!(save_version_of(&old),Some(u32::from_le_bytes(*b"HPC1")));
    let clock=Clock::from_parts(55801,801,1234,true).unwrap();w.native_clock=Some(clock);
    let bytes=encode(&w);assert_eq!(save_version_of(&bytes),Some(VERSION));let game=game_from_bytes(&bytes).unwrap();
    let other=&game.others[0];assert_eq!(other.world.native_clock,Some(clock));
    let node=&other.tech.kinetic.nodes[&p];assert_eq!(node.common_hopper_slots(),Some(slots));assert_eq!(node.hopper_cooldown,6);
    let end=bytes.len()-4;let f=end-12;let mut bare=bytes[..f-LEN].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    assert_eq!(encode(&other.world),bytes);
    println!("NWC1_HPC1_COEXISTENCE_OK exact_inner=1 slot5=13 cooldown=6 fractional=1");
}

#[cfg(all(test,feature="qa-hut-cat-native",feature="qa-common-hopper-oriented-app"))]
#[test]
fn native_world_clock_hct1_hpc1_mixed_and_reverse_refused(){
    use crate::{block::oriented_hopper,common_hopper::HopperFacing,hut_cat_native,mobs::{Mob,MobKind},math::Vec3,item::ITEM_SEEDS,tech::TechState};
    let seed=191;let mut w=World::new(seed);let p=IVec3::new(8,150,8);
    w.set_block_quiet(p,oriented_hopper(HopperFacing::East));
    let items=ItemRegistry::new();let mut tech=TechState::new();tech.ensure_kinetic(p);
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();assert!(node.claim_common_hopper(&items));
    let slots=[None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,13))];
    assert!(node.replace_common_hopper_slots(slots,&items));node.hopper_cooldown=6;
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|world:&World|game_to_bytes_dimensions(seed,world,None,&ex,&[]);
    let hpc=encode(&w);assert_eq!(save_version_of(&hpc),Some(u32::from_le_bytes(*b"HPC1")));
    let cats=hut_cat_native::snapshot(&[Mob::new(MobKind::Cat,Vec3::new(9.5,151.,8.5),73)]);assert!(w.set_hut_cat_records(&cats));
    let hct=encode(&w);assert_eq!(save_version_of(&hct),Some(hut_cat_profile::VERSION));
    let clock=Clock::from_parts(73_000,192,500_000_000,true).unwrap();w.native_clock=Some(clock);
    let mixed=encode(&w);let g=game_from_bytes(&mixed).unwrap();
    assert_eq!(g.world.native_clock,Some(clock));assert_eq!(g.world.hut_cat_records(),cats.as_slice());
    assert_eq!(g.tech.kinetic.nodes[&p].common_hopper_slots(),Some(slots));assert_eq!(g.tech.kinetic.nodes[&p].hopper_cooldown,6);
    let end=mixed.len()-4;let f=end-12;let mut bare=mixed[..f-LEN].to_vec();bare[4..8].copy_from_slice(&mixed[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,hct);
    assert_eq!(encode(&g.world),mixed);
    let wrong=hut_cat_profile::wrap(wrap(hpc,&w,&[]),&w,&[]);
    assert_eq!(save_version_of(&wrong),Some(hut_cat_profile::VERSION));assert!(game_from_bytes(&wrong).is_err());
    println!("NWC1_HCT1_HPC1_MIX_OK exact_inner=1 cat=1 slot5=13 cooldown=6 reversed_refused=1");
}
