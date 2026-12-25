//! Single-control subset of source Breeze TRIGGER_BLOCK explosions.
//! Exact shell-ray affected membership with explicit observed equal RNG
//! samples; no Java RNG/hash shuffle parity, multi-target order, block
//! damage/drop, or unverified callback.
use super::*;
use crate::{block::{BlockId,AIR,STONE,BEDROCK,LEVER_OFF,LEVER_ON,BUTTON_OFF,BUTTON_ON,is_water},breeze_native_body as body};
use super::{breeze_native_flight as flight,breeze_native_burst as player,breeze_owner_burst as owner};
const MAGIC:&[u8]=b"BWT1";
pub(super) const MARK:&str="qa-breeze-trigger-process.txt";
pub(super) const MARK_BYTES:&[u8]=b"TECHCRAFT BREEZE TRIGGER PROCESS 1\n";
const RAYS:u16=1352;
const ROW:usize=8+3*8+4+1+1+2+4+64+12+2+2;
type V=[f64;3];
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Plan{pub mob_griefing:bool,pub sample:f32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Status{Toggle,Press,PoweredNoop,GriefingOff,NoTarget,MultiRefused}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Receipt{
    owner:u64,center:V,plan:Plan,status:Status,count:u32,affected_hash:[u8;64],target:IVec3,before:BlockId,after:BlockId,
}
fn control(id:BlockId)->bool{matches!(id,LEVER_OFF|LEVER_ON|BUTTON_OFF|BUTTON_ON)}
fn affected(w:&World,center:V,sample:f32)->Option<(Vec<IVec3>,[u8;64])>{
    if !center.iter().all(|v|v.is_finite()&&v.abs()<30_000_000.)||!sample.is_finite()||!(0.0..1.0).contains(&sample){return None;}
    let mut set=std::collections::HashSet::new();let mut rays=0u16;
    for i in 0..16{for j in 0..16{for k in 0..16{
        if i!=0&&i!=15&&j!=0&&j!=15&&k!=0&&k!=15{continue;}
        rays+=1;
        let v=[i,j,k].map(|n|f64::from(n as f32/15.0f32*2.0f32-1.0f32));
        let norm=v.iter().map(|x|x*x).sum::<f64>().sqrt();
        let d=v.map(|x|x/norm);
        let mut p=center;
        let mut strength=3.0f32*(0.7f32+sample*0.6f32);
        while strength>0.{
            let q=IVec3::new(p[0].floor()as i32,p[1].floor()as i32,p[2].floor()as i32);
            // Scope is resident low altitude, away from Java vs native
            // world-height/world-border differences; never invent cells.
            if !w.is_resident(q){return None;}
            let id=w.get_block(q);
            if id==BEDROCK{
                // Source tag also contains Barrier. No native Barrier
                // is registered in this profile; generic unknown refuses.
                strength-=(3_600_000.0f32+0.3f32)*0.3f32;
            }else if !(id==AIR||id==STONE||is_water(id)||control(id)){
                return None; // unknown block callback or resistance
            }
            if strength>0.{set.insert(q);}
            for axis in 0..3{p[axis]+=d[axis]*f64::from(0.3f32);}
            strength-=0.22500000894069672f32;
        }
    }}}
    assert_eq!(rays,RAYS);
    // Source HashSet and shuffle order NOT reproduced. Sort only for a
    // membership witness and archive. A single control callback avoids
    // multi-target order dependency entirely.
    let mut v=set.into_iter().collect::<Vec<_>>();
    v.sort_by_key(|p|(p.x,p.y,p.z));
    let mut raw=Vec::with_capacity(v.len()*12);
    for p in &v{for n in [p.x,p.y,p.z]{raw.extend_from_slice(&n.to_le_bytes());}}
    let h: [u8;64]=crate::updater::sha256_hex(&raw).into_bytes().try_into().ok()?;
    Some((v,h))
}
impl Receipt{
    fn valid(self)->bool{
        if self.owner!=body::ID||!self.center.iter().all(|v|v.is_finite()&&v.abs()<30_000_000.)
            ||!self.plan.sample.is_finite()||!(0.0..1.0).contains(&self.plan.sample)||self.count==0||self.count>u32::from(RAYS)*20
            ||!self.affected_hash.iter().all(|x|x.is_ascii_hexdigit()&&!x.is_ascii_uppercase()){return false;}
        let none=self.target==IVec3::new(0,0,0)&&self.before==AIR&&self.after==AIR;
        match self.status{
            Status::Toggle=>self.plan.mob_griefing&&matches!((self.before,self.after),(LEVER_OFF,LEVER_ON)|(LEVER_ON,LEVER_OFF)),
            Status::Press=>self.plan.mob_griefing&&self.before==BUTTON_OFF&&self.after==BUTTON_ON,
            Status::PoweredNoop=>self.plan.mob_griefing&&self.before==BUTTON_ON&&self.after==BUTTON_ON,
            Status::GriefingOff=>!self.plan.mob_griefing&&none,
            Status::NoTarget|Status::MultiRefused=>self.plan.mob_griefing&&none,
        }
    }
    fn encode(self)->Vec<u8>{
        let mut b=Vec::with_capacity(ROW);b.extend_from_slice(&self.owner.to_le_bytes());
        for f in self.center{b.extend_from_slice(&f.to_le_bytes());}
        b.extend_from_slice(&self.plan.sample.to_le_bytes());b.push(u8::from(self.plan.mob_griefing));b.push(self.status as u8);
        b.extend_from_slice(&RAYS.to_le_bytes());b.extend_from_slice(&self.count.to_le_bytes());b.extend_from_slice(&self.affected_hash);
        for n in [self.target.x,self.target.y,self.target.z]{b.extend_from_slice(&n.to_le_bytes());}
        b.extend_from_slice(&self.before.0.to_le_bytes());b.extend_from_slice(&self.after.0.to_le_bytes());
        assert_eq!(b.len(),ROW);b
    }
    fn decode(b:&[u8])->Option<Self>{
        if b.len()!=ROW||b[36]>1||u16::from_le_bytes(b[38..40].try_into().unwrap())!=RAYS{return None;}
        let status=match b[37]{0=>Status::Toggle,1=>Status::Press,2=>Status::PoweredNoop,3=>Status::GriefingOff,4=>Status::NoTarget,5=>Status::MultiRefused,_=>return None};
        let r=Self{owner:u64::from_le_bytes(b[0..8].try_into().unwrap()),
            center:std::array::from_fn(|i|f64::from_le_bytes(b[8+8*i..16+8*i].try_into().unwrap())),
            plan:Plan{sample:f32::from_le_bytes(b[32..36].try_into().unwrap()),mob_griefing:b[36]==1},status,count:u32::from_le_bytes(b[40..44].try_into().unwrap()),
            affected_hash:b[44..108].try_into().unwrap(),target:IVec3::new(i32::from_le_bytes(b[108..112].try_into().unwrap()),i32::from_le_bytes(b[112..116].try_into().unwrap()),i32::from_le_bytes(b[116..120].try_into().unwrap())),
            before:BlockId(u16::from_le_bytes(b[120..122].try_into().unwrap())),after:BlockId(u16::from_le_bytes(b[122..124].try_into().unwrap()))};
        r.valid().then_some(r)
    }
}
type Inner=(save::SaveGame,Option<Mob>,flight::Flight,Option<player::Receipt>,Option<player::Motion>,Option<owner::Receipt>);
fn inner(raw:&[u8])->Result<Inner,String>{
    if owner::is_archive(raw){let((g,m,f,r,motion),o)=owner::open(raw)?;Ok((g,m,f,r,motion,Some(o)))}
    else if player::is_archive(raw){let(g,m,f,r,motion)=player::open(raw)?;Ok((g,m,f,Some(r),Some(motion),None))}
    else{let(g,m,f)=flight::open(raw)?;Ok((g,m,f,None,None,None))}
}
pub(super) fn is_archive(raw:&[u8])->bool{raw.starts_with(MAGIC)}
pub(super) fn seal(base:&[u8],r:Receipt)->Result<Vec<u8>,String>{
    let(_,_,f,_,_,_)=inner(base)?;
    if !r.valid()||f.owner_id()!=r.owner||f.pending_center()!=Some(r.center){return Err("BWT1 canonical owner/contact".into());}
    let mut b=Vec::with_capacity(8+base.len()+ROW+64);b.extend_from_slice(MAGIC);b.extend_from_slice(&(base.len()as u32).to_le_bytes());b.extend_from_slice(base);
    b.extend_from_slice(&r.encode());b.extend_from_slice(crate::updater::sha256_hex(&b).as_bytes());Ok(b)
}
pub(super) fn open(raw:&[u8])->Result<(Inner,Receipt),String>{
    if raw.len()<8+ROW+64||!is_archive(raw){return Err("BWT1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    if n>64*1024*1024+4096||8+n+ROW+64!=raw.len(){return Err("BWT1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BWT1 hash".into());}
    let i=inner(&raw[8..8+n])?;let r=Receipt::decode(&raw[8+n..end]).ok_or("BWT1 receipt")?;
    if i.2.owner_id()!=r.owner||i.2.pending_center()!=Some(r.center){return Err("BWT1 owner/contact mismatch".into());}
    Ok((i,r))
}
impl App{
    pub(super) fn breeze_native_trigger_tick(&mut self){
        let Some(s)=self.breeze_body_session.as_mut()else{return;};
        if !s.trigger_enabled||s.trigger.is_some(){return;}
        let Some(f)=s.flight.as_ref()else{return;};
        let Some(center)=f.pending_center()else{return;};
        s.trigger_enabled=false;
        let Some(plan)=s.trigger_plan.take()else{return;};
        if !s.trigger_scope(){return;}
        let owner=f.owner_id();
        let Some((cells,hash))=affected(&self.world,center,plan.sample)else{return;};
        let mut r=Receipt{owner,center,plan,status:Status::NoTarget,count:cells.len()as u32,affected_hash:hash,
            target:IVec3::new(0,0,0),before:AIR,after:AIR};
        let targets=cells.into_iter().filter_map(|p|{let id=self.world.get_block(p);control(id).then_some((p,id))}).collect::<Vec<_>>();
        if !plan.mob_griefing{r.status=Status::GriefingOff;}
        else if targets.len()>1{r.status=Status::MultiRefused;}
        else if let Some(&(p,id))=targets.first(){
            r.target=p;r.before=id;
            match id{
                LEVER_OFF|LEVER_ON=>{
                    r.status=Status::Toggle;r.after=if id==LEVER_OFF{LEVER_ON}else{LEVER_OFF};
                    if !r.valid(){return;}
                    if self.redstone.toggle_lever(&mut self.world,p)!=Some(r.after==LEVER_ON){return;}
                    self.queue_affected(p);
                },
                BUTTON_OFF=>{
                    r.status=Status::Press;r.after=BUTTON_ON;
                    if !r.valid()||!self.redstone.press_button(&mut self.world,p){return;}
                    self.queue_affected(p);
                },
                BUTTON_ON=>{r.status=Status::PoweredNoop;r.after=id;},
                _=>return,
            }
        }
        if !r.valid(){return;}
        self.breeze_body_session.as_mut().unwrap().trigger=Some(r);
    }
}

pub(super) fn verify(a:&mut App,case:&str)->Result<(),String>{
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    let m=a.mobs.iter().find(|m|m.kind==MobKind::Breeze&&m.id==body::ID).ok_or("owner absent")?.pos;
    let y=m.y.floor()as i32;
    // Genuine disposable native BRQ1 room; known full cube/air volume
    // encloses every possible source ray of this fixture.
    for cp in [ChunkPos::new(0,0),ChunkPos::new(1,0)]{
        if a.world.chunk(cp).is_none(){a.world.insert_chunk(crate::generation::generate_chunk(body::SEED,cp));}
    }
    for x in 4..=18{for yy in y-6..=y+7{for z in 1..=15{
        a.world.set_block_quiet(IVec3::new(x,yy,z),if yy==y-1{STONE}else{AIR});
    }}}
    let wall=IVec3::new(11,y,8);
    for yy in y..=y+2{for z in 7..=9{a.world.set_block_quiet(IVec3::new(11,yy,z),STONE);}}
    let ordinary=IVec3::new(10,y,9);
    let target=if case=="immune"{IVec3::new(10,y,11)}else if case=="unknown"{IVec3::new(10,y,7)}else{ordinary};
    let before=match case{
        "lever-on"=>LEVER_ON,
        "button"|"button-powered"=>BUTTON_OFF,
        "lever"|"griefing-off"|"immune"|"multi"|"unknown"=>LEVER_OFF,
        _=>return Err("case".into()),
    };
    a.world.set_block_quiet(target,before);
    let second=IVec3::new(10,y,7);
    if case=="multi"{a.world.set_block_quiet(second,BUTTON_OFF);}
    if case=="immune"{for x in 4..=18{for yy in y-6..=y+7{a.world.set_block_quiet(IVec3::new(x,yy,10),BEDROCK);}}}
    if case=="unknown"{a.world.set_block_quiet(ordinary,crate::block::GLASS);}
    a.world.relight_positions(&[ChunkPos::new(0,0),ChunkPos::new(1,0)]);
    if case=="button-powered"{
        assert!(a.redstone.press_button(&mut a.world,target));a.tick_scoped_redstone(0.25);
        assert_eq!(a.redstone.button_timers().get(&target),Some(&0.75));
    }
    let initial_control=a.world.get_block(target);
    a.player.pos=m+Vec3::new(4.,0.,0.);a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.survival.mode=GameMode::Survival;a.survival.health=20.;
    let plan=Plan{mob_griefing:case!="griefing-off",sample:0.5};
    let s=a.breeze_body_session.as_mut().unwrap();assert!(s.trigger_enabled);s.trigger_plan=Some(plan);
    assert!(!a.breeze_body_can_save(false)); // explicit observed RNG plan not silently lost
    super::breeze_body_phase::start_flight_proof(a,super::breeze_wind_launch::Plan{samples:[0.5;6],passenger:false})?;
    let drops=a.drops.len();let xp=a.orbs.len();
    for _ in 0..33{a.tick_projectiles(0.05,true);}
    let s=a.breeze_body_session.as_ref().unwrap();
    let center=s.flight.as_ref().and_then(flight::Flight::pending_center).ok_or("contact absent")?;
    let receipt=s.trigger;assert!(!s.trigger_enabled&&s.trigger_plan.is_none());
    let player_receipt=s.burst;let owner_receipt=s.owner_burst;
    let p_motion=player::Motion::get(&a.player);
    let native=a.mobs.iter().find(|m|m.id==body::ID).unwrap();let o_motion=native.vel;
    assert_eq!(native.health,30.);assert_eq!(a.survival.health,20.);
    assert_eq!(a.world.get_block(wall),STONE);assert_eq!(a.drops.len(),drops);assert_eq!(a.orbs.len(),xp);
    let wanted=match case{"lever"=>LEVER_ON,"lever-on"=>LEVER_OFF,"button"|"button-powered"=>BUTTON_ON,_=>initial_control};
    assert_eq!(a.world.get_block(target),wanted);
    if case=="unknown"{
        assert!(receipt.is_none());assert!(affected(&a.world,center,plan.sample).is_none());
    }else{
        let r=receipt.expect("trigger receipt");assert!(r.valid());assert_eq!(r.owner,body::ID);
        let(cells,hash)=affected(&a.world,center,plan.sample).ok_or("known cells")?;
        assert_eq!(r.count,cells.len()as u32);assert_eq!(r.affected_hash,hash);
        if case=="immune"{
            assert!(!cells.contains(&target));assert!(!cells.contains(&IVec3::new(10,y,10)));assert_eq!(a.world.get_block(IVec3::new(10,y,10)),BEDROCK);assert_eq!(r.status,Status::NoTarget);
        }else{
            assert!(cells.contains(&target));
            match case{
                "lever"|"lever-on"=>assert_eq!(r.status,Status::Toggle),
                "button"=>assert_eq!(r.status,Status::Press),
                "button-powered"=>assert_eq!(r.status,Status::PoweredNoop),
                "griefing-off"=>assert_eq!(r.status,Status::GriefingOff),
                "multi"=>{assert_eq!(r.status,Status::MultiRefused);assert!(cells.contains(&second));assert_eq!(a.world.get_block(second),BUTTON_OFF);},
                _=>unreachable!(),
            }
        }
    }
    if case=="button"{
        assert_eq!(a.redstone.button_timers().get(&target),Some(&1.0));
        a.tick_scoped_redstone(0.25);
        assert_eq!(a.redstone.button_timers().get(&target),Some(&0.75));
    }
    if case=="button-powered"{assert_eq!(a.redstone.button_timers().get(&target),Some(&0.75));}
    for _ in 0..20{a.tick_projectiles(0.05,true);}
    assert_eq!(a.world.get_block(target),wanted);assert_eq!(a.breeze_body_session.as_ref().unwrap().trigger,receipt);
    assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,player_receipt);assert_eq!(a.breeze_body_session.as_ref().unwrap().owner_burst,owner_receipt);
    assert_eq!(player::Motion::get(&a.player),p_motion);assert_eq!(a.mobs.iter().find(|m|m.id==body::ID).unwrap().vel,o_motion);
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    if let Some(r)=receipt{
        let(i,stored)=open(&raw)?;assert_eq!(stored,r);assert_eq!(i.3,player_receipt);assert_eq!(i.5,owner_receipt);
        assert!(owner::open(&raw).is_err());assert!(save::game_from_bytes(&raw).is_err());
        for offset in [0,38]{
            let mut forged=raw.clone();let end=forged.len()-64;forged[end-ROW+offset]^=1;
            let h=crate::updater::sha256_hex(&forged[..end]);forged[end..].copy_from_slice(h.as_bytes());assert!(open(&forged).is_err());
        }
    }else{assert!(open(&raw).is_err());}
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==body::SLUG).cloned().ok_or("room missing")?;
        a.start_loading("QA Breeze native trigger",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing{return Err(a.error_message.clone());}Ok(())
    };
    let mut expect=wanted;
    for round in 0..2{
        reopen(a)?;assert_eq!(a.world.get_block(target),expect);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().trigger,receipt);assert!(!a.breeze_body_session.as_ref().unwrap().trigger_enabled);
        assert_eq!(a.breeze_body_session.as_ref().unwrap().burst,player_receipt);assert_eq!(a.breeze_body_session.as_ref().unwrap().owner_burst,owner_receipt);
        if player_receipt.is_some(){assert_eq!(player::Motion::get(&a.player),p_motion);}
        assert_eq!(a.mobs.iter().find(|m|m.id==body::ID).unwrap().vel,o_motion);
        if receipt.is_some(){
            let marker=path.parent().unwrap().parent().unwrap().parent().unwrap().join(MARK);
            std::fs::write(&marker,b"bad").map_err(|e|e.to_string())?;assert!(!a.breeze_body_can_save(false));std::fs::write(&marker,MARK_BYTES).map_err(|e|e.to_string())?;
        }else{a.world.set_block_quiet(ordinary,AIR);}
        if matches!(case,"button"|"button-powered")&&round==0{
            assert_eq!(a.redstone.button_timers().get(&target),Some(&0.75));
            a.tick_scoped_redstone(0.75);assert_eq!(a.world.get_block(target),BUTTON_OFF);
            assert!(!a.redstone.button_timers().contains_key(&target));expect=BUTTON_OFF;
        }
        for _ in 0..20{a.tick_projectiles(0.05,true);}
        assert_eq!(a.world.get_block(target),expect);assert_eq!(a.breeze_body_session.as_ref().unwrap().trigger,receipt);
        assert_eq!(a.world.get_block(wall),STONE);assert_eq!(a.drops.len(),drops);assert_eq!(a.orbs.len(),xp);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    }
    println!("BREEZE_NATIVE_TRIGGER_OK case={} rays1352=1 observed_equal_draws=1 mob_griefing={} affected={} receipt={} native_reopen=2 duplicate=0 block_damage=0 drops=0 java_random_order_unimplemented=1",case,u8::from(plan.mob_griefing),receipt.map_or(0,|r|r.count),u8::from(receipt.is_some()));
    Ok(())
}
