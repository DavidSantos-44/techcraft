//! OCB1: positive Ocelot lifecycle claims bound to exact OCA1 bodies.
//! No owner fields, no separate Mob spawn, no old-format reinterpretation.
use super::*;
use crate::{dimension::Dimension,ocelot_lifecycle::{self,Record}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"OCB1");
const FOOT:&[u8;4]=b"OCBF";
const LIMIT:usize=3*256*32+32;
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut groups=Vec::new();let mut ids=std::collections::HashSet::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        let rows=w.ocelot_lifecycles();if rows.is_empty(){continue;}
        if !ocelot_lifecycle::valid(rows)||rows.iter().any(|r|!ids.insert(r.id)||!w.ocelot_records().iter().any(|b|b.body.id==r.id)){return Vec::new();}
        groups.push((w.dimension.id(),rows));
    }
    if groups.is_empty(){return base;}
    if save_version_of(&base)!=Some(ocelot_profile::VERSION){return Vec::new();}
    groups.sort_unstable_by_key(|(d,_)|*d);if groups.windows(2).any(|a|a[0].0==a[1].0){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.push(groups.len()as u8);
    for(d,rows)in groups{base.push(d);base.extend((rows.len()as u16).to_le_bytes());let mut rows=rows.to_vec();rows.sort_unstable_by_key(|r|r.id);
        for r in rows{base.extend(r.id.to_le_bytes());base.extend(r.age.to_le_bytes());base.extend(r.forced_age.to_le_bytes());base.extend(r.love.to_le_bytes());
            if let Some(id)=r.cause{base.push(1);base.extend(id.to_le_bytes());}else{base.push(0);}
        }
    }
    let n=base.len()-start;if n>LIMIT{return Vec::new();}base.extend((n as u32).to_le_bytes());base.extend(ocelot_profile::VERSION.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")] if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>LIMIT||inner!=ocelot_profile::VERSION{return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?as usize;if !(1..=3).contains(&count){return Err(err());}
    let mut groups=Vec::new();let mut prior_dim=None;let mut ids=std::collections::HashSet::new();
    for _ in 0..count{
        let d=r.u8()?;let dim=Dimension::from_id(d).ok_or_else(err)?;
        if prior_dim.is_some_and(|p|p>=d){return Err(err());}prior_dim=Some(d);
        let len=r.u16()?as usize;if !(1..=256).contains(&len){return Err(err());}
        let mut rows=Vec::with_capacity(len);let mut prior_id=None;
        for _ in 0..len{
            let id=r.u64()?;if prior_id.is_some_and(|p|p>=id)||!ids.insert(id){return Err(err());}prior_id=Some(id);
            let age=r.u32()?as i32;let forced_age=r.u32()?as i32;let love=r.u16()?;
            let cause=match r.u8()?{0=>None,1=>Some(r.u64()?),_=>return Err(err())};
            rows.push(Record{id,age,forced_age,love,cause});
        }
        if !ocelot_lifecycle::valid(&rows){return Err(err());}
        groups.push((dim,rows));
    }
    if r.at!=n{return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut game=game_from_bytes(&base)?;
    for(dim,rows)in groups{
        let w=if game.world.dimension==dim{&mut game.world}else{&mut game.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        if !w.ocelot_lifecycles().is_empty()||!w.set_ocelot_lifecycles(&rows){return Err(err());}
    }
    game.versao=VERSION;Ok(game)
}
#[test]
fn ocelot_breed_profile_exact_oca_inner_and_actual_cold_lifecycle(){
    use crate::{math::Vec3,ocelot_breed::Lifecycle,ocelot_record,ocelot_contract::UseContext,item::{Inventory,ItemRegistry,ItemStack,ITEM_COD}};
    let mut w=World::new(935);let mut a=Mob::new_selected_ocelot(Vec3::new(5.,220.,5.),931001).unwrap();a.ocelot_trusting=true;
    let mut b=Mob::new_selected_ocelot(Vec3::new(7.,220.,5.),931003).unwrap();b.ocelot_reproduction=Lifecycle{age:-19440,forced_age:4560,love:0,cause:None,force_timer:40};
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,1));
    let _=a.ocelot_full_food_interact(&mut inv,&reg,UseContext{creative:false,temptation_running:Some(true),squared_distance:4.},91,|_|panic!("trusted"));
    assert!(a.ocelot_reproduction.in_love());let bodies=ocelot_record::snapshot(&[a,b]);let life=ocelot_lifecycle::snapshot(&[a,b]);
    assert!(!ocelot_record::can_snapshot(w.dimension,&[a,b]));assert!(ocelot_record::can_snapshot_lifecycle(w.dimension,&[a,b]));
    assert!(!w.set_ocelot_lifecycles(&life));assert!(w.set_ocelot_records(&bodies));let old=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&old),Some(ocelot_profile::VERSION));
    assert!(w.set_ocelot_lifecycles(&life));let bytes=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.world.ocelot_lifecycles(),&life);assert_eq!(g.world.ocelot_records(),&bodies);
    let mut actual=Vec::new();assert!(ocelot_record::restore(w.dimension,&mut actual,g.world.ocelot_records()));assert!(ocelot_lifecycle::restore(&mut actual,g.world.ocelot_lifecycles()));
    assert_eq!(ocelot_lifecycle::snapshot(&actual),life);assert_eq!(actual[1].ocelot_reproduction.force_timer,0);assert!(!ocelot_lifecycle::restore(&mut actual,&life));
    assert_eq!(game_to_bytes(&g.world,None,&HashMap::new()),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for (i,val)in [(start,0u8),(start+1,7),(start+22,3)]{
        let mut corrupt=bytes.clone();corrupt[i]=val;let crc=crc32(&corrupt[..end]).to_le_bytes();corrupt[end..].copy_from_slice(&crc);assert!(game_from_bytes(&corrupt).is_err());
    }
    assert!(w.set_ocelot_lifecycles(&[]));assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    if let Some(path)=std::env::var_os("TECHCRAFT_OCB_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("OCB_PROFILE_OK exact_oca=1 positive_love_age_cause=1 cold_native_body=1 timer_transient=1 malformed_refused=3 no_duplicate=1");
}
