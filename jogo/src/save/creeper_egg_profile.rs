//! CGE1 signed direct Creeper egg origin witness. Actual body lives only
//! in NCR1, whose high state bit distinguishes an egg from ordinary
//! natural admission. The outer ID list + SHA of exact native row bytes
//! is a witness, not a duplicate body carrier.
use super::*;
use crate::creeper_native_archive as native;
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"CGE1");
const FOOT:&[u8;4]=b"CGEF";
const MAX:usize=4+native::CAP*8+64;
fn err()->SaveError{SaveError::CorruptChunk}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn decoding_inner()->bool{READING.with(|c|c.get())}
pub(super) struct WriterInner;
impl Drop for WriterInner{fn drop(&mut self){READING.with(|c|c.set(false));}}
fn has(mobs:&[Mob])->bool{mobs.iter().any(Mob::creeper_egg_body)}
fn live_mobs<'a>(e:&SaveExtras<'a>)->&'a[Mob]{e.village.as_ref().map_or(&[][..],|v|v.mobs)}
fn rows(w:&World,mobs:&[Mob])->Result<Vec<native::Record>,SaveError>{
    for m in mobs.iter().filter(|m|m.creeper_egg_body()){
        if m.kind!=MobKind::Creeper||m.native_creeper_traits().is_none()||!m.health.is_finite()
            ||m.farm_kept||m.egg_spawned()||crate::creeper_native_archive::confirmed(m){return Err(err())}
    }
    let r=native::snapshot(w.dimension,mobs).ok_or_else(err)?;
    Ok(r.into_iter().filter(|r|r.egg).collect())
}
fn live(w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Result<Vec<native::Record>,SaveError>{
    if others.iter().any(|(_,e)|has(live_mobs(e))){return Err(err())}
    let m=live_mobs(e);if !has(m){return Ok(Vec::new())}
    rows(w,m)
}
fn scope(w:&World)->bool{w.dimension==Dimension::Overworld&&w.seed==spawn_egg_profile::SEED}
fn witness(rows:&[native::Record])->Result<Vec<u8>,SaveError>{
    if rows.is_empty()||rows.len()>native::CAP{return Err(err())}
    let mut b=Vec::with_capacity(4+rows.len()*8+64);let mut encoded=Vec::new();let mut prev=None;
    b.extend((rows.len()as u32).to_le_bytes());
    for r in rows{
        if !r.egg||prev.is_some_and(|p|p>=r.body.id){return Err(err())}
        prev=Some(r.body.id);b.extend(r.body.id.to_le_bytes());creeper_native_profile::encode(Dimension::Overworld.id(),r,&mut encoded);
    }
    let hash=crate::updater::sha256_hex(&encoded);if hash.len()!=64{return Err(err())}
    b.extend(hash.as_bytes());Ok(b)
}
pub(super) fn begin_writer_inner(w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Result<Option<WriterInner>,SaveError>{
    let r=live(w,e,others)?;if r.is_empty(){return Ok(None)}
    if decoding_inner()||packed||p.is_none()||!scope(w)||witness(&r).is_err(){return Err(err())}
    #[cfg(feature="qa-general79-composite")] if !p.is_some_and(|p|r.iter().all(|r|spawn_egg_profile::parrot_id(r.body.id,p.survival.use_counter))){return Err(err())}
    READING.with(|c|c.set(true));Ok(Some(WriterInner))
}
pub(super) fn has_claims(g:&SaveGame)->bool{has(&g.village_mobs)||g.others.iter().any(|d|has(&d.village_mobs))}
pub(super) fn owns_inner(bytes:&[u8],version:u32)->bool{
    if save_version_of(bytes)!=Some(VERSION)||bytes.len()<24{return false}
    let f=bytes.len()-16;&bytes[f+8..f+12]==FOOT&&u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap())==version
}
fn allowed_inner(v:u32)->bool{
    if v==creeper_native_profile::VERSION||v==spawn_egg_profile::VERSION{return true;}
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if v==egg_spawner_profile::VERSION{return true;}
    #[cfg(feature="qa-general79-composite")] if matches!(v,ocelot_profile::VERSION|parrot_profile::VERSION){return true;}
    false
}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    if base.is_empty(){return base}
    let Ok(r)=live(w,e,others)else{return Vec::new()};
    if r.is_empty(){return base}
    if packed||p.is_none()||!scope(w){return Vec::new()}
    let Ok(payload)=witness(&r)else{return Vec::new()};
    let Some(inner)=save_version_of(&base).filter(|v|allowed_inner(*v))else{return Vec::new()};
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner()||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());if n>MAX||!allowed_inner(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    READING.with(|c|c.set(true));let _reset=WriterInner;
    let mut g=game_from_bytes(&base)?;
    if !scope(&g.world)||g.base_seed!=spawn_egg_profile::SEED||g.dimension!=Dimension::Overworld||g.player.is_none()
        ||g.others.iter().any(|d|has(&d.village_mobs)){return Err(err())}
    if spawn_egg_profile::has_claims(&g){
        let egg_inner=inner==spawn_egg_profile::VERSION;
        #[cfg(feature="qa-spawn-egg-spawner-profile")] let egg_inner=egg_inner||inner==egg_spawner_profile::VERSION;
        if !egg_inner{return Err(err())}
    }
    #[cfg(feature="qa-spawn-egg-spawner-profile")] if egg_spawner_profile::has_claims(&g)&&inner!=egg_spawner_profile::VERSION{return Err(err())}
    let r=rows(&g.world,&g.village_mobs)?;
    #[cfg(feature="qa-general79-composite")] {
        let p=g.player.as_ref().ok_or_else(err)?;
        if !r.iter().all(|r|spawn_egg_profile::parrot_id(r.body.id,p.survival.use_counter))||p.parrot_shoulders.slots.iter().any(Option::is_some){return Err(err())}
        if (!g.world.parrot_records().is_empty()||g.others.iter().any(|d|!d.world.parrot_records().is_empty()))&&!spawn_egg_profile::parrot_claims_valid(&g){return Err(err())}
        if (!g.world.ocelot_records().is_empty()||g.others.iter().any(|d|!d.world.ocelot_records().is_empty()))&&!spawn_egg_profile::ocelot_claims_valid(&g){return Err(err())}
        if inner==ocelot_profile::VERSION&&g.world.ocelot_records().is_empty(){return Err(err())}
        if inner==parrot_profile::VERSION&&g.world.parrot_records().is_empty(){return Err(err())}
    }
    if witness(&r)?.as_slice()!=&bytes[start..f]{return Err(err())}
    g.versao=VERSION;Ok(g)
}

#[cfg(test)]
#[test]
fn creeper_egg_profile_exact_single_carrier_and_scope(){
    use crate::{creeper_finalize,slime_spawn::SchedulerRandom,math::Vec3,spawn_egg};
    let reg=ItemRegistry::new();let w=World::new(spawn_egg_profile::SEED);let p=Vec3::new(5.5,220.,5.5);
    let mut body=Mob::new(MobKind::Creeper,p,0x0000_6800_0000_0003);let mut rng=SchedulerRandom::direct_reference_seed(73);
    assert!(creeper_finalize::apply(&mut body,&mut rng)&&body.mark_creeper_egg_body());
    body.positive_ordinary_spawn();assert!(!native::confirmed(&body));
    body.creeper_charged=true;body.health=13.;body.vel=Vec3::new(1.,0.,0.);
    let mut pl=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    pl.survival.use_counter=1;pl.survival.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::CREEPER,2));
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let village=crate::village::VillageState::default();
    let encode=|w:&World,pl:&PlayerSave,mobs:&[Mob]|{
        let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&village,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(w.seed,w,Some(pl),&extras,&[])
    };
    let bodies=[body];let bytes=encode(&w,&pl,&bodies);assert_eq!(save_version_of(&bytes),Some(VERSION));
    assert!(owns_inner(&bytes,spawn_egg_profile::VERSION));
    let g=game_from_bytes(&bytes).unwrap();
    assert_eq!(native::snapshot(Dimension::Overworld,&g.village_mobs),native::snapshot(Dimension::Overworld,&bodies));
    assert_eq!(g.village_mobs.len(),1);assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[0],pl.survival.inventory.slots[0]);
    assert!(g.village_mobs[0].creeper_egg_body()&&!native::confirmed(&g.village_mobs[0]));
    assert!(!creeper_native_profile::other_carrier(&g.world,bodies[0].id));
    assert_eq!(encode(&g.world,g.player.as_ref().unwrap(),&g.village_mobs),bytes);
    fn strip(x:&[u8])->Vec<u8>{let f=x.len()-16;let n=u32::from_le_bytes(x[f..f+4].try_into().unwrap())as usize;let mut b=x[..f-n].to_vec();b[4..8].copy_from_slice(&x[f+4..f+8]);b.extend(crc32(&b).to_le_bytes());b}
    assert!(game_from_bytes(&strip(&bytes)).is_err());
    let mut bad=bytes.clone();let f=bad.len()-16;bad[f-1]^=1;let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
    let foreign=World::new(spawn_egg_profile::SEED+1);assert!(encode(&foreign,&pl,&bodies).is_empty());
    assert!(encode(&w,&pl,&[bodies[0],bodies[0]]).is_empty());
    // Even with no egg item left, origin is encoded once in NCR1 and
    // cannot be stripped or reinterpreted as an ordinary natural body.
    pl.survival.inventory.slots[0]=None;let only=encode(&w,&pl,&bodies);
    assert_eq!(save_version_of(&only),Some(VERSION));assert!(owns_inner(&only,creeper_native_profile::VERSION));
    assert!(game_from_bytes(&strip(&only)).is_err());assert_eq!(game_from_bytes(&only).unwrap().village_mobs.len(),1);
    if let Some(path)=std::env::var_os("TECHCRAFT_CGE1_WITNESS"){std::fs::write(path,only).unwrap();}
    println!("CREEPER_EGG_PROFILE_OK body_only=1 NCR1_marker=1 no_duplicate=1 exact_reencode=1 charged_traits=1 outer_stripped_refused=2 digest_tamper_refused=1 foreign_refused=1 no_natural=1");
}
