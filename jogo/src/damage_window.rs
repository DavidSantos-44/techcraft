//! Java 1.21.1 LivingEntity.hurt admission, after a source's preliminary
//! checks/adjustment and before actual damage reductions. This deliberately
//! does not install a global runtime policy or serialize transient state.
use crate::alchemy::{InstantOutcome,InstantSource};
pub const INVULNERABLE_TICKS:u8=20;
pub const DIFFERENTIAL_UNTIL:u8=10;
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct DamageWindow { remaining:u8,last_hurt:f32 }
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Admission {
    /// Normal hit: new invulnerability window and hurt presentation.
    Full(f32),
    /// During first half: only the positive difference reaches damage;
    /// the existing window/presentation is not restarted.
    Difference(f32),
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct MagicAdmission { pub admission:Admission,pub source:InstantSource }
impl DamageWindow {
    pub fn remaining(self)->u8{self.remaining}
    pub fn last_hurt(self)->f32{self.last_hurt}
    pub fn tick(&mut self){self.remaining=self.remaining.saturating_sub(1)}
    /// Existing motor must supply positive finite adjusted damage. Zero,
    /// negative, NaN, arbitrary custom sources and other eligibility
    /// checks are not modeled by this isolated window.
    pub fn admit(&mut self,amount:f32,bypasses_cooldown:bool)->Option<Admission>{
        if !amount.is_finite()||amount<=0.{return None;}
        if self.remaining>DIFFERENTIAL_UNTIL&&!bypasses_cooldown{
            if amount<=self.last_hurt{return None;}
            let difference=amount-self.last_hurt;
            self.last_hurt=amount;
            Some(Admission::Difference(difference))
        }else{
            self.last_hurt=amount;self.remaining=INVULNERABLE_TICKS;
            Some(Admission::Full(amount))
        }
    }
    /// Java 1.21.1 LivingEntity.hurt: a shield-admitted positive
    /// hit becomes zero BEFORE the ordinary differential window.
    /// At <=10 it starts a new zero-last-hurt window; at >10 a
    /// zero cannot exceed last_hurt. Do not broaden generic zero
    /// admission for unrelated sources.
    #[cfg(feature="qa-creeper-game-damage-admission")]
    pub(crate) fn admit_blocked_zero(&mut self)->Option<Admission>{
        if self.remaining>DIFFERENTIAL_UNTIL{return None;}
        self.last_hurt=0.;self.remaining=INVULNERABLE_TICKS;
        Some(Admission::Full(0.))
    }
    /// Verified magic/indirect_magic do NOT bypass cooldown. Preserve
    /// source on accepted damage only; a heal is not a damage event, and
    /// a refused damage event never fabricates an attacker.
    pub fn admit_magic(&mut self,outcome:InstantOutcome)->Option<MagicAdmission>{
        let InstantOutcome::Damage{amount,source}=outcome else{return None;};
        self.admit(amount,false).map(|admission|MagicAdmission{admission,source})
    }
    /// Java serializes HurtTime (presentation), Health, active_effects,
    /// etc. but not invulnerableTime/lastHurt. This helper represents
    /// freshly constructed/reloaded entity state, not the presentation.
    pub fn fresh_after_nbt()->Self{Self::default()}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endgame::ProjectileOrigin;
    #[test]
    fn vanilla_differential_boundaries(){
        let mut w=DamageWindow::default();assert_eq!(w.admit(5.,false),Some(Admission::Full(5.)));
        assert_eq!(w.remaining(),20);
        let before=w;
        for amount in [1.,5.,0.,-1.,f32::NAN,f32::INFINITY]{assert_eq!(w.admit(amount,false),None);}
        assert_eq!(w,before);
        assert_eq!(w.admit(8.,false),Some(Admission::Difference(3.)));assert_eq!(w.remaining(),20);
        assert_eq!(w.last_hurt(),8.);
        for _ in 0..9{w.tick();}assert_eq!(w.remaining(),11);
        assert_eq!(w.admit(9.,false),Some(Admission::Difference(1.)));assert_eq!(w.remaining(),11);
        w.tick();assert_eq!(w.remaining(),10);assert_eq!(w.admit(2.,false),Some(Admission::Full(2.)));
        assert_eq!(w.admit(1.,true),Some(Admission::Full(1.)));assert_eq!(w.remaining(),20);
        for _ in 0..20{w.tick();}assert_eq!(w.remaining(),0);
        assert_eq!(w.admit(0.5,false),Some(Admission::Full(0.5)));
        println!("DAMAGE_WINDOW_OK full=20 differential_gt10=1 at10_full=1 bypass_resets=1 refused_unchanged=1");
    }
    #[test]
    fn magic_admission_carries_actual_owner_only(){
        use InstantSource::*;use InstantOutcome::*;
        let mut w=DamageWindow::default();
        assert_eq!(w.admit(7.,false),Some(Admission::Full(7.)));
        assert_eq!(w.admit_magic(Heal(8.)),None);
        assert_eq!(w.admit_magic(Damage{amount:6.,source:Magic}),None);
        let owner=IndirectMagic{owner:ProjectileOrigin::Unknown};
        assert_eq!(w.admit_magic(Damage{amount:12.,source:owner}),Some(MagicAdmission{admission:Admission::Difference(5.),source:owner}));
        let player=IndirectMagic{owner:ProjectileOrigin::Player};
        assert_eq!(w.admit_magic(Damage{amount:12.,source:player}),None);
        for _ in 0..10{w.tick();}
        assert_eq!(w.admit_magic(Damage{amount:2.,source:player}),Some(MagicAdmission{admission:Admission::Full(2.),source:player}));
        let recovered=DamageWindow::fresh_after_nbt();assert_eq!(recovered,DamageWindow::default());
        assert_eq!(recovered.remaining(),0);assert_eq!(recovered.last_hurt(),0.);
        println!("DAMAGE_MAGIC_WINDOW_OK refused=1 diff=5 unknown_preserved=1 player=1 heal_no_damage=1 nbt_transient=1");
    }
}
