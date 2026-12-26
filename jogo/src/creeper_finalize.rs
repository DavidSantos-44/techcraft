//! Creeper inherits generic Mob.finalizeSpawn in Java 1.21.1. Actual
//! permanent follow-range modifier (triangular, NOT Gaussian) and handed
//! state. This candidate is not inserted by the scheduler or saved yet.
use crate::{mobs::{Mob,MobKind},slime_spawn::{NaturalDraws,SchedulerRandom}};
const SPREAD:f64=0.11485000000000001;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Traits{pub follow_modifier:f64,pub left_handed:bool}
impl Traits{
    pub(crate) fn valid(self)->bool{self.follow_modifier.is_finite()&&self.follow_modifier.abs()<=SPREAD}
    pub(crate) fn follow_range(self)->f64{16.+16.*self.follow_modifier}
}
pub(crate) trait FinalizeDraws:NaturalDraws{fn double(&mut self)->Option<f64>;}
impl FinalizeDraws for SchedulerRandom{fn double(&mut self)->Option<f64>{Some(self.next_double())}}
/// The selected entity's yaw precedes the generic finalizer. Existing
/// modifier skips the two doubles, but handedness is selected anew.
pub(crate) fn sample(existing:Option<f64>,rng:&mut impl FinalizeDraws)->Option<(f32,Traits)>{
    let yaw=rng.unit()?;if !(0.0..1.0).contains(&yaw){return None;}
    let follow_modifier=if let Some(v)=existing{
        if !v.is_finite()||v.abs()>SPREAD{return None;}v
    }else{
        let a=rng.double()?;let b=rng.double()?;
        if !(0.0..1.0).contains(&a)||!(0.0..1.0).contains(&b){return None;}
        SPREAD*(a-b)
    };
    let handed=rng.unit()?;if !(0.0..1.0).contains(&handed){return None;}
    Some((yaw*360.,Traits{follow_modifier,left_handed:handed<0.05f32}))
}
/// Convert Java yaw (zero toward +Z) into the existing engine convention
/// (zero toward -Z). This is not a movement physics retune.
pub(crate) fn apply(body:&mut Mob,rng:&mut impl FinalizeDraws)->bool{
    if body.kind!=MobKind::Creeper{return false;}
    let Some((yaw,traits))=sample(body.native_creeper_traits().map(|t|t.follow_modifier),rng)else{return false;};
    if !body.set_native_creeper_traits(traits){return false;}
    body.yaw=(std::f32::consts::PI-yaw.to_radians()).rem_euclid(std::f32::consts::TAU);
    true
}
#[test]
fn creeper_finalize_native_exact_java_random_and_next_draw(){
    let mut bytes=Vec::new();let mut count=0;let mut left=0;
    for i in 0..8192u64{for existing in [false,true]{
        let seed=i.wrapping_mul(0x9e3779b97f4a7c15)^(1u64<<63);
        let mut rng=SchedulerRandom::direct_reference_seed(seed);
        let (yaw,traits)=sample(existing.then_some(0.03125),&mut rng).unwrap();
        assert!(traits.valid());if traits.left_handed{left+=1;}
        bytes.extend(yaw.to_le_bytes());bytes.extend(traits.follow_modifier.to_le_bytes());bytes.extend(traits.follow_range().to_le_bytes());
        bytes.push(u8::from(traits.left_handed));bytes.extend(rng.bounded(997).unwrap().to_le_bytes());count+=1;
    }}
    let sha=crate::updater::sha256_hex(&bytes);assert_eq!((count,left),(16384,853));
    assert_eq!(sha,"338a36e78115f1993422fade4c521a24689e29792ce0ed7f6f97310067401cd8");
    println!("CREEPER_FINALIZE_JAVA_OK rows={count} left={left} sha={sha} existing_skip2=1 next_draw=1");
}
#[test]
fn creeper_finalize_native_real_body_aggro_and_legacy_unchanged(){
    use crate::math::Vec3;
    let mut original=Mob::new(MobKind::Creeper,Vec3::new(5.5,150.,5.5),81);
    let mut rng=SchedulerRandom::direct_reference_seed(901);
    let mut invalid=Mob::new(MobKind::Zombie,Vec3::ZERO,83);assert!(!apply(&mut invalid,&mut rng));
    let mut expected=SchedulerRandom::direct_reference_seed(901);let (yaw,traits)=sample(None,&mut expected).unwrap();
    assert!(original.native_creeper_traits().is_none());assert_eq!(original.def().aggro_range,16.);
    assert!(apply(&mut original,&mut rng));assert_eq!(original.native_creeper_traits(),Some(traits));
    assert_eq!(original.def().aggro_range,traits.follow_range()as f32);assert_eq!(original.health,20.);
    assert_eq!(original.yaw,(std::f32::consts::PI-yaw.to_radians()).rem_euclid(std::f32::consts::TAU));
    let second=sample(Some(traits.follow_modifier),&mut expected).unwrap().1;
    assert!(apply(&mut original,&mut rng));assert_eq!(original.native_creeper_traits(),Some(second));
    assert_eq!(rng.bounded(997),expected.bounded(997));
    let prev=original.native_creeper_traits();assert!(!original.set_native_creeper_traits(Traits{follow_modifier:0.9,left_handed:false}));assert_eq!(original.native_creeper_traits(),prev);
    let legacy=Mob::new(MobKind::Creeper,Vec3::ZERO,81);assert_eq!(legacy.def().aggro_range,16.);assert!(legacy.native_creeper_traits().is_none());
    println!("CREEPER_FINALIZE_BODY_OK real_range=1 yaw_axes=1 existing_modifier_retained=1 legacy_unchanged=1 no_insertion=1");
}
