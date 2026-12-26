//! PON1 native precise player-flight collection. Separate from PRL1 and
//! older V78 projectile rows. No legacy flight may be duplicated in the
//! same dimension while this collection has a live flight.
use super::*;
use crate::{dimension::Dimension,endgame::ProjectileKind,pearl_kinematics::Flight,pearl_ordinary_core::{Clock,Collection,Row,Snapshot,MAX_LIVE}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"PON1");
const FOOT:&[u8;4]=b"PONF";
const CAP:usize=1+3*(1+8+8+1+MAX_LIVE*(8+48));
fn err()->SaveError{SaveError::CorruptChunk}
fn legacy_pearl(end:Option<&EndgameState>)->bool{
    end.is_some_and(|e|e.projectiles.iter().any(|p|p.kind==ProjectileKind::Pearl))
}
fn encode(d:u8,s:&Snapshot,out:&mut Vec<u8>){
    out.push(d);out.extend(s.flights.highwater().to_le_bytes());out.extend(s.clock.phase().to_le_bytes());
    out.push(s.flights.rows().len()as u8);
    for row in s.flights.rows(){out.extend(row.id.to_le_bytes());for v in row.flight.position.into_iter().chain(row.flight.motion){out.extend(v.to_le_bytes());}}
}
fn decode(r:&mut Reader<'_>)->Result<(Dimension,Snapshot),SaveError>{
    let dim=Dimension::from_id(r.u8()?).ok_or_else(err)?;let highwater=r.u64()?;
    let clock=Clock::restore(f64::from_bits(r.u64()?)).ok_or_else(err)?;let n=r.u8()?as usize;
    if highwater==0||n>MAX_LIVE{return Err(err());}
    let mut rows=Vec::with_capacity(n);
    for _ in 0..n{
        let id=r.u64()?;let mut a=[0.;6];for v in &mut a{*v=f64::from_bits(r.u64()?);}
        let flight=Flight::new(a[..3].try_into().unwrap(),a[3..].try_into().unwrap()).ok_or_else(err)?;
        rows.push(Row{id,flight});
    }
    let flights=Collection::restore(dim,highwater,&rows).ok_or_else(err)?;
    Ok((dim,Snapshot{flights,clock}))
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extra:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut seen=[false;3];let mut rows=Vec::new();
    for(w,e)in std::iter::once((world,extra)).chain(others.iter().copied()){
        let d=w.dimension.id();if seen[d as usize]{return Vec::new();}seen[d as usize]=true;
        if let Some(s)=w.native_pearl_archive(){
            if !s.valid(w.dimension)||(!s.flights.rows().is_empty()&&legacy_pearl(e.endgame)){return Vec::new();}
            rows.push((d,s));
        }
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,_)|*d);
    let Some(inner)=save_version_of(&base)else{return Vec::new();};if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.push(rows.len()as u8);
    for(d,s)in rows{encode(d,s,&mut base);}
    let n=(base.len()-start)as u32;base.extend(n.to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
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
    if n>CAP||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?;if !(1..=3).contains(&count){return Err(err());}
    let mut rows=Vec::with_capacity(count as usize);let mut prior=None;
    for _ in 0..count{
        let (dim,s)=decode(&mut r)?;if prior.is_some_and(|p|p>=dim.id()){return Err(err());}prior=Some(dim.id());rows.push((dim,s));
    }
    if r.at!=n{return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;let mut g=game_from_bytes(&base)?;
    if g.world.native_pearl_archive().is_some()||g.others.iter().any(|o|o.world.native_pearl_archive().is_some()){return Err(err());}
    for(dim,s)in rows{
        let(w,end)=if g.world.dimension==dim{(&mut g.world,&g.endgame)}else{
            let o=g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?;(&mut o.world,&o.endgame)
        };
        if (!s.flights.rows().is_empty()&&legacy_pearl(Some(end)))||!w.set_native_pearl_archive(Some(s)){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn pearl_ordinary_archive_two_dimensions_watermark_and_exact_inner(){
    let seed=199;let mut w=World::new(seed);let mut e=World::new_dimension(seed,Dimension::Final);
    let (f,c,t,en,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&en,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    #[cfg(feature="qa-endermite-ordinary")]
    {
        use crate::{endermite_ordinary,mobs::{Mob,MobKind},math::Vec3};
        let rows=endermite_ordinary::snapshot(&[Mob::new(MobKind::Endermite,Vec3::new(-4.5,150.,2.5),1991)]);
        assert!(w.set_ordinary_endermite_records(&rows));
    }
    let make=|w:&World,e:&World|game_to_bytes_dimensions(seed,w,None,&ex,&[(e,&ex)]);
    let old=make(&w,&e);
    let row=Row{id:7,flight:Flight::new([2.5,102.75,-5.5],[1.5,-0.035,-0.023]).unwrap()};
    let a=Snapshot{flights:Collection::restore(Dimension::Overworld,7,&[row]).unwrap(),clock:Clock::restore(0.018).unwrap()};
    // Even with no active rows, a used dimension keeps its watermark.
    let b=Snapshot{flights:Collection::restore(Dimension::Final,55,&[]).unwrap(),clock:Clock::default()};
    assert!(w.set_native_pearl_archive(Some(a.clone()))&&e.set_native_pearl_archive(Some(b.clone())));
    let bytes=make(&w,&e);assert_eq!(save_version_of(&bytes),Some(VERSION));let g=game_from_bytes(&bytes).unwrap();
    assert_eq!(g.world.native_pearl_archive(),Some(&a));assert_eq!(g.others[0].world.native_pearl_archive(),Some(&b));
    assert_eq!(make(&g.world,&g.others[0].world),bytes);
    #[cfg(feature="qa-endermite-ordinary")]assert_eq!(g.world.ordinary_endermite_records().len(),1);
    let mut x=b.flights.clone();assert!(!x.insert(Dimension::Final,Row{id:55,flight:row.flight}));
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for(p,v)in[(start+1,vec![9]),(start+2,0u64.to_le_bytes().to_vec()),(start+10,f64::NAN.to_le_bytes().to_vec()),(start+18,vec![17])]{let mut bad=bytes.clone();bad[p..p+v.len()].copy_from_slice(&v);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());}
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_PEARL_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("PEARL_ORDINARY_ARCHIVE_OK dims=2 double_bits=1 empty_watermark=1 stale_id_refused=1 prior_exact=1 malformed_crc=4");
}
#[test]
fn pearl_ordinary_archive_refuses_legacy_duplicate_and_unused_stays_exact(){
    use crate::{endgame::{Projectile,ProjectileOrigin},math::Vec3};
    let mut w=World::new(73);
    let old=game_to_bytes(&w,None,&HashMap::new());
    assert!(!w.set_native_pearl_archive(Some(Snapshot{flights:Collection::default(),clock:Clock::default()})));
    assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    let row=Row{id:7,flight:Flight::new([2.5,100.5,4.5],[1.5,0.,0.]).unwrap()};
    let a=Snapshot{flights:Collection::restore(Dimension::Overworld,7,&[row]).unwrap(),clock:Clock::default()};
    assert!(w.set_native_pearl_archive(Some(a)));
    let mut end=EndgameState::default();end.projectiles.push(Projectile::new(ProjectileKind::Pearl,Vec3::new(2.5,100.5,4.5),Vec3::new(18.,0.,0.),0.).with_origin(ProjectileOrigin::Player));
    let (f,c,t,en,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&en,anvils:&a,tech:None,village:None,endgame:Some(&end),structures:None,brewing:None,wither:None,beacons:None};
    assert!(wrap(old.clone(),&w,&ex,&[]).is_empty());
    assert!(w.set_native_pearl_archive(None));assert_eq!(game_to_bytes(&w,None,&HashMap::new()),old);
    println!("PEARL_ORDINARY_ARCHIVE_LEGACY_GUARD_OK empty_exact=1 live_legacy_duplicate_refused=1");
}
