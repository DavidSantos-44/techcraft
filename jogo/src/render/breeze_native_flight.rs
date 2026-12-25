//! Source-backed un-deflected native Breeze projectile, in an isolated
//! signed process carrier. Exact full-block / air / water and fresh
//! unarmored Survival player only; other shapes/targets fail closed.
use super::*;
use crate::{block::{AIR,STONE,is_water},breeze_native_body as body};
use super::breeze_wind_launch::Plan;
const MAGIC:&[u8]=b"BWF1";
pub(super) const MARK:&str="qa-breeze-flight-process.txt";
pub(super) const MARK_BYTES:&[u8]=b"TECHCRAFT BREEZE FLIGHT PROCESS 1\n";
const SPEED:f64=0.7f32 as f64;
const SCALE:f64=0.0172275;
const MARGIN:f64=0.3f32 as f64;
const HALF:f64=0.15625;
const OFFSET:f64=0.15f32 as f64;
const ROW:usize=8+8+8+1+1+1+1+3+1+24*8;
type V=[f64;3];
fn plus(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn sub(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn mul(a:V,b:f64)->V{std::array::from_fn(|i|a[i]*b)}
fn arr(v:Vec3)->V{[f64::from(v.x),f64::from(v.y),f64::from(v.z)]}
fn finite(v:V)->bool{v.iter().all(|x|x.is_finite()&&x.abs()<30_000_100.)}
fn pos(v:V)->IVec3{IVec3::new(v[0].floor()as i32,v[1].floor()as i32,v[2].floor()as i32)}
fn vel(center:V,aim:V,draw:[f64;6],d:u8)->Option<V>{
    if d>3||!finite(center)||!finite(aim)||!draw.iter().all(|x|x.is_finite()&&(0.0..1.0).contains(x)){return None;}
    let raw=sub(aim,center);let n=raw.iter().map(|x|x*x).sum::<f64>().sqrt();if n<=f64::EPSILON{return None;}
    Some(std::array::from_fn(|i|(raw[i]/n+SCALE*f64::from(5-4*i32::from(d))*(draw[2*i]-draw[2*i+1]))*SPEED))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Status{Flying, BlockPending, EntityPending, OwnerDiscard, ChunkDiscard}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Flight{
    owner:u64,ticks:u64,fraction:f64,difficulty:u8,passenger:bool,status:Status,left_owner:bool,normal:[i8;3],direct:bool,
    origin:V,center:V,aim:V,draw:[f64;6],velocity:V,position:V,burst:V,
}
impl Flight{
    pub(super) fn new(m:&Mob,target:Vec3,target_height:f32,difficulty:u8,p:Plan)->Option<Self>{
        if m.id!=body::ID||m.kind!=MobKind::Breeze||m.health<=0.||!target_height.is_finite()||target_height<=0.{return None;}
        let feet=arr(m.pos);
        let origin=plus(feet,[0.,f64::from(body::EYE_HEIGHT)-0.4,0.]);
        // Source audit: aim direction is relative to the BODY center,
        // not the eye-minus-.4 projectile origin. Old BWL1 differs and
        // must not be reinterpreted as this corrected flight.
        let center=plus(feet,[0.,f64::from(body::HEIGHT)*0.5,0.]);
        let aim=plus(arr(target),[0.,f64::from(target_height)*if p.passenger{0.8}else{0.3},0.]);
        let velocity=vel(center,aim,p.samples,difficulty)?;
        Some(Self{owner:m.id,ticks:0,fraction:0.,difficulty,passenger:p.passenger,status:Status::Flying,left_owner:false,normal:[0;3],direct:false,origin,center,aim,draw:p.samples,velocity,position:origin,burst:[0.;3]})
    }
    pub(super) fn active(&self)->bool{self.status==Status::Flying}
    #[cfg(feature="qa-breeze-native-burst")]
    #[cfg(feature="qa-breeze-owner-burst")]
    pub(super) fn owner_id(&self)->u64{self.owner}
    #[cfg(feature="qa-breeze-native-burst")]
    pub(super) fn pending_center(&self)->Option<V>{matches!(self.status,Status::BlockPending|Status::EntityPending).then_some(self.burst)}
    fn valid(&self)->bool{
        if self.owner!=body::ID||!finite(self.origin)||!finite(self.center)||!finite(self.position)||!finite(self.burst)
            ||self.origin[0]!=self.center[0]||self.origin[2]!=self.center[2]
            ||(self.origin[1]-self.center[1]-(f64::from(body::EYE_HEIGHT)-0.4-f64::from(body::HEIGHT)*0.5)).abs()>1e-8
            ||vel(self.center,self.aim,self.draw,self.difficulty)!=Some(self.velocity)
            ||!self.fraction.is_finite()||!(0.0..0.05).contains(&self.fraction)||self.ticks>100_000_000{return false;}
        let expected=plus(self.origin,mul(self.velocity,self.ticks as f64));
        if sub(expected,self.position).iter().any(|x|x.abs()>1e-6+(self.ticks as f64)*1e-8){return false;}
        match self.status{
            Status::BlockPending=>self.normal.iter().all(|x|(-1..=1).contains(x))
                &&self.normal.iter().map(|x|x.abs()).sum::<i8>()==1&&!self.direct
                &&{
                    let n=self.normal.map(f64::from);let hit=sub(self.burst,mul(n,0.25));
                    let axis=self.normal.iter().position(|x|*x!=0).unwrap();
                    let norm2=self.velocity.iter().map(|v|v*v).sum::<f64>();
                    let diff=sub(hit,self.position);
                    let t=diff.iter().zip(self.velocity).map(|(a,b)|a*b).sum::<f64>()/norm2;
                    (-1e-9..=1.+1e-9).contains(&t)&&self.velocity[axis]*n[axis]<0.
                        &&(hit[axis]-hit[axis].round()).abs()<1e-8
                        &&sub(hit,plus(self.position,mul(self.velocity,t))).iter().all(|x|x.abs()<1e-8)
                },
            Status::EntityPending=>self.normal==[0;3]&&self.burst==self.position&&self.direct,
            _=>self.normal==[0;3]&&self.burst==[0.;3]&&!self.direct,
        }
    }
    fn encode(&self)->Vec<u8>{
        let mut b=Vec::with_capacity(ROW);b.extend_from_slice(&self.owner.to_le_bytes());b.extend_from_slice(&self.ticks.to_le_bytes());b.extend_from_slice(&self.fraction.to_le_bytes());
        b.extend_from_slice(&[self.difficulty,u8::from(self.passenger),self.status as u8,u8::from(self.left_owner),self.normal[0]as u8,self.normal[1]as u8,self.normal[2]as u8,u8::from(self.direct)]);
        for x in self.origin.iter().chain(&self.center).chain(&self.aim).chain(&self.draw).chain(&self.velocity).chain(&self.position).chain(&self.burst){b.extend_from_slice(&x.to_le_bytes());}
        assert_eq!(b.len(),ROW);b
    }
    fn decode(b:&[u8])->Option<Self>{
        if b.len()!=ROW||[b[25],b[27],b[31]].into_iter().any(|x|x>1){return None;}
        let status=match b[26]{0=>Status::Flying,1=>Status::BlockPending,2=>Status::EntityPending,3=>Status::OwnerDiscard,4=>Status::ChunkDiscard,_=>return None};
        let f=|i:usize|f64::from_le_bytes(b[32+8*i..40+8*i].try_into().unwrap());
        let x=Self{owner:u64::from_le_bytes(b[0..8].try_into().unwrap()),ticks:u64::from_le_bytes(b[8..16].try_into().unwrap()),fraction:f64::from_le_bytes(b[16..24].try_into().unwrap()),
            difficulty:b[24],passenger:b[25]==1,status,left_owner:b[27]==1,normal:[b[28]as i8,b[29]as i8,b[30]as i8],direct:b[31]==1,
            origin:std::array::from_fn(|i|f(i)),center:std::array::from_fn(|i|f(3+i)),aim:std::array::from_fn(|i|f(6+i)),draw:std::array::from_fn(|i|f(9+i)),
            velocity:std::array::from_fn(|i|f(15+i)),position:std::array::from_fn(|i|f(18+i)),burst:std::array::from_fn(|i|f(21+i))};
        x.valid().then_some(x)
    }
}
pub(super) fn is_archive(raw:&[u8])->bool{raw.starts_with(MAGIC)}
pub(super) fn seal(brq:&[u8],f:Flight)->Result<Vec<u8>,String>{
    let(_,m)=body::open(brq)?;
    if !f.valid()||(f.active()&&m.is_none()){return Err("BWF1 invalid owner/flight".into());}
    let mut out=Vec::with_capacity(8+brq.len()+ROW+64);out.extend_from_slice(MAGIC);out.extend_from_slice(&(brq.len()as u32).to_le_bytes());out.extend_from_slice(brq);out.extend_from_slice(&f.encode());
    out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub(super) fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>,Flight),String>{
    if raw.len()<8+ROW+64||!is_archive(raw){return Err("BWF1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    if n>64*1024*1024+4096||8+n+ROW+64!=raw.len(){return Err("BWF1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BWF1 hash".into());}
    let(g,m)=body::open(&raw[8..8+n])?;let f=Flight::decode(&raw[8+n..end]).ok_or("BWF1 record")?;
    if f.active()&&m.is_none(){return Err("BWF1 missing owner".into());}Ok((g,m,f))
}
#[derive(Clone,Copy,Debug,PartialEq)]
enum Contact{Clear,Unknown,Block{hit:V,normal:[i8;3]},Player}
fn intersect(a:V,d:V,lo:V,hi:V)->Option<(f64,[i8;3])>{
    let mut near=0.;let mut far=1.;let mut norm=[0;3];
    for i in 0..3{
        if d[i].abs()<1e-15{if a[i]<lo[i]||a[i]>hi[i]{return None;}continue;}
        let p=(lo[i]-a[i])/d[i];let q=(hi[i]-a[i])/d[i];let enter=p.min(q);let exit=p.max(q);
        if enter>near{near=enter;norm=[0;3];norm[i]=if d[i]>0.{-1}else{1};}
        if exit<far{far=exit;}
        if near>far{return None;}
    }
    if near>=0.&&near<=1.&&far>=0.{Some((near,norm))}else{None}
}
fn overlaps(lo:V,hi:V,blo:V,bhi:V)->bool{(0..3).all(|i|lo[i]<bhi[i]&&hi[i]>blo[i])}
fn bb(m:&Mob)->(V,V){let b=m.aabb();(arr(b.min),arr(b.max))}
fn contact(w:&World,f:&Flight,player:Vec3,owner:&Mob,actor_count:usize)->Contact{
    if actor_count!=1{return Contact::Unknown;} // unknown candidate ordering/vehicles refused
    let a=f.position;let d=f.velocity;let z=plus(a,d);let ca=pos(a);let cz=pos(z);
    // Full-block collision subset, fluid NONE. A segment queries at most
    // 8 touched cubes with the current source-backed speed. Absent cells
    // and unknown shapes are never interpreted as air or solid.
    let mut block:Option<(f64,[i8;3])>=None;
    for x in ca.x.min(cz.x)..=ca.x.max(cz.x){for y in ca.y.min(cz.y)..=ca.y.max(cz.y){for z in ca.z.min(cz.z)..=ca.z.max(cz.z){
        let p=IVec3::new(x,y,z);let lo=[f64::from(x),f64::from(y),f64::from(z)];let hi=plus(lo,[1.;3]);
        let Some((t,n))=intersect(a,d,lo,hi)else{continue;};
        if !w.is_resident(p){return Contact::Unknown;}
        let id=w.get_block(p);if id==AIR||is_water(id){continue;}
        if id!=STONE||n==[0;3]{return Contact::Unknown;}
        if block.is_none_or(|(old,_)|t<old){block=Some((t,n));}
    }}}
    // Candidate broad-phase exact projectile AABB (not an arbitrary sphere),
    // expand towards delta, inflate 1. Player target AABB expands .3f.
    let flo=[a[0]-HALF,a[1]-OFFSET,a[2]-HALF];
    let fhi=[a[0]+HALF,a[1]-OFFSET+0.3125,a[2]+HALF];
    let lo=std::array::from_fn(|i|flo[i]+d[i].min(0.)-1.);
    let hi=std::array::from_fn(|i|fhi[i]+d[i].max(0.)+1.);
    let p=arr(player);let hw=f64::from(crate::physics::PLAYER_HALF_WIDTH);
    let plo=plus(p,[-hw,0.,-hw]);let phi=plus(p,[hw,f64::from(crate::physics::PLAYER_HEIGHT),hw]);
    // Owner is static and excluded before leaving its swept candidate box.
    // Same-owner reentry needs full source owner/root vehicle + deflection
    // handling, refused instead of inventing a contact.
    if f.left_owner{
        let(olo,ohi)=bb(owner);
        if overlaps(lo,hi,olo,ohi)&&intersect(a,d,sub(olo,[MARGIN;3]),plus(ohi,[MARGIN;3])).is_some(){return Contact::Unknown;}
    }
    if overlaps(lo,hi,plo,phi){
        if let Some((t,_))=intersect(a,d,sub(plo,[MARGIN;3]),plus(phi,[MARGIN;3])){
            if block.is_none_or(|(bt,_)|t<bt){return Contact::Player;}
        }
    }
    if let Some((t,normal))=block{Contact::Block{hit:plus(a,mul(d,t)),normal}}else{Contact::Clear}
}
impl App{
    pub(super) fn breeze_native_flight_tick(&mut self,dt:f32,targetable:bool){
        let Some(session)=self.breeze_body_session.as_mut()else{return;};
        let Some(mut f)=session.flight.take()else{return;};
        if !f.active()||!dt.is_finite()||dt<=0.{session.flight=Some(f);return;}
        f.fraction+=f64::from(dt.min(0.25));
        while f.fraction+1e-8>=0.05&&f.active(){
            f.fraction=(f.fraction-0.05).max(0.);
            let Some(owner)=self.mobs.iter().find(|m|m.id==f.owner&&m.kind==MobKind::Breeze&&m.health>0.)else{f.status=Status::OwnerDiscard;break;};
            let c=pos(f.position);
            if self.world.chunk(ChunkPos::from_world(c.x,c.z)).is_none(){f.status=Status::ChunkDiscard;break;}
            let a=f.position;let d=f.velocity;
            let lo=[a[0]-HALF+d[0].min(0.)-1.,a[1]-OFFSET+d[1].min(0.)-1.,a[2]-HALF+d[2].min(0.)-1.];
            let hi=[a[0]+HALF+d[0].max(0.)+1.,a[1]-OFFSET+0.3125+d[1].max(0.)+1.,a[2]+HALF+d[2].max(0.)+1.];
            let(olo,ohi)=bb(owner);if !overlaps(lo,hi,olo,ohi){f.left_owner=true;}
            match contact(&self.world,&f,self.player.pos,owner,self.mobs.len()){
                Contact::Clear=>{f.position=plus(f.position,f.velocity);f.ticks+=1;},
                Contact::Unknown=>{}, // retain unresolved flight; no fabricated event
                Contact::Block{hit,normal}=>{
                    f.status=Status::BlockPending;f.normal=normal;
                    f.burst=plus(hit,normal.map(|n|f64::from(n)*0.25));
                },
                Contact::Player=>{
                    // Only the proven initially healthy unarmored Normal
                    // survival fixture. No common cooldown/armor/shield
                    // admission rewrite and no explosion damage.
                    if targetable&&self.settings.difficulty==crate::shell::Difficulty::Normal
                        &&self.survival.mode==GameMode::Survival&&self.survival.health==20.&&!self.player.seated
                        &&self.survival.armor.iter().all(Option::is_none)&&self.survival.effects.is_empty()&&self.survival.absorption()==0.
                        &&!self.shield.is_blocking_in_hands(&self.survival){
                        self.survival.damage(1.);self.survival.add_exhaustion(0.1);
                        f.status=Status::EntityPending;f.burst=f.position;f.direct=true;
                    }
                }
            }
        }
        // After a terminal transition, no other ticks or burst are
        // synthesized. Preserve a canonical fractional state for save.
        if !f.active(){f.fraction=0.;}
        session.flight=Some(f);
    }
}

pub(super) fn verify(a:&mut App,case:&str)->Result<(),String>{
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    let m=a.mobs.iter().find(|m|m.kind==MobKind::Breeze).unwrap().pos;
    let y=m.y.floor()as i32;
    a.player.pos=m+Vec3::new(4.,0.,0.);a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.survival.mode=GameMode::Survival;a.survival.health=20.;
    // Explicit disposable fixture, not normal spawn or terrain edits.
    if case=="block"{for yy in y..=y+2{a.world.set_block_quiet(IVec3::new(11,yy,8),STONE);}}
    if case=="long"{
        let cp=ChunkPos::new(1,0);
        if a.world.chunk(cp).is_none(){a.world.insert_chunk(crate::generation::generate_chunk(body::SEED,cp));}
        for x in 8..=27{for yy in y..=y+2{for z in 7..=9{
            a.world.set_block_quiet(IVec3::new(x,yy,z),if x==27{STONE}else if (11..=14).contains(&x)&&yy==y&&z==8{crate::block::WATER}else{AIR});
        }}}
        a.player.pos.y=m.y+f64::from(body::HEIGHT).mul_add(0.5,-f64::from(crate::physics::PLAYER_HEIGHT)*0.3)as f32;
    }
    let plan=Plan{samples:[0.5;6],passenger:false};
    let initial_shots=a.endgame.projectiles.len();
    super::breeze_body_phase::start_flight_proof(a,plan)?;
    for _ in 0..16{a.tick_projectiles(0.05,true);}
    assert!(a.breeze_body_session.as_ref().unwrap().flight.is_none());
    a.tick_projectiles(0.05,true);
    let get=|a:&App|a.breeze_body_session.as_ref().unwrap().flight.unwrap();
    let l=get(a);assert_eq!(l.status,Status::Flying);assert_eq!(l.position,l.origin);assert_eq!(l.ticks,0);
    assert_eq!(l.center[1],f64::from(m.y)+f64::from(body::HEIGHT)*0.5);
    assert_eq!(l.origin[1],f64::from(m.y)+f64::from(body::EYE_HEIGHT)-0.4);
    assert_eq!(l.velocity,vel(l.center,l.aim,l.draw,2).unwrap());
    assert_ne!(l.velocity,vel(l.origin,l.aim,l.draw,2).unwrap()); // regression for old snout aim
    assert!(!a.breeze_body_can_save(false));
    let mut saved_chunk=None;
    if case=="long"{a.player.pos.z+=4.;}
    if case=="owner"{a.mobs.retain(|m|m.kind!=MobKind::Breeze);}
    if case=="chunk"{saved_chunk=a.world.remove_chunk(ChunkPos::from_world(m.x.floor()as i32,m.z.floor()as i32));assert!(saved_chunk.is_some());}
    a.tick_projectiles(0.02,true);
    assert_eq!(get(a).ticks,0);
    a.tick_projectiles(0.03,true);
    if let Some(chunk)=saved_chunk.take(){a.world.insert_chunk(chunk);}
    let first=get(a);
    if matches!(case,"direct"|"block"|"long"){
        assert_eq!(first.ticks,1);assert_eq!(first.position,plus(l.origin,l.velocity));assert_eq!(first.velocity,l.velocity);
    }
    for _ in 0..15{a.tick_projectiles(0.05,true);}
    let mut after=get(a);
    match case{
        "direct"=>{assert_eq!(after.status,Status::EntityPending);assert_eq!(after.burst,after.position);assert_eq!(a.survival.health,19.);assert!((a.survival.exhaustion-0.1).abs()<1e-6);assert!(after.direct);},
        "block"=>{assert_eq!(after.status,Status::BlockPending);assert_eq!(after.normal,[-1,0,0]);assert!((after.burst[0]-10.75).abs()<1e-10);assert_eq!(a.survival.health,20.);},
        "long"=>{assert_eq!(after.status,Status::Flying);assert_eq!(after.ticks,16);assert_eq!(after.velocity,l.velocity);assert!(after.left_owner);assert!(after.position[0]>19.);},
        "owner"=>{assert_eq!(after.status,Status::OwnerDiscard);assert_eq!(after.ticks,0);},
        "chunk"=>{assert_eq!(after.status,Status::ChunkDiscard);assert_eq!(after.ticks,0);},
        _=>return Err("unknown proof case".into()),
    }
    if case=="long"{
        a.tick_projectiles(0.02,true);let partial=get(a);
        assert_eq!(partial.position,after.position);assert_eq!(partial.ticks,after.ticks);
        assert!((partial.fraction-0.02).abs()<1e-6);after=partial;
    }
    assert_eq!(a.endgame.projectiles.len(),initial_shots);assert!(a.breeze_body_can_save(false));
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    assert!(body::open(&raw).is_err());assert!(super::breeze_wind_launch::open(&raw).is_err());assert_eq!(open(&raw)?.2,after);
    let mut forged=raw.clone();let end=forged.len()-64;forged[end-ROW]^=1;
    let sum=crate::updater::sha256_hex(&forged[..end]);forged[end..].copy_from_slice(sum.as_bytes());assert!(open(&forged).is_err());
    let reopen=|a:&mut App|->Result<(),String>{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==body::SLUG).cloned().ok_or("room missing")?;
        a.start_loading("QA native Breeze flight",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        if a.screen!=ShellScreen::Playing{return Err(a.error_message.clone());}Ok(())
    };
    reopen(a)?;assert_eq!(get(a),after);
    let mark=path.parent().unwrap().parent().unwrap().parent().unwrap().join(MARK);
    std::fs::write(&mark,b"bad").map_err(|e|e.to_string())?;assert!(!a.breeze_body_can_save(false));std::fs::write(&mark,MARK_BYTES).map_err(|e|e.to_string())?;
    assert!(super::breeze_body_phase::start_flight_proof(a,plan).is_err());
    if case=="long"{
        a.tick_projectiles(0.03,true);assert_eq!(get(a).ticks,after.ticks+1);
        for _ in 0..20{a.tick_projectiles(0.05,true);}
        let terminal=get(a);assert_eq!(terminal.status,Status::BlockPending);assert_eq!(terminal.normal,[-1,0,0]);assert!((terminal.burst[0]-26.75).abs()<1e-10);assert_eq!(terminal.velocity,l.velocity);
        assert_eq!(a.survival.health,20.);
    }else{
        for _ in 0..20{a.tick_projectiles(0.05,true);}
        assert_eq!(get(a),after);assert_eq!(a.survival.health,if case=="direct"{19.}else{20.});
    }
    let terminal=get(a);a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
    if terminal.status==Status::BlockPending{
        let mut corrupt=std::fs::read(&path).map_err(|e|e.to_string())?;
        let end=corrupt.len()-64;let row=end-ROW;let burst_x=row+32+21*8;
        corrupt[burst_x..burst_x+8].copy_from_slice(&(terminal.burst[0]+0.5).to_le_bytes());
        let sum=crate::updater::sha256_hex(&corrupt[..end]);corrupt[end..].copy_from_slice(sum.as_bytes());
        assert!(open(&corrupt).is_err());
    }
    reopen(a)?;
    assert_eq!(get(a),terminal);assert!(super::breeze_body_phase::start_flight_proof(a,plan).is_err());
    for _ in 0..20{a.tick_projectiles(0.05,true);}
    assert_eq!(get(a),terminal);assert_eq!(a.survival.health,if case=="direct"{19.}else{20.});
    println!("BREEZE_NATIVE_FLIGHT_PROCESS_OK case={} source_body_aim=1 owner=1 split_step=1 fractional_save={} native_reopen=2 duplicate_refused=2 rehashed_owner_refused=1 marker_refused=1 canonical_block_burst={} block_pending={} player_direct={} discard={} water_inertia={} blast_executed=0",case,u8::from(case=="long"),u8::from(terminal.status==Status::BlockPending),u8::from(terminal.status==Status::BlockPending),u8::from(terminal.direct),u8::from(matches!(terminal.status,Status::OwnerDiscard|Status::ChunkDiscard)),u8::from(case=="long"));
    Ok(())
}
