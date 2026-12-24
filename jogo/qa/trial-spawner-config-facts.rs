//! Independent Java1.21.1 ordinary spawner numeric invariant proof.
//! This is not a runtime spawner, detector, placement policy, UUID admission,
//! loot selector, cooldown scheduler, or save carrier. Unknown input refuses.
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrdinaryConfig { Default, RangedBogged, SlowRangedBogged, Breeze }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Limits { range:u8, total:u32, simultaneous:u32, interval:u16 }
impl OrdinaryConfig {
    fn limits(self, players:u32)->Option<Limits>{
        // Source uses Math.floor(float base + float increment * extras).
        // Half units are exact throughout the supported QA participants.
        // Beyond this bound the runtime's admission is unproved.
        if players==0||players>64{return None;}
        let extra=players-1;
        let (base_total,add_total,base_sim2,add_sim2,interval)=match self{
            Self::Default=>(6,2,4,2,40),
            Self::RangedBogged=>(6,2,6,1,20),
            Self::SlowRangedBogged=>(6,2,8,4,160),
            Self::Breeze=>(2,1,2,1,20),
        };
        Some(Limits{range:4,total:base_total+add_total*extra,simultaneous:(base_sim2+add_sim2*extra)/2,interval})
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action { Refuse, Wait, Attempt, Finish }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Observed {
    players:BTreeSet<u128>, live:BTreeSet<u128>, total_spawned:u32, next:i64
}
impl Observed{
    // Called only after authoritative detector scan admits a new player.
    fn register_confirmed(&mut self,id:u128,tick:Option<i64>)->bool{
        if self.players.len()>=64||self.players.contains(&id){return false;}
        let Some(next)=tick.filter(|x|*x>=0).and_then(|t|t.checked_add(40))else{return false;};
        self.players.insert(id);self.next=self.next.max(next);true
    }
    fn decide(&self,config:OrdinaryConfig,tick:Option<i64>,ready:Option<bool>)->Action{
        let Some(t)=tick.filter(|n|*n>=0)else{return Action::Refuse;};
        let Some(n)=config.limits(self.players.len() as u32)else{return Action::Refuse;};
        if ready!=Some(true)||self.live.len() as u32>self.total_spawned||self.total_spawned>n.total||self.live.len() as u32>n.simultaneous{return Action::Refuse;}
        if self.total_spawned>=n.total{return if self.live.is_empty(){Action::Finish}else{Action::Wait};}
        if t>=self.next&&(self.live.len() as u32)<n.simultaneous {Action::Attempt}else{Action::Wait}
    }
    // Successful spawn callback only; an attempt with no admitted entity
    // does not spend population or move its deadline.
    fn confirm_spawn(&mut self,config:OrdinaryConfig,tick:Option<i64>,id:u128,ready:Option<bool>)->bool{
        if self.decide(config,tick,ready)!=Action::Attempt||self.live.contains(&id){return false;}
        let n=config.limits(self.players.len() as u32).unwrap();
        let Some(next)=tick.and_then(|t|t.checked_add(i64::from(n.interval)))else{return false;};
        self.live.insert(id);self.total_spawned+=1;self.next=next;true
    }
    // Only an externally confirmed removal; do not infer unload/death
    // from absence or award defeat credit here.
    fn observed_removal(&mut self,id:u128)->bool{self.live.remove(&id)}
}
#[test]
fn native_numeric_configs_and_floor(){
    use OrdinaryConfig::*;
    let expected=[
        (Default,[(6,2,40),(8,3,40),(10,4,40)]),
        (RangedBogged,[(6,3,20),(8,3,20),(10,4,20)]),
        (SlowRangedBogged,[(6,4,160),(8,6,160),(10,8,160)]),
        (Breeze,[(2,1,20),(3,1,20),(4,2,20)]),
    ];
    for (c,rows) in expected{
        assert_eq!(c.limits(0),None);assert_eq!(c.limits(65),None);
        for (i,(total,simultaneous,interval)) in rows.into_iter().enumerate(){
            assert_eq!(c.limits(i as u32+1),Some(Limits{range:4,total,simultaneous,interval}));
        }
    }
    println!("TRIAL_ORDINARY_CONFIG_FACTS_OK profiles=4 player_rows=12 floor_half=2 invalid_player_count=8");
}
#[test]
fn ranged_bogged_observed_deadlines_population_and_finish(){
    use OrdinaryConfig::RangedBogged;use Action::*;
    let mut a=Observed::default();assert_eq!(a.decide(RangedBogged,Some(100),Some(true)),Refuse);
    assert!(a.register_confirmed(1,Some(100)));assert_eq!(a.next,140);
    assert!(!a.register_confirmed(1,Some(120)));assert_eq!(a.next,140);
    assert_eq!(a.decide(RangedBogged,Some(139),Some(true)),Wait);
    assert_eq!(a.decide(RangedBogged,Some(140),Some(true)),Attempt);
    assert_eq!(a.decide(RangedBogged,Some(140),None),Refuse);
    let unchanged=a.clone();assert_eq!(a.decide(RangedBogged,Some(142),Some(true)),Attempt);assert_eq!(a,unchanged);
    assert!(a.confirm_spawn(RangedBogged,Some(142),10,Some(true)));assert_eq!(a.next,162);
    assert_eq!(a.decide(RangedBogged,Some(161),Some(true)),Wait);
    assert!(a.confirm_spawn(RangedBogged,Some(162),11,Some(true)));
    assert!(!a.confirm_spawn(RangedBogged,Some(182),11,Some(true)));
    assert!(a.confirm_spawn(RangedBogged,Some(182),12,Some(true)));
    assert_eq!(a.live.len(),3);assert_eq!(a.total_spawned,3);
    assert_eq!(a.decide(RangedBogged,Some(202),Some(true)),Wait);
    assert!(!a.observed_removal(99));assert!(a.observed_removal(10));assert!(!a.observed_removal(10));
    assert!(a.confirm_spawn(RangedBogged,Some(202),13,Some(true)));
    assert!(a.observed_removal(11));assert!(a.confirm_spawn(RangedBogged,Some(222),14,Some(true)));
    assert!(a.observed_removal(12));assert!(a.confirm_spawn(RangedBogged,Some(242),15,Some(true)));
    assert_eq!(a.total_spawned,6);assert_eq!(a.decide(RangedBogged,Some(999),Some(true)),Wait);
    for id in [13,14,15]{assert!(a.observed_removal(id));}
    assert_eq!(a.decide(RangedBogged,Some(999),Some(true)),Finish);
    assert!(!a.confirm_spawn(RangedBogged,Some(999),16,Some(true)));
    println!("TRIAL_ORDINARY_OBSERVED_WAVE_OK first_delay40=1 interval20=5 cap3=1 total6=1 failed_attempt_immutable=1 duplicate_live_refused=1 duplicate_removal_refused=1 finish_waits_for_empty=1");
}
#[test]
fn additional_player_delays_without_reset_and_unknown_refuses(){
    use OrdinaryConfig::RangedBogged;use Action::*;
    let mut a=Observed::default();assert!(a.register_confirmed(1,Some(100)));
    assert!(a.confirm_spawn(RangedBogged,Some(140),10,Some(true)));assert_eq!(a.next,160);
    assert!(a.register_confirmed(2,Some(150)));assert_eq!(a.next,190);
    assert_eq!(a.total_spawned,1);assert_eq!(a.live.len(),1);
    assert_eq!(a.decide(RangedBogged,Some(189),Some(true)),Wait);
    assert_eq!(a.decide(RangedBogged,Some(190),Some(true)),Attempt);
    let before=a.clone();
    assert!(!a.register_confirmed(3,None));assert!(!a.register_confirmed(3,Some(i64::MAX)));
    assert!(!a.confirm_spawn(RangedBogged,Some(i64::MAX),11,Some(true)));
    assert!(!a.confirm_spawn(RangedBogged,Some(190),11,None));assert_eq!(a,before);
    println!("TRIAL_ORDINARY_OBSERVED_JOIN_OK deadline_max=1 prior_population_unchanged=1 unknown_refused=2 overflow_refused=2");
}
