//! Private snowball thrown-source damage sandbox. The actual game and
//! all ordinary Mob::hurt/armor paths remain untouched. This is only the
//! verified unblocked, living, unarmored, effect-free, nonlethal domain.
//! Combat AI, shields, armor wear, death/loot, arbitrary sources, random
//! horizontal fallback and damage persistence are not enabled.
use crate::{damage_window::{DamageWindow,Admission},mobs::{Mob,MobKind},math::Vec3,player_snowball_qa::PlayerSnowball};
/// Source identity is separate from entity kind and damage amount.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ThrownSource{pub projectile_id:u64,pub player_owner_id:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Eligibility{VerifiedBareUnblocked,Unsupported}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct HitReceipt{
    pub source:ThrownSource,pub raw:f32,pub admission:Option<Admission>,pub health_lost:f32,
    pub full_hurt_presentation:bool,pub knocked:bool,pub panic_cause:bool,
    pub owner_credit_ticks:u8,pub event:u8,pub discard:bool,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Sandbox{
    target:u64,pub window:DamageWindow,pub hurt_ticks:u8,pub last_source:Option<ThrownSource>,pub last_source_tick:Option<u64>,
    /// Initial Java lastHurtByPlayerTime=100; expiry and AI are not
    /// implemented by this sandbox, nor is it read by normal mob logic.
    pub owner_credit_on_hit:u8,
}
impl Sandbox{
    pub fn new(mob:&Mob)->Self{Self{target:mob.id,window:DamageWindow::default(),hurt_ticks:0,last_source:None,last_source_tick:None,owner_credit_on_hit:0}}
    pub fn tick(&mut self,mob:&mut Mob)->bool{
        if mob.id!=self.target{return false;}self.window.tick();self.hurt_ticks=self.hurt_ticks.saturating_sub(1);
        mob.hurt_timer=f32::from(self.hurt_ticks)/20.;true
    }
}
/// 1.21.1 Projectile returns delta x/z; LivingEntity negates both before
/// knockback(strength, x, z). Knockback subtracts the normalized input,
/// thus the target moves WITH projectile horizontal travel. Exact
/// Java source strength is float 0.4 converted to double; vertical cap
/// is double 0.4. The random near-zero direction branch is not modeled.
/// Units here are Java blocks/game-tick, not the engine's blocks/second.
pub fn knockback(old:[f64;3],delta:[f64;3],grounded:bool,resistance:f64)->Option<([f64;3],bool)>{
    if !old.iter().chain(delta.iter()).all(|x|x.is_finite())||!(0.0..=1.0).contains(&resistance){return None;}
    let strength=f64::from(0.4_f32)*(1.-resistance);
    if strength<=0.{return Some((old,false));}
    let sq=delta[0]*delta[0]+delta[2]*delta[2];
    if !sq.is_finite()||sq<f64::from(1.0e-5_f32){return None;}
    let length=sq.sqrt();
    let dx=delta[0]/length*strength;let dz=delta[2]/length*strength;
    let out=[old[0]/2.+dx,if grounded{(old[1]/2.+strength).min(0.4)}else{old[1]},old[2]/2.+dz];
    out.iter().all(|x|x.is_finite()).then_some((out,true))
}
/// Mutates the actual Mob health, velocity and hurt presentation only
/// in an explicitly verified sandbox. Source, panic tag and owner
/// attribution are carried in the QA receipt/side state, never faked as
/// an AI action. No common combat path calls this function.
pub fn hit(mob:&mut Mob,state:&mut Sandbox,snowball:PlayerSnowball,source:ThrownSource,
    eligibility:Eligibility,grounded:bool,resistance:f64,game_tick:u64)->Option<HitReceipt>{
    if eligibility!=Eligibility::VerifiedBareUnblocked||state.target!=mob.id||source.projectile_id==0||source.player_owner_id==0
        ||!matches!(mob.kind,MobKind::Blaze|MobKind::Cow)||!mob.effects.is_empty()
        ||!mob.health.is_finite()||mob.health<=0.||!crate::vehicle::finite(mob.vel)
        ||snowball.item.item!=crate::item::ITEM_SNOWBALL||snowball.item.count!=1||!snowball.has_been_shot
        ||!snowball.flight.position.iter().chain(snowball.flight.motion.iter()).all(|v|v.is_finite())
        ||!(0.0..=1.0).contains(&resistance)
        ||state.last_source_tick.is_some_and(|last|game_tick<last){return None;}
    let impact=snowball.hit_entity(mob.kind);let raw=impact.raw_damage;
    // Lethal hits require death/totem/loot provenance, not represented
    // here. Never lower health to zero and leave an undecided entity.
    if mob.health<=raw{return None;}
    let mut next=*state;
    let Some(admission)=next.window.admit_thrown(raw)else{
        return Some(HitReceipt{source,raw,admission:None,health_lost:0.,full_hurt_presentation:false,knocked:false,
            panic_cause:false,owner_credit_ticks:0,event:impact.event,discard:impact.discard});
    };
    let (amount,full)=match admission{Admission::Full(a)=>(a,true),Admission::Difference(a)=>(a,false)};
    let mut vel=mob.vel;let mut knocked=false;
    if full{
        let old=[f64::from(vel.x)/20.,f64::from(vel.y)/20.,f64::from(vel.z)/20.];
        let (v,k)=knockback(old,snowball.flight.motion,grounded,resistance)?;
        vel=Vec3::new((v[0]*20.)as f32,(v[1]*20.)as f32,(v[2]*20.)as f32);
        if !crate::vehicle::finite(vel){return None;}knocked=k;next.hurt_ticks=10;
    }
    // The verified unarmored/zero-absorption/effect-free domain does
    // not need or alter any ordinary armor or protection path. Zero
    // damage still admits, sets presentation, attribution and impulse.
    let old_health=mob.health;
    mob.health-=amount;mob.vel=vel;
    if full{mob.hurt_timer=0.5;}
    next.last_source=Some(source);next.last_source_tick=Some(game_tick);next.owner_credit_on_hit=100;
    *state=next;
    Some(HitReceipt{source,raw,admission:Some(admission),health_lost:old_health-mob.health,
        full_hurt_presentation:full,knocked,panic_cause:true,owner_credit_ticks:100,event:impact.event,discard:impact.discard})
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ItemRegistry,ItemStack,ITEM_SNOWBALL},survival::SurvivalState};
    fn shot()->PlayerSnowball{
        let reg=ItemRegistry::new();let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_SNOWBALL,1));
        PlayerSnowball::use_held(&mut s,&reg,[1.,80.,1.],[1.,0.,0.],[0.5;6],[0.;3],true).unwrap().advance_clear(false,true).unwrap()
    }
    fn src(i:u64)->ThrownSource{ThrownSource{projectile_id:i,player_owner_id:9}}
    fn near(a:f32,b:f32){assert!((a-b).abs()<1e-5,"{a} != {b}");}
    #[test]
    fn snowball_thrown_qa_zero_and_blaze_actual_mob_sandbox(){
        let s=shot();let bare=Eligibility::VerifiedBareUnblocked;
        let mut blaze=Mob::new(MobKind::Blaze,Vec3::new(4.,80.,1.),81);
        let mut b=Sandbox::new(&blaze);let hp=blaze.health;
        blaze.vel=Vec3::new(4.,2.,-2.);let r=hit(&mut blaze,&mut b,s,src(1),bare,true,0.,1).unwrap();
        assert_eq!(r.admission,Some(Admission::Full(3.)));assert_eq!(blaze.health,hp-3.);assert_eq!(r.health_lost,3.);
        assert_eq!(b.window.remaining(),20);assert_eq!(b.hurt_ticks,10);assert_eq!(blaze.hurt_timer,0.5);
        near(blaze.vel.x,10.);near(blaze.vel.y,8.);near(blaze.vel.z,-1.);
        assert!(r.knocked&&r.full_hurt_presentation&&r.panic_cause);assert_eq!(b.last_source,Some(src(1)));assert_eq!(r.owner_credit_ticks,100);
        let saved=(blaze.health,blaze.vel,blaze.hurt_timer,b);
        let repeated=hit(&mut blaze,&mut b,s,src(2),bare,true,0.,2).unwrap();assert!(repeated.admission.is_none());assert_eq!((blaze.health,blaze.vel,blaze.hurt_timer,b),saved);
        assert_eq!((repeated.event,repeated.discard),(3,true)); // snowball still impacts if hurt refuses
        for _ in 0..10{assert!(b.tick(&mut blaze));}
        assert_eq!(b.window.remaining(),10);assert_eq!(b.hurt_ticks,0);
        assert_eq!(hit(&mut blaze,&mut b,s,src(3),bare,false,0.,12).unwrap().admission,Some(Admission::Full(3.)));
        assert_eq!(blaze.health,hp-6.);near(blaze.vel.y,8.); // airborne vertical unchanged
        let mut cow=Mob::new(MobKind::Cow,Vec3::new(4.,80.,2.),82);let mut c=Sandbox::new(&cow);let health=cow.health;
        let zero=hit(&mut cow,&mut c,s,src(4),bare,true,0.,1).unwrap();assert_eq!(zero.admission,Some(Admission::Full(0.)));
        assert_eq!(cow.health,health);assert_eq!(zero.health_lost,0.);assert_eq!(cow.hurt_timer,0.5);near(cow.vel.x,8.);near(cow.vel.y,8.);
        assert!(zero.knocked&&zero.panic_cause&&zero.full_hurt_presentation);assert_eq!(c.last_source,Some(src(4)));assert_eq!(zero.owner_credit_ticks,100);
        let unchanged=(cow.health,cow.vel,cow.hurt_timer,c);
        let second=hit(&mut cow,&mut c,s,src(5),bare,true,0.,2).unwrap();assert!(second.admission.is_none());assert_eq!((cow.health,cow.vel,cow.hurt_timer,c),unchanged);
        for _ in 0..10{c.tick(&mut cow);}
        let next=hit(&mut cow,&mut c,s,src(6),bare,true,1.,12).unwrap();assert_eq!(next.admission,Some(Admission::Full(0.)));assert!(!next.knocked);assert_eq!(cow.health,health);
        let mut ordinary=DamageWindow::default();assert_eq!(ordinary.admit(0.,false),None); // common path untouched
        println!("SNOWBALL_THROWN_ACTUAL_MOB_QA_OK blaze3=2 zero0=2 hurt10=1 window20=1 attribution=1 panic_tag=1 kb_ground=1 kb_air=1 kb_resistance=1 repeated_refused=2 impact_discard=1 common_zero_unchanged=1");
    }
    #[test]
    fn snowball_thrown_qa_differential_and_unsupported_unchanged(){
        let s=shot();let bare=Eligibility::VerifiedBareUnblocked;let mut m=Mob::new(MobKind::Blaze,Vec3::new(4.,80.,1.),83);let mut st=Sandbox::new(&m);
        // A verified preexisting 1.5 hit in the active window. Test
        // difference without restarting presentation or knockback.
        st.window.admit(1.5,false).unwrap();st.hurt_ticks=6;m.hurt_timer=0.3;m.health-=1.5;
        let before=(m.health,m.vel,m.hurt_timer);let r=hit(&mut m,&mut st,s,src(1),bare,true,0.,2).unwrap();
        assert_eq!(r.admission,Some(Admission::Difference(1.5)));assert!(!r.knocked&&!r.full_hurt_presentation);assert_eq!(m.health,before.0-1.5);assert_eq!((m.vel,m.hurt_timer),(before.1,before.2));assert_eq!(st.hurt_ticks,6);
        let before=(m.health,m.vel,m.hurt_timer,st);
        assert!(hit(&mut m,&mut st,s,src(2),Eligibility::Unsupported,true,0.,3).is_none());
        assert!(hit(&mut m,&mut st,s,src(0),bare,true,0.,3).is_none());
        assert!(hit(&mut m,&mut st,s,src(2),bare,true,0.,1).is_none());
        assert_eq!((m.health,m.vel,m.hurt_timer,st),before);
        assert!(knockback([0.;3],[0.,1.,0.],true,0.).is_none());assert!(knockback([0.;3],[1.,0.,0.],true,f64::NAN).is_none());
        let mut other=Mob::new(MobKind::Skeleton,Vec3::new(1.,80.,1.),84);let mut o=Sandbox::new(&other);assert!(hit(&mut other,&mut o,s,src(3),bare,true,0.,3).is_none());
        let mut lethal=Mob::new(MobKind::Blaze,Vec3::new(1.,80.,1.),85);lethal.health=3.;let mut l=Sandbox::new(&lethal);assert!(hit(&mut lethal,&mut l,s,src(4),bare,true,0.,3).is_none());assert_eq!(lethal.health,3.);
        let mut protected=Mob::new(MobKind::Blaze,Vec3::new(1.,80.,1.),86);protected.effects.apply(crate::alchemy::EffectKind::Resistance,0,20.);let mut p=Sandbox::new(&protected);
        let saved=(protected.health,protected.vel,protected.effects,p);assert!(hit(&mut protected,&mut p,s,src(5),bare,true,0.,3).is_none());assert_eq!((protected.health,protected.vel,protected.effects,p),saved);
        println!("SNOWBALL_THROWN_DIFFERENTIAL_QA_OK positive_delta=1 no_restart=1 unsupported_refused=8 no_mutation=1 protected_unchanged=1 random_fallback_refused=1 lethal_refused=1");
    }
}
