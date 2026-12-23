//! Isolated level-I effects needed by the suspicious-stew recipe.
//! Neither EffectKind nor runtime/player/global save IDs are changed.
use crate::{survival::{SurvivalState,MAX_HUNGER},suspicious_stew_core::{StewEffect,StewSpec}};

const SAT_TICKS:u16=7;
const BLIND_TICKS:u16=160;

#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct StewEffects {
    saturation:u16,
    blindness:u16,
    subtick:f64,
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct FogLimits { pub start:f32,pub end:f32 }

impl StewEffects{
    pub fn remaining_saturation(self)->u16{self.saturation}
    pub fn remaining_blindness(self)->u16{self.blindness}
    pub fn is_empty(self)->bool{self.saturation==0&&self.blindness==0}
    pub fn subtick(self)->f64{self.subtick}

    pub(crate) fn restore(saturation:u16,blindness:u16,subtick:f64)->Option<Self>{
        if saturation>SAT_TICKS||blindness>BLIND_TICKS||!subtick.is_finite()||!(0.0..1.0).contains(&subtick)
            ||(saturation==0&&blindness==0&&subtick!=0.){return None;}
        Some(Self{saturation,blindness,subtick})
    }

    /// Exact single effect from the current recipe, level I. Reapplication
    /// refreshes the duration, never adds it. Unsupported effects are left
    /// for normal EffectSet; this QA does not apply them.
    pub fn apply_stew(&mut self,spec:StewSpec)->bool{
        match (spec.kind,spec.ticks){
            (StewEffect::Saturation,SAT_TICKS)=>self.saturation=SAT_TICKS,
            (StewEffect::Blindness,BLIND_TICKS)=>self.blindness=BLIND_TICKS,
            _=>return false
        }
        true
    }

    pub(crate) fn valid_player(player:&SurvivalState)->bool{
        player.hunger.is_finite()&&player.saturation.is_finite()&&player.hunger.fract()==0.
            &&(0.0..=MAX_HUNGER).contains(&player.hunger)&&(0.0..=player.hunger).contains(&player.saturation)
            &&!player.is_dead()
    }

    /// One unit of hunger and two saturation points each positive
    /// level-I saturation tick, capped by current hunger. Exactly
    /// seven pulses from the stew, including the last tick.
    pub fn advance_ticks(&mut self,player:&mut SurvivalState,ticks:u32)->Option<u16>{
        if self.is_empty(){return Some(0);}
        if !Self::valid_player(player){return None;}
        let pulses=ticks.min(u32::from(self.saturation)) as u16;
        for _ in 0..pulses{
            player.hunger=(player.hunger+1.).min(MAX_HUNGER);
            player.saturation=(player.saturation+2.).min(player.hunger);
        }
        self.saturation-=pulses;self.blindness=self.blindness.saturating_sub(ticks.min(u32::from(u16::MAX)) as u16);
        if self.is_empty(){self.subtick=0.;}
        Some(pulses)
    }

    /// QA adapter for wall-clock samples. The production scheduler should
    /// call advance_ticks at the same integer world tick boundary as Java.
    pub fn advance_elapsed(&mut self,player:&mut SurvivalState,dt:f64)->Option<u16>{
        if !dt.is_finite()||dt<0.{return None;}
        if self.is_empty(){return Some(0);}
        let total=self.subtick+dt*20.;
        let whole=(total+1e-9).floor().min(u32::MAX as f64) as u32;
        let pulses=self.advance_ticks(player,whole)?;
        if !self.is_empty(){self.subtick=(total-f64::from(whole)).max(0.);}
        Some(pulses)
    }

    pub fn blocks_sprint_start(self)->bool{self.blindness>0}
    pub fn blocks_critical(self)->bool{self.blindness>0}

    /// The blindness-specific distances, not a replacement for the rest
    /// of the camera fog pipeline. No effect produces no override.
    pub fn blindness_fog(self,far_plane:f32,sky:bool)->Option<FogLimits>{
        if self.blindness==0||!far_plane.is_finite()||far_plane<=0.{return None;}
        let blend=(f32::from(self.blindness)/20.).min(1.);
        let distance=far_plane+blend*(5.-far_plane);
        Some(if sky{FogLimits{start:0.,end:distance*0.8}}else{FogLimits{start:distance*0.25,end:distance}})
    }
}
