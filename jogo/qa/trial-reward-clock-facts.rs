//! Java1.21.1 ordinary trial reward phase timing - diagnostic only.
//! Does not choose loot, produce a stack, decide deaths, own a clock,
//! materialize entities, save runtime state, or model ominous conversion.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase{WaitingReward,Ejecting,Cooldown,WaitingPlayer}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Table{Key,Consumables}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Action{None,OpenShutter,EjectOne(Table),CloseShutter,Reset}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Error{Unknown,Clock,AlreadyFinished}
const COOLDOWN:i64=36000;
const OPEN_DELAY:i64=40;
const EJECT_INTERVAL:i64=30;
// Java's shutter compares converted f32 gameTime; restrict this proof to
// integer-exact domain rather than claim arbitrary old world's precision.
const MAX_EXACT:i64=1<<24;
#[derive(Clone,Debug,PartialEq,Eq)]
struct Observed{phase:Phase,anchor:i64,cooldown_ends_at:i64,last_tick:i64,remaining:bool,table:Option<Table>}
impl Observed{
    fn after_confirmed_clear(tick:Option<i64>, confirmed:Option<bool>)->Result<Self,Error>{
        let t=tick.ok_or(Error::Unknown)?;
        if confirmed!=Some(true){return Err(Error::Unknown);}
        let end=t.checked_add(COOLDOWN).filter(|e|*e<=MAX_EXACT&&t>=0).ok_or(Error::Clock)?;
        Ok(Self{phase:Phase::WaitingReward,anchor:t,cooldown_ends_at:end,last_tick:t,remaining:true,table:None})
    }
    // Requires each completed authoritative tick, one registered player,
    // ordinary config, no Omen reconfiguration. Missing observations refuse
    // without consuming a player claim or moving the timeline.
    fn tick(&mut self,tick:Option<i64>,observed_table:Option<Table>,ordinary_uninterrupted:Option<bool>)->Result<Action,Error>{
        if ordinary_uninterrupted!=Some(true){return Err(Error::Unknown);}
        let t=tick.ok_or(Error::Unknown)?;
        if Some(t)!=self.last_tick.checked_add(1)||t>MAX_EXACT{return Err(Error::Clock);}
        let mut next=self.clone();next.last_tick=t;
        let elapsed=t-self.anchor;
        let action=match self.phase{
            Phase::WaitingReward if elapsed>=OPEN_DELAY=>{next.phase=Phase::Ejecting;Action::OpenShutter}
            Phase::Ejecting if elapsed%EJECT_INTERVAL==0=>{
                if !self.remaining{
                    next.phase=Phase::Cooldown;next.table=None;Action::CloseShutter
                }else{
                    let selected=self.table.or(observed_table).ok_or(Error::Unknown)?;
                    if observed_table.is_some_and(|v|v!=selected){return Err(Error::Unknown);}
                    next.remaining=false;next.table=Some(selected);Action::EjectOne(selected)
                }
            }
            Phase::Cooldown if t>=self.cooldown_ends_at=>{next.phase=Phase::WaitingPlayer;Action::Reset}
            Phase::WaitingPlayer=>return Err(Error::AlreadyFinished),
            _=>Action::None,
        };
        *self=next;Ok(action)
    }
}
#[test]
fn one_player_exact_reward_shutter_and_anchored_cooldown(){
    let anchor=1000;let mut s=Observed::after_confirmed_clear(Some(anchor),Some(true)).unwrap();
    assert_eq!(s.cooldown_ends_at,37000);
    let mut events=Vec::new();
    for t in anchor+1..=37000 {
        let table=(t==anchor+60).then_some(Table::Key);
        let a=s.tick(Some(t),table,Some(true)).unwrap();if a!=Action::None{events.push((t,a));}
    }
    assert_eq!(events,vec![(1040,Action::OpenShutter),(1060,Action::EjectOne(Table::Key)),(1090,Action::CloseShutter),(37000,Action::Reset)]);
    assert_eq!(s.phase,Phase::WaitingPlayer);assert_eq!(s.table,None);assert!(!s.remaining);
    assert_eq!(s.tick(Some(37001),None,Some(true)),Err(Error::AlreadyFinished));
    println!("TRIAL_REWARD_CLOCK_FACTS_OK open40=1 eject60=1 close90=1 cooldown_anchor36000=1 ejections1=1 no_early_reward=1");
}
#[test]
fn opaque_table_and_missing_ticks_refuse_without_spending_claim(){
    let mut s=Observed::after_confirmed_clear(Some(0),Some(true)).unwrap();
    for t in 1..60{s.tick(Some(t),None,Some(true)).unwrap();}
    let before=s.clone();
    assert_eq!(s.tick(Some(60),None,Some(true)),Err(Error::Unknown));
    assert_eq!(s.tick(None,Some(Table::Consumables),Some(true)),Err(Error::Unknown));
    assert_eq!(s.tick(Some(61),Some(Table::Consumables),Some(true)),Err(Error::Clock));
    assert_eq!(s.tick(Some(60),Some(Table::Consumables),None),Err(Error::Unknown));assert_eq!(s,before);
    assert_eq!(s.tick(Some(60),Some(Table::Consumables),Some(true)),Ok(Action::EjectOne(Table::Consumables)));
    let spent=s.clone();assert_eq!(s.tick(Some(60),Some(Table::Key),Some(true)),Err(Error::Clock));assert_eq!(s,spent);
    for t in 61..90{assert_eq!(s.tick(Some(t),None,Some(true)),Ok(Action::None));}
    assert_eq!(s.tick(Some(90),None,Some(true)),Ok(Action::CloseShutter));
    assert_eq!(Observed::after_confirmed_clear(None,Some(true)),Err(Error::Unknown));
    assert_eq!(Observed::after_confirmed_clear(Some(1),Some(false)),Err(Error::Unknown));
    assert_eq!(Observed::after_confirmed_clear(Some(-1),Some(true)),Err(Error::Clock));
    assert_eq!(Observed::after_confirmed_clear(Some(i64::MAX),Some(true)),Err(Error::Clock));
    assert_eq!(Observed::after_confirmed_clear(Some(MAX_EXACT-COOLDOWN+1),Some(true)),Err(Error::Clock));
    println!("TRIAL_REWARD_OBSERVATION_REFUSALS_OK missing_table1 missing_tick1 skipped_tick1 unknown_regroup1 duplicate_tick1 invalid_clear2 time_bound3 no_stack_generated1");
}
