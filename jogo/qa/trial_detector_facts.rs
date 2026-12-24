//! Pure Java 1.21.1 detector planner proof, no runtime integration.
//! The caller must provide an actual completed world tick and the result
//! of a VISUAL-shape ray (eye to center, fluids NONE, empty context).
//! Unknown geometry or undelivered ticks never manufacture eligibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pos(i32, i32, i32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode { Survival, Adventure, Creative, Spectator }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State { Inactive, Waiting, Active, WaitingReward, Ejecting, Cooldown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VisualRay { HitSpawner, Miss, HitOther, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect { None, Bad, Trial }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Observation { NoScan, NotVisible, Visible, ConvertBad, BecomeOminous, Unknown }
fn packed(Pos(x,y,z):Pos)->i64 {
    (((x as i64)&0x3ffffff)<<38)|(((z as i64)&0x3ffffff)<<12)|((y as i64)&0xfff)
}
fn in_range(a:Pos,b:Pos)->bool {
    // i128 avoids overflow with any i32 inputs. At vanilla valid world
    // coordinates this equals Java's exact integer squared double.
    let d=|x:i32,y:i32|{let v=i128::from(x)-i128::from(y);v*v};
    d(a.0,b.0)+d(a.1,b.1)+d(a.2,b.2)<14*14
}
fn scan_tick(spawner:Pos,game_time:i64)->bool {
    packed(spawner).wrapping_add(game_time)%20==0
}
fn block_position(p:(f64,f64,f64))->Option<Pos> {
    let floor=|v:f64|v.is_finite().then(||v.floor()).filter(|v|*v>=i32::MIN as f64&&*v<=i32::MAX as f64).map(|x|x as i32);
    Some(Pos(floor(p.0)?,floor(p.1)?,floor(p.2)?))
}
fn plan(spawner:Pos,feet:Pos,mode:Mode,state:State,ominous:bool,
    waiting_active_ready:Option<bool>, tick:Option<i64>,ray:VisualRay,effect:Effect)->Observation {
    let Some(t)=tick else {return Observation::Unknown};
    if !scan_tick(spawner,t){return Observation::NoScan;}
    match state {
        State::Waiting|State::Active=>match waiting_active_ready {
            Some(true)=>{},Some(false)=>return Observation::NoScan,None=>return Observation::Unknown,
        },
        State::Cooldown if !ominous=>{},
        _=>return Observation::NoScan,
    }
    if matches!(mode,Mode::Creative|Mode::Spectator)||!in_range(spawner,feet){return Observation::NotVisible;}
    match ray {
        VisualRay::Unknown=>return Observation::Unknown,
        VisualRay::HitOther=>return Observation::NotVisible,
        VisualRay::HitSpawner|VisualRay::Miss=>{},
    }
    match (ominous,effect,state) {
        (false,Effect::Bad,_)=>Observation::ConvertBad,
        (false,Effect::Trial,_)=>Observation::BecomeOminous,
        (_,_,State::Cooldown)=>Observation::NoScan,
        _=>Observation::Visible,
    }
}
#[test]
fn strict_integer_sphere_floor_and_cadence(){
    let origin=Pos(0,-20,0);
    let mut admitted=0;let mut refused=0;
    for x in -15..=15 {for y in -15..=15{for z in -15..=15{
        let got=in_range(origin,Pos(x,y-20,z));
        assert_eq!(got,(x*x+y*y+z*z)<196);
        if got{admitted+=1}else{refused+=1}
    }}}
    assert_eq!(admitted+refused,31usize.pow(3));
    assert!(in_range(origin,Pos(13,-20,0)));
    assert!(!in_range(origin,Pos(14,-20,0)));
    assert!(!in_range(origin,Pos(0,-6,0)));
    assert!(!in_range(origin,Pos(0,-20,-14)));
    assert!(in_range(origin,Pos(9,-11,5)));
    assert!(!in_range(origin,Pos(10,-10,0)));
    assert_eq!(block_position((-0.01,-20.01,13.999)),Some(Pos(-1,-21,13)));
    assert_eq!(block_position((f64::NAN,0.,0.)),None);
    assert_eq!(packed(Pos(1,2,3)),(1i64<<38)|(3<<12)|2);
    assert_eq!(packed(Pos(-1,-1,-1)),-1);
    for p in [origin,Pos(-1,-1,-1),Pos(30000000,319,-30000000),Pos(-30000000,-64,30000000)] {
        for start in [-101,0,1,100,i64::MAX-19]{
            assert_eq!((0..20).filter(|i|scan_tick(p,start.wrapping_add(*i))).count(),1);
        }
    }
    println!("TRIAL_DETECTOR_INTEGER_OK admitted={admitted} refused={refused} strict14=1 floor_negative=1 cadence20=20");
}
#[test]
fn visual_eligibility_and_cooldown(){
    let sp=Pos(0,0,0);let feet=Pos(13,0,0);
    let choose=|mode,state,ominous,ready,tick,ray,effect|plan(sp,feet,mode,state,ominous,ready,tick,ray,effect);
    for ray in [VisualRay::HitSpawner,VisualRay::Miss] {
        for m in [Mode::Survival,Mode::Adventure] {
            for s in [State::Waiting,State::Active,State::Cooldown] {
                assert_eq!(choose(m,s,false,Some(true),Some(0),ray,Effect::Bad),Observation::ConvertBad);
                assert_eq!(choose(m,s,false,Some(true),Some(0),ray,Effect::Trial),Observation::BecomeOminous);
            }
        }
        for m in [Mode::Creative,Mode::Spectator]{
            assert_eq!(choose(m,State::Waiting,false,Some(true),Some(0),ray,Effect::Bad),Observation::NotVisible);
        }
        for s in [State::Inactive,State::WaitingReward,State::Ejecting]{
            assert_eq!(choose(Mode::Survival,s,false,Some(true),Some(0),ray,Effect::Bad),Observation::NoScan);
        }
        assert_eq!(choose(Mode::Survival,State::Cooldown,true,Some(true),Some(0),ray,Effect::Bad),Observation::NoScan);
        assert_eq!(choose(Mode::Survival,State::Cooldown,false,None,Some(0),ray,Effect::None),Observation::NoScan);
        assert_eq!(choose(Mode::Survival,State::Active,true,Some(true),Some(0),ray,Effect::Bad),Observation::Visible);
    }
    assert_eq!(choose(Mode::Survival,State::Waiting,false,Some(true),Some(0),VisualRay::HitOther,Effect::Bad),Observation::NotVisible);
    assert_eq!(choose(Mode::Survival,State::Waiting,false,Some(true),Some(0),VisualRay::Unknown,Effect::Bad),Observation::Unknown);
    assert_eq!(choose(Mode::Survival,State::Waiting,false,None,Some(0),VisualRay::Miss,Effect::Bad),Observation::Unknown);
    assert_eq!(choose(Mode::Survival,State::Waiting,false,Some(false),Some(0),VisualRay::Miss,Effect::Bad),Observation::NoScan);
    assert_eq!(choose(Mode::Survival,State::Waiting,false,Some(true),None,VisualRay::Miss,Effect::Bad),Observation::Unknown);
    assert_eq!(choose(Mode::Survival,State::Waiting,false,Some(true),Some(1),VisualRay::Miss,Effect::Bad),Observation::NoScan);
    println!("TRIAL_DETECTOR_VISUAL_OK hit_spawner=1 miss=1 other_refused=1 unknown=3 modes=4 normal_cooldown_conversion=1 ominous_cooldown_refused=1 phase_refused=3");
}
