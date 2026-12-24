//! Omen state machine for the existing isolated QA feature (Java 1.21.1).
//! ONE clock owned by the caller, never Native save or App. Evidence:
//! official Java 1.21 launch notes: Ominous Bottle grants 100 min,
//! Raid Omen 30 s at acquisition position, Trial Omen 15 min per level;
//! milk cancels Raid Omen. No new ItemIds or save versions.
use crate::{
    camara_desafio::PRESSAGIO, cerco::{Estado,Evento},
    item::{ItemRegistry,ItemStack}, math::{IVec3,Vec3},
    milk::{BucketUse,finish_drinking}, mobs::{Mob,MobKind},
    shell::Difficulty, survival::{GameMode,SurvivalState}, world::World,
};

pub const BAD_TICKS: u32 = 120_000;
pub const RAID_TICKS: u16 = 600;
pub const TRIAL_TICKS_PER_LEVEL: u32 = 18_000;

pub fn trial_ticks_for_level(level:u8)->Option<u32>{
    (1..=5).contains(&level).then_some(TRIAL_TICKS_PER_LEVEL*u32::from(level))
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Phase {
    None,
    Bad{level:u8,ticks:u32},
    Raid{level:u8,ticks:u16,origin:Vec3,center:IVec3},
    Trial{level:u8,ticks:u32},
}

/// No second independent Bad/Raid/Trial timer. Private storage prevents
/// invalid state injection; callers observe a copy of the current phase.
#[derive(Debug)]
pub struct Omen { phase: Phase }
impl Default for Omen { fn default()->Self{Self{phase:Phase::None}} }

/// Expiration is a single event, moved rather than copied. Raid activation
/// uses the original saved location, not the player's current coordinate.
#[derive(Debug,PartialEq)]
pub enum Expired { None, Bad, Trial, Raid(RaidExpiry) }
#[derive(Debug,PartialEq)]
pub struct RaidExpiry { level:u8, origin:Vec3, center:IVec3 }
impl RaidExpiry {
    pub fn origin(&self)->Vec3{self.origin}
    pub fn center(&self)->IVec3{self.center}
    pub fn level(&self)->u8{self.level}
    /// Reuse cerco's real wave initialization. Resident, still valid village
    /// only, with its existing POI approximation; exact Java POI admission
    /// and absent/unloaded village behavior are outside this QA domain.
    pub fn activate(self, raid:&mut Estado, w:&World, d:Difficulty, mobs:&[Mob])->Evento {
        raid.qa_omen_iniciar(w,self.origin,self.center,d,mobs)
    }
}

impl Omen {
    pub fn phase(&self)->Phase{self.phase}
    pub fn clear(&mut self)->bool {
        let did=self.phase!=Phase::None;self.phase=Phase::None;did
    }
    /// A level confirmed externally; the current QA bottle carries only
    /// level I. Overlapping/reapplication effects are not inferred.
    pub fn grant_verified_bad(&mut self, level:u8)->bool {
        if self.phase!=Phase::None || !(1..=5).contains(&level){return false;}
        self.phase=Phase::Bad{level,ticks:BAD_TICKS};true
    }
    /// Verified finished-use event: bottle breaks (no empty glass returned).
    /// Only Survival level I is admitted, not speculative variant metadata or
    /// creative use. Caller owns the start/stop drink animation and timing.
    pub fn consume_bottle_level_one(&mut self,p:&mut SurvivalState,r:&ItemRegistry)->bool {
        if self.phase!=Phase::None || p.mode!=GameMode::Survival {return false;}
        let Some(stack)=p.inventory.held() else{return false;};
        if stack.item!=PRESSAGIO || !(1..=r.max_stack(PRESSAGIO)).contains(&stack.count)
            || r.get(PRESSAGIO).is_none(){return false;}
        if !p.inventory.consume_from(p.inventory.selected,1){return false;}
        self.grant_verified_bad(1)
    }
    /// Captain outside raid drops a bottle, never applies Bad Omen.
    /// The existing QA item has no variant; caller confirms level I for
    /// this controlled test. Natural level roll is not invented.
    pub fn captain_bottle_level_one(
        &self, dead:&Mob, raid:&Estado, registry:&ItemRegistry
    )->Option<ItemStack>{
        (dead.kind==MobKind::Pillager && dead.cerco.capitao && !dead.cerco.onda
            && dead.health<=0.0 && raid.invasao.is_none() && registry.get(PRESSAGIO).is_some())
            .then(||ItemStack::new(registry,PRESSAGIO,1))
    }
    /// A proven detection of a non-ominous Trial Spawner converts the
    /// same Bad Omen, never starts a parallel Trial timer.
    pub fn try_trial(&mut self, detection_proven:bool)->bool {
        let Phase::Bad{level,..}=self.phase else{return false;};
        if !detection_proven{return false;}
        let Some(ticks)=trial_ticks_for_level(level) else{return false;};
        self.phase=Phase::Trial{level,ticks};
        true
    }
    pub fn trial_active(&self)->bool{matches!(self.phase,Phase::Trial{..})}
    /// Capture acquisition location and the village recognized by the
    /// existing cerco. This does not initialize the invasion.
    pub fn try_raid(&mut self, raid:&Estado,w:&World,origin:Vec3,d:Difficulty,mobs:&[Mob])->bool{
        let Phase::Bad{level,..}=self.phase else{return false;};
        let Some(center)=raid.qa_omen_vila(w,origin,d,mobs) else{return false;};
        self.phase=Phase::Raid{level,ticks:RAID_TICKS,origin,center};true
    }
    /// Use the actual existing milk transaction. Cancellation occurs
    /// only on successful completed drinking, not on attempt/click.
    pub fn finish_milk(&mut self,p:&mut SurvivalState,r:&ItemRegistry)->BucketUse {
        let result=finish_drinking(p,r);
        if result==BucketUse::Applied {self.clear();}
        result
    }
    /// Exactly one 20Hz game tick. Both adapters must share this owner;
    /// never call this once for each subsystem.
    pub fn tick(&mut self)->Expired {
        match self.phase{
            Phase::None=>Expired::None,
            Phase::Bad{level,ticks} if ticks>1=>{
                self.phase=Phase::Bad{level,ticks:ticks-1};Expired::None
            }
            Phase::Trial{level,ticks} if ticks>1=>{
                self.phase=Phase::Trial{level,ticks:ticks-1};Expired::None
            }
            Phase::Raid{level,ticks,origin,center} if ticks>1=>{
                self.phase=Phase::Raid{level,ticks:ticks-1,origin,center};Expired::None
            }
            expired=>{
                self.phase=Phase::None;
                match expired{
                    Phase::Bad{..}=>Expired::Bad,Phase::Trial{..}=>Expired::Trial,
                    Phase::Raid{level,origin,center,..}=>Expired::Raid(RaidExpiry{level,origin,center}),
                    Phase::None=>unreachable!(),
                }
            }
        }
    }
}
