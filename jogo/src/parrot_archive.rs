//! Native parrot bodies with exact carrier data. No shoulder records
//! or ordinary App activation yet. Scope is the opt-in world archive.
use crate::{cave_spider,dimension::Dimension,mobs::{Mob,MobKind},parrot_contract::Variant};
pub(crate) const CAP:usize=256;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{pub body:cave_spider::Record,pub variant:Variant,pub tamed:bool,pub sitting:bool,pub ride_ticks:u16}
pub(crate) fn valid(dim:Dimension,rows:&[Record])->bool{
    if rows.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    rows.iter().all(|r|r.body.id&1==1&&r.body.id&(1u64<<63)==0&&ids.insert(r.body.id)
        &&cave_spider::valid_for(std::slice::from_ref(&r.body),6.)
        &&r.body.floats[0].abs()<=dim.coord_limit()as f32&&r.body.floats[2].abs()<=dim.coord_limit()as f32
        &&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&r.body.floats[1])
        &&(!r.sitting||r.tamed)&&r.ride_ticks<=101)
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{
    let mut rows:Vec<_>=mobs.iter().filter(|m|m.kind==MobKind::Parrot&&m.health>0.)
        .map(|m|Record{body:m.registro_corpo(),variant:m.parrot_variant,tamed:m.parrot_tamed,sitting:m.parrot_sitting,ride_ticks:m.parrot_ride_ticks}).collect();
    rows.sort_unstable_by_key(|r|r.body.id);rows
}
pub(crate) fn can_snapshot(dim:Dimension,mobs:&[Mob])->bool{
    mobs.iter().filter(|m|m.kind==MobKind::Parrot).all(|m|m.health.is_finite()&&m.eco_id.is_none()&&m.leash.is_none()
        &&!m.farm_kept&&m.villager.is_none()&&m.home_center.is_none()&&!m.de_gerador)
        &&valid(dim,&snapshot(mobs))
}
pub(crate) fn restore(dim:Dimension,mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(dim,rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
    mobs.extend(rows.iter().map(|r|{let mut m=Mob::de_registro_corpo(MobKind::Parrot,r.body);
        m.parrot_variant=r.variant;m.parrot_tamed=r.tamed;m.parrot_sitting=r.sitting;m.parrot_ride_ticks=r.ride_ticks;m}));
    true
}
#[test]
fn parrot_native_archive_body_exact_and_duplicate_refusal(){
    use crate::{math::Vec3,alchemy::EffectKind};
    let mut m=Mob::new_selected_parrot(Vec3::new(-3.5,128.,7.5),912001,|_|Some(2)).unwrap();
    m.vel=Vec3::new(0.4,0.2,-0.3);m.parrot_tamed=true;m.parrot_sitting=true;m.parrot_ride_ticks=101;
    m.effects.apply_java_periodic(EffectKind::Poison,0,876);m.health=4.;
    assert!(can_snapshot(Dimension::Overworld,&[m]));let row=snapshot(&[m]);
    let mut got=Vec::new();assert!(restore(Dimension::Overworld,&mut got,&row));assert_eq!(snapshot(&got),row);
    assert!(!restore(Dimension::Overworld,&mut got,&row));assert_eq!(got.len(),1);
    let mut bad=row[0];bad.sitting=true;bad.tamed=false;assert!(!valid(Dimension::Overworld,&[bad]));
    bad=row[0];bad.ride_ticks=102;assert!(!valid(Dimension::Overworld,&[bad]));
    assert!(!valid(Dimension::Overworld,&[row[0],row[0]]));
    println!("PARROT_ARCHIVE_BODY_OK exact=1 duplicate_refused=1 sit_owner=1 ride_delay=1 effect_phase=1");
}
