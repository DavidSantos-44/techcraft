//! Player portion of scoped Breeze wind burst. No block TRIGGER,
//! non-player entity impulse, blast damage, particles, or deflection.
use super::*;
use crate::block::{AIR,STONE,is_water};
use super::breeze_native_flight as flight;
const MAGIC:&[u8]=b"BWB1";
pub(super) const MARK:&str="qa-breeze-burst-process.txt";
pub(super) const MARK_BYTES:&[u8]=b"TECHCRAFT BREEZE BURST PROCESS 1\n";
type V=[f64;3];
const REACH:f64=6.;
const ROW:usize=2+2+1+8*13+4*18;
fn arr(v:Vec3)->V{[f64::from(v.x),f64::from(v.y),f64::from(v.z)]}
fn sub(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn add(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn mul(a:V,b:f64)->V{std::array::from_fn(|i|a[i]*b)}
fn length(a:V)->f64{a.iter().map(|v|v*v).sum::<f64>().sqrt()}
fn finite(a:V)->bool{a.iter().all(|v|v.is_finite()&&v.abs()<30_000_100.)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Exposure{pub(super) visible:u16,pub(super) total:u16}
impl Exposure{
    fn valid(self)->bool{self.visible<=self.total&&self.total<=216}
    fn ratio(self)->f64{if self.total==0{0.}else{f64::from(self.visible as f32/self.total as f32)}}
}
fn intersects(a:V,d:V,lo:V,hi:V)->bool{
    let mut near:f64=0.;let mut far:f64=1.;
    for i in 0..3{
        if d[i].abs()<1e-15{if a[i]<lo[i]||a[i]>hi[i]{return false;}continue;}
        let p=(lo[i]-a[i])/d[i];let q=(hi[i]-a[i])/d[i];
        near=near.max(p.min(q));far=far.min(p.max(q));
        if near>far{return false;}
    }near<=1.&&far>=0.
}
/// The source uses COLLIDER with Fluid.NONE. This narrow pocket accepts
/// only known full stone cubes/air/water; unknown cells fail closed,
/// never falsely count a ray as clear or occluded.
fn seen(w:&World,sample:V,center:V)->Option<bool>{
    let d=sub(center,sample);
    let min=std::array::from_fn::<_,3,_>(|i|sample[i].min(center[i]).floor()as i32);
    let max=std::array::from_fn::<_,3,_>(|i|sample[i].max(center[i]).floor()as i32);
    if (0..3).any(|i|max[i]-min[i]>8){return None;}
    let mut blocked=false;
    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
        let lo=[f64::from(x),f64::from(y),f64::from(z)];
        if !intersects(sample,d,lo,add(lo,[1.;3])){continue;}
        let p=IVec3::new(x,y,z);if !w.is_resident(p){return None;}
        let id=w.get_block(p);if id==AIR||is_water(id){continue;}
        if id==STONE{blocked=true;}else{return None;}
    }}}
    Some(!blocked)
}
pub(super) fn exposure(w:&World,lo:V,hi:V,center:V)->Option<Exposure>{
    let size=sub(hi,lo);if !finite(lo)||!finite(hi)||size.iter().any(|x|*x<0.||*x>2.){return None;}
    let step=size.map(|x|1./(x*2.+1.));
    let offset=[(1.-(1./step[0]).floor()*step[0])/2.,0.,(1.-(1./step[2]).floor()*step[2])/2.];
    let mut e=Exposure{visible:0,total:0};let mut x=0.;
    while x<=1.{let mut y=0.;while y<=1.{let mut z=0.;while z<=1.{
        let t=[x,y,z];
        let sample=std::array::from_fn(|i|lo[i]+t[i]*(hi[i]-lo[i])+offset[i]);
        e.total+=1;if seen(w,sample,center)?{e.visible+=1;}
        z+=step[2];
    }y+=step[1];}x+=step[0];}
    e.valid().then_some(e)
}
pub(super) fn impulse(feet:V,eye_y:f64,center:V,e:Exposure,flying:bool,resistance:f64)->Option<V>{
    if !finite(feet)||!eye_y.is_finite()||!finite(center)||!e.valid()||!resistance.is_finite(){return None;}
    let q=length(sub(feet,center))/REACH;
    let direction=sub([feet[0],eye_y,feet[2]],center);
    let len=length(direction);
    if q>1.||len==0.{return (e.total==0).then_some([0.;3]);}
    if e.total==0{return None;}
    let multiplier=if flying{0.}else{1.};
    let strength=(1.-q)*e.ratio()*multiplier*(1.-resistance);
    Some(mul(direction.map(|x|x/len),strength))
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Motion{pub vel:Vec3,pub knockback:Vec3}
impl Motion{
    pub(super) fn get(p:&Player)->Self{Self{vel:p.vel,knockback:p.knockback}}
    pub(super) fn restore(self,p:&mut Player){p.vel=self.vel;p.knockback=self.knockback;}
    fn valid(self)->bool{[self.vel,self.knockback].into_iter().all(|v|crate::vehicle::finite(v)&&v.x.abs()<1e6&&v.y.abs()<1e6&&v.z.abs()<1e6)}
    fn bumped(self,delta:V)->Self{
        // Java deltaMovement is blocks/tick; TechCraft Player::vel is
        // blocks/sec. Its horizontal knockback carrier survives the
        // next movement-input update. No double integration: update
        // assigns horizontal velocity from control+knockback.
        let d=Vec3::new((delta[0]*20.)as f32,(delta[1]*20.)as f32,(delta[2]*20.)as f32);
        Self{vel:self.vel+d,knockback:self.knockback+Vec3::new(d.x,0.,d.z)}
    }
    fn bytes(self,o:&mut Vec<u8>){for v in [self.vel,self.knockback]{for x in [v.x,v.y,v.z]{o.extend_from_slice(&x.to_le_bytes());}}}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Receipt{
    center:V,feet:V,eye:f64,e:Exposure,flying:bool,resistance:f64,delta:V,before:Motion,after:Motion,
}
impl Receipt{
    fn valid(self)->bool{
        self.resistance==0.&&self.eye==self.feet[1]+f64::from(crate::physics::EYE_HEIGHT)&&self.before.valid()&&self.after.valid()&&self.before.knockback.y==0.
            &&impulse(self.feet,self.eye,self.center,self.e,self.flying,self.resistance)==Some(self.delta)
            &&self.before.bumped(self.delta)==self.after
    }
    fn encode(self,current:Motion)->Vec<u8>{
        let mut out=Vec::with_capacity(ROW);out.extend_from_slice(&self.e.visible.to_le_bytes());out.extend_from_slice(&self.e.total.to_le_bytes());out.push(u8::from(self.flying));
        for x in self.center.iter().chain(&self.feet).chain(&[self.eye,self.resistance]).chain(&self.delta){
            out.extend_from_slice(&x.to_le_bytes());
        }
        // 3+3+2+3 =11 scalar doubles, two explicit reserved zeros.
        out.extend_from_slice(&[0;16]);
        self.before.bytes(&mut out);self.after.bytes(&mut out);current.bytes(&mut out);
        assert_eq!(out.len(),ROW);out
    }
    fn decode(b:&[u8])->Option<(Self,Motion)>{
        if b.len()!=ROW||b[4]>1||b[5+11*8..5+13*8]!=[0;16]{return None;}
        let f=|i:usize|f64::from_le_bytes(b[5+i*8..13+i*8].try_into().unwrap());
        let g=|i:usize|f32::from_le_bytes(b[109+i*4..113+i*4].try_into().unwrap());
        let m=|i:usize|Motion{vel:Vec3::new(g(i),g(i+1),g(i+2)),knockback:Vec3::new(g(i+3),g(i+4),g(i+5))};
        let r=Self{e:Exposure{visible:u16::from_le_bytes(b[0..2].try_into().unwrap()),total:u16::from_le_bytes(b[2..4].try_into().unwrap())},flying:b[4]==1,
            center:std::array::from_fn(|i|f(i)),feet:std::array::from_fn(|i|f(3+i)),eye:f(6),resistance:f(7),delta:std::array::from_fn(|i|f(8+i)),before:m(0),after:m(6)};
        let current=m(12);(r.valid()&&current.valid()).then_some((r,current))
    }
}
pub(super) fn is_archive(b:&[u8])->bool{b.starts_with(MAGIC)}
pub(super) fn seal(bwf:&[u8],receipt:Receipt,current:Motion)->Result<Vec<u8>,String>{
    let(_,_,f)=flight::open(bwf)?;
    if f.pending_center()!=Some(receipt.center)||!receipt.valid()||!current.valid(){return Err("BWB1 invalid receipt".into());}
    let mut out=Vec::with_capacity(8+bwf.len()+ROW+64);out.extend_from_slice(MAGIC);out.extend_from_slice(&(bwf.len()as u32).to_le_bytes());out.extend_from_slice(bwf);
    out.extend_from_slice(&receipt.encode(current));out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub(super) fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>,flight::Flight,Receipt,Motion),String>{
    if raw.len()<8+ROW+64||!is_archive(raw){return Err("BWB1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    if n>64*1024*1024+4096||8+n+ROW+64!=raw.len(){return Err("BWB1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BWB1 hash".into());}
    let(g,m,f)=flight::open(&raw[8..8+n])?;let(r,motion)=Receipt::decode(&raw[8+n..end]).ok_or("BWB1 canonical receipt")?;
    if f.pending_center()!=Some(r.center){return Err("BWB1 contact mismatch".into());}Ok((g,m,f,r,motion))
}
impl App{
    pub(super) fn breeze_native_burst_tick(&mut self){
        let Some(s)=self.breeze_body_session.as_mut()else{return;};
        if !s.burst_enabled||s.burst.is_some(){return;}
        let Some(center)=s.flight.as_ref().and_then(flight::Flight::pending_center)else{return;};
        // First terminal observation is the sole attempted player effect.
        // Unknown before contact cannot be silently retried after terrain
        // changes/reopen: an unconsumed terminal BWF1 opens with this off.
        s.burst_enabled=false;
        if !s.burst_scope(){return;}
        // Only standing, unequipped, non-riding native Player. The
        // real source has more target kinds and attributes; no invented
        // default for a protected/mounted/crouching target.
        if self.player.seated||self.player.sneaking||self.player.gliding||self.survival.is_dead()
            ||self.survival.armor.iter().any(Option::is_some)||!self.survival.effects.is_empty()
            ||self.player.knockback.y!=0.{return;}
        let feet=arr(self.player.pos);let eye=feet[1]+f64::from(crate::physics::EYE_HEIGHT);
        let direction=sub([feet[0],eye,feet[2]],center);let q=length(sub(feet,center))/REACH;
        let e=if q>1.||length(direction)==0.{Exposure{visible:0,total:0}}else{
            // Source target box built from nominal float dimensions,
            // in double coordinates. Same scope as BWF1.
            let hw=f64::from(crate::physics::PLAYER_HALF_WIDTH);
            let lo=add(feet,[-hw,0.,-hw]);let hi=add(feet,[hw,f64::from(crate::physics::PLAYER_HEIGHT),hw]);
            let Some(e)=exposure(&self.world,lo,hi,center)else{return;};e
        };
        let flying=self.player.flying;let resistance=0.;
        let Some(delta)=impulse(feet,eye,center,e,flying,resistance)else{return;};
        let before=Motion::get(&self.player);let after=before.bumped(delta);
        let receipt=Receipt{center,feet,eye,e,flying,resistance,delta,before,after};
        if !receipt.valid(){return;}
        // This receipt consumes only the player impulse, not the burst
        // block effects or other entities. No explosion HP damage.
        after.restore(&mut self.player);s.burst=Some(receipt);
    }
}

pub(super) fn verify(a:&mut App,case:&str)->Result<(),String>{
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    let owner=a.mobs.iter().find(|m|m.kind==MobKind::Breeze).unwrap().pos;
    let ay=owner.y.floor()as i32;
    a.player.pos=owner+Vec3::new(4.,0.,0.);
    a.settings.difficulty=crate::shell::Difficulty::Normal;a.survival.mode=GameMode::Survival;a.survival.health=20.;
    let block=IVec3::new(11,ay,8);
    match case{
        "clear"=>{},
        "partial"|"flying"=>{a.world.set_block_quiet(block,STONE);},
        "wall"|"far"|"unknown"=>{for y in ay..=ay+2{for z in 7..=9{a.world.set_block_quiet(IVec3::new(11,y,z),STONE);}}},
        _=>return Err("case".into()),
    }
    if case=="unknown"{a.world.set_block_quiet(IVec3::new(12,ay,8),crate::block::GLASS);}
    let before=Motion{vel:Vec3::new(1.,2.,-3.),knockback:Vec3::new(0.5,0.,-0.25)};
    before.restore(&mut a.player);
    assert!(a.breeze_body_session.as_ref().unwrap().burst_enabled);
    super::breeze_body_phase::start_flight_proof(a,super::breeze_wind_launch::Plan{samples:[0.5;6],passenger:false})?;
    for _ in 0..17{a.tick_projectiles(0.05,true);}
    assert!(a.breeze_body_session.as_ref().unwrap().burst.is_none());
    // For the partial witness, move sideways only after the charge
    // launches. Its fixed ray still hits the same full stone; target
    // sample rays straddle the block's lateral edge.
    if matches!(case,"partial"|"flying"){a.player.pos.z=owner.z+3.55;}
    if case=="far"{a.player.pos=owner+Vec3::new(13.,0.,0.);}
    if case=="flying"{a.survival.mode=GameMode::Creative;a.player.flying=true;}
    let drops=a.drops.len();let orbs=a.orbs.len();
    for _ in 0..16{a.tick_projectiles(0.05,true);}
    let s=a.breeze_body_session.as_ref().unwrap();
    assert!(s.flight.as_ref().and_then(flight::Flight::pending_center).is_some());
    assert!(!s.burst_enabled);assert_eq!(a.drops.len(),drops);assert_eq!(a.orbs.len(),orbs);
    assert_eq!(a.survival.health,if case=="clear"{19.}else{20.});
    if case!="clear"{assert_eq!(a.world.get_block(block),STONE);}
    let receipt=s.burst;
    if case=="unknown"{
        assert!(receipt.is_none());assert_eq!(Motion::get(&a.player),before);
    }else{
        let r=receipt.expect("player receipt");
        assert_eq!(r.before,before);assert_eq!(r.after,Motion::get(&a.player));assert!(r.valid());
        match case{
            "clear"=>{assert_eq!(r.e.visible,r.e.total);assert!(r.e.total>0);assert!(length(r.delta)>0.);},
            "partial"=>{assert!(r.e.visible>0&&r.e.visible<r.e.total,"partial exposure {:?}",r.e);assert!(length(r.delta)>0.);},
            "wall"=>{assert_eq!(r.e.visible,0);assert!(r.e.total>0);assert_eq!(r.delta,[0.;3]);},
            "far"=>{assert_eq!(r.e.total,0);assert_eq!(r.delta,[0.;3]);},
            "flying"=>{assert!(r.flying);assert!(r.e.visible>0);assert_eq!(r.delta,[0.;3]);},
            _=>unreachable!(),
        }
        // Independently check exact resistance factor on same witnessed
        // exposure and position; native no-armor attribute remains 0.
        if length(r.delta)>0.{
            assert_eq!(impulse(r.feet,r.eye,r.center,r.e,false,1.),Some([0.;3]));
            let reduced=impulse(r.feet,r.eye,r.center,r.e,false,0.25).unwrap();
            assert!(sub(reduced,mul(r.delta,0.75)).iter().all(|x|x.abs()<1e-10));
            assert_eq!(r.after.knockback.y,before.knockback.y);
        }
    }
    let saved_motion=Motion::get(&a.player);
    for _ in 0..20{a.tick_projectiles(0.05,true);}
    assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,receipt);assert_eq!(Motion::get(&a.player),saved_motion);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    if receipt.is_some(){assert_eq!(a.player.vel,Vec3::ZERO);assert_eq!(a.player.knockback,Vec3::ZERO);}
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    if let Some(r)=receipt{
        assert_eq!(open(&raw)?.3,r);assert_eq!(open(&raw)?.4,saved_motion);assert!(flight::open(&raw).is_err());assert!(save::game_from_bytes(&raw).is_err());
        // Rehash forged delta, canonical relation to source inputs fails.
        let mut tampered=raw.clone();let end=tampered.len()-64;let off=end-ROW+5+8*8;
        tampered[off..off+8].copy_from_slice(&(r.delta[0]+0.5).to_le_bytes());
        let sha=crate::updater::sha256_hex(&tampered[..end]);tampered[end..].copy_from_slice(sha.as_bytes());assert!(open(&tampered).is_err());
    }else{assert!(flight::open(&raw).is_ok());}
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==crate::breeze_native_body::SLUG).cloned().ok_or("room missing")?;
        a.start_loading("QA Breeze player burst",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing{return Err(a.error_message.clone());}Ok(())
    };
    for _ in 0..2{
        reopen(a)?;
        assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,receipt);
        assert!(!a.breeze_body_session.as_ref().unwrap().burst_enabled);
        if receipt.is_some(){
            assert_eq!(Motion::get(&a.player),saved_motion);
            let mark=path.parent().unwrap().parent().unwrap().parent().unwrap().join(MARK);
            std::fs::write(&mark,b"bad").map_err(|e|e.to_string())?;assert!(!a.breeze_body_can_save(false));std::fs::write(&mark,MARK_BYTES).map_err(|e|e.to_string())?;
        }else{
            // Changing geometry after the withheld terminal must never
            // synthesize a delayed source burst.
            a.world.set_block_quiet(IVec3::new(12,ay,8),AIR);
        }
        let prior=Motion::get(&a.player);
        for _ in 0..20{a.tick_projectiles(0.05,true);}
        assert_eq!(Motion::get(&a.player),prior);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,receipt);
        assert_eq!(a.survival.health,if case=="clear"{19.}else{20.});
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    }
    if let Some(r)=receipt{
        reopen(a)?;assert_eq!(Motion::get(&a.player),saved_motion);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,Some(r));
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug=="qa-camara-da-patina").cloned().ok_or("prior room missing")?;
        a.start_loading("QA prior world",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing);assert!(a.breeze_body_session.is_none());assert_eq!(a.player.vel,Vec3::ZERO);assert_eq!(a.player.knockback,Vec3::ZERO);
    }
    let e=receipt.map_or(Exposure{visible:0,total:0},|r|r.e);
    println!("BREEZE_NATIVE_PLAYER_BURST_OK case={} visible={} total={} player_consumed={} impulse={} native_reopen=2 duplicate=0 blast_hp_damage=0 block_trigger=0 scope_isolated=1",case,e.visible,e.total,u8::from(receipt.is_some()),u8::from(receipt.is_some_and(|r|length(r.delta)>0.)));
    Ok(())
}
