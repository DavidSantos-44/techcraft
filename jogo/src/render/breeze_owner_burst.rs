//! Own Breeze receives its projectile burst's entity impulse. Source
//! proves no ignoreExplosion override/default resistance0. Native body
//! velocity is recorded; general Brain/locomotion is a different owner.
use super::*;
use crate::breeze_native_body as body;
use super::{breeze_native_burst as player,breeze_native_flight as flight};
const MAGIC:&[u8]=b"BWO1";
pub(super) const MARK:&str="qa-breeze-owner-burst-process.txt";
pub(super) const MARK_BYTES:&[u8]=b"TECHCRAFT BREEZE OWNER BURST PROCESS 1\n";
const ROW:usize=8+2+2+10*8+6*4;
type V=[f64;3];
fn arr(v:Vec3)->V{[f64::from(v.x),f64::from(v.y),f64::from(v.z)]}
fn sub(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn add(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn length(a:V)->f64{a.iter().map(|v|v*v).sum::<f64>().sqrt()}
fn bump(v:Vec3,d:V)->Vec3{v+Vec3::new((d[0]*20.)as f32,(d[1]*20.)as f32,(d[2]*20.)as f32)}
fn finite(v:Vec3)->bool{crate::vehicle::finite(v)&&v.x.abs()<1e6&&v.y.abs()<1e6&&v.z.abs()<1e6}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Receipt{
    owner:u64,center:V,feet:V,eye:f64,e:player::Exposure,delta:V,before:Vec3,after:Vec3,
}
impl Receipt{
    fn valid(self)->bool{
        self.owner==body::ID&&self.eye==self.feet[1]+f64::from(body::EYE_HEIGHT)
            &&finite(self.before)&&finite(self.after)
            &&player::impulse(self.feet,self.eye,self.center,self.e,false,0.)==Some(self.delta)
            &&bump(self.before,self.delta)==self.after
    }
    fn encode(self)->Vec<u8>{
        let mut out=Vec::with_capacity(ROW);out.extend_from_slice(&self.owner.to_le_bytes());
        out.extend_from_slice(&self.e.visible.to_le_bytes());out.extend_from_slice(&self.e.total.to_le_bytes());
        for x in self.center.iter().chain(&self.feet).chain(&[self.eye]).chain(&self.delta){out.extend_from_slice(&x.to_le_bytes());}
        for v in [self.before,self.after]{for x in [v.x,v.y,v.z]{out.extend_from_slice(&x.to_le_bytes());}}
        assert_eq!(out.len(),ROW);out
    }
    fn decode(b:&[u8])->Option<Self>{
        if b.len()!=ROW{return None;}
        let f=|i:usize|f64::from_le_bytes(b[12+i*8..20+i*8].try_into().unwrap());
        let g=|i:usize|f32::from_le_bytes(b[92+i*4..96+i*4].try_into().unwrap());
        let r=Self{owner:u64::from_le_bytes(b[0..8].try_into().unwrap()),e:player::Exposure{visible:u16::from_le_bytes(b[8..10].try_into().unwrap()),total:u16::from_le_bytes(b[10..12].try_into().unwrap())},
            center:std::array::from_fn(|i|f(i)),feet:std::array::from_fn(|i|f(3+i)),eye:f(6),delta:std::array::from_fn(|i|f(7+i)),
            before:Vec3::new(g(0),g(1),g(2)),after:Vec3::new(g(3),g(4),g(5))};
        r.valid().then_some(r)
    }
}
type Inner=(save::SaveGame,Option<Mob>,flight::Flight,Option<player::Receipt>,Option<player::Motion>);
fn inner(raw:&[u8])->Result<Inner,String>{
    if player::is_archive(raw){let(g,m,f,r,motion)=player::open(raw)?;Ok((g,m,f,Some(r),Some(motion)))}
    else{let(g,m,f)=flight::open(raw)?;Ok((g,m,f,None,None))}
}
fn bound(r:Receipt,m:Option<&Mob>,f:&flight::Flight)->bool{
    r.valid()&&f.owner_id()==r.owner&&f.pending_center()==Some(r.center)
        &&m.is_none_or(|m|m.id==r.owner&&m.kind==MobKind::Breeze&&m.vel==r.after)
}
pub(super) fn seal(base:&[u8],r:Receipt)->Result<Vec<u8>,String>{
    let(_,m,f,_,_)=inner(base)?;
    if !bound(r,m.as_ref(),&f){return Err("BWO1 native owner receipt mismatch".into());}
    let mut out=Vec::with_capacity(8+base.len()+ROW+64);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.extend_from_slice(base);
    out.extend_from_slice(&r.encode());out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub(super) fn is_archive(raw:&[u8])->bool{raw.starts_with(MAGIC)}
pub(super) fn open(raw:&[u8])->Result<(Inner,Receipt),String>{
    if raw.len()<8+ROW+64||!is_archive(raw){return Err("BWO1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    if n>64*1024*1024+4096||8+n+ROW+64!=raw.len(){return Err("BWO1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BWO1 hash".into());}
    let i=inner(&raw[8..8+n])?;let r=Receipt::decode(&raw[8+n..end]).ok_or("BWO1 canonical receipt")?;
    if !bound(r,i.1.as_ref(),&i.2){return Err("BWO1 owner mismatch".into());}Ok((i,r))
}
impl App{
    pub(super) fn breeze_owner_burst_tick(&mut self){
        let Some(s)=self.breeze_body_session.as_mut()else{return;};
        if !s.owner_burst_enabled||s.owner_burst.is_some(){return;}
        let Some(f)=s.flight.as_ref()else{return;};
        let Some(center)=f.pending_center()else{return;};
        // Only first actual observation. Unsupported geometry is withheld
        // and never retroactively replays after edits/reopen.
        s.owner_burst_enabled=false;
        if !s.owner_burst_scope(){return;}
        let mut matches=self.mobs.iter_mut().filter(|m|m.id==f.owner_id()&&m.kind==MobKind::Breeze&&m.health>0.);
        let Some(m)=matches.next()else{return;};if matches.next().is_some(){return;}
        if !m.effects.is_empty()||m.leash.is_some(){return;}
        let feet=arr(m.pos);let eye=feet[1]+f64::from(body::EYE_HEIGHT);
        let q=length(sub(feet,center))/6.;
        let e=if q>1.||length(sub([feet[0],eye,feet[2]],center))==0.{player::Exposure{visible:0,total:0}}
        else{
            let hw=f64::from(body::WIDTH)*0.5;
            let lo=add(feet,[-hw,0.,-hw]);let hi=add(feet,[hw,f64::from(body::HEIGHT),hw]);
            let Some(e)=player::exposure(&self.world,lo,hi,center)else{return;};e
        };
        let Some(delta)=player::impulse(feet,eye,center,e,false,0.)else{return;};
        let before=m.vel;let after=bump(before,delta);
        let r=Receipt{owner:m.id,center,feet,eye,e,delta,before,after};
        if !r.valid(){return;}
        m.vel=after;s.owner_burst=Some(r);
    }
}

pub(super) fn verify(a:&mut App,case:&str)->Result<(),String>{
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    let index=a.mobs.iter().position(|m|m.kind==MobKind::Breeze&&m.id==body::ID).ok_or("owner absent")?;
    let origin=a.mobs[index].pos;let y=origin.y.floor()as i32;
    a.player.pos=origin+Vec3::new(4.,0.,0.);
    a.settings.difficulty=crate::shell::Difficulty::Normal;a.survival.mode=GameMode::Survival;a.survival.health=20.;
    let block=IVec3::new(11,y,8);
    match case{
        "clear"|"far"=>{},
        "wall"|"unknown"=>{
            for yy in y..=y+2{for z in 7..=9{a.world.set_block_quiet(IVec3::new(11,yy,z),crate::block::STONE);}}
            if case=="wall"{for yy in y..=y+2{for x in 7..=12{a.world.set_block_quiet(IVec3::new(x,yy,10),crate::block::STONE);}}}
            else{for yy in y..=y+2{for x in 9..=10{a.world.set_block_quiet(IVec3::new(x,yy,10),crate::block::GLASS);}}}
        },
        _=>return Err("case".into()),
    }
    let before=Vec3::new(1.5,-0.75,0.25);
    a.mobs[index].vel=before;
    let p_before=player::Motion{vel:Vec3::new(0.5,0.25,-0.5),knockback:Vec3::new(0.125,0.,-0.25)};
    p_before.restore(&mut a.player);
    assert!(a.breeze_body_session.as_ref().unwrap().owner_burst_enabled);
    super::breeze_body_phase::start_flight_proof(a,super::breeze_wind_launch::Plan{samples:[0.5;6],passenger:false})?;
    for _ in 0..17{a.tick_projectiles(0.05,true);}
    assert!(a.breeze_body_session.as_ref().unwrap().owner_burst.is_none());
    // Explicit witnessed positions after the projectile launch. The
    // projectile's owner identity/velocity remain the same native body.
    // Not claimed as autonomous movement AI.
    if matches!(case,"wall"|"unknown"){a.mobs[index].pos.z=origin.z+3.55;}
    if case=="far"{a.mobs[index].pos.z=origin.z+10.;}
    let feet=a.mobs[index].pos;
    for _ in 0..16{a.tick_projectiles(0.05,true);}
    let s=a.breeze_body_session.as_ref().unwrap();
    assert!(s.flight.as_ref().and_then(flight::Flight::pending_center).is_some());
    assert!(!s.owner_burst_enabled);assert!(!s.burst_enabled);
    let r=s.owner_burst;
    let player_receipt=s.burst.expect("separate source player receipt");
    let player_after=player::Motion::get(&a.player);
    let native=a.mobs.iter().find(|m|m.id==body::ID).unwrap();
    assert_eq!(native.health,30.);assert_eq!(native.pos,feet);
    if case=="unknown"{
        assert!(r.is_none());assert_eq!(native.vel,before);
    }else{
        let r=r.expect("native owner receipt");assert!(r.valid());assert_eq!(r.owner,body::ID);
        assert_eq!(r.before,before);assert_eq!(native.vel,r.after);
        assert_eq!(r.feet,arr(feet));
        match case{
            "clear"=>{assert_eq!(r.e.visible,r.e.total);assert!(r.e.total>0);assert!(length(r.delta)>0.);assert!(r.after.x<before.x);},
            "wall"=>{assert_eq!(r.e.visible,0);assert!(r.e.total>0);assert_eq!(r.after,before);},
            "far"=>{assert_eq!(r.e.total,0);assert_eq!(r.after,before);},
            _=>unreachable!(),
        }
    }
    if matches!(case,"wall"|"unknown"){assert_eq!(a.world.get_block(block),crate::block::STONE);}
    assert_eq!(a.survival.health,if matches!(case,"clear"|"far"){19.}else{20.});
    let owner_after=native.vel;
    for _ in 0..20{a.tick_projectiles(0.05,true);}
    assert_eq!(a.mobs.iter().find(|m|m.id==body::ID).unwrap().vel,owner_after);
    assert_eq!(player::Motion::get(&a.player),player_after);
    assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,Some(player_receipt));
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;
    if let Some(r)=r{
        let(i,stored)=open(&bytes)?;
        assert_eq!(stored,r);assert_eq!(i.1.unwrap().vel,owner_after);assert_eq!(i.3,Some(player_receipt));assert_eq!(i.4,Some(player_after));
        assert!(player::open(&bytes).is_err());assert!(flight::open(&bytes).is_err());assert!(save::game_from_bytes(&bytes).is_err());
        for offset in [0,12+7*8]{
            let mut forged=bytes.clone();let end=forged.len()-64;forged[end-ROW+offset]^=1;
            let h=crate::updater::sha256_hex(&forged[..end]);forged[end..].copy_from_slice(h.as_bytes());assert!(open(&forged).is_err());
        }
    }else{assert!(player::open(&bytes).is_ok());}
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==body::SLUG).cloned().ok_or("room missing")?;
        a.start_loading("QA Breeze own wind burst",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing{return Err(a.error_message.clone());}Ok(())
    };
    for _ in 0..2{
        reopen(a)?;
        let m=a.mobs.iter().find(|m|m.id==body::ID).unwrap();
        assert_eq!(m.vel,owner_after);assert_eq!(m.pos,feet);assert_eq!(m.health,30.);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().owner_burst,r);assert!(!a.breeze_body_session.as_ref().unwrap().owner_burst_enabled);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,Some(player_receipt));assert_eq!(player::Motion::get(&a.player),player_after);
        if r.is_some(){
            let marker=path.parent().unwrap().parent().unwrap().parent().unwrap().join(MARK);
            std::fs::write(&marker,b"bad").map_err(|e|e.to_string())?;assert!(!a.breeze_body_can_save(false));std::fs::write(&marker,MARK_BYTES).map_err(|e|e.to_string())?;
        }else{
            for yy in y..=y+2{for x in 9..=10{a.world.set_block_quiet(IVec3::new(x,yy,10),crate::block::AIR);}}
        }
        for _ in 0..20{a.tick_projectiles(0.05,true);}
        let n=a.mobs.iter().find(|m|m.id==body::ID).unwrap();
        assert_eq!(n.vel,owner_after);assert_eq!(n.pos,feet);assert_eq!(n.health,30.);
        assert_eq!(player::Motion::get(&a.player),player_after);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    }
    let e=r.map_or(player::Exposure{visible:0,total:0},|r|r.e);
    println!("BREEZE_NATIVE_OWNER_BURST_OK case={} owner_id=1 visible={} total={} owner_consumed={} additive_velocity={} native_reopen=2 duplicate_owner=0 duplicate_player=0 owner_hp30=1 displacement_unimplemented=1 block_trigger=0",case,e.visible,e.total,u8::from(r.is_some()),u8::from(r.is_some_and(|r|length(r.delta)>0.)));
    Ok(())
}
