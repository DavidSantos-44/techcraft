//! Sparse finite player effect overlap. Experimental V92 only.
//! No per-mob allocations and no persistent representation without a hidden layer.
use crate::{alchemy::{ActiveEffect,EffectKind,EffectSet,java_period},
    beacon_overlap::{Layer,MAX_FINITE_TICKS}};
#[derive(Clone,Debug,PartialEq)]
pub struct Track{pub kind:EffectKind,pub phase:f64,pub layers:Vec<Layer>}
#[derive(Clone,Debug,Default,PartialEq)]
pub struct HiddenEffects{pub tracks:Vec<Track>}
fn supported(kind:EffectKind)->bool{
    crate::beacon::primary_min_level(kind).is_some()||kind==EffectKind::Regeneration
}
fn valid_layer(l:Layer)->bool{(1..=MAX_FINITE_TICKS).contains(&l.ticks)}
impl Track{
    fn valid(&self)->bool{
        supported(self.kind)&&(0.0..1.).contains(&self.phase)&&(2..=256).contains(&self.layers.len())
          &&self.layers.iter().copied().all(valid_layer)&&self.layers.windows(2).all(|w|w[0].amplifier>w[1].amplifier&&w[0].ticks<w[1].ticks)
    }
    fn offer(&mut self,layer:Layer){
        if !valid_layer(layer)||self.layers.iter().any(|old|old.amplifier>=layer.amplifier&&old.ticks>=layer.ticks){return;}
        self.layers.retain(|old|old.amplifier>layer.amplifier||old.ticks>layer.ticks);
        self.layers.push(layer);self.layers.sort_unstable_by(|a,b|b.amplifier.cmp(&a.amplifier));
    }
    fn projected(&self)->Option<ActiveEffect>{
        let layer=self.layers.first()?;
        Some(ActiveEffect::hidden_projection(self.kind,layer.amplifier,layer.ticks,self.phase))
    }
    /// Count active-only periodic pulses with the same divisor rule as
    /// EffectSet. A large frame can cross more than one promotion; at most
    /// 256 finite layers per kind, never a loop over elapsed ticks.
    fn advance(&mut self,dt:f32)->(Option<ActiveEffect>,u32){
        let total=self.phase+f64::from(dt)*20.;
        let mut ticks=(total+1e-7).floor().min(f64::from(u32::MAX)) as u32;
        self.phase=(total-f64::from(ticks)).clamp(0.,1.-f64::EPSILON);
        let mut pulses=0u32;
        while ticks!=0&&!self.layers.is_empty(){
            let visible=self.layers[0];
            let step=ticks.min(visible.ticks);
            if let Some(period)=java_period(self.kind,visible.amplifier){
                pulses=pulses.saturating_add(visible.ticks/period-(visible.ticks-step)/period);
            }
            for layer in &mut self.layers{layer.ticks=layer.ticks.saturating_sub(step);}
            self.layers.retain(|l|l.ticks!=0);ticks-=step;
        }
        (self.projected(),pulses)
    }
}
impl HiddenEffects{
    pub fn is_empty(&self)->bool{self.tracks.is_empty()}
    pub fn get(&self,kind:EffectKind)->Option<&Track>{self.tracks.iter().find(|t|t.kind==kind)}
    pub fn retain_matching(&mut self,effects:&EffectSet){
        // Defensive guard against an unconverted direct writer. Never
        // resurrect a status whose visible counterpart was cleared/replaced.
        self.tracks.retain(|t|t.projected().as_ref()==effects.get(t.kind));
    }
    /// Return true when this source has been handled (including dominated
    /// updates to an already tracked kind); false means legacy EffectSet.
    pub fn offer(&mut self,effects:&mut EffectSet,kind:EffectKind,amp:u8,duration:f32)->bool{
        if !supported(kind)||!duration.is_finite(){return false;}
        let raw=f64::from(duration)*20.;let rounded=raw.round();
        if !(1.0..=f64::from(MAX_FINITE_TICKS)).contains(&rounded){return self.get(kind).is_some();}
        let incoming=Layer{amplifier:amp,ticks:rounded as u32};
        if let Some(i)=self.tracks.iter().position(|t|t.kind==kind){
            self.tracks[i].offer(incoming);
            effects.replace_hidden_projection(self.tracks[i].projected().unwrap());
            if self.tracks[i].layers.len()<2{self.tracks.remove(i);}
            return true;
        }
        let Some(old)=effects.get(kind).copied()else{return false;};
        let Some((ticks,phase))=old.hidden_clock()else{return false;};
        let old=Layer{amplifier:old.amplifier,ticks};
        // Allocate only for truly nondominated, unequal amplitudes.
        if !(old.amplifier>incoming.amplifier&&old.ticks<incoming.ticks||
            old.amplifier<incoming.amplifier&&old.ticks>incoming.ticks){return false;}
        let mut track=Track{kind,phase,layers:vec![old]};track.offer(incoming);
        debug_assert!(track.valid());
        effects.replace_hidden_projection(track.projected().unwrap());
        self.tracks.push(track);self.tracks.sort_by_key(|t|t.kind.id());true
    }
    pub fn advance_kind(&mut self,kind:EffectKind,dt:f32)->Option<(Option<ActiveEffect>,u32)>{
        let i=self.tracks.iter().position(|t|t.kind==kind)?;
        let result=self.tracks[i].advance(dt);
        if self.tracks[i].layers.len()<2{self.tracks.remove(i);}
        Some(result)
    }
    /// Save validates canonical ordering, sparse bounds, a matching active
    /// effect and exactly the projected legacy phase/remaining bits.
    pub fn valid_for(&self,effects:&EffectSet)->bool{
        !self.tracks.is_empty()&&self.tracks.len()<=6&&self.tracks.windows(2).all(|w|w[0].kind.id()<w[1].kind.id())
          &&self.tracks.iter().all(|t|t.valid()&&t.projected().as_ref()==effects.get(t.kind))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::survival::SurvivalState;
    #[test]
    fn hidden_effects_sparse_clock_partition_and_cleanup(){
        let mut a=SurvivalState::new();let k=EffectKind::Speed;
        a.apply_player_effect(k,0,180.);assert!(a.hidden_effects.is_none());
        a.apply_player_effect(k,1,17.);assert!(a.hidden_effects.is_some());
        a.tick(0.025);
        let track=a.hidden_effects.as_ref().unwrap().get(k).unwrap();
        assert!((track.phase-0.5).abs()<1e-6);assert_eq!(track.layers[0].ticks,340);
        assert_eq!(track.layers[1].ticks,3600);
        let mut b=a.clone();a.tick(0.025);b.tick(0.010);b.tick(0.015);
        for state in [&a,&b]{
            let track=state.hidden_effects.as_ref().unwrap().get(k).unwrap();
            assert!(track.phase.abs()<1e-6);assert_eq!(track.layers[0].ticks,339);
            assert_eq!(track.layers[1].ticks,3599);
            assert!(state.hidden_effects.as_ref().unwrap().valid_for(&state.effects));
        }
        for _ in 0..339{a.tick(0.05);}
        b.tick(16.95);
        for state in [&a,&b]{
            assert!(state.hidden_effects.is_none());
            assert_eq!(state.effects.amplifier(k),Some(0));
            assert!((state.effects.get(k).unwrap().remaining-163.).abs()<1e-4);
        }
        a.apply_player_effect(k,1,10.);assert!(a.hidden_effects.is_some());a.clear_effects();
        a.tick(15.);assert!(a.effects.is_empty());assert!(a.hidden_effects.is_none());
        println!("HIDDEN_EFFECTS_CLOCK_OK partitions=2 phase=1 promotion=340 residual=3260 sparse=1 clear=1");
    }
    #[test]
    fn hidden_effects_regen_actual_pulses_and_boundary(){
        let mut state=SurvivalState::new();state.hunger=5.;state.health=8.;
        state.apply_player_effect(EffectKind::Regeneration,0,5.);
        state.apply_player_effect(EffectKind::Regeneration,1,1.25);
        let mut split=state.clone();
        for _ in 0..75{split.tick(0.05);}
        state.tick(3.75);
        // Regen II at 25 then Regen I at remaining 50, but never a
        // hidden pulse at 100. Split and large frame agree.
        for s in [&state,&split]{
            assert!((s.health-10.).abs()<1e-5);assert_eq!(s.effects.amplifier(EffectKind::Regeneration),Some(0));
            assert!((s.effects.get(EffectKind::Regeneration).unwrap().remaining-1.25).abs()<1e-5);
            assert!(s.hidden_effects.is_none());
        }
        println!("HIDDEN_EFFECTS_REGEN_OK partitions=2 actual_heals=2 hidden_heals=0 residual=25");
    }
}
