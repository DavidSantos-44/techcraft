//! Ordinary-flight collection kernel, not yet connected to App input,
//! normal save or gateway generation. A caller supplies the actual
//! owner/destination and commits the result to the ordinary world.
use crate::{dimension::Dimension,math::IVec3,mobs::Mob,painting::HangingTarget,pearl_kinematics::{self,Flight,SegmentContact,Impact,Vec3d},world::World};
pub const MAX_LIVE:usize=16; // contribution bound, not claimed Java gameplay cap
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Row{pub id:u64,pub flight:Flight}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum TerminalKind{Block,Mob(u64),Hanging(HangingTarget)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct ImpactReceipt{pub id:u64,pub kind:TerminalKind,pub before:Flight}
impl ImpactReceipt{
    pub fn owner_impact(self,owner_valid:bool,owner_motion:Vec3d)->Impact{
        self.before.impact(owner_valid,owner_motion)
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct GatewayToken{row:Row,pub block:IVec3}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct HangingToken{row:Row,pub target:HangingTarget}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Notice{Terminal(ImpactReceipt),Gateway(GatewayToken),Hanging(HangingToken),Discarded(u64),
    #[cfg(feature="qa-pearl-end-transit-native")] EndContact(Row),
    #[cfg(feature="qa-pearl-stream-tickets")] Pending(IVec3),
}
#[derive(Default,Clone,Debug,PartialEq)]
pub struct Collection{rows:Vec<Row>,highwater:u64,#[cfg(feature="qa-pearl-end-transit-native")] global:Vec<u64>}
fn valid(dim:Dimension,row:Row)->bool{
    let f=row.flight;let l=f64::from(dim.coord_limit());
    row.id!=0&&Flight::new(f.position,f.motion).is_some()&&f.position[0].abs()<=l&&f.position[2].abs()<=l
        &&f.position[1].abs()<=1_000_000.&&f.motion.iter().all(|v|v.abs()<=16.)
}
impl Collection{
    pub fn rows(&self)->&[Row]{&self.rows}
    pub fn highwater(&self)->u64{self.highwater}
    pub fn discard_all(&mut self){self.rows.clear();#[cfg(feature="qa-pearl-end-transit-native")] self.global.clear();}
    fn valid_rows(dim:Dimension,highwater:u64,rows:&[Row])->bool{
        rows.len()<=MAX_LIVE&&rows.iter().all(|r|valid(dim,*r)&&r.id<=highwater)
            &&rows.windows(2).all(|w|w[0].id<w[1].id)
    }
    pub fn restore(dim:Dimension,highwater:u64,rows:&[Row])->Option<Self>{
        Self::valid_rows(dim,highwater,rows).then(||Self{rows:rows.to_vec(),highwater,#[cfg(feature="qa-pearl-end-transit-native")] global:Vec::new()})
    }
    /// Caller owns the inventory transaction. A monotonic identity
    /// watermark survives snapshots even after the row is consumed; a
    /// delayed token cannot apply to a freshly reused identity.
    pub fn insert(&mut self,dim:Dimension,row:Row)->bool{
        if self.rows.len()>=MAX_LIVE||!valid(dim,row)||row.id<=self.highwater{return false;}
        self.highwater=row.id;self.rows.push(row);true
    }
    #[cfg(feature="qa-pearl-end-transit-native")]
    pub(crate) fn global_ids(&self)->&[u64]{&self.global}
    #[cfg(feature="qa-pearl-end-transit-native")]
    pub(crate) fn restore_global_ids(&mut self,ids:&[u64])->bool{
        if ids.len()>self.rows.len()||!ids.windows(2).all(|w|w[0]<w[1])||
            ids.iter().any(|id|self.rows.binary_search_by_key(id,|r|r.id).is_err()){return false;}
        self.global=ids.to_vec();true
    }
    #[cfg(feature="qa-pearl-end-transit-native")]
    pub(crate) fn insert_global(&mut self,dim:Dimension,row:Row,world_max:u64)->bool{
        if row.id<=world_max||!self.insert(dim,row){return false;}
        self.global.push(row.id);true
    }
    /// A transfer preserves the exact world-global identity and motion.
    /// Allocate at throw time above all dimension watermarks. Older PON1
    /// rows lack that proof and are deliberately never transferred.
    #[cfg(feature="qa-pearl-end-transit-native")]
    pub(crate) fn transfer_to_end(&mut self,from:Dimension,expected:Row,dest:&mut Collection,arrival:Vec3d)->bool{
        if from==Dimension::Final||self.global.binary_search(&expected.id).is_err()
            ||dest.rows.len()>=MAX_LIVE||dest.rows.iter().any(|r|r.id==expected.id){return false;}
        let Some(i)=self.rows.iter().position(|r|*r==expected)else{return false;};
        let Some(flight)=Flight::new(arrival,expected.flight.motion)else{return false;};
        let row=Row{id:expected.id,flight};if !valid(Dimension::Final,row){return false;}
        self.rows.remove(i);self.global.retain(|id|*id!=row.id);
        dest.highwater=dest.highwater.max(row.id);
        let i=dest.rows.partition_point(|r|r.id<row.id);dest.rows.insert(i,row);
        let i=dest.global.partition_point(|id|*id<row.id);dest.global.insert(i,row.id);
        true
    }

    /// Advance exactly one game tick in the dimension where the flights
    /// reside. Missing terrain never produces an impact. A confirmed
    /// block/mob collision removes its row before publishing its receipt,
    /// whereas special contacts retain ownership until explicitly resolved.
    pub fn step(&mut self,world:&World,mobs:&[Mob],owner_alive:bool,vanish_on_death:bool,out:&mut Vec<Notice>){
        self.step_where(world,mobs,owner_alive,vanish_on_death,out,|_|true);
    }
    pub(crate) fn step_where(&mut self,world:&World,mobs:&[Mob],owner_alive:bool,vanish_on_death:bool,out:&mut Vec<Notice>,mut eligible:impl FnMut(&Row)->bool){
        #[cfg(feature="qa-pearl-end-transit-native")] let global=&self.global;
        self.rows.retain_mut(|row|{
            if !eligible(row){return true;}
            if !owner_alive&&vanish_on_death{out.push(Notice::Discarded(row.id));return false;}
            match pearl_kinematics::resident_contact(world,row.flight,mobs){
                SegmentContact::Clear(next)=>{let changed=Row{id:row.id,flight:next};if !valid(world.dimension,changed){out.push(Notice::Discarded(row.id));false}else{
                    #[cfg(feature="qa-pearl-end-transit-native")]
                    if world.dimension!=Dimension::Final&&global.binary_search(&row.id).is_ok()&&pearl_kinematics::end_portal_contact(world,row.flight){out.push(Notice::EndContact(changed));}
                    *row=changed;true}},
                SegmentContact::Pending(_at)=>{
                    #[cfg(feature="qa-pearl-stream-tickets")] out.push(Notice::Pending(_at));
                    true
                },
                SegmentContact::Gateway(hit)=>{out.push(Notice::Gateway(GatewayToken{row:*row,block:hit.block}));true},
                SegmentContact::Hanging(target)=>{out.push(Notice::Hanging(HangingToken{row:*row,target}));true},
                SegmentContact::Block(_)=>{out.push(Notice::Terminal(ImpactReceipt{id:row.id,kind:TerminalKind::Block,before:row.flight}));false},
                SegmentContact::Mob(id)=>{out.push(Notice::Terminal(ImpactReceipt{id:row.id,kind:TerminalKind::Mob(id),before:row.flight}));false},
                SegmentContact::Invalid=>{out.push(Notice::Discarded(row.id));false},
            }
        });
        #[cfg(feature="qa-pearl-end-transit-native")] self.global.retain(|id|self.rows.binary_search_by_key(id,|r|r.id).is_ok());
    }
    /// A valid gate moves the pearl itself, never the player and never
    /// consumes an endermite draw. Destination and cooldown come from the
    /// actual gateway owner; stale tokens cannot advance a later flight.
    pub fn resolve_gateway(&mut self,dim:Dimension,token:GatewayToken,destination:Vec3d)->bool{
        if dim!=Dimension::Final{return false;}
        let Some(f)=token.row.flight.gateway(destination)else{return false;};
        let next=Row{id:token.row.id,flight:f};if !valid(dim,next){return false;}
        let Some(row)=self.rows.iter_mut().find(|r|**r==token.row)else{return false;};
        *row=next;true
    }
    /// Revalidate geometry and complete target identity before the App
    /// changes a hanging entity. Other receipts from the same tick may
    /// already have removed/reindexed a target or emptied its contents.
    pub fn hanging_current(&self,world:&World,mobs:&[Mob],token:HangingToken)->bool{
        self.rows.iter().any(|r|*r==token.row)
            &&matches!(pearl_kinematics::resident_contact(world,token.row.flight,mobs),SegmentContact::Hanging(t) if t==token.target)
    }
    /// Hanging effects are a separate App transaction. Once the target
    /// effect is confirmed, return the terminal receipt and consume once.
    pub fn resolve_hanging(&mut self,token:HangingToken,confirmed:bool)->Option<ImpactReceipt>{
        if !confirmed{return None;}
        let i=self.rows.iter().position(|r|*r==token.row)?;
        let row=self.rows.remove(i);
        #[cfg(feature="qa-pearl-end-transit-native")] self.global.retain(|id|*id!=row.id);
        Some(ImpactReceipt{id:row.id,kind:TerminalKind::Hanging(token.target),before:row.flight})
    }
}
/// The outer scheduler consumes due steps one at a time, including special
/// transitions, before proceeding to the next tick. Session fractions
/// roundtrip exactly if explicitly snapshotted; no render-framerate physics.
#[derive(Default,Clone,Copy,Debug,PartialEq)]
pub struct Clock{phase:f64}
impl Clock{
    pub fn restore(phase:f64)->Option<Self>{(phase.is_finite()&&(0.0..0.05).contains(&phase)).then_some(Self{phase})}
    pub fn phase(self)->f64{self.phase}
    pub fn due(&mut self,dt:f32)->u8{
        if !dt.is_finite()||dt<=0.{return 0;}
        self.phase+=f64::from(dt.min(0.25));let mut n=0;
        while self.phase+1e-8>=0.05{self.phase=(self.phase-0.05).max(0.);n+=1;}n
    }
}
/// Transient Java 1.21.1 End portal ticket witness. The portal creates
/// a level-30 ticket, allowing entity ticking within Chebyshev radius 1,
/// until age >300. A dimension without player/forced chunks independently
/// stops entity ticks after 300 empty ticks. This engine has no forced
/// chunk API; the sole tracked dimension is End and no cold owner cache.
#[cfg(feature="qa-pearl-end-ticket-hot")]
#[derive(Default)]
pub(crate) struct RemoteEnd{
    tick:u64,empty_ticks:u16,awake:bool,
    ticket:Option<(crate::chunk::ChunkPos,u64)>,hot:Vec<u64>,
}
#[cfg(feature="qa-pearl-end-ticket-hot")]
impl RemoteEnd{
    pub(crate) fn completed_tick(&mut self,active:Dimension){
        self.tick=self.tick.saturating_add(1);
        self.awake=active==Dimension::Final||self.empty_ticks<300;
        if active==Dimension::Final{self.empty_ticks=0;}else{self.empty_ticks=self.empty_ticks.saturating_add(1).min(300);}
        if self.ticket.is_some_and(|(_,issued)|self.tick.saturating_sub(issued)>300){self.ticket=None;}
    }
    pub(crate) fn issue(&mut self,cp:crate::chunk::ChunkPos){self.ticket=Some((cp,self.tick));}
    pub(crate) fn allows(&self,row:&Row)->bool{
        let Some((cp,issued))=self.ticket else{return false;};
        if !self.awake||self.tick<=issued||self.tick-issued>300{return false;}
        let p=crate::chunk::ChunkPos::from_world(row.flight.position[0].floor()as i32,row.flight.position[2].floor()as i32);
        (i64::from(p.x)-i64::from(cp.x)).abs()<=1&&(i64::from(p.z)-i64::from(cp.z)).abs()<=1
    }
    pub(crate) fn remember(&mut self,id:u64){
        if id!=0&&!self.hot.contains(&id)&&self.hot.len()<3*MAX_LIVE{self.hot.push(id);}
    }
    pub(crate) fn hot(&self,id:u64)->bool{self.hot.contains(&id)}
    pub(crate) fn forget(&mut self,id:u64){self.hot.retain(|v|*v!=id);}
    pub(crate) fn retain_hot(&mut self,mut f:impl FnMut(u64)->bool){self.hot.retain(|id|f(*id));}
    pub(crate) fn discard_owner(&mut self){self.hot.clear();}
}
#[cfg(all(test,feature="qa-pearl-end-ticket-hot"))]
#[test]
fn pearl_ordinary_remote_end_ticket_boundaries(){
    use crate::chunk::ChunkPos;
    let pos=|x,z|Row{id:7,flight:Flight::new([x,162.,z],[0.,0.,0.]).unwrap()};
    let cp=ChunkPos::new(3,0);let mut r=RemoteEnd::default();
    r.completed_tick(Dimension::Final);r.issue(cp);r.remember(7);
    assert!(!r.allows(&pos(48.5,0.5))); // distinct completed tick after transfer
    r.completed_tick(Dimension::Overworld);
    assert!(r.allows(&pos(32.,-16.)));assert!(r.allows(&pos(79.99,31.99)));assert!(!r.allows(&pos(79.99,32.)));
    assert!(r.allows(&pos(79.99,15.99)));assert!(!r.allows(&pos(80.,0.)));assert!(!r.allows(&pos(48.,-16.01)));
    assert!(r.hot(7));r.forget(7);assert!(!r.hot(7));r.remember(7);
    for _ in 1..300{r.completed_tick(Dimension::Overworld);}
    assert!(r.allows(&pos(48.5,0.5))); // 300th empty tick
    r.completed_tick(Dimension::Overworld);assert!(!r.allows(&pos(48.5,0.5)));assert!(r.ticket.is_none());
    r.issue(cp);r.completed_tick(Dimension::Overworld);assert!(!r.allows(&pos(48.5,0.5))); // cold idle dimension stays asleep
    r.completed_tick(Dimension::Final);r.completed_tick(Dimension::Overworld);assert!(r.allows(&pos(48.5,0.5)));
    r.discard_owner();assert!(!r.hot(7));assert!(r.allows(&pos(48.5,0.5)));
    let fresh=RemoteEnd::default();assert!(!fresh.hot(7)&&!fresh.allows(&pos(48.5,0.5)));
    println!("PEARL_REMOTE_TICKET_BOUNDS_OK level30=1 entity_radius1=1 timeout300=1 empty300=1 cold_cache_absent=1");
}

#[test]
fn pearl_ordinary_collection_actual_contact_pending_and_gateway(){
    use crate::{block::{AIR,STONE,END_GATEWAY},chunk::ChunkPos};
    let mut world=World::new_dimension(73,Dimension::Final);
    let wall=IVec3::new(4,100,2);world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 1..=6{world.set_block_quiet(IVec3::new(x,100,2),AIR);}
    world.set_block_quiet(wall,STONE);
    let f=Flight::new([2.5,100.5,2.5],[1.7,0.,0.]).unwrap();
    let row=Row{id:7,flight:f};let mut c=Collection::default();assert!(c.insert(Dimension::Final,row));assert!(!c.insert(Dimension::Final,row));let mut out=Vec::new();
    c.step(&world,&[],true,true,&mut out);assert_eq!(out,[Notice::Terminal(ImpactReceipt{id:7,kind:TerminalKind::Block,before:f})]);assert!(c.rows().is_empty());
    out.clear();c.step(&world,&[],true,true,&mut out);assert!(out.is_empty());
    let pending=Row{id:8,flight:Flight::new([15.5,100.5,2.5],[1.5,0.,0.]).unwrap()};
    world.set_block_quiet(IVec3::new(15,100,2),AIR);assert!(c.insert(Dimension::Final,pending));
    assert_eq!(Collection::restore(Dimension::Final,c.highwater(),c.rows()).unwrap(),c);
    c.step(&world,&[],true,true,&mut out);
    #[cfg(not(feature="qa-pearl-stream-tickets"))] assert!(out.is_empty());
    #[cfg(feature="qa-pearl-stream-tickets")] {assert!(matches!(out.as_slice(),[Notice::Pending(_)]));out.clear();}
    assert_eq!(c.rows(),&[pending]);
    c.step(&world,&[],false,true,&mut out);assert_eq!(out,[Notice::Discarded(8)]);assert!(c.rows().is_empty());out.clear();
    world.set_block_quiet(wall,END_GATEWAY);assert!(!c.insert(Dimension::Final,row));let row=Row{id:9,flight:f};assert!(c.insert(Dimension::Final,row));
    c.step(&world,&[],true,true,&mut out);let [Notice::Gateway(token)]=out.as_slice()else{panic!("expected real gateway")};let token=*token;
    assert_eq!(token.block,wall);assert_eq!(c.rows(),&[row]);assert!(c.resolve_gateway(Dimension::Final,token,[8.5,110.5,2.5]));
    assert_eq!(c.rows()[0].flight.motion,[0.,-1.,0.]);assert!(!c.resolve_gateway(Dimension::Final,token,[9.,110.,2.]));
    // The moved pearl subsequently hits a real floor; only now is there one
    // owner receipt, using the new pre-movement position and retained motion.
    world.set_block_quiet(IVec3::new(8,110,2),AIR);world.set_block_quiet(IVec3::new(8,109,2),STONE);out.clear();
    c.step(&world,&[],true,true,&mut out);let [Notice::Terminal(r)]=out.as_slice()else{panic!("expected terminal after gateway")};
    assert_eq!(r.before.position,[8.5,110.5,2.5]);assert!(c.rows().is_empty());
    assert!(matches!(r.owner_impact(true,[1.,2.,3.]),Impact::OwnerTeleport{destination:[8.5,110.5,2.5],retained_motion:[1.,2.,3.],raw_fall_damage:5.,..}));
    assert!(Collection::restore(Dimension::Final,9,&[row,row]).is_none());
    let mut cold=Collection::restore(Dimension::Final,c.highwater(),c.rows()).unwrap();assert!(!cold.insert(Dimension::Final,row));assert_eq!(cold.highwater(),9);
    println!("PEARL_ORDINARY_COLLECTION_OK exact_receipt=1 pending=1 owner_death=1 gateway_flight_only=1 stale_refused=1 terminal_after_gateway=1 no_duplicate=1");
}
#[test]
fn pearl_ordinary_clock_split_fraction_roundtrip(){
    let mut c=Clock::default();assert_eq!(c.due(0.02),0);let mut d=Clock::restore(c.phase()).unwrap();assert_eq!(c,d);
    assert_eq!(d.due(0.03),1);assert_eq!(d.due(0.2),4);assert_eq!(d.due(0.01),0);assert_eq!(d.due(0.04),1);
    assert_eq!(d.due(f32::NAN),0);assert!(Clock::restore(f64::NAN).is_none());
    println!("PEARL_ORDINARY_CLOCK_OK exact20hz=1 split=1 fraction=1 invalid=1");
}

#[test]
fn pearl_ordinary_hanging_requires_committed_effect_once(){
    use crate::{block::STONE,chunk::{Chunk,ChunkPos},item_frame::ItemFrame};
    let mut world=World::new(73);world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let wall=IVec3::new(6,100,4);world.set_block_quiet(wall,STONE);
    let frame=ItemFrame::placed(IVec3::new(5,100,4),IVec3::new(-1,0,0)).unwrap();assert!(world.place_item_frame(frame));
    let row=Row{id:1,flight:Flight::new([2.5,100.5,4.5],[4.,0.,0.]).unwrap()};
    let mut c=Collection::default();assert!(c.insert(Dimension::Overworld,row));let mut out=Vec::new();
    c.step(&world,&[],true,true,&mut out);let [Notice::Hanging(token)]=out.as_slice()else{panic!("actual frame contact")};let token=*token;
    assert_eq!(token.target,HangingTarget::Frame(frame));assert_eq!(c.rows(),&[row]);
    assert!(c.hanging_current(&world,&[],token));
    assert!(c.resolve_hanging(token,false).is_none());assert_eq!(c.rows(),&[row]);
    assert!(world.attack_item_frame(frame).is_some());assert!(!c.hanging_current(&world,&[],token));
    let r=c.resolve_hanging(token,true).unwrap();assert_eq!(r.kind,TerminalKind::Hanging(HangingTarget::Frame(frame)));
    assert!(c.resolve_hanging(token,true).is_none());assert!(c.rows().is_empty());
    println!("PEARL_ORDINARY_HANGING_RECEIPT_OK real_contact=1 uncommitted_retained=1 confirmed_once=1");
}


/// The native archive carries the highwater even with no live flights.
/// Before any use (zero watermark), the ordinary serializer stays on its
/// exact prior format. Owner cooldown/damage window remain transient.
#[cfg(feature="qa-pearl-ordinary-archive")]
#[derive(Clone,Debug,PartialEq)]
pub(crate) struct Snapshot{pub flights:Collection,pub clock:Clock}
#[cfg(feature="qa-pearl-ordinary-archive")]
impl Snapshot{
    pub(crate) fn valid(&self,dim:Dimension)->bool{
        self.flights.highwater()>0&&Clock::restore(self.clock.phase()).is_some()
            &&Collection::valid_rows(dim,self.flights.highwater(),self.flights.rows())
    }
}
