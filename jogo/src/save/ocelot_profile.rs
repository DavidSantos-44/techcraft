//! OCA1: selected native ocelot bodies and permanent trust; no ordinary App activation.
use super::*;
use crate::{dimension::Dimension,ocelot_record::{self,Record}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"OCA1");
const FOOT:&[u8;4]=b"OCAF";
const CAP:usize=3*256;
const LIMIT:usize=CAP*400+4;
fn err()->SaveError{SaveError::CorruptChunk}
fn inner_admitted(v:u32,mixed:bool)->bool{
    #[cfg(feature="qa-general79-composite")] if mixed&&matches!(v,parrot_profile::VERSION|creeper_native_profile::VERSION){return true;}
    let _=mixed;
    if v==VERSION||!supported_disk_version(v){return false;}
    // Positive signed scopes cannot borrow this isolated record's authority.
    #[cfg(feature="qa-goat-cooldown-profile")] if v==goat_cooldown_profile::VERSION{return false;}
    #[cfg(feature="qa-goat-ram-memory-profile")] if v==goat_ram_memory_profile::VERSION{return false;}
    #[cfg(feature="qa-parrot-archive")] if v==parrot_profile::VERSION{return false;}
    #[cfg(feature="qa-parrot-shoulder-profile")] if v==parrot_shoulder_profile::VERSION{return false;}
    #[cfg(feature="qa-armadillo-scute-archive")] if v==armadillo_scute_profile::VERSION{return false;}
    #[cfg(feature="qa-contact-hostile-archive")] if v==contact_hostile_profile::VERSION{return false;}
    #[cfg(feature="qa-pearl-ordinary-archive")] if v==pearl_ordinary_profile::VERSION{return false;}
    #[cfg(feature="qa-pearl-end-transit-native")] if v==pearl_transit_profile::VERSION{return false;}
    #[cfg(feature="qa-endermite-ordinary")] if v==endermite_ordinary_profile::VERSION{return false;}
    #[cfg(feature="qa-creeper-archive-native")] if v==creeper_native_profile::VERSION{return false;}
    #[cfg(feature="qa-creeper-ignite-archive")] if v==creeper_ignite_profile::VERSION{return false;}
    #[cfg(feature="qa-horse-life-native")] if v==horse_life_profile::VERSION{return false;}
    true
}
fn encode(d:u8,r:&Record,out:&mut Vec<u8>){
    out.push(d);out.push(u8::from(r.trusting));crate::cave_spider::encode(std::slice::from_ref(&r.body),out);
}
fn decode(r:&mut Reader<'_>)->Result<(u8,Record),SaveError>{
    let dim=r.u8()?;let trusting=match r.u8()?{0=>false,1=>true,_=>return Err(err())};
    let mut body=crate::cave_spider::Reader{bytes:&r.data[r.at..],at:0};
    let rows=body.records_for(10.)?;if rows.len()!=1{return Err(err());}r.at+=body.at;
    Ok((dim,Record{body:rows[0],trusting}))
}
pub(super) fn collision(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>)->bool{collision_scoped(w,mobs,ids,false)}
fn collision_scoped(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>,mixed:bool)->bool{
    let _=mixed;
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
    #[cfg(feature="qa-parrot-archive")]
    if !w.parrot_records().is_empty()&&(!mixed||w.parrot_records().iter().any(|r|ids.contains(&r.body.id))){return true;}
    #[cfg(feature="qa-goat-cooldown-profile")]
    if !w.goat_cooldowns.is_empty(){return true;}
    #[cfg(feature="qa-goat-ram-memory-profile")]
    if !w.goat_ram_memories.is_empty(){return true;}
    false
}
// The live App passes all mobs as VillageSave input even though the
// village encoder stores only its own kinds. Admit precisely the same
// native ocelot already projected into this dimension; reject duplicates
// or a body from another dimension or with mismatched state.
fn collision_live(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>)->bool{collision_live_scoped(w,mobs,ids,false)}
fn collision_live_scoped(w:&World,mobs:&[Mob],ids:&std::collections::HashSet<u64>,mixed:bool)->bool{
    if collision_scoped(w,&[],ids,mixed){return true;}
    for m in mobs.iter().filter(|m|ids.contains(&m.id)){
        if m.kind!=MobKind::Ocelot||mobs.iter().filter(|x|x.id==m.id).count()!=1{return true;}
        let body_only=ocelot_record::can_snapshot(w.dimension,std::slice::from_ref(m));
        #[cfg(feature="qa-ocelot-breed-profile")]
        let body_only=body_only||(ocelot_record::can_snapshot_lifecycle(w.dimension,std::slice::from_ref(m))
            &&crate::ocelot_lifecycle::snapshot(std::slice::from_ref(m)).iter().all(|x|w.ocelot_lifecycles().contains(x))
            &&m.ocelot_reproduction.has_persistent_state());
        if !body_only{return true;}
        let row=ocelot_record::snapshot(std::slice::from_ref(m));
        if row.len()!=1||!w.ocelot_records().iter().any(|r|*r==row[0]){return true;}
    }
    false
}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    let _=player;
    if base.is_empty(){return base;}
    let mut seen=[false;3];let mut rows=Vec::new();
    for w in std::iter::once(world).chain(others.iter().map(|(w,_)|*w)){
        let d=w.dimension.id();if seen[d as usize]{return Vec::new();}seen[d as usize]=true;
        let v=w.ocelot_records();if !ocelot_record::valid(w.dimension,v){return Vec::new();}
        rows.extend(v.iter().map(|r|(d,r)));
    }
    if rows.is_empty(){return base;}
    rows.sort_unstable_by_key(|(d,r)|(*d,r.body.id));
    let mut ids=std::collections::HashSet::new();if rows.iter().any(|(_,r)|!ids.insert(r.body.id)){return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};
    let mixed=false;
    #[cfg(feature="qa-general79-composite")]
    let mixed=matches!(inner,parrot_profile::VERSION|creeper_native_profile::VERSION)
        &&player.is_some_and(|p|mixed_scope(world,p,extras.village.as_ref().map_or(&[],|v|v.mobs),inner)
            &&rows.iter().all(|(d,r)|*d==Dimension::Overworld.id()&&spawn_egg_profile::ocelot_id(r.body.id,p.survival.use_counter)))
        &&others.iter().all(|(w,e)|w.parrot_records().is_empty()&&w.ocelot_records().is_empty()&&w.ocelot_lifecycles().is_empty()
            &&!e.village.as_ref().is_some_and(|v|v.mobs.iter().any(|m|m.creeper_egg_body()||m.native_creeper_traits().is_some())));
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let mobs=e.village.as_ref().map(|v|v.mobs).unwrap_or(&[]);
        if collision_live_scoped(w,mobs,&ids,mixed){return Vec::new();}
    }
    if !inner_admitted(inner,mixed)||rows.len()>CAP{return Vec::new();}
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
    // This early check is structural only. The scoped admission is checked again after actual rows and inner save load.
    let candidate=false;
    #[cfg(feature="qa-general79-composite")] let candidate=matches!(inner,parrot_profile::VERSION|creeper_native_profile::VERSION);
    if n>LIMIT||!inner_admitted(inner,candidate){return Err(err());}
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
    if !g.world.ocelot_records().is_empty()||g.others.iter().any(|o|!o.world.ocelot_records().is_empty()){return Err(err());}
    let mixed=false;
    #[cfg(feature="qa-general79-composite")]
    let mixed=candidate&&g.base_seed==spawn_egg_profile::SEED&&g.dimension==Dimension::Overworld
        &&g.player.as_ref().is_some_and(|p|mixed_scope(&g.world,p,&g.village_mobs,inner)
            &&rows[Dimension::Overworld.id() as usize].iter().all(|r|spawn_egg_profile::ocelot_id(r.body.id,p.survival.use_counter)))
        &&rows.iter().enumerate().all(|(d,r)|d==Dimension::Overworld.id() as usize||r.is_empty())
        &&g.others.iter().all(|o|o.world.parrot_records().is_empty()&&o.world.ocelot_records().is_empty()&&o.world.ocelot_lifecycles().is_empty()
            &&!o.village_mobs.iter().any(|m|m.creeper_egg_body()||m.native_creeper_traits().is_some()));
    if !inner_admitted(inner,mixed){return Err(err());}
    if collision_scoped(&g.world,&g.village_mobs,&ids,mixed)||g.others.iter().any(|o|collision_scoped(&o.world,&o.village_mobs,&ids,mixed)){return Err(err());}
    for(d,rs)in rows.into_iter().enumerate(){
        if rs.is_empty(){continue;}let dim=Dimension::from_id(d as u8).ok_or_else(err)?;
        let w=if g.world.dimension==dim{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==dim).ok_or_else(err)?.world};
        if !w.set_ocelot_records(&rs){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn ocelot_profile_exact_inner_cold_two_dimensions_and_live_projection(){
    use crate::{math::Vec3,alchemy::EffectKind};
    let mut ow=World::new(935);let mut nether=World::new_dimension(935,Dimension::Infernal);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let encode=|w:&World,n:&World|game_to_bytes_dimensions(935,w,None,&ex,&[(n,&ex)]);
    let old=encode(&ow,&nether);assert!(!old.is_empty());
    let mut m=Mob::new_selected_ocelot(Vec3::new(-3.,140.,2.),931001).unwrap();m.ocelot_trusting=true;m.ocelot_age_ticks=6000;
    m.health=7.5;m.effects.apply_java_periodic(EffectKind::Poison,0,876);
    let a=ocelot_record::snapshot(&[m]);let b=ocelot_record::snapshot(&[Mob::new_selected_ocelot(Vec3::new(4.,80.,-4.),931003).unwrap()]);
    assert!(ow.set_ocelot_records(&a));assert!(nether.set_ocelot_records(&b));
    let bytes=encode(&ow,&nether);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.world.ocelot_records(),&a);assert_eq!(g.others[0].world.ocelot_records(),&b);assert_eq!(encode(&g.world,&g.others[0].world),bytes);
    let mut actual=Vec::new();assert!(ocelot_record::restore(Dimension::Overworld,&mut actual,g.world.ocelot_records()));assert!(actual[0].ocelot_trusting);assert_eq!(actual[0].ocelot_age_ticks,0);
    let end=bytes.len()-4;let f=end-12;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-n;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[f+4..f+8]);bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    for (pos,val)in[(start+4,7u8),(start+5,2),(start+6,0)]{
        let mut corrupt=bytes.clone();corrupt[pos]=val;let crc=crc32(&corrupt[..end]).to_le_bytes();corrupt[end..].copy_from_slice(&crc);assert!(game_from_bytes(&corrupt).is_err());
    }
    let ids=std::collections::HashSet::from([m.id]);assert!(!collision_live(&ow,&[m],&ids));assert!(collision_live(&nether,&[m],&ids));
    let mut wrong=m;wrong.ocelot_trusting=false;assert!(collision_live(&ow,&[wrong],&ids));
    let cat=Mob::new(MobKind::Cat,Vec3::new(0.,140.,0.),m.id);assert!(collision_live(&ow,&[cat],&ids));assert!(collision_live(&ow,&[m,m],&ids));
    assert!(nether.set_ocelot_records(&a));assert!(encode(&ow,&nether).is_empty());
    assert!(ow.set_ocelot_records(&[]));assert!(nether.set_ocelot_records(&[]));assert_eq!(encode(&ow,&nether),old);
    if let Some(path)=std::env::var_os("TECHCRAFT_OCELOT_PROFILE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("OCELOT_PROFILE_OK two_dimensions=1 trust_cold=1 transient_tick_reset=1 exact_inner=1 reencode=1 malformed_crc=3 live_projection=1 cross_dimension_duplicate_refused=1");
}

#[cfg(feature="qa-general79-composite")]
fn mixed_scope(w:&World,p:&PlayerSave,mobs:&[Mob],inner:u32)->bool{
    let counter=p.survival.use_counter;
    let birds=w.parrot_records();
    let creepers=mobs.iter().filter(|m|m.native_creeper_traits().is_some()||m.creeper_egg_body()).collect::<Vec<_>>();
    if w.seed!=spawn_egg_profile::SEED||w.dimension!=Dimension::Overworld||!w.ocelot_lifecycles().is_empty()
        ||p.parrot_shoulders.slots.iter().any(Option::is_some)
        ||birds.iter().any(|r|!spawn_egg_profile::parrot_id(r.body.id,counter))
        ||creepers.iter().any(|m|!m.creeper_egg_body()||!spawn_egg_profile::parrot_id(m.id,counter)){return false;}
    if !creepers.is_empty()&&!creeper_egg_profile::decoding_inner(){return false;}
    match inner{
        parrot_profile::VERSION=>!birds.is_empty(),
        creeper_native_profile::VERSION=>birds.is_empty()&&!creepers.is_empty(),
        _=>false
    }
}
