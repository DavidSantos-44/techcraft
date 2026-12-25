//! Native black resident cat body, distinct from the signed cat arena.
//! The structure marker is saved already, but the common MobKind::Cat
//! body previously was omitted on reload. This is the state kernel only;
//! normal save and App integration are separate gates.
use crate::{alchemy::EffectSet,math::IVec3,mobs::{Mob,MobKind,MobState}};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{
    pub id:u64,pub rng:u64,pub home:Option<IVec3>,pub state:MobState,
    pub effects:EffectSet,pub floats:[f32;18],
}
pub(crate) const CAP:usize=256;
fn home_valid(p:IVec3)->bool{
    let l=crate::dimension::WORLD_LIMIT as u32;
    p.x.unsigned_abs()<=l&&p.z.unsigned_abs()<=l&&(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)
}
pub(crate) fn valid(rows:&[Record])->bool{
    let mut ids=std::collections::HashSet::new();
    rows.len()<=CAP&&rows.iter().all(|r|{
        r.id!=0&&r.rng!=0&&ids.insert(r.id)&&r.home.is_none_or(home_valid)
        &&r.floats.into_iter().all(f32::is_finite)
        &&r.floats[0].abs()<=30_000_010.&&r.floats[1].abs()<=1_000_000.&&r.floats[2].abs()<=30_000_010.
        &&r.floats[7]>0.&&r.floats[7]<=crate::mobs::mob_def(MobKind::Cat).max_health
        &&r.floats[8..12].iter().all(|v|*v>=0.)&&r.floats[12..15].iter().all(|v|*v>=-1.)
        &&r.effects.iter().all(|e|!e.kind.is_instant()&&e.remaining.is_finite()&&e.remaining>0.&&e.tick_accum.is_finite()&&e.tick_accum>=0.)
    })
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{
    let mut rows:Vec<_>=mobs.iter().filter_map(Mob::hut_cat_record).collect();
    rows.sort_unstable_by_key(|r|r.id);rows
}
pub(crate) fn restore(mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(rows.iter().copied().map(Mob::from_hut_cat_record));true
}

#[cfg(test)]
#[test]
fn hut_cat_native_body_roundtrip_and_duplicate_refusal(){
    use crate::math::Vec3;
    let mut a=Mob::new(MobKind::Cat,Vec3::new(-14.5,130.,18.5),73);
    a.home_center=Some(IVec3::new(-16,127,18));a.state=MobState::Wander;a.vel=Vec3::new(0.2,0.,-0.1);
    a.health=7.;a.walk_phase=1.2;a.think_timer=0.7;a.wander_dir=Vec3::new(0.5,0.,-0.5);
    a.age=6.;a.hurt_timer=0.1;a.burn_timer=0.15;a.attack_cooldown=0.2;
    let mut b=Mob::new(MobKind::Cat,Vec3::new(5.,140.,3.),191);b.health=0.;
    let rows=snapshot(&[a,b,Mob::new(MobKind::Witch,Vec3::ZERO,404)]);
    assert_eq!(rows.len(),1);assert!(valid(&rows));let mut mobs=Vec::new();assert!(restore(&mut mobs,&rows));
    assert_eq!(snapshot(&mobs),rows);let before=mobs.len();assert!(!restore(&mut mobs,&rows));assert_eq!(mobs.len(),before);
    let mut bad=rows[0];bad.floats[7]=11.;assert!(!valid(&[bad]));bad=rows[0];bad.floats[0]=f32::NAN;assert!(!valid(&[bad]));
    assert!(!valid(&[rows[0],rows[0]]));
    println!("HUT_CAT_NATIVE_BODY_OK live=1 dead_omitted=1 witch_separate=1 stable_id_rng_home_state=1 duplicate_refused=1");
}
