//! Native global 20 Hz clock for an explicit ordinary-world carrier.
//! Separates game time, daylight and fractional frame phase. It does not
//! manufacture an elapsed-day history for older saves and does not claim
//! chunk occupation. The App owns precisely one active clock.
use crate::{phantom_attempt::JavaWorldClock,sky::DayCycle};
pub const DAY_TICKS:u64=24_000;
pub const DAY_SECONDS:f32=1_200.;
const FRAME_UNIT:u64=1_000_000_000;
const SNAP:u64=256;
const MAX_DT:f32=0.1;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Clock{
    day_ticks:u64,
    simulated_ticks:u64,
    remainder:u32,
    daylight:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{InvalidFrame,Overflow,InvalidRecord}
impl Clock{
    pub const fn fresh()->Self{Self{day_ticks:0,simulated_ticks:0,remainder:0,daylight:true}}
    pub const fn day_ticks(self)->u64{self.day_ticks}
    pub const fn simulated_ticks(self)->u64{self.simulated_ticks}
    pub const fn remainder(self)->u32{self.remainder}
    pub const fn daylight(self)->bool{self.daylight}
    pub fn from_parts(day_ticks:u64,simulated_ticks:u64,remainder:u32,daylight:bool)->Result<Self,Error>{
        if u64::from(remainder)>=FRAME_UNIT{return Err(Error::InvalidRecord);}
        Ok(Self{day_ticks,simulated_ticks,remainder,daylight})
    }
    pub const fn phase(self)->u8{((self.day_ticks/DAY_TICKS)%8)as u8}
    pub fn moon_brightness(self)->f32{self.phase().abs_diff(4)as f32*0.25}
    pub const fn java(self)->JavaWorldClock{JavaWorldClock::from_ticks(self.day_ticks,self.simulated_ticks)}
    pub fn set_daylight(&mut self,enabled:bool){self.daylight=enabled;}
    /// Consume only a completed frame supplied by the world scheduler;
    /// world pauses/loading are excluded by the caller. The prior App
    /// simulation caps a frame at 100ms; no wall-time backlog is minted.
    pub fn advance_completed_frame(&mut self,dt:f32)->Result<u8,Error>{
        if !dt.is_finite()||!(0.0..=MAX_DT).contains(&dt){return Err(Error::InvalidFrame);}
        if dt==0.{return Ok(0);}
        let units=(f64::from(dt)*20.*FRAME_UNIT as f64).round()as u64;
        let total=u64::from(self.remainder)+units;
        let mut ticks=total/FRAME_UNIT;let mut rem=total%FRAME_UNIT;
        if rem>=FRAME_UNIT-SNAP{ticks+=1;rem=0;}
        else if ticks>0&&rem<=SNAP{rem=0;}
        if ticks>2{return Err(Error::InvalidFrame);}
        let game=self.simulated_ticks.checked_add(ticks).ok_or(Error::Overflow)?;
        let day=if self.daylight{self.day_ticks.checked_add(ticks).ok_or(Error::Overflow)?}else{self.day_ticks};
        self.simulated_ticks=game;self.day_ticks=day;self.remainder=rem as u32;
        Ok(ticks as u8)
    }
    /// After the existing real sleep decision accepted the transition.
    /// Never advance game ticks or consume a fractional frame by sleeping.
    pub fn accepted_sleep(&mut self)->Result<(),Error>{
        if self.daylight{
            self.day_ticks=self.day_ticks.checked_add(DAY_TICKS-self.day_ticks%DAY_TICKS).ok_or(Error::Overflow)?;
        }
        Ok(())
    }
    /// Single canonical projection consumed by the existing sky shader/IA.
    /// Uses only authoritative integer day ticks. A fractional game tick
    /// does not move the sun while daylight is frozen; moon is discrete.
    pub fn project(self,day:&mut DayCycle){
        day.day_index=self.day_ticks/DAY_TICKS;
        day.time_of_day=(self.day_ticks%DAY_TICKS)as f32/DAY_TICKS as f32;
        day.day_length_secs=DAY_SECONDS;
        day.paused=!self.daylight;
    }
}

/// Explicit installer used by the disposable ordinary preview builder.
/// Does not run during normal legacy world creation or loading.
pub fn prepare_ordinary_preview(world:&mut crate::world::World,clock:Clock)->bool{
    if world.dimension!=crate::dimension::Dimension::Overworld||world.native_clock.is_some(){return false;}
    world.native_clock=Some(clock);true
}
pub fn archived(world:&crate::world::World)->Option<Clock>{world.native_clock}

#[cfg(test)]
#[test]
fn native_world_clock_exact_tick_moon_sleep_and_overflow(){
    let mut a=Clock::fresh();let mut b=a;
    for _ in 0..1200{a.advance_completed_frame(0.05).unwrap();}
    for _ in 0..3600{b.advance_completed_frame(1./60.).unwrap();}
    assert_eq!(a,b);assert_eq!(a.day_ticks(),1200);assert_eq!(a.remainder(),0);
    let mut c=Clock::fresh();
    for _ in 0..10_800{c.advance_completed_frame(1./180.).unwrap();}
    assert_eq!(c,a);
    let before=a;a.set_daylight(false);for _ in 0..20{a.advance_completed_frame(0.05).unwrap();}
    assert_eq!(a.day_ticks(),before.day_ticks());assert_eq!(a.simulated_ticks(),before.simulated_ticks()+20);
    a.accepted_sleep().unwrap();assert_eq!(a.day_ticks(),before.day_ticks());
    a.set_daylight(true);a.advance_completed_frame(0.025).unwrap();let game=a.simulated_ticks();let remainder=a.remainder();
    a.accepted_sleep().unwrap();assert_eq!(a.day_ticks(),DAY_TICKS);assert_eq!(a.simulated_ticks(),game);assert_eq!(a.remainder(),remainder);
    for(i,expect)in [1.,0.75,0.5,0.25,0.,0.25,0.5,0.75].into_iter().enumerate(){
        let c=Clock::from_parts(i as u64*DAY_TICKS,0,0,true).unwrap();assert_eq!(c.phase(),i as u8);assert_eq!(c.moon_brightness(),expect);
        let mut day=DayCycle::default();c.project(&mut day);assert_eq!(day.day_index,i as u64);assert_eq!(day.time_of_day,0.);assert_eq!(day.day_length_secs,1200.);
    }
    let mut overflow=Clock::from_parts(u64::MAX,u64::MAX,0,true).unwrap();let saved=overflow;
    assert_eq!(overflow.advance_completed_frame(0.05),Err(Error::Overflow));assert_eq!(overflow,saved);
    assert_eq!(overflow.accepted_sleep(),Err(Error::Overflow));assert_eq!(overflow,saved);
    assert!(Clock::from_parts(1,2,1_000_000_000,true).is_err());assert_eq!(overflow.advance_completed_frame(f32::NAN),Err(Error::InvalidFrame));
    println!("NATIVE_WORLD_CLOCK_CORE_OK fps20_60_180=1 ticks=1200 moon_phases=8 daylight_freeze=1 sleep_only_day=1 fractional_persistable=1 overflow_atomic=1");
}
