//! PSH1 is a player-level positive envelope. It never projects
//! shoulder-owned parrots into any dimension's resident Mob records.
use super::*;
use crate::parrot_shoulders::Shoulders;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"PSH1");
const FOOT:&[u8;4]=b"PSHF";
const LIMIT:usize=1024;
fn err()->SaveError{SaveError::CorruptChunk}
fn ids(s:&Shoulders)->std::collections::HashSet<u64>{s.slots.iter().flatten().map(|r|r.body.id).collect()}
fn disjoint(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>)->bool{
    !parrot_profile::collision(w,mobs,ids)&&!w.parrot_records().iter().any(|r|ids.contains(&r.body.id))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let Some(p)=player else{return base;};let s=&p.parrot_shoulders;
    if s.slots.iter().all(Option::is_none){return base;}
    let Some(payload)=s.encode()else{return Vec::new();};if payload.len()>LIMIT{return Vec::new();}
    let ids=ids(s);
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        if !disjoint(w,e.village.as_ref().map(|v|v.mobs).unwrap_or(&[]),&ids){return Vec::new();}
    }
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<33||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>LIMIT||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let s=Shoulders::decode(&bytes[start..f]).ok_or_else(err)?;if s.slots.iter().all(Option::is_none){return Err(err());}
    let ids=ids(&s);let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if !disjoint(&g.world,&g.village_mobs,&ids)||g.others.iter().any(|d|!disjoint(&d.world,&d.village_mobs,&ids)){return Err(err());}
    let p=g.player.as_mut().ok_or_else(err)?;if p.parrot_shoulders.slots.iter().any(Option::is_some){return Err(err());}
    p.parrot_shoulders=s;g.versao=VERSION;Ok(g)
}
#[cfg(test)]
#[test]
fn parrot_shoulder_profile_player_level_two_dimensions_and_exact_inner(){
    use crate::{math::Vec3,mobs::Mob,dimension::Dimension,parrot_archive,alchemy::EffectKind};
    let seed=210;let mut w=World::new(seed);let mut n=World::new_dimension(seed,Dimension::Infernal);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut p=PlayerSave::new(Vec3::new(0.,140.,0.),0.,0.,Vec3::new(0.,140.,0.),SurvivalState::new());
    let mk=|id,v|{let mut m=Mob::new_selected_parrot(Vec3::new(2.,140.,13.),id,|_|Some(v)).unwrap();
        m.parrot_tamed=true;m.parrot_ride_ticks=101;m.effects.apply_java_periodic(EffectKind::Regeneration,0,120);
        parrot_archive::snapshot(&[m])[0]};
    let a=mk(21,3);let b=mk(23,2);let body=mk(25,1);assert!(w.set_parrot_records(&[body]));
    let enc=|world:&World,nether:&World,p:&PlayerSave|game_to_bytes_dimensions(seed,nether,Some(p),&ex,&[(world,&ex)]);
    let old=enc(&w,&n,&p);assert_eq!(save_version_of(&old),Some(parrot_profile::VERSION));
    p.parrot_shoulders=Shoulders{slots:[Some(a),Some(b)],mounted_at:99};
    let bytes=enc(&w,&n,&p);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let got=game_from_bytes(&bytes).unwrap();let pp=got.player.as_ref().unwrap();
    assert_eq!(pp.parrot_shoulders.slots,p.parrot_shoulders.slots);assert_eq!(pp.parrot_shoulders.mounted_at,0);
    assert_eq!(got.others[0].world.parrot_records(),&[body]);assert!(got.world.parrot_records().is_empty());
    assert_eq!(enc(&got.others[0].world,&got.world,pp),bytes);
    let end=bytes.len()-4;let f=end-12;let len=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-len;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    p.parrot_shoulders.slots[0]=Some(body);assert!(enc(&w,&n,&p).is_empty());
    p.parrot_shoulders.slots[0]=Some(a);assert!(n.set_parrot_records(&[b]));assert!(enc(&w,&n,&p).is_empty());
    let mut bad=bytes.clone();bad[start+4]=4;let payload_end=f-4;
    let crc=crc32(&bad[start..payload_end]).to_le_bytes();bad[payload_end..f].copy_from_slice(&crc);
    let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    println!("PARROT_SHOULDER_PROFILE_OK player_level=1 full_slots=2 native_world_body=1 dimension_independent=1 exact_inner=1 reencode=1 duplicate_refused=2 malformed_crc_valid=1");
}
