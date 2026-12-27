//! STA1 selected trap-arrow metadata on actual ordered V78 projectiles.
//! Source weapon levels and sub-tick phase remain owned by the fired arrow,
//! not by the current shooter, even if the native rider died.
use super::*;
use crate::{endgame::{Projectile,ProjectileOrigin},horse::skeleton_arrow::TrapArrow};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"STA1");
const FOOT:&[u8;4]=b"STAF";
const BYTES:usize=4+8+8+4+3+36;
const MAX_ROWS:usize=1024;
fn err()->SaveError{SaveError::CorruptChunk}
fn witness(p:&Projectile)->[u32;9]{[p.pos.x,p.pos.y,p.pos.z,p.vel.x,p.vel.y,p.vel.z,p.damage,p.age,p.lifetime].map(f32::to_bits)}
fn owner(p:&Projectile)->Option<u64>{match p.origin{ProjectileOrigin::Mob{kind:MobKind::Skeleton,id}=>Some(id),_=>None}}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut rows=Vec::new();
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let Some(s)=e.endgame else{continue};
        for (i,p) in s.projectiles.iter().enumerate(){if let Some(meta)=p.trap_arrow{
            if w.dimension!=Dimension::Overworld||i>=MAX_ROWS||!meta.fits(p)||p.age>=p.lifetime{return Vec::new()}
            rows.push((i as u32,*p,meta));
        }}
    }
    if rows.is_empty(){return base}
    if rows.len()>MAX_ROWS||rows.windows(2).any(|r|r[0].0>=r[1].0){return Vec::new()}
    let Some(inner)=save_version_of(&base).filter(|v|*v!=VERSION&&supported_disk_version(*v))else{return Vec::new()};
    let mut payload=Vec::with_capacity(4+rows.len()*BYTES);payload.extend((rows.len()as u32).to_le_bytes());
    for(i,p,m)in rows{
        payload.extend(i.to_le_bytes());payload.extend(owner(&p).unwrap().to_le_bytes());payload.extend(m.base.to_bits().to_le_bytes());
        payload.extend(m.phase.to_le_bytes());payload.extend([m.power,m.punch,u8::from(m.flame)]);
        for v in witness(&p){payload.extend(v.to_le_bytes());}
    }
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>4+MAX_ROWS*BYTES||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;
    if count==0||count>MAX_ROWS||n!=4+count*BYTES{return Err(err())}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    let state=if g.dimension==Dimension::Overworld{&mut g.endgame}else{&mut g.others.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or_else(err)?.endgame};
    let mut prev=None;
    for _ in 0..count{
        let index=r.u32()?as usize;if index>=MAX_ROWS||prev.is_some_and(|p|p>=index){return Err(err())}prev=Some(index);
        let id=r.u64()?;let base=f64::from_bits(r.u64()?);let phase=r.u32()?;let power=r.u8()?;let punch=r.u8()?;let flame=match r.u8()?{0=>false,1=>true,_=>return Err(err())};
        let mut w=[0u32;9];for v in &mut w{*v=r.u32()?;}
        let meta=TrapArrow{base,power,punch,flame,phase};let p=state.projectiles.get_mut(index).ok_or_else(err)?;
        if p.trap_arrow.is_some()||owner(p)!=Some(id)||w!=witness(p)||!meta.fits(p)||p.age>=p.lifetime{return Err(err())}
        p.trap_arrow=Some(meta);
    }
    if r.at!=n{return Err(err())}g.versao=VERSION;Ok(g)
}
#[test]
fn skeleton_trap_arrow_profile_actual_native_flight_phase_and_owner(){
    use crate::{endgame::{Projectile,ProjectileKind},horse::{skeleton_arrow,skeleton_equipment::{Levels,Gear,Kind}},math::Vec3};
    let w=World::new(11);let mut b=[0u8;11];b[Kind::Power as usize]=3;b[Kind::Punch as usize]=2;b[Kind::Flame as usize]=1;
    let levels=Levels::from_bytes(Gear::Bow,b).unwrap();let from=Vec3::new(8.5,230.,8.5);let mut p=skeleton_arrow::native_shot(81,from,from+Vec3::new(6.,0.,0.),1.8,1.,2,levels,||0.5).unwrap();
    p.trap_arrow.as_mut().unwrap().phase=400_000_000;
    let mut state=EndgameState::default();state.projectiles.push(Projectile::skeleton_arrow(from,from+Vec3::new(3.,0.,0.)));state.projectiles.push(p);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let encode=|state:&EndgameState|{let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(state),structures:None,brewing:None,wither:None,beacons:None};game_to_bytes_dimensions(11,&w,None,&ex,&[])};
    let bytes=encode(&state);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.endgame.projectiles,state.projectiles);
    assert_eq!(encode(&g.endgame),bytes);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());
    let mut old=state.clone();old.projectiles[1].trap_arrow=None;assert_eq!(bare,encode(&old));
    for(at,val)in [(start+4,0),(start+4+4,0),(start+4+24,6),(start+4+26,2),(start+4+27,255)]{
        let mut bad=bytes.clone();bad[at]=val;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"malformed STA offset {at}");
    }
    let mut bad=state;bad.projectiles[1].kind=ProjectileKind::PlayerArrow;assert!(encode(&bad).is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_STA_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("SKELETON_TRAP_ARROW_PROFILE_OK STA1=1 native_flight=1 phase=1 owner_frozen=1 legacy_inner_exact=1 malformed=5");
}
