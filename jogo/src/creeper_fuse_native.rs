//! Isolated Java 1.21.1 Creeper fuse state contract. Entity tick consumes
//! the existing direction before AI; the goal's cached target and scheduler
//! are supplied by the caller. No App, item registry, damage, pathfinding,
//! manual-use binding or terrain-blast implementation in this stage.
const DEFAULT_MAX:u8=30;
const DEFAULT_RADIUS:u8=3;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Direction{Cooling,Rising}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Event{Silent,Primed,Terminal{game_power:u8},AlreadyTerminal}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Igniter{FlintAndSteel,FireCharge}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum IgnitionCost{OneDurability,OneItem}
impl Igniter{
    pub(crate) fn cost(self)->IgnitionCost{match self{
        Self::FlintAndSteel=>IgnitionCost::OneDurability,Self::FireCharge=>IgnitionCost::OneItem
    }}
}
/// The normal game has no command mutation of fuse or radius. Explicit
/// parameters, never a transient current progression, are the persistent
/// source fields. Only default values are admitted in this slice.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Persisted{pub max_ticks:u8,pub radius:u8,pub ignited:bool,pub powered:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Fuse{
    current:u8,previous:u8,direction:Direction,ignited:bool,terminal:bool,
}
impl Default for Fuse{fn default()->Self{Self{current:0,previous:0,direction:Direction::Cooling,ignited:false,terminal:false}}}
impl Fuse{
    pub(crate) fn restore(p:Persisted)->Option<Self>{
        (p.max_ticks==DEFAULT_MAX&&p.radius==DEFAULT_RADIUS)
            .then_some(Self{ignited:p.ignited,..Self::default()})
    }
    pub(crate) fn persisted(self,powered:bool)->Option<Persisted>{
        (!self.terminal).then_some(Persisted{max_ticks:DEFAULT_MAX,radius:DEFAULT_RADIUS,ignited:self.ignited,powered})
    }
    pub(crate) fn ticks(self)->u8{self.current}
    pub(crate) fn ignite(&mut self){if !self.terminal{self.ignited=true;}}
    pub(crate) fn goal_can_start(self,current_target_distance_sq:Option<f64>)->bool{
        !self.terminal&&(self.direction==Direction::Rising||
            current_target_distance_sq.is_some_and(|d|d.is_finite()&&d>=0.&&d<9.))
    }
    /// The input is the target cached by goal start, not a newly selected
    /// entity. A stopped/restarted goal still needs the caller's actual
    /// control-selector state. A missing/invalid target cannot ignite.
    pub(crate) fn goal_tick(&mut self,cached_target_distance_sq:Option<f64>,visible:bool){
        if self.terminal{return;}
        self.direction=if visible&&cached_target_distance_sq.is_some_and(|d|d.is_finite()&&(0.0..=49.0).contains(&d)){
            Direction::Rising
        }else{Direction::Cooling};
    }
    /// The ordinary entity tick precedes AI. Manual ignition overrides
    /// any negative direction written by the goal on a previous tick.
    pub(crate) fn before_ai(&mut self,powered:bool)->Event{
        if self.terminal{return Event::AlreadyTerminal;}
        self.previous=self.current;
        if self.ignited{self.direction=Direction::Rising;}
        match self.direction{
            Direction::Cooling=>{self.current=self.current.saturating_sub(1);Event::Silent}
            Direction::Rising=>{
                let prime=self.current==0;
                self.current+=1;
                if self.current>=DEFAULT_MAX{
                    self.current=DEFAULT_MAX;self.terminal=true;
                    Event::Terminal{game_power:if powered{DEFAULT_RADIUS*2}else{DEFAULT_RADIUS}}
                }else if prime{Event::Primed}else{Event::Silent}
            }
        }
    }
    /// Applied after the parent fall callback. Fall distance is a game
    /// coordinate value; no modification to the parent's damage receipt.
    pub(crate) fn fall(&mut self,distance:f32)->bool{
        if self.terminal||!distance.is_finite()||distance<0.{return false;}
        self.current=(u32::from(self.current).saturating_add((distance*1.5)as u32).min(u32::from(DEFAULT_MAX-5)))as u8;
        true
    }
    pub(crate) fn render_fraction(self,partial:f32)->Option<f32>{
        (partial.is_finite()&&(0.0..=1.0).contains(&partial)).then(||{
            (f32::from(self.previous)+partial*(f32::from(self.current)-f32::from(self.previous)))/f32::from(DEFAULT_MAX-2)
        })
    }
}
#[test]
fn creeper_fuse_native_goal_boundary_pause_reprime_and_order(){
    let mut f=Fuse::default();
    assert!(!f.goal_can_start(None));assert!(!f.goal_can_start(Some(9.)));assert!(f.goal_can_start(Some(8.999)));
    // Start selected during AI, not retroactively in this entity tick.
    assert_eq!(f.before_ai(false),Event::Silent);assert_eq!(f.ticks(),0);
    f.goal_tick(Some(8.999),true);assert!(f.goal_can_start(None));
    assert_eq!(f.before_ai(false),Event::Primed);assert_eq!(f.ticks(),1);
    assert_eq!(f.render_fraction(0.),Some(0.));assert_eq!(f.render_fraction(1.),Some(1./28.));
    // Cached target exactly seven blocks remains eligible; beyond cools.
    f.goal_tick(Some(49.),true);for _ in 0..9{assert_eq!(f.before_ai(false),Event::Silent);}
    assert_eq!(f.ticks(),10);f.goal_tick(Some(49.0001),true);
    assert!(!f.goal_can_start(Some(25.)));
    for _ in 0..3{assert_eq!(f.before_ai(false),Event::Silent);}assert_eq!(f.ticks(),7);
    f.goal_tick(Some(8.),true);
    assert_eq!(f.before_ai(false),Event::Silent);assert_eq!(f.ticks(),8); // no repeated hiss while warm
    f.goal_tick(Some(8.),false);for _ in 0..12{assert_eq!(f.before_ai(false),Event::Silent);}
    assert_eq!(f.ticks(),0);f.goal_tick(None,true);assert_eq!(f.before_ai(false),Event::Silent);
    f.goal_tick(Some(8.),true);assert_eq!(f.before_ai(false),Event::Primed);
    for _ in 0..28{assert_eq!(f.before_ai(false),Event::Silent);}
    assert_eq!(f.ticks(),29);assert_eq!(f.before_ai(false),Event::Terminal{game_power:3});
    assert_eq!(f.before_ai(false),Event::AlreadyTerminal);assert!(f.persisted(false).is_none());
    println!("CREEPER_FUSE_GOAL_OK strict_start9=1 continuation49=1 cached_target=1 pre_ai=1 cool_one=1 reprime_zero=1 terminal_once=1");
}
#[test]
fn creeper_fuse_native_ignition_cold_state_and_fall(){
    assert_eq!(Igniter::FlintAndSteel.cost(),IgnitionCost::OneDurability);
    assert_eq!(Igniter::FireCharge.cost(),IgnitionCost::OneItem);
    let mut f=Fuse::default();f.goal_tick(Some(0.),true);for _ in 0..9{f.before_ai(false);}
    let data=f.persisted(true).unwrap();assert_eq!((data.max_ticks,data.radius,data.ignited,data.powered),(30,3,false,true));
    let mut cold=Fuse::restore(data).unwrap();assert_eq!(cold.ticks(),0);assert_eq!(cold.before_ai(true),Event::Silent);
    cold.ignite();cold.goal_tick(None,false);assert_eq!(cold.before_ai(true),Event::Primed);
    assert!(cold.fall(3.9));assert_eq!(cold.ticks(),6); // truncates 5.85
    assert!(cold.fall(20.));assert_eq!(cold.ticks(),25);assert!(!cold.fall(f32::NAN));
    let data=cold.persisted(true).unwrap();assert!(data.ignited);let mut reopened=Fuse::restore(data).unwrap();
    assert_eq!(reopened.ticks(),0);assert_eq!(reopened.before_ai(data.powered),Event::Primed);
    for _ in 0..28{reopened.goal_tick(None,false);assert_eq!(reopened.before_ai(data.powered),Event::Silent);}
    assert_eq!(reopened.before_ai(data.powered),Event::Terminal{game_power:6});
    for p in [Persisted{max_ticks:29,..data},Persisted{radius:4,..data}]{assert!(Fuse::restore(p).is_none());}
    println!("CREEPER_FUSE_IGNITER_OK flint_cost=1 charge_cost=1 manual_latch=1 fall_trunc=1 cap25=1 cold_progress_zero=1 powered6=1");
}

/// The native server's completed-entity tick and runtime integer entity ID
/// are explicit witnesses; the engine's random persistent Mob.id cannot
/// silently stand in for the Java session's sequential entity ID.
pub(crate) fn full_goal_selection(entity_tick:i32,runtime_entity_id:i32)->bool{
    entity_tick<=1||entity_tick.wrapping_add(runtime_entity_id)%2==0
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Observation{pub identity:u64,pub distance_sq:f64,pub visible:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct GoalReceipt{pub started:bool,pub stopped:bool,pub halt_navigation:bool,pub ticked:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Selector{running:bool,cached:Option<u64>}
impl Selector{
    pub(crate) fn running(self)->bool{self.running}
    /// Full selector pass performs cleanup and admission; alternate pass
    /// ticks a running every-tick goal only. Control/priority eligibility
    /// and target observations come from the real carrier. Do not treat a
    /// target changed by target-selector as the retained goal target.
    pub(crate) fn after_pre_ai(&mut self,fuse:&mut Fuse,entity_tick:i32,runtime_entity_id:i32,
        movement_control_enabled:bool,can_claim_movement:bool,current_target:Option<Observation>,
        mut resolve:impl FnMut(u64)->Option<Observation>)->GoalReceipt{
        let mut r=GoalReceipt::default();
        if fuse.terminal{self.running=false;self.cached=None;return r;}
        if full_goal_selection(entity_tick,runtime_entity_id){
            let may_run=fuse.goal_can_start(current_target.map(|x|x.distance_sq));
            if self.running&&(!movement_control_enabled||!can_claim_movement||!may_run){
                self.running=false;self.cached=None;r.stopped=true;
            }
            if !self.running&&movement_control_enabled&&can_claim_movement&&may_run{
                self.running=true;self.cached=current_target.map(|t|t.identity);
                r.started=true;r.halt_navigation=true;
            }
        }
        if self.running{
            let cached=self.cached.and_then(|k|resolve(k).filter(|o|o.identity==k));
            fuse.goal_tick(cached.map(|o|o.distance_sq),cached.is_some_and(|o|o.visible));
            r.ticked=true;
        }
        r
    }
}

#[test]
fn creeper_fuse_native_selector_cadence_identity_and_cleanup(){
    for id in [-3,-2,0,1,2,i32::MAX]{for t in 0..20{
        assert_eq!(full_goal_selection(t,id),t<=1||(t.wrapping_add(id)&1)==0);
    }}
    assert!(full_goal_selection(i32::MAX,1)); // signed wrapping i32 addition
    let mut f=Fuse::default();let mut s=Selector::default();
    let a=Observation{identity:10,distance_sq:8.,visible:true};
    let b=Observation{identity:20,distance_sq:1.,visible:true};
    let observe=|id|if id==a.identity{Some(a)}else if id==b.identity{Some(b)}else{None};
    assert_eq!(f.before_ai(false),Event::Silent);
    assert_eq!(s.after_pre_ai(&mut f,1,1,true,true,Some(a),observe),GoalReceipt{started:true,halt_navigation:true,ticked:true,stopped:false});
    assert_eq!(f.before_ai(false),Event::Primed);
    // Alternate pass must not rerun start/cleanup even with changed
    // current target and blocked controls; it uses the cached original.
    let removed=|_:u64|None;
    assert_eq!(s.after_pre_ai(&mut f,2,1,false,false,Some(b),removed),GoalReceipt{started:false,stopped:false,halt_navigation:false,ticked:true});
    assert!(s.running());assert_eq!(f.before_ai(false),Event::Silent);assert_eq!(f.ticks(),0);
    assert_eq!(s.after_pre_ai(&mut f,3,1,false,false,Some(b),observe),GoalReceipt{started:false,stopped:true,halt_navigation:false,ticked:false});
    assert!(!s.running());
    // Alternate pass cannot start even an immediately eligible target.
    assert_eq!(s.after_pre_ai(&mut f,4,1,true,true,Some(b),observe),GoalReceipt::default());
    assert!(!s.running());
    // Higher-priority control owner on a full pass prevents admission.
    assert_eq!(s.after_pre_ai(&mut f,5,1,true,false,Some(b),observe),GoalReceipt::default());
    assert_eq!(s.after_pre_ai(&mut f,6,1,true,true,Some(b),observe),GoalReceipt::default());
    assert_eq!(s.after_pre_ai(&mut f,7,1,true,true,Some(b),observe),GoalReceipt{started:true,stopped:false,halt_navigation:true,ticked:true});
    assert_eq!(f.before_ai(false),Event::Primed);
    // A resolver returning a different identity is unknown, not a cached
    // target switch, even when it is a valid accessible target.
    assert!(s.after_pre_ai(&mut f,8,1,true,true,Some(a),|_|Some(a)).ticked);
    assert_eq!(f.before_ai(false),Event::Silent);assert_eq!(f.ticks(),0);
    // On a full pass, a higher-priority MOVE goal can displace the
    // running goal. The caller supplies this ownership result.
    assert_eq!(s.after_pre_ai(&mut f,9,1,true,false,Some(a),observe),GoalReceipt{started:false,stopped:true,halt_navigation:false,ticked:false});
    assert!(!s.running());
    println!("CREEPER_FUSE_SELECTOR_OK full_parity=1 alternate_running_only=1 retained_identity=1 cleanup=1 movement_claim=1 actual_navigation_receipt=1");
}
