//! STG1: canonical actual skeletal rider equipment ownership on top of
//! a positively decoded STQ1 native body archive. No (unsupported)
//! enchants inserted into the legacy ItemStack EnchantSet.
use super::*;
use crate::horse::skeleton_equipment as gear;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"STG1");
const FOOT:&[u8;4]=b"STGF";
const MAX:usize=6+35*256;
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut chosen=None;
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let rows=w.skeleton_gear_archive();let mobs=e.village.as_ref().map_or(&[][..],|s|s.mobs);
        if mobs.iter().any(|m|m.trap_rider||m.trap_equipment.is_some())
            &&gear::gear_records(mobs,&crate::item::ItemRegistry::new()).as_deref()!=Some(rows){return Vec::new()}
        if rows.is_empty(){continue}
        if chosen.is_some()||w.dimension!=Dimension::Overworld||!gear::gear_bound_to_riders(w.skeleton_trap_archive(),rows){return Vec::new()}
        chosen=Some(rows);
    }
    let Some(rows)=chosen else{return base};
    if save_version_of(&base)!=Some(skeleton_trap_profile::VERSION){return Vec::new()}
    let Some(payload)=gear::encode_gear_records(rows)else{return Vec::new()};
    if payload.len()>MAX{return Vec::new()}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());
    base.extend(skeleton_trap_profile::VERSION.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}
    base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    if n>MAX||u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap())!=skeleton_trap_profile::VERSION{return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let rows=gear::decode_gear_records(&bytes[start..f]).filter(|r|!r.is_empty()).ok_or_else(err)?;
    let mut inner=bytes[..start].to_vec();inner[4..8].copy_from_slice(&skeleton_trap_profile::VERSION.to_le_bytes());inner.extend(crc32(&inner).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&inner)?;
    let w=if g.world.dimension==Dimension::Overworld{&mut g.world}
        else{&mut g.others.iter_mut().find(|o|o.world.dimension==Dimension::Overworld).ok_or_else(err)?.world};
    if !w.skeleton_gear_archive().is_empty()||!gear::gear_bound_to_riders(w.skeleton_trap_archive(),&rows)
        ||!w.set_skeleton_gear_archive(&rows){return Err(err())}
    g.versao=VERSION;Ok(g)
}
#[test]
fn skeleton_trap_gear_profile_actual_owner_body_and_worn_helmet_cold(){
    use crate::{horse::{HorseFleet,TrapTick},horse_breeding::{Record,Life,Phenotype,Attributes},
        item::ItemRegistry,math::{Vec3,IVec3},slime_spawn::SchedulerRandom};
    let reg=ItemRegistry::new();let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
    for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
    let mut fleet=HorseFleet::new(11);
    let r=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
    let mut armed=fleet.arm_selected_skeleton_trap(81,p,r,0).unwrap();let mut mobs=Vec::new();let mut receipt=None;
    assert_eq!(armed.complete(1,true,true,||{receipt=fleet.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5);receipt.is_some()}),TrapTick::Triggered);
    let mut r=SchedulerRandom::direct_reference_seed(73);
    let body=fleet.skeleton_trap_archive(&[armed],&mobs,&reg).unwrap();let equines=fleet.equine_archive(&reg).unwrap();
    assert!(w.replace_skeleton_trap_archives(fleet.records(),fleet.native_archive(),&equines,body.clone(),&reg));
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let state=crate::village::VillageState::default();
    let encode=|w:&World,mobs:&[Mob]|{let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};game_to_bytes_dimensions(11,w,None,&ex,&[])};
    let old=encode(&w,&mobs);assert_eq!(save_version_of(&old),Some(skeleton_trap_profile::VERSION));
    assert!(gear::equip_native_trap_riders(&receipt.unwrap(),&mut mobs,&reg,4.,[gear::Gear::Bow,gear::Gear::IronHelmet],&mut r));
    struct One;impl crate::slime_spawn::NaturalDraws for One{fn bounded(&mut self,n:u32)->Option<u32>{assert_eq!(n,2);Some(1)}fn unit(&mut self)->Option<f32>{None}}
    assert_eq!(mobs[0].selected_trap_helmet_tick(true,&mut One),Some(gear::HelmetTick::Protected));
    assert!(fleet.skeleton_trap_archive(&[armed],&mobs,&reg).is_none());
    let (new_body,rows)=fleet.skeleton_trap_and_gear_archive(&[armed],&mobs,&reg).unwrap();assert_eq!(new_body,body);
    assert_eq!(rows.len(),4);
    assert!(!w.set_skeleton_gear_archive(&rows[1..]));
    // Actual live native gear must never serialize into an STQ1-only
    // world carrier, even if a caller bypasses the combined snapshot.

    assert!(encode(&w,&mobs).is_empty());
    assert!(w.replace_skeleton_trap_and_gear_archives(fleet.records(),fleet.native_archive(),&equines,new_body.clone(),&rows,&reg));
    let bytes=encode(&w,&mobs);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.world.skeleton_gear_archive(),&rows);assert_eq!(g.world.skeleton_trap_archive(),&body);
    let mut cold=HorseFleet::new(11);assert!(cold.restore(g.world.horse_records()));assert!(cold.restore_native(g.world.horse_life_archive().cloned()));assert!(cold.restore_equine_archive(g.world.equine_archive(),&reg));
    let mut bodies=Vec::new();let clocks=cold.restore_skeleton_trap_archive(&mut bodies,&body,&reg).unwrap();
    assert!(gear::restore_gear_records(&mut bodies,g.world.skeleton_gear_archive(),&reg));
    assert_eq!(cold.skeleton_trap_and_gear_archive(&clocks,&bodies,&reg),Some((body.clone(),rows.clone())));
    assert_eq!(bodies[0].trap_equipment.as_ref().unwrap().helmet().unwrap().0.durability,Some(164));
    assert_eq!(encode(&g.world,&bodies),bytes);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());
    // Identical native bodies and extras give exactly the previous STQ1 bytes.
    assert_eq!(bare,old);
    for(at,val)in [(start+4,0),(start+6,0),(start+6+10,1),(start+6+21,2),(foot+4,0)]{
        let mut bad=bytes.clone();bad[at]=val;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&bad).is_err(),"malformed STG offset {at}");
    }
    let mut g=g;assert!(!g.world.replace_skeleton_trap_and_gear_archives(cold.records(),cold.native_archive(),&equines,body.clone(),&rows[..3],&reg));
    assert_eq!(g.world.skeleton_gear_archive(),rows.as_slice());
    if let Some(path)=std::env::var_os("TECHCRAFT_STG_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("SKELETON_TRAP_GEAR_PROFILE_OK STG1=1 exact_STQ1_inner=1 four_native_owners=1 worn_helmet=1 actual_cold=1 live_mismatch_refused=1 malformed=5 atomic=1");
}
