//! SPB1 selected player bow flight: weapon effects and exact ammunition
//! belong to the actual arrow (not current inventory). V78 remains the
//! byte-identical legacy inner; no misuse of dispenser-only PAC1.
use super::*;
use crate::{endgame::Projectile,horse::player_gear_arrow::PlayerGearArrow,item::{ItemRegistry,ItemStack}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"SPB1");
const FOOT:&[u8;4]=b"SPBF";
const MAX:usize=1024;const MAX_PAYLOAD:usize=MAX*340+4;
fn err()->SaveError{SaveError::CorruptChunk}
fn witness(p:&Projectile)->[u32;9]{[p.pos.x,p.pos.y,p.pos.z,p.vel.x,p.vel.y,p.vel.z,p.damage,p.age,p.lifetime].map(f32::to_bits)}
fn canon(s:ItemStack)->Vec<u8>{let mut b=Vec::new();write_slot(&mut b,Some(s));b}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut rows=Vec::new();let items=ItemRegistry::new();
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let Some(s)=e.endgame else{continue};
        for(i,p)in s.projectiles.iter().enumerate(){if let Some(meta)=p.player_gear_arrow{
            if w.seed!=956||w.dimension!=Dimension::Overworld||i>=MAX||!meta.fits(p)||p.age>=p.lifetime||!crate::item::persistable_stack(meta.ammo,&items){return Vec::new()}
            rows.push((i as u32,*p,meta));
        }}
    }
    if rows.is_empty(){return base}
    if rows.len()>MAX||rows.windows(2).any(|r|r[0].0>=r[1].0){return Vec::new()}
    let Some(inner)=save_version_of(&base).filter(|v|*v!=VERSION&&supported_disk_version(*v))else{return Vec::new()};
    let mut payload=Vec::new();payload.extend((rows.len()as u32).to_le_bytes());
    for(i,p,m)in rows{payload.extend(i.to_le_bytes());payload.extend([m.power,m.punch,u8::from(m.critical)|u8::from(m.intangible)<<1]);
        payload.extend(m.fire_ticks.to_le_bytes());payload.extend(m.phase.to_le_bytes());payload.extend(m.rng.to_le_bytes());
        for n in witness(&p){payload.extend(n.to_le_bytes());}
        let ammo=canon(m.ammo);payload.extend((ammo.len()as u16).to_le_bytes());payload.extend(ammo);}
    if payload.len()>MAX_PAYLOAD{return Vec::new()}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX_PAYLOAD||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    if g.base_seed!=956||g.dimension!=Dimension::Overworld||g.world.seed!=956||g.player.is_none(){return Err(err())}
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;if count==0||count>MAX{return Err(err())}
    let items=ItemRegistry::new();let mut prev=None;
    for _ in 0..count{
        let i=r.u32()? as usize;if i>=MAX||prev.is_some_and(|v|v>=i){return Err(err())}prev=Some(i);
        let power=r.u8()?;let punch=r.u8()?;let flags=r.u8()?;if flags>3{return Err(err())}
        let fire_ticks=r.u16()?;let phase=r.u32()?;let rng=r.u64()?;
        let mut w=[0;9];for v in &mut w{*v=r.u32()?;}
        let len=r.u16()?as usize;if !(10..=265).contains(&len){return Err(err())}
        let b=r.take(len)?;let mut sr=Reader{data:b,at:0};let ammo=sr.slot(5)?.ok_or_else(err)?;
        if sr.at!=len||canon(ammo)!=b||!crate::item::persistable_stack(ammo,&items){return Err(err())}
        let meta=PlayerGearArrow{power,punch,fire_ticks,critical:flags&1!=0,intangible:flags&2!=0,phase,rng,ammo};
        let p=g.endgame.projectiles.get_mut(i).ok_or_else(err)?;
        if p.player_gear_arrow.is_some()||w!=witness(p)||!meta.fits(p)||p.age>=p.lifetime{return Err(err())}
        p.player_gear_arrow=Some(meta);
    }
    if r.at!=n{return Err(err())}g.versao=VERSION;Ok(g)
}
#[test]
fn skeleton_trap_player_gear_arrow_profile_exact_ammo_and_flight(){
    use crate::{horse::{player_gear_arrow::shot,skeleton_equipment::{Gear,Kind,Levels}},math::Vec3,item::{ItemName,ITEM_ARROW}};
    let items=ItemRegistry::new();let mut l=[0;11];l[Kind::Power as usize]=5;l[Kind::Flame as usize]=1;l[Kind::Punch as usize]=2;
    let levels=Levels::from_bytes(Gear::Bow,l).unwrap();let p=Vec3::new(8.5,220.,8.5);let w=World::new(956);
    let mut arrow=shot(p,Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,levels,ItemStack{name:ItemName::new("Flecha QA"),..ItemStack::new(&items,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,1)},false,777,||0.5).unwrap();
    arrow.player_gear_arrow.as_mut().unwrap().phase=720_000_000;arrow.player_gear_arrow.as_mut().unwrap().fire_ticks=1931;
    let mut ordinary=shot(p,Vec3::new(0.,0.,1.),Vec3::ZERO,true,9,levels,ItemStack::new(&items,ITEM_ARROW,1),false,778,||0.5).unwrap();
    ordinary.player_gear_arrow=None;
    let mut state=EndgameState::default();state.projectiles=vec![ordinary,arrow];
    let player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let encode=|state:&EndgameState|{let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(state),structures:None,brewing:None,wither:None,beacons:None};game_to_bytes_dimensions(956,&w,Some(&player),&ex,&[])};
    let bytes=encode(&state);assert_eq!(save_version_of(&bytes),Some(VERSION));let restored=game_from_bytes(&bytes).unwrap();assert_eq!(restored.endgame.projectiles,state.projectiles);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());
    let mut legacy=state.clone();legacy.projectiles[1].player_gear_arrow=None;assert_eq!(bare,encode(&legacy));
    for(at,val)in[(start+4,0),(start+8,9),(start+10,7),(start+12,255)]{
        let mut bad=bytes.clone();bad[at]=val;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"malformed offset {at}");
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_SPB_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("SKELETON_TRAP_PLAYER_GEAR_PROFILE_OK SPB1=1 ammo_exact=1 phase=1 frozen_weapon=1 legacy_inner_exact=1 malformed=4");
}
