//! Narrow signed body carrier for the two actual hostile contact sources.
//! Generic spawning does not set the marker. No shared hurt window or
//! player-credit timer is serialized, matching their cold reset.
use crate::{cave_spider,dimension::Dimension,mobs::{Mob,MobKind,MobState}};
pub(crate) const CAP:usize=32;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{
    pub body:cave_spider::Record,pub kind:MobKind,pub state:MobState,pub aggro:f32,pub shoot:f32,
}
pub(crate) fn valid(dim:Dimension,rows:&[Record])->bool{
    if rows.is_empty(){return true;}
    if dim!=Dimension::Overworld||rows.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    rows.iter().all(|r|ids.insert(r.body.id)&&matches!(r.kind,MobKind::Zombie|MobKind::Skeleton)
        &&cave_spider::valid_for(std::slice::from_ref(&r.body),20.)
        &&r.body.floats[0].abs()<=dim.coord_limit()as f32&&r.body.floats[2].abs()<=dim.coord_limit()as f32
        &&r.aggro.is_finite()&&r.aggro>=0.&&r.shoot.is_finite()&&r.shoot>=0.)
}
pub(crate) fn snapshot(dim:Dimension,mobs:&[Mob])->Option<Vec<Record>>{
    let mut rows=Vec::new();
    for m in mobs.iter().filter(|m|m.contact_hostile_archive_marked()){
        if !m.eligible_contact_hostile_archive()||!m.health.is_finite(){return None;}
        if m.health<=0.{continue;}
        if mobs.iter().filter(|x|x.id==m.id).count()!=1{return None;}
        rows.push(Record{body:m.registro_corpo(),kind:m.kind,state:m.state,aggro:m.aggro_timer,shoot:m.shoot_cooldown});
    }
    rows.sort_unstable_by_key(|r|r.body.id);valid(dim,&rows).then_some(rows)
}
pub(crate) fn restore(dim:Dimension,mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(dim,rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
    let mut staged=Vec::with_capacity(rows.len());
    for r in rows{
        let mut m=Mob::de_registro_corpo(r.kind,r.body);
        m.state=r.state;m.aggro_timer=r.aggro;m.shoot_cooldown=r.shoot;
        if !m.mark_contact_hostile_archive(){return false;}
        staged.push(m);
    }
    mobs.extend(staged);true
}
#[test]
fn contact_hostile_archive_exact_live_carrier_only(){
    use crate::math::Vec3;
    let mut a=Mob::new(MobKind::Zombie,Vec3::new(3.,90.,5.),111);
    let mut b=Mob::new(MobKind::Skeleton,Vec3::new(-4.,95.,2.),113);
    assert!(snapshot(Dimension::Overworld,&[a,b]).unwrap().is_empty());
    assert!(a.mark_contact_hostile_archive()&&b.mark_contact_hostile_archive());
    a.health=13.;a.state=MobState::Chase;a.aggro_timer=2.;a.burn_timer=3.;
    b.health=17.;b.shoot_cooldown=1.75;b.vel=Vec3::new(0.1,0.,-2.);
    let saved=snapshot(Dimension::Overworld,&[b,a]).unwrap();assert_eq!(saved.len(),2);
    assert!(snapshot(Dimension::Infernal,&[a,b]).is_none());
    assert!(snapshot(Dimension::Overworld,&[a,a]).is_none());
    let mut out=Vec::new();assert!(restore(Dimension::Overworld,&mut out,&saved));
    assert_eq!(snapshot(Dimension::Overworld,&out),Some(saved.clone()));
    assert!(out.iter().all(Mob::contact_hostile_archive_marked));
    assert!(!restore(Dimension::Overworld,&mut out,&saved));assert_eq!(out.len(),2);
    let mut unknown=Mob::new(MobKind::Husk,Vec3::ZERO,115);assert!(!unknown.mark_contact_hostile_archive());
    let mut baby=a;baby.make_juvenile();assert!(snapshot(Dimension::Overworld,&[baby]).is_none());
    let mut invalid=saved;invalid[0].shoot=f32::NAN;assert!(!restore(Dimension::Overworld,&mut Vec::new(),&invalid));
    println!("CONTACT_HOSTILE_ARCHIVE_CORE_OK exact_body=2 unmarked_ignored=1 duplicate_refused=1 malformed_refused=1 non_overworld_refused=1");
}
