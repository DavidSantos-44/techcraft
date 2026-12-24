//! Isolated core for the verified canonical one-tick instant effect that
//! a Java tipped arrow installs in the active-effects map. It is NOT a
//! new world-save format or a runtime queue yet. The caller owns the
//! living entity's effect iteration order (no invented dual-effect order).
use crate::alchemy::{EffectKind,InstantOutcome,InstantSource,instant_outcome};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct InstantPending(u8);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Offer { Installed, Upgraded, Unchanged }
impl InstantPending {
    fn shift(kind:EffectKind)->Option<u8>{match kind{EffectKind::Healing=>Some(0),EffectKind::Harming=>Some(2),_=>None}}
    pub fn amplifier(self,kind:EffectKind)->Option<u8>{
        let shift=Self::shift(kind)?;
        match self.0>>shift&3 {1=>Some(0),2=>Some(1),_=>None}
    }
    /// Arrow.doPostHurtEffects uses max(1, base_duration/8). Both canonical
    /// instant contents have base duration1, so only duration1 and levels
    /// I/II are admitted. Higher amplifier replaces; same or weaker one-
    /// tick instance cannot extend duration or create a hidden instance.
    pub fn offer(&mut self,kind:EffectKind,amplifier:u8,duration_ticks:u8)->Option<Offer>{
        let shift=Self::shift(kind)?;
        if amplifier>1||duration_ticks!=1{return None;}
        let state=match self.amplifier(kind){
            None=>Offer::Installed,
            Some(current) if amplifier>current=>Offer::Upgraded,
            Some(_)=>return Some(Offer::Unchanged),
        };
        self.0=(self.0&!(3<<shift))|((amplifier+1)<<shift);
        Some(state)
    }
    /// Process exactly once on that living entity's next status tick.
    /// Java's effect tick has Magic source (no direct entity/owner). The
    /// caller must still handle actual damage admission/loot separately.
    pub fn take_at_effect_tick(&mut self,kind:EffectKind,inverted:bool)->Option<InstantOutcome>{
        let shift=Self::shift(kind)?;
        let amplifier=self.amplifier(kind)?;
        self.0&=!(3<<shift);
        instant_outcome(kind,amplifier,1.0,inverted,InstantSource::Magic)
    }
    /// Milk/removal in the same pipeline clears a pending effect before
    /// the next tick, without applying it. No producer wired in this core.
    pub fn clear_kind(&mut self,kind:EffectKind){if let Some(shift)=Self::shift(kind){self.0&=!(3<<shift);}}
    pub fn clear(&mut self){self.0=0;}
    /// Canonical one-byte snapshot for subsequent archive integration.
    /// NBT preserves active effect duration/amplifier, not arrow owner.
    /// Reserved encodings are rejected, not normalized to valid entries.
    pub fn snapshot(self)->u8{self.0}
    pub fn restore(byte:u8)->Option<Self>{
        if byte&0xf0!=0||byte&3==3||(byte>>2)&3==3{None}else{Some(Self(byte))}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn one_tick_merge_and_source(){
        use EffectKind::*;use InstantOutcome::*;
        let mut q=InstantPending::default();
        assert_eq!(q.offer(Healing,0,1),Some(Offer::Installed));
        assert_eq!(q.offer(Healing,1,1),Some(Offer::Upgraded));
        assert_eq!(q.offer(Healing,0,1),Some(Offer::Unchanged));
        assert_eq!(q.offer(Healing,1,1),Some(Offer::Unchanged));
        assert_eq!(q.offer(Harming,0,1),Some(Offer::Installed));
        assert_eq!(q.offer(Poison,0,1),None);
        assert_eq!(q.offer(Harming,2,1),None);
        assert_eq!(q.offer(Harming,0,2),None);
        let mut restored=InstantPending::restore(q.snapshot()).unwrap();
        // One caller-chosen status iteration; core does not predict
        // Java's HashMap ordering for simultaneous distinct effects.
        assert_eq!(restored.take_at_effect_tick(Healing,false),Some(Heal(8.)));
        assert_eq!(restored.take_at_effect_tick(Healing,false),None);
        assert_eq!(restored.take_at_effect_tick(Harming,false),Some(Damage{amount:6.,source:InstantSource::Magic}));
        assert_eq!(restored.take_at_effect_tick(Harming,false),None);
        assert_eq!(restored.snapshot(),0);
        assert_eq!(q.take_at_effect_tick(Harming,true),Some(Heal(4.)));
        assert_eq!(q.take_at_effect_tick(Healing,true),Some(Damage{amount:12.,source:InstantSource::Magic}));
        q.offer(Healing,1,1);q.clear_kind(Healing);
        assert_eq!(q.take_at_effect_tick(Healing,false),None);
        q.offer(Harming,1,1);q.clear();assert_eq!(q.snapshot(),0);
        println!("INSTANT_PENDING_CORE_OK merge_stronger=1 one_tick=1 source_magic=1 inversion=1 removal=1 snapshot=1");
    }
    #[test]
    fn arrow_physical_hit_then_instant_tick_window(){
        use crate::damage_window::{Admission,DamageWindow,MagicAdmission};
        let mut q=InstantPending::default();let mut window=DamageWindow::default();
        assert_eq!(window.admit(7.,false),Some(Admission::Full(7.)));
        q.offer(EffectKind::Harming,0,1);
        window.tick();
        assert_eq!(window.admit_magic(q.take_at_effect_tick(EffectKind::Harming,false).unwrap()),None);
        assert_eq!(q.snapshot(),0); // Refused damage still consumed duration1.
        q.offer(EffectKind::Harming,1,1);
        window.tick();
        assert_eq!(window.admit_magic(q.take_at_effect_tick(EffectKind::Harming,false).unwrap()),
            Some(MagicAdmission{admission:Admission::Difference(5.),source:InstantSource::Magic}));
        assert_eq!(q.snapshot(),0);
        q.offer(EffectKind::Harming,1,1);
        // Fresh entity load resets the transient window, not pending effect.
        let mut q=InstantPending::restore(q.snapshot()).unwrap();let mut window=DamageWindow::fresh_after_nbt();
        assert_eq!(window.admit_magic(q.take_at_effect_tick(EffectKind::Harming,false).unwrap()),
            Some(MagicAdmission{admission:Admission::Full(12.),source:InstantSource::Magic}));
        assert_eq!(q.snapshot(),0);
        println!("INSTANT_PENDING_WINDOW_OK first_refused=1 second_difference=5 snapshot_after_load=12 consumed=3");
    }
    #[test]
    fn canonical_snapshot_strict(){
        let mut valid=0;
        for b in 0..=u8::MAX{
            match InstantPending::restore(b){
                Some(q)=>{valid+=1;assert_eq!(q.snapshot(),b);}
                None=>assert!(b&0xf0!=0||b&3==3||(b>>2)&3==3),
            }
        }
        assert_eq!(valid,9);assert_eq!(std::mem::size_of::<InstantPending>(),1);
        println!("INSTANT_PENDING_SNAPSHOT_OK valid=9 rejected=247 bytes=1 owner=0");
    }
}
