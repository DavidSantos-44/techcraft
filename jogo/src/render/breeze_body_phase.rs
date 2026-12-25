//! Authored Java 1.21.1 standing-Shoot timed subset, over the native BRQ1
//! owner. Receives explicit observed Brain memories: no autonomous target
//! acquisition, projectile, aim, Brain persistence, or movement is invented.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase { Idle, Charging(u64), Recovering(u64), Cooldown(u64) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Target { Player, Mob(u64), Missing }
#[derive(Clone,Copy,Debug)]
struct Observation { target:Target, shoot:bool, walking:bool, jumping:bool, standing:bool, facing:f64 }
impl Default for Observation {
    fn default()->Self{Self{target:Target::Missing,shoot:false,walking:false,jumping:false,standing:true,facing:0.}}
}
pub(super) struct Clock {
    phase:Phase, ticks:u64, fraction:f64, observation:Observation,
    launch_requests:u32, erased:u32, interrupted:u32,
}
impl Clock {
    fn new(o:Observation)->Self{Self{phase:Phase::Idle,ticks:0,fraction:0.,observation:o,launch_requests:0,erased:0,interrupted:0}}
    pub(super) fn settled(&self)->bool{self.phase==Phase::Idle&&self.launch_requests==0&&!self.observation.shoot}
    // Java Brain forgets an expiring memory before decrementing remaining
    // lifetimes. Behavior timeout is strict now>end. Thus first charge
    // starts at S, launch requested at S+16, stop S+21, release S+32.
    fn tick(&mut self,dt:f32,distance_squared:Option<f64>) {
        if !dt.is_finite()||dt<=0.{return;}
        self.fraction+=f64::from(dt.min(0.25));
        while self.fraction+1e-8>=0.05{
            self.fraction=(self.fraction-0.05).max(0.);
            self.ticks+=1;let now=self.ticks;
            let o=self.observation;
            if matches!(self.phase,Phase::Charging(_)|Phase::Recovering(_)) && (distance_squared.is_none()||!o.shoot){
                self.phase=Phase::Cooldown(now);self.observation.shoot=false;self.interrupted+=1;continue;
            }
            match self.phase {
                Phase::Cooldown(stopped) if now-stopped>10=>self.phase=Phase::Idle,
                Phase::Charging(start) if now-start>15=>{
                    self.phase=Phase::Recovering(start);
                    if o.facing.is_finite()&&o.facing>0.5 {self.launch_requests+=1;}
                    continue;
                }
                Phase::Recovering(start) if now-start>20=>{
                    self.phase=Phase::Cooldown(now);self.observation.shoot=false;continue;
                }
                _=>{}
            }
            if self.phase==Phase::Idle && o.shoot && !o.walking && !o.jumping && o.standing {
                if let Some(d)=distance_squared.filter(|d|d.is_finite()&&*d>=0.){
                    if d<=4.||d>=256. { self.observation.shoot=false;self.erased+=1; }
                    else { self.phase=Phase::Charging(now); }
                }
            }
        }
    }
}
impl App {
    pub(super) fn breeze_body_phase_tick(&mut self,dt:f32,targetable:bool){
        let Some(session)=self.breeze_body_session.as_mut()else{return;};
        let Some(clock)=session.phase.as_mut()else{return;};
        let resident=self.mobs.iter().find(|m|m.id==crate::breeze_native_body::ID&&m.kind==MobKind::Breeze&&m.health>0.);
        let target=match clock.observation.target{
            Target::Player if targetable&&!self.survival.is_dead()&&!self.survival.mode.is_creative()=>Some(self.player.pos),
            Target::Mob(id)=>self.mobs.iter().find(|m|m.id==id&&m.kind==MobKind::Golem&&m.health>0.).map(|m|m.pos),
            _=>None,
        };
        let d=resident.zip(target).map(|(m,p)|{let v=p-m.pos;f64::from(v.dot(v))});
        clock.tick(dt,d);
        #[cfg(feature="qa-breeze-native-flight")]
        if clock.launch_requests==1&&session.flight.is_none(){
            if let(Some(p),Some(m),Some(target))=(session.flight_plan,resident,target){
                if clock.observation.target==Target::Player{
                    let difficulty=match self.settings.difficulty{crate::shell::Difficulty::Peaceful=>0,crate::shell::Difficulty::Easy=>1,crate::shell::Difficulty::Normal=>2,crate::shell::Difficulty::Hard=>3};
                    if let Some(f)=super::breeze_native_flight::Flight::new(m,target,crate::physics::PLAYER_HEIGHT,difficulty,p){
                        session.flight=Some(f);session.flight_plan=None;clock.launch_requests=0;
                    }
                }
            }
        }
        #[cfg(feature="qa-breeze-native-wind-launch")]
        if clock.launch_requests==1&&session.wind.is_none(){
            if let (Some(p),Some(m),Some(target))=(session.wind_plan,resident,target){
                if clock.observation.target==Target::Player{
                    let difficulty=match self.settings.difficulty{
                        crate::shell::Difficulty::Peaceful=>0,crate::shell::Difficulty::Easy=>1,
                        crate::shell::Difficulty::Normal=>2,crate::shell::Difficulty::Hard=>3,
                    };
                    if let Some(l)=super::breeze_wind_launch::Launch::from_observed(m,target,crate::physics::PLAYER_HEIGHT,difficulty,p){
                        session.wind=Some(l);session.wind_plan=None;clock.launch_requests=0;
                    }
                }
            }
        }
    }
}
/// Only called by the disposable headless native App probe. No persisted
/// Brain state or projectile is minted. An unresolved launch request blocks save.
pub(super) fn verify(a:&mut App)->Result<(),String>{
    let m=a.mobs.iter().find(|m|m.kind==MobKind::Breeze).ok_or("native resident absent")?.pos;
    let original=a.current_world.as_ref().ok_or("native room absent")?.save_path.clone();
    let bytes=std::fs::read(&original).map_err(|e|e.to_string())?;
    a.survival.mode=GameMode::Survival;a.survival.health=20.;
    let ready=Observation{target:Target::Player,shoot:true,standing:true,walking:false,jumping:false,facing:1.};
    // Exact range boundary, including native resident and actual player.
    for x in [2.,16.] {
        a.player.pos=m+Vec3::new(x,0.,0.);
        a.breeze_body_session.as_mut().unwrap().phase=Some(Clock::new(ready));
        a.tick_projectiles(0.05,true);
        let c=a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap();
        assert_eq!(c.phase,Phase::Idle);assert_eq!(c.erased,1);assert!(c.settled());
    }
    a.player.pos=m+Vec3::new(4.,0.,0.);
    for blocked in [Observation{walking:true,..ready},Observation{jumping:true,..ready},
        Observation{standing:false,..ready},Observation{target:Target::Missing,..ready},Observation{target:Target::Mob(u64::MAX),..ready}]{
        a.breeze_body_session.as_mut().unwrap().phase=Some(Clock::new(blocked));
        a.tick_projectiles(0.05,true);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap().phase,Phase::Idle);
    }
    // A live actual native IronGolem is eligible, a live native sheep is not.
    let gid=99916501;let sid=99916502;
    a.mobs.push(Mob::new(MobKind::Golem,m+Vec3::new(4.,0.,0.),gid));
    a.mobs.push(Mob::new(MobKind::Sheep,m+Vec3::new(4.,0.,0.),sid));
    for (id,expected) in [(sid,Phase::Idle),(gid,Phase::Charging(1))]{
        a.breeze_body_session.as_mut().unwrap().phase=Some(Clock::new(Observation{target:Target::Mob(id),..ready}));
        a.tick_projectiles(0.05,true);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap().phase,expected);
    }
    a.mobs.retain(|m|m.id!=gid&&m.id!=sid);
    // Loss of observed target interrupts; expires exactly after cooldown.
    a.breeze_body_session.as_mut().unwrap().phase=Some(Clock::new(ready));
    a.tick_projectiles(0.05,true);a.tick_projectiles(0.05,false);
    assert_eq!(a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap().phase,Phase::Cooldown(2));
    for _ in 0..10{a.tick_projectiles(0.05,true);}
    assert_eq!(a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap().phase,Phase::Cooldown(2));
    a.tick_projectiles(0.05,true);
    assert!(a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap().settled());
    // Facing 0.5 (strict) no request; facing >.5 exactly one request.
    for (face,wanted) in [(0.5,0),(0.50001,1)]{
        a.breeze_body_session.as_mut().unwrap().phase=Some(Clock::new(Observation{facing:face,..ready}));
        let get=|a:&App|{let c=a.breeze_body_session.as_ref().unwrap().phase.as_ref().unwrap();(c.phase,c.ticks,c.launch_requests)};
        let before=a.endgame.projectiles.len();
        a.tick_projectiles(0.02,true);assert_eq!(get(a),(Phase::Idle,0,0));
        a.tick_projectiles(0.03,true);assert_eq!(get(a),(Phase::Charging(1),1,0));
        assert!(!a.breeze_body_can_save(false));
        for _ in 0..15{a.tick_projectiles(0.05,true);}
        assert_eq!(get(a),(Phase::Charging(1),16,0));
        a.tick_projectiles(0.05,true);assert_eq!(get(a),(Phase::Recovering(1),17,wanted));
        for _ in 0..4{a.tick_projectiles(0.05,true);}
        assert_eq!(get(a),(Phase::Recovering(1),21,wanted));
        a.tick_projectiles(0.05,true);assert_eq!(get(a),(Phase::Cooldown(22),22,wanted));
        for _ in 0..10{a.tick_projectiles(0.05,true);}
        assert_eq!(get(a),(Phase::Cooldown(22),32,wanted));
        a.tick_projectiles(0.05,true);assert_eq!(get(a),(Phase::Idle,33,wanted));
        assert_eq!(a.breeze_body_can_save(false),wanted==0);
        assert_eq!(a.endgame.projectiles.len(),before);
    }
    // Actual save path cannot overwrite BRQ1 with an unresolved shot.
    assert!(!a.save_game());assert_eq!(std::fs::read(&original).map_err(|e|e.to_string())?,bytes);
    println!("BREEZE_NATIVE_STANDING_PHASE_OK range_edges=2 memory_refusals=5 native_target_kinds=2 interrupted=1 charge15=1 request_offset16=1 recovery4=1 stop21=1 cooldown10=1 release32=1 split_step=1 facing_strict=1 pending_save_refused=1 projectile_minted=0 source_unchanged=1");
    Ok(())
}

#[cfg(feature="qa-breeze-native-wind-launch")]
pub(super) fn start_wind_proof(a:&mut App,p:super::breeze_wind_launch::Plan)->Result<(),String>{
    let s=a.breeze_body_session.as_mut().ok_or("missing native owner")?;
    if s.wind.is_some()||s.wind_plan.is_some()||s.phase.is_some(){return Err("BWL1 duplicate launch owner".into());}
    #[cfg(feature="qa-breeze-native-flight")]
    if s.flight.is_some()||s.flight_plan.is_some(){return Err("BWF1 existing owner".into());}
    s.wind_plan=Some(p);
    s.phase=Some(Clock::new(Observation{target:Target::Player,shoot:true,walking:false,jumping:false,standing:true,facing:1.}));
    Ok(())
}

#[cfg(feature="qa-breeze-native-flight")]
pub(super) fn start_flight_proof(a:&mut App,p:super::breeze_wind_launch::Plan)->Result<(),String>{
    let s=a.breeze_body_session.as_mut().ok_or("missing native owner")?;
    if s.flight.is_some()||s.flight_plan.is_some()||s.wind.is_some()||s.wind_plan.is_some()||s.phase.is_some(){return Err("BWF1 duplicate owner".into());}
    s.flight_plan=Some(p);s.phase=Some(Clock::new(Observation{target:Target::Player,shoot:true,walking:false,jumping:false,standing:true,facing:1.}));Ok(())
}
