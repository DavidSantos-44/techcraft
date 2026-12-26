//! Isolated native ocelot body record. The source stores Trusting as a
//! boolean (Java 1.21.1 fact gate 52006492184). Entity.tickCount is the
//! transient despawn counter, NOT the Animal age or persisted trust.
//! No game-envelope or App admission yet.
use crate::{cave_spider,dimension::Dimension,mobs::{Mob,MobKind},save::SaveError};
const CAP:usize=256;
const MAGIC:&[u8;4]=b"OCR1";
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{pub body:cave_spider::Record,pub trusting:bool}
pub(crate) fn valid(dim:Dimension,rows:&[Record])->bool{
    if rows.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    rows.iter().all(|r|r.body.id&1==1&&r.body.id&(1u64<<63)==0&&ids.insert(r.body.id)
        &&cave_spider::valid_for(std::slice::from_ref(&r.body),10.)
        &&r.body.floats[0].abs()<=dim.coord_limit()as f32&&r.body.floats[2].abs()<=dim.coord_limit()as f32
        &&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.body.floats[1]))
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{
    let mut rows:Vec<_>=mobs.iter().filter(|m|m.kind==MobKind::Ocelot&&m.health>0.)
        .map(|m|Record{body:m.registro_corpo(),trusting:m.ocelot_trusting}).collect();
    rows.sort_unstable_by_key(|r|r.body.id);rows
}
pub(crate) fn can_snapshot(dim:Dimension,mobs:&[Mob])->bool{
    #[cfg(feature="qa-ocelot-breed-core")]
    if mobs.iter().any(|m|m.kind==MobKind::Ocelot&&m.ocelot_reproduction.has_persistent_state()){return false;} // OCA1 has no breeding carrier
    can_snapshot_body(dim,mobs)
}
#[cfg(feature="qa-ocelot-breed-profile")]
pub(crate) fn can_snapshot_lifecycle(dim:Dimension,mobs:&[Mob])->bool{
    mobs.iter().filter(|m|m.kind==MobKind::Ocelot).all(|m|m.ocelot_reproduction.valid())&&can_snapshot_body(dim,mobs)
}
fn can_snapshot_body(dim:Dimension,mobs:&[Mob])->bool{
    mobs.iter().filter(|m|m.kind==MobKind::Ocelot).all(|m|m.health.is_finite()&&m.eco_id.is_none()&&m.leash.is_none()
        &&!m.farm_kept&&m.villager.is_none()&&m.home_center.is_none()&&!m.de_gerador)
        &&valid(dim,&snapshot(mobs))
}
pub(crate) fn restore(dim:Dimension,mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(dim,rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
    mobs.extend(rows.iter().map(|r|{let mut m=Mob::de_registro_corpo(MobKind::Ocelot,r.body);
        m.ocelot_trusting=r.trusting;m.ocelot_age_ticks=0;m}));
    true
}
pub(crate) fn encode(dim:Dimension,rows:&[Record])->Option<Vec<u8>>{
    if !valid(dim,rows){return None;}
    let mut sorted=rows.to_vec();sorted.sort_unstable_by_key(|r|r.body.id);
    let mut bytes=MAGIC.to_vec();bytes.push(dim.id());bytes.extend((sorted.len()as u16).to_le_bytes());
    for r in &sorted{
        bytes.push(u8::from(r.trusting));cave_spider::encode(std::slice::from_ref(&r.body),&mut bytes);
    }
    bytes.extend(crate::texpack::crc32(&bytes).to_le_bytes());Some(bytes)
}
pub(crate) fn decode(dim:Dimension,bytes:&[u8])->Result<Vec<Record>,SaveError>{
    let bad=||SaveError::CorruptChunk;
    if bytes.len()<11||bytes.len()>CAP*400+11{return Err(bad());}
    let end=bytes.len()-4;
    if crate::texpack::crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    if &bytes[..4]!=MAGIC||bytes[4]!=dim.id(){return Err(bad());}
    let n=u16::from_le_bytes(bytes[5..7].try_into().unwrap())as usize;
    if n>CAP{return Err(bad());}
    let mut at=7;let mut rows=Vec::with_capacity(n);let mut prior=None;
    for _ in 0..n{
        let trusting=match bytes.get(at).filter(|_|at<end){Some(0)=>false,Some(1)=>true,_=>return Err(bad())};at+=1;
        let mut r=cave_spider::Reader{bytes:&bytes[at..end],at:0};let bodies=r.records_for(10.)?;
        if bodies.len()!=1||prior.is_some_and(|p|p>=bodies[0].id){return Err(bad());}
        prior=Some(bodies[0].id);at+=r.at;
        rows.push(Record{body:bodies[0],trusting});
    }
    if at!=end||!valid(dim,&rows){return Err(bad());}
    Ok(rows)
}
#[test]
fn ocelot_record_native_body_trust_cold_exact_no_age_or_cat_alias(){
    use crate::{math::Vec3,alchemy::EffectKind,item::{Inventory,ItemRegistry,ItemStack,ITEM_COD},ocelot_contract::{UseContext,UseResult}};
    let dim=Dimension::Overworld;
    let mut a=Mob::new_selected_ocelot(Vec3::new(-4.5,141.,3.5),931001).unwrap();
    let mut b=Mob::new_selected_ocelot(Vec3::new(7.,142.,-9.),931003).unwrap();
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,1));
    let ctx=UseContext{creative:false,temptation_running:Some(true),squared_distance:1.};
    assert_eq!(a.ocelot_held_interact(&mut inv,&reg,ctx,|_|Some(0)),UseResult::TrustAttempt{success:true,debited:true});
    a.ocelot_age_ticks=3900;b.ocelot_age_ticks=2800;
    a.health=7.;a.vel=Vec3::new(0.25,0.5,-0.25);a.effects.apply_java_periodic(EffectKind::Poison,0,876);
    assert!(can_snapshot(dim,&[a,b]));let rows=snapshot(&[a,b]);assert_eq!(rows.len(),2);
    let bytes=encode(dim,&rows).unwrap();assert_eq!(encode(dim,&[rows[1],rows[0]]).unwrap(),bytes);
    let got=decode(dim,&bytes).unwrap();assert_eq!(got,rows);
    let mut restored=Vec::new();assert!(restore(dim,&mut restored,&got));
    assert_eq!(snapshot(&restored),rows);assert!(restored[0].ocelot_trusting);assert!(!restored[1].ocelot_trusting);
    assert!(restored.iter().all(|m|m.kind==MobKind::Ocelot&&m.ocelot_age_ticks==0));
    assert!(!restore(dim,&mut restored,&got));assert_eq!(restored.len(),2);
    let mut cat=vec![Mob::new(MobKind::Cat,Vec3::new(0.,141.,0.),931001)];assert!(!restore(dim,&mut cat,&rows));assert_eq!(cat.len(),1);
    assert!(decode(Dimension::Infernal,&bytes).is_err());
    let mut bad=bytes.clone();bad[7]=2;let end=bad.len()-4;let crc=crate::texpack::crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(decode(dim,&bad).is_err());
    assert!(decode(dim,&bytes[..bytes.len()-1]).is_err());assert!(encode(dim,&[rows[0],rows[0]]).is_none());
    let mut invalid=rows[0];invalid.body.floats[7]=10.1;assert!(encode(dim,&[invalid]).is_none());
    assert!(decode(dim,&encode(dim,&[]).unwrap()).unwrap().is_empty());
    println!("OCELOT_RECORD_OK real_fish_trust=1 both_flags=1 actual_body_effects=1 transient_tick_count_reset=1 canonical_order=1 corrupt_refused=1 cat_collision=1");
}
