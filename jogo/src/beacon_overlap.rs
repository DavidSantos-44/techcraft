//! Experimental player-only proof of finite overlapping beacon/potion effects.
//! Not part of ordinary EffectSet, Mob, save codecs or the active UI.
//! Java 1.21.1 Yarn documents the hidden effect concept: a weaker longer
//! effect counts down while hidden by a shorter stronger one and reappears.
//! This implementation models the observable amplifier/time frontier using
//! original Rust code, not Java implementation or assets.
use crate::alchemy::{EffectKind,EffectSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Layer{pub amplifier:u8,pub ticks:u32}
pub const MAX_FINITE_TICKS:u32=1_000_000;

#[derive(Default,Debug,PartialEq,Eq)]
pub struct EffectTimeline{layers:Vec<Layer>}
impl EffectTimeline{
    pub fn visible(&self)->Option<Layer>{self.layers.first().copied()}
    pub fn hidden_count(&self)->usize{self.layers.len().saturating_sub(1)}
    /// Pareto frontier: in descending strength, a layer is useful only
    /// when it outlasts every stronger layer. Same strength keeps max time.
    /// All layers start counting down immediately, not on promotion.
    pub fn offer(&mut self,layer:Layer)->bool{
        if !(1..=MAX_FINITE_TICKS).contains(&layer.ticks){return false;}
        if self.layers.iter().any(|old|old.amplifier>=layer.amplifier&&old.ticks>=layer.ticks){return false;}
        self.layers.retain(|old|old.amplifier>layer.amplifier||old.ticks>layer.ticks);
        self.layers.push(layer);
        self.layers.sort_unstable_by(|a,b|b.amplifier.cmp(&a.amplifier));
        true
    }
    /// Duration is wall-clock game ticks for both visible and hidden entries.
    pub fn advance(&mut self,ticks:u32){
        for layer in &mut self.layers{layer.ticks=layer.ticks.saturating_sub(ticks);}
        self.layers.retain(|layer|layer.ticks!=0);
    }
}
fn is_beacon_effect(kind:EffectKind)->bool{
    crate::beacon::primary_min_level(kind).is_some()||kind==EffectKind::Regeneration
}

#[derive(Default)]
pub struct BeaconOverlapAudit{tracks:Vec<(EffectKind,EffectTimeline)>}
impl BeaconOverlapAudit{
    pub fn visible(&self,kind:EffectKind)->Option<Layer>{
        self.tracks.iter().find(|(k,_)|*k==kind).and_then(|(_,timeline)|timeline.visible())
    }
    pub fn hidden_count(&self,kind:EffectKind)->usize{
        self.tracks.iter().find(|(k,_)|*k==kind).map_or(0,|(_,t)|t.hidden_count())
    }
    pub fn has_hidden(&self)->bool{self.tracks.iter().any(|(_,t)|t.hidden_count()!=0)}
    /// Explicit test bridge. Initial visible effect may come from ordinary
    /// potion code. Only whole-tick finite durations are accepted; no
    /// guessed conversion of legacy sub-tick saves or infinite effects.
    pub fn offer(&mut self,effects:&mut EffectSet,kind:EffectKind,amp:u8,ticks:u32)->bool{
        if !is_beacon_effect(kind)||!(1..=MAX_FINITE_TICKS).contains(&ticks){return false;}
        let index=if let Some(i)=self.tracks.iter().position(|(k,_)|*k==kind){i}else{
            let mut timeline=EffectTimeline::default();
            if let Some(old)=effects.get(kind){
                let raw=f64::from(old.remaining)*20.;
                if !raw.is_finite()||raw.round()<1.||raw.round()>f64::from(MAX_FINITE_TICKS)||
                   (raw-raw.round()).abs()>(raw*f64::from(f32::EPSILON)).max(0.001){return false;}
                timeline.offer(Layer{amplifier:old.amplifier,ticks:raw.round() as u32});
            }
            self.tracks.push((kind,timeline));self.tracks.len()-1
        };
        let timeline=&mut self.tracks[index].1;
        let old=timeline.visible();
        if !timeline.offer(Layer{amplifier:amp,ticks}){return false;}
        if timeline.visible()!=old{
            let visible=timeline.visible().unwrap();
            effects.apply_java_duration(kind,visible.amplifier,visible.ticks as f32/20.);
        }
        true
    }

    /// One QA tick using the genuine EffectSet pulse engine. Restore the
    /// weaker layer only after the former visible layer's final tick.
    /// Hidden effects never emit a second periodic pulse in parallel.
    pub fn tick(&mut self,effects:&mut EffectSet)->Vec<(EffectKind,u32)>{
        let pulses=effects.tick(0.05);
        for (kind,timeline) in &mut self.tracks{
            let before=timeline.visible();
            timeline.advance(1);
            let after=timeline.visible();
            if before.map(|l|l.amplifier)!=after.map(|l|l.amplifier)||
                effects.amplifier(*kind)!=after.map(|l|l.amplifier){
                effects.remove(*kind);
                if let Some(layer)=after{effects.apply_java_duration(*kind,layer.amplifier,layer.ticks as f32/20.);}
            }
        }
        self.tracks.retain(|(_,t)|t.visible().is_some());
        pulses
    }
    /// Explicit removal/clear adapters for the audit. No resurrected
    /// shadow effects after clearing a visible effect or consuming milk.
    pub fn remove(&mut self,effects:&mut EffectSet,kind:EffectKind){
        self.tracks.retain(|(k,_)|*k!=kind);effects.remove(kind);
    }
    pub fn clear(&mut self,effects:&mut EffectSet){self.tracks.clear();effects.clear();}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn beacon_overlap_timeline_frontier_exhaustive_discrete(){
        // Compare every order of 3 finite layers against independent per-
        // tick highest-active-amplifier oracle (including equal lengths).
        let mut cases=0;
        for a in 1..=7{for b in 1..=7{for c in 1..=7{
            let entries=[Layer{amplifier:0,ticks:a},Layer{amplifier:1,ticks:b},Layer{amplifier:2,ticks:c}];
            for order in [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]{
                let mut timeline=EffectTimeline::default();
                for i in order{timeline.offer(entries[i]);}
                for elapsed in 0..=7{
                    let expected=entries.iter().filter(|l|l.ticks>elapsed).max_by_key(|l|l.amplifier)
                        .map(|l|Layer{amplifier:l.amplifier,ticks:l.ticks-elapsed});
                    assert_eq!(timeline.visible(),expected);
                    timeline.advance(1);
                }
                cases+=1;
            }
        }}}
        let mut t=EffectTimeline::default();
        assert!(t.offer(Layer{amplifier:1,ticks:10}));
        assert!(!t.offer(Layer{amplifier:1,ticks:5}));
        assert!(t.offer(Layer{amplifier:1,ticks:15}));assert_eq!(t.hidden_count(),0);
        assert!(!t.offer(Layer{amplifier:0,ticks:15}));
        assert!(t.offer(Layer{amplifier:0,ticks:20}));assert_eq!(t.hidden_count(),1);
        t.advance(15);assert_eq!(t.visible(),Some(Layer{amplifier:0,ticks:5}));
        assert!(!t.offer(Layer{amplifier:99,ticks:0}));assert!(!t.offer(Layer{amplifier:99,ticks:MAX_FINITE_TICKS+1}));
        println!("BEACON_OVERLAP_FRONTIER_OK cases={cases} orders=6 equal=1 hidden=1 invalid=2");
    }
    #[test]
    fn beacon_overlap_periodic_and_clear(){
        let mut effects=EffectSet::new();let mut overlay=BeaconOverlapAudit::default();let k=EffectKind::Regeneration;
        assert!(overlay.offer(&mut effects,k,0,100));
        assert!(overlay.offer(&mut effects,k,1,25));
        let count=(0..25).map(|_|overlay.tick(&mut effects).iter().filter(|(kind,_)|*kind==k).map(|(_,n)|*n).sum::<u32>()).sum::<u32>();
        // Actual effect engine: one Regen II pulse in 25 ticks; the
        // hidden Regen I must not fire an additional 100-tick pulse.
        assert_eq!(count,1);assert_eq!(effects.amplifier(k),Some(0));
        assert_eq!(overlay.visible(k),Some(Layer{amplifier:0,ticks:75}));
        assert_eq!(effects.get(k).unwrap().remaining,3.75);
        assert!(overlay.offer(&mut effects,k,1,10));assert!(overlay.has_hidden());
        overlay.remove(&mut effects,k);for _ in 0..12{assert!(overlay.tick(&mut effects).is_empty());}
        assert!(effects.is_empty());assert!(!overlay.has_hidden());
        assert!(overlay.offer(&mut effects,k,0,100));assert!(overlay.offer(&mut effects,k,1,25));
        overlay.clear(&mut effects);for _ in 0..26{assert!(overlay.tick(&mut effects).is_empty());}
        assert!(effects.is_empty());assert!(!overlay.has_hidden());
        println!("BEACON_OVERLAP_PERIODIC_OK visible_pulses={count} hidden_pulses=0 promoted=75 remove=1 clear=1");
    }
}
