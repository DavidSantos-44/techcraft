//! Native finalized natural Creeper body records. Core only; the future
//! envelope must avoid double ownership with BRS1 for charged rows.
use crate::{cave_spider,creeper_finalize::Traits,dimension::Dimension,mobs::{Mob,MobKind,MobState},slime_population::Persistence};
pub(crate) const CAP:usize=256;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{pub body:cave_spider::Record,pub traits:Traits,pub charged:bool,pub state:MobState,pub aggro:f32,
    #[cfg(feature="qa-creeper-egg-direct")] pub egg:bool,
}
/// A finalized candidate is not proof of actual ordinary admission.
pub(crate) fn confirmed(m:&Mob)->bool{
    m.kind==MobKind::Creeper&&m.native_creeper_traits().is_some()&&m.native_census_persistence()==Persistence::No
}
pub(crate) fn valid(dim:Dimension,rows:&[Record])->bool{
    if rows.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    rows.iter().all(|r|ids.insert(r.body.id)&&cave_spider::valid_for(std::slice::from_ref(&r.body),20.)&&r.traits.valid()&&r.aggro.is_finite()&&r.aggro>=0.
        &&r.body.floats[0].abs()<=dim.coord_limit()as f32&&r.body.floats[2].abs()<=dim.coord_limit()as f32)
}
pub(crate) fn snapshot(dim:Dimension,mobs:&[Mob])->Option<Vec<Record>>{
    let mut rows=Vec::new();
    for m in mobs.iter().filter(|m|m.kind==MobKind::Creeper&&m.native_creeper_traits().is_some()){
        #[cfg(feature="qa-creeper-egg-direct")]
        let confirmed_body=confirmed(m)||m.creeper_egg_body();
        #[cfg(not(feature="qa-creeper-egg-direct"))]
        let confirmed_body=confirmed(m);
        if !m.health.is_finite()||!confirmed_body{return None;}
        if m.health<=0.{continue;}
        if mobs.iter().filter(|other|other.id==m.id).count()!=1{return None;}
        rows.push(Record{body:m.registro_corpo(),traits:m.native_creeper_traits()?,charged:m.creeper_charged,state:m.state,aggro:m.aggro_timer,
            #[cfg(feature="qa-creeper-egg-direct")] egg:m.creeper_egg_body(),
        });
    }
    rows.sort_unstable_by_key(|r|r.body.id);valid(dim,&rows).then_some(rows)
}
/// Restore exact native attributes and body, but not a transient proximity
/// fuse. This does not invent a persistent manual-ignition feature.
pub(crate) fn restore(dim:Dimension,mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(dim,rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
    let mut bodies=Vec::with_capacity(rows.len());
    for r in rows{
        let mut m=Mob::de_registro_corpo(MobKind::Creeper,r.body);
        if !m.set_native_creeper_traits(r.traits){return false;}
        m.creeper_charged=r.charged;m.state=r.state;m.aggro_timer=r.aggro;
        #[cfg(feature="qa-creeper-egg-direct")]
        if r.egg{
            if !m.mark_creeper_egg_body(){return false;}
            bodies.push(m);continue;
        }
        m.positive_ordinary_spawn();
        if !confirmed(&m){return false;}
        bodies.push(m);
    }
    mobs.extend(bodies);true
}
#[test]
fn creeper_native_archive_core_actual_traits_and_charge(){
    use crate::{math::Vec3,creeper_finalize,slime_spawn::SchedulerRandom};
    let mut a=Mob::new(MobKind::Creeper,Vec3::new(-3.5,120.,7.5),701);let mut b=Mob::new(MobKind::Creeper,Vec3::new(3.5,120.,7.5),703);
    let mut r=SchedulerRandom::direct_reference_seed(99);
    assert!(creeper_finalize::apply(&mut a,&mut r)&&creeper_finalize::apply(&mut b,&mut r));
    assert!(snapshot(Dimension::Overworld,&[a]).is_none()); // candidate not admitted
    a.positive_ordinary_spawn();b.positive_ordinary_spawn();b.creeper_charged=true;b.health=13.;b.state=MobState::Chase;b.aggro_timer=3.;b.vel=Vec3::new(1.,0.,0.);
    let mut legacy=Mob::new(MobKind::Creeper,Vec3::new(8.5,120.,7.5),705);legacy.creeper_charged=true;
    let saved=snapshot(Dimension::Overworld,&[legacy,b,a]).unwrap();assert_eq!(saved.len(),2);assert!(!saved[0].charged&&saved[1].charged);
    let mut out=vec![legacy];assert!(restore(Dimension::Overworld,&mut out,&saved));assert_eq!(out.len(),3);assert_eq!(snapshot(Dimension::Overworld,&out).unwrap(),saved);
    assert_eq!(out[2].creeper_fuse_progress(),0.);assert_eq!(out[2].health,13.);assert_eq!(out[2].state,MobState::Chase);assert!(out[2].creeper_charged);
    assert_eq!(out[2].def().aggro_range,b.def().aggro_range);assert!(confirmed(&out[1])&&confirmed(&out[2]));assert!(!confirmed(&out[0]));
    assert!(!restore(Dimension::Overworld,&mut out,&saved));assert_eq!(out.len(),3);
    let mut bad=saved.clone();bad[0].traits.follow_modifier=1.;assert!(!restore(Dimension::Overworld,&mut Vec::new(),&bad));
    println!("CREEPER_NATIVE_ARCHIVE_CORE_OK confirmed=1 charged=1 legacy_separate=1 exact_body=1 fuse_reset=1 duplicate_refused=1 malformed_refused=1");
}
