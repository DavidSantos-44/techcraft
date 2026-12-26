//! PRA1: positive native parrot bodies across dimensions, outermost.
//! Empty extension preserves exact prior bytes. Shoulder player storage
//! is a distinct future envelope; no ordinary App activation here.
use super::*;
use crate::{dimension::Dimension,parrot_archive::{self,Record},parrot_contract::Variant};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"PRA1");
const FOOT:&[u8;4]=b"PRAF";
const CAP:usize=3*parrot_archive::CAP;
const LIMIT:usize=CAP*400+4;
fn err()->SaveError{SaveError::CorruptChunk}
fn encode(d:u8,r:&Record,out:&mut Vec<u8>){
    out.push(d);out.push(r.variant as u8);out.push(u8::from(r.tamed)|(u8::from(r.sitting)<<1));
    out.extend(r.ride_ticks.to_le_bytes());crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
}
fn decode(r:&mut Reader<'_>)->Result<(u8,Record),SaveError>{
    let dim=r.u8()?;let variant=Variant::decode(r.u8()?).ok_or_else(err)?;let flags=r.u8()?;
    if flags&!3!=0{return Err(err());}let ride_ticks=r.u16()?;
    let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};
    let rows=body.records_for(6.)?;if rows.len()!=1{return Err(err());}r.at+=body.at;
    Ok((dim,Record{body:rows[0],variant,tamed:flags&1!=0,sitting:flags&2!=0,ride_ticks}))
}
pub(super) fn collision(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>)->bool{
    if mobs.iter().any(|m|ids.contains(&m.id))||w.farm_records().iter().any(|m|ids.contains(&m.id))
        ||w.squid_records().iter().any(|m|ids.contains(&m.id))||w.wolf_records().iter().any(|m|ids.contains(&m.id))
        ||w.armadillo_records().iter().any(|m|ids.contains(&m.id))||w.witch_records().iter().any(|m|ids.contains(&m.id))
        ||w.slime_records().iter().any(|m|ids.contains(&m.id))||w.husk_records().iter().any(|m|ids.contains(&m.id))
        ||w.cave_spider_records().iter().any(|m|ids.contains(&m.id))||w.stray_records().iter().any(|m|ids.contains(&m.body.id))
        {return true;}
    // Horse/fish carriers use separate u32 identity namespaces; do not
    // reject identical numeric values in the distinct Mob id domain.
    #[cfg(feature="qa-hut-cat-native")]
    if w.hut_cat_records().iter().any(|m|ids.contains(&m.id)){return true;}
    #[cfg(feature="qa-endermite-ordinary")]
    if w.ordinary_endermite_records().iter().any(|m|ids.contains(&m.body.id)){return true;}
    false
}
// The live App passes all mobs as VillageSave input even though the
// village encoder stores only its own kinds. Admit precisely the same
// native parrot already projected into this dimension; reject duplicates
// or a body from another dimension or with mismatched state.
fn collision_live(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>)->bool{
    if collision(w,&[],ids){return true;}
    for m in mobs.iter().filter(|m|ids.contains(&m.id)){
        if m.kind!=MobKind::Parrot||mobs.iter().filter(|x|x.id==m.id).count()!=1
            ||!parrot_archive::can_snapshot(w.dimension,std::slice::from_ref(m)){return true;}
        let row=parrot_archive::snapshot(std::slice::from_ref(m));
        if row.len()!=1||!w.parrot_records().iter().any(|r|*r==row[0]){return true;}
    }
    false
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut seen=[false;3];let mut rows=Vec::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        let d=w.dimension.id();if seen[d as usize]{return Vec::new();}seen[d as usize]=true;
        let v=w.parrot_records();if !parrot_archive::valid(w.dimension,v){return Vec::new();}
        rows.extend(v.iter().map(|r|(d,r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.body.id));
    let mut ids=std::collections::HashSet::new();if rows.iter().any(|(_,r)|!ids.insert(r.body.id)){return Vec::new();}
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let mobs=e.village.as_ref().map(|v|v.mobs).unwrap_or(&[]);
        if collision_live(w,mobs,&ids){return Vec::new();}
    }
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner)||rows.len()>CAP{return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.extend((rows.len()as u32).to_le_bytes());
    for(d,r)in rows{encode(d,r,&mut base);}
    let n=base.len()-start;if n>LIMIT{return Vec::new();}
    base.extend((n as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    #[cfg(feature="qa-common-hopper-oriented-block")]
    if common_hopper_profile::decoding_inner(){return Err(err());}
    if READING.with(|v|v.get())||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>LIMIT||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;if count==0||count>CAP{return Err(err());}
    let mut rows:[Vec<Record>;3]=std::array::from_fn(|_|Vec::new());
    let mut prior=None;let mut ids=std::collections::HashSet::new();
    for _ in 0..count{
        let(d,record)=decode(&mut r)?;let key=(d,record.body.id);
        if prior.is_some_and(|p|p>=key)||!ids.insert(record.body.id){return Err(err());}prior=Some(key);
        rows.get_mut(d as usize).ok_or_else(err)?.push(record);
    }
    if r.at!=n{return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if !g.world.parrot_records().is_empty()||g.others.iter().any(|o|!o.world.parrot_records().is_empty()){return Err(err());}
    if collision(&g.world,&g.village_mobs,&ids)||g.others.iter().any(|o|collision(&o.world,&o.village_mobs,&ids)){return Err(err());}
    for(d,rs)in rows.into_iter().enumerate(){
        if rs.is_empty(){continue;}let dim=Dimension::from_id(d as u8).ok_or_else(err)?;
        let w=if g.world.dimension==dim{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        if !w.set_parrot_records(&rs){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn parrot_archive_profile_exact_inner_two_dimensions_and_old_witness(){
    use crate::{math::Vec3,mobs::{Mob,MobKind},alchemy::EffectKind};
    let mut ow=World::new(199);let mut nether=World::new_dimension(199,Dimension::Infernal);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode_world=|w:&World,o:&World|game_to_bytes_dimensions(199,w,None,&ex,&[(o,&ex)]);
    // Positive old native wrapper, if the exact mixed feature is on.
    #[cfg(feature="qa-endermite-ordinary")]
    {let e=Mob::new(MobKind::Endermite,Vec3::new(0.,130.,0.),901);assert!(ow.set_ordinary_endermite_records(&crate::endermite_ordinary::snapshot(&[e])));}
    let old=encode_world(&ow,&nether);assert!(!old.is_empty());
    let mut body=Mob::new_selected_parrot(Vec3::new(-3.5,140.,2.),913001,|_|Some(4)).unwrap();
    body.parrot_tamed=true;body.parrot_sitting=true;body.parrot_ride_ticks=101;
    body.effects.apply_java_periodic(EffectKind::Poison,0,876);
    let a=parrot_archive::snapshot(&[body]);let b=parrot_archive::snapshot(&[Mob::new_selected_parrot(Vec3::new(4.,80.,-4.),913003,|_|Some(1)).unwrap()]);
    assert!(ow.set_parrot_records(&a));assert!(nether.set_parrot_records(&b));
    let bytes=encode_world(&ow,&nether);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let game=game_from_bytes(&bytes).unwrap();assert_eq!(game.world.parrot_records(),&a);assert_eq!(game.others[0].world.parrot_records(),&b);
    assert_eq!(encode_world(&game.world,&game.others[0].world),bytes);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for (pos,val)in[(start+4,7u8),(start+5,255),(start+6,128)]{
        let mut corrupt=bytes.clone();corrupt[pos]=val;let crc=crc32(&corrupt[..end]).to_le_bytes();corrupt[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&corrupt).is_err());
    }
    assert!(nether.set_parrot_records(&a));assert!(encode_world(&ow,&nether).is_empty());
    #[cfg(feature="qa-endermite-ordinary")]
    {
        assert!(nether.set_parrot_records(&b));let mut collision=a[0];collision.body.id=901;
        assert!(ow.set_parrot_records(&[collision]));assert!(encode_world(&ow,&nether).is_empty());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_PARROT_ARCHIVE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("PARROT_ARCHIVE_PROFILE_OK two_dimensions=1 exact_inner=1 reencode=1 malformed_valid_crc=3 duplicate_refused=1");
}

#[test]
fn parrot_archive_profile_real_live_village_input_projection_not_collision(){
    use crate::math::Vec3;
    let mut w=World::new(123);let m=Mob::new_selected_parrot(Vec3::new(6.,140.,3.),912001,|_|Some(2)).unwrap();
    assert!(w.set_parrot_records(&parrot_archive::snapshot(std::slice::from_ref(&m))));
    let ids=std::collections::HashSet::from([m.id]);
    assert!(!collision_live(&w,std::slice::from_ref(&m),&ids));
    let mut different=Mob::new_selected_parrot(m.pos,m.id,|_|Some(2)).unwrap();different.health=3.;
    assert!(collision_live(&w,&[different],&ids));
    let duplicate=Mob::new_selected_parrot(m.pos,m.id,|_|Some(2)).unwrap();
    let other=World::new(123);assert!(collision_live(&other,std::slice::from_ref(&m),&ids));
    assert!(collision_live(&w,&[m,duplicate],&ids));
    println!("PARROT_LIVE_PROFILE_BINDING_OK exact_native_self_projection=1 wrong_state_refused=1 duplicate_refused=1 wrong_dimension_refused=1");
}
