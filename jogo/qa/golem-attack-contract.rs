//! Evidence-only numerical contract for IronGolem Java 1.21.1.
//! Source facts verified from authorized official server/mappings in RAM:
//! IronGolem.createAttributes/doHurtTarget, MeleeAttackGoal every-tick
//! cooldown and admission. No copied code/assets. No runtime hook,
//! sink, RNG/provider, save, mesh, audio, or independent scheduler.
//! Reach/LOS are inputs from a future faithful collision/target pipeline.

pub const HEALTH:f64=100.;
pub const MOVEMENT_SPEED_ATTRIBUTE:f64=0.25;
pub const KNOCKBACK_RESISTANCE:f64=1.;
pub const ATTACK_DAMAGE_ATTRIBUTE:f32=15.;
pub const STEP_HEIGHT:f64=1.;
pub const MELEE_GOAL_SPEED:f64=1.;
pub const MELEE_LONG_MEMORY:bool=true;
pub const MELEE_INTERVAL_TICKS:u8=20;
pub const ATTACK_ANIMATION_TICKS:u8=10;
pub const ATTACK_ENTITY_EVENT:u8=4;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GoalStep{pub remaining:u8,pub admitted:bool}
/// A pure observed-goal step, not an installed clock. Reset occurs before
/// the target's hurt admission, even if that later rejects the attack.
pub fn goal_step(remaining:u8,within_melee_range:bool,line_of_sight:bool)->Option<GoalStep>{
    if remaining>MELEE_INTERVAL_TICKS{return None;}
    let remaining=remaining.saturating_sub(1);
    let admitted=remaining==0&&within_melee_range&&line_of_sight;
    Some(GoalStep{remaining:if admitted{MELEE_INTERVAL_TICKS}else{remaining},admitted})
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct AttackIntent{
    pub raw_damage:f32,
    pub animation_ticks:u8,
    pub entity_event:u8,
    pub sound_volume:f32,
    pub sound_pitch:f32,
}
/// The integer uniform sample is supplied by a separately proven provider.
/// It is NOT generated, guessed or reseeded here; invalid samples refuse.
/// Java float-to-int truncation/saturation is represented by the Rust cast
/// only for this finite nonnegative input domain.
pub fn intent(base_damage:f32,uniform_draw:Option<u32>)->Option<AttackIntent>{
    if !base_damage.is_finite()||base_damage<0.{return None;}
    let bound=base_damage as i32;
    let raw_damage=if bound>0{
        let draw=uniform_draw?;
        if draw>=bound as u32{return None;}
        base_damage/2.+draw as f32
    }else{
        if uniform_draw.is_some(){return None;}
        base_damage
    };
    Some(AttackIntent{raw_damage,animation_ticks:ATTACK_ANIMATION_TICKS,
        entity_event:ATTACK_ENTITY_EVENT,sound_volume:1.,sound_pitch:1.})
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct HurtReaction{
    /// Extra vertical velocity, in Java blocks/tick, *after* the target's
    /// admitted hurt. Does NOT replace normal target hurt/knockback.
    pub extra_y:f64,
    pub extra_x:f64,
    pub extra_z:f64,
    pub server_post_hit_enchantments:bool,
}
pub fn reaction(hurt_admitted:bool,knockback_resistance:Option<f64>,server_level:bool)->Option<HurtReaction>{
    if !hurt_admitted{return Some(HurtReaction{extra_y:0.,extra_x:0.,extra_z:0.,server_post_hit_enchantments:false});}
    let r=knockback_resistance.unwrap_or(0.);
    if !r.is_finite(){return None;}
    let extra_y=f64::from(0.4f32)*(1.-r).max(0.);
    if !extra_y.is_finite(){return None;}
    Some(HurtReaction{extra_y,extra_x:0.,extra_z:0.,server_post_hit_enchantments:server_level})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_damage_draw_and_admission_evidence(){
        let mut draws=0;
        for n in 0..15{
            let i=intent(ATTACK_DAMAGE_ATTRIBUTE,Some(n)).unwrap();
            assert_eq!(i.raw_damage,7.5+n as f32);assert_eq!((i.animation_ticks,i.entity_event),(10,4));
            assert_eq!((i.sound_volume,i.sound_pitch),(1.,1.));draws+=1;
        }
        assert!(intent(15.,Some(15)).is_none());assert!(intent(15.,None).is_none());
        assert!(intent(0.75,Some(0)).is_none());assert_eq!(intent(0.75,None).unwrap().raw_damage,0.75);
        assert_eq!(intent(0.,None).unwrap().raw_damage,0.);
        for n in 0..3{assert_eq!(intent(3.75,Some(n)).unwrap().raw_damage,1.875+n as f32);}
        assert!(intent(3.75,Some(3)).is_none());
        for invalid in [-1.,f32::NAN,f32::INFINITY,f32::NEG_INFINITY]{assert!(intent(invalid,None).is_none());}
        let mut remaining=0;let mut admissions=Vec::new();
        for tick in 0..=40{let step=goal_step(remaining,true,true).unwrap();remaining=step.remaining;if step.admitted{admissions.push(tick);}}
        assert_eq!(admissions,[0,20,40]);assert_eq!(remaining,20);
        assert_eq!(goal_step(1,false,true),Some(GoalStep{remaining:0,admitted:false}));
        assert_eq!(goal_step(0,true,false),Some(GoalStep{remaining:0,admitted:false}));
        assert_eq!(goal_step(0,true,true),Some(GoalStep{remaining:20,admitted:true}));
        assert!(goal_step(21,true,true).is_none());
        let lift=f64::from(0.4f32);
        for (r,expected) in [(None,lift),(Some(0.),lift),(Some(0.5),lift*0.5),(Some(1.),0.),(Some(2.),0.)]{
            let got=reaction(true,r,true).unwrap();assert_eq!(got.extra_y.to_bits(),expected.to_bits());
            assert_eq!((got.extra_x,got.extra_z),(0.,0.));assert!(got.server_post_hit_enchantments);
        }
        assert!(!reaction(true,None,false).unwrap().server_post_hit_enchantments);
        assert!(reaction(true,Some(f64::NAN),true).is_none());
        let reject=reaction(false,Some(f64::NAN),true).unwrap();assert_eq!(reject.extra_y,0.);assert!(!reject.server_post_hit_enchantments);
        println!("GOLEM_ATTACK_CONTRACT_OK raw_draws={} min=7.5 max=21.5 fractional=1 invalid_refused=1 interval=20 range_los=1 animation=10 event=4 lift_exact=5 rejected_lift0=1 server_hook=1 rng_provider=unbound runtime=0",draws);
    }
}
