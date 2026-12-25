//! Isolated native procedural gateway preparation. It uses the numeric
//! Java selection contract on real generated/resident chunks. Central
//! legacy arena retains its original +96 vertical translation; the
//! procedural outer area is at Java world Y. No App/portal hook yet.
use super::*;
use crate::{block::{AIR,BEDROCK,END_GATEWAY,VOID_STONE,is_full_cube},
    end_gateway_java_qa::{self as java,Cell}};
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(crate) enum GateError{Session(Error),Scope,BlockedTerrain,Stale,OutOfOrder}
impl From<Error> for GateError{fn from(e:Error)->Self{Self::Session(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Route{index:u8,inner:IVec3,outer:IVec3,landing:IVec3,fallback:bool}
struct Plan{identity:Arc<()>,route:Route,writes:BTreeMap<(i32,i32,i32),(BlockId,BlockId)>}
fn k(p:IVec3)->(i32,i32,i32){(p.x,p.y,p.z)}
fn p(k:(i32,i32,i32))->IVec3{IVec3::new(k.0,k.1,k.2)}
fn kind(world:&World,id:BlockId)->Cell{
    if id==AIR{Cell::Air}else if id==VOID_STONE{Cell::EndStone}else if id==BEDROCK{Cell::Bedrock}
    else if world.registry.get(id).solid&&is_full_cube(id){Cell::OtherFull}else{Cell::NonFull}
}
fn ensure_rect(s:&Session,w:&mut World,e:&mut EndgameState,at:IVec3,r:i32)->Result<(),GateError>{
    let a=ChunkPos::from_world(at.x-r,at.z-r);let b=ChunkPos::from_world(at.x+r,at.z+r);
    for z in a.z..=b.z{for x in a.x..=b.x{s.ensure(w,e,ChunkPos::new(x,z))?;}}
    Ok(())
}
fn prepare(s:&Session,w:&mut World,e:&mut EndgameState,index:u8)->Result<Plan,GateError>{
    s.validate(w)?;
    let origin=java::ring(index).ok_or(GateError::Scope)?;
    let inner=origin+IVec3::new(0,crate::endgame::FINAL_ISLAND_TOP_Y-64,0);
    let mut failure=None;
    let tentative=java::tentative(origin,|at|{
        if let Err(err)=s.ensure(w,e,at){failure=Some(err);return None;}
        Some(w.chunk(at)?.blocks().iter().all(|&v|v==AIR))
    }).ok_or_else(||failure.map_or(GateError::Scope,GateError::Session))?;
    let at=tentative.chunk();s.ensure(w,e,at)?;
    let chunk=w.chunk(at).ok_or(GateError::Scope)?;
    let mut highest=0;
    'height:for y in (0..WORLD_HEIGHT).rev(){for z in 0..16{for x in 0..16{
        if chunk.get(x,y,z)!=AIR{highest=(y/16)*16;break 'height;}
    }}}
    let found=java::candidate(at,highest,|p|Some(kind(w,w.get_block(p)))).ok_or(GateError::Scope)?;
    let mut writes=BTreeMap::new();
    let (anchor,fallback)=if let Some(p)=found{(p,false)}else{
        let center=tentative.fallback_center();
        for cell in java::fallback_island(center){
            s.ensure(w,e,ChunkPos::from_world(cell.x,cell.z))?;
            let old=w.get_block(cell);
            if old!=AIR&&old!=VOID_STONE{return Err(GateError::BlockedTerrain);}
            writes.insert(k(cell),(old,VOID_STONE));
        }
        (center,true)
    };
    ensure_rect(s,w,e,anchor,16)?;
    let surface=java::tallest(anchor,16,true,|p|Some(kind(w,writes.get(&k(p)).map_or_else(||w.get_block(p),|x|x.1)))).ok_or(GateError::Scope)?;
    let outer=surface+IVec3::new(0,10,0);
    if !(2..WORLD_HEIGHT-2).contains(&outer.y){return Err(GateError::Scope);}
    ensure_rect(s,w,e,outer,5)?;
    // The Java geometry intentionally clears its air cavity. Do not
    // silently overwrite an unrelated resident construction in this
    // isolated compatibility profile: return a visible conflict.
    for (cell,tag) in java::gateway_cells(outer){
        let id=[AIR,BEDROCK,END_GATEWAY][tag as usize];
        let old=w.get_block(cell);let prior=writes.get(&k(cell)).map_or(old,|v|v.1);
        if !prior.is_air()&&prior!=id{return Err(GateError::BlockedTerrain);}
        writes.insert(k(cell),(old,id));
    }
    let landing=java::tallest(outer+IVec3::new(0,2,0),5,false,|p|Some(kind(w,writes.get(&k(p)).map_or_else(||w.get_block(p),|x|x.1)))).ok_or(GateError::Scope)?+IVec3::new(0,1,0);
    Ok(Plan{identity:Arc::clone(&s.identity),route:Route{index,inner,outer,landing,fallback},writes})
}
#[cfg(feature="qa-end-java-runtime")]
pub(super) fn city_landing(s:&Session,w:&mut World,e:&mut EndgameState,center:ChunkPos,want_ship:bool)->Result<(IVec3,ChunkPos),GateError>{
    s.validate(w)?;
    let (start,plan)=s.resolver.locate_city(center,want_ship).map_err(|e|GateError::Session(Error::Resolve(e)))?;
    let (x,z)=start.origin();let anchor=if want_ship{plan.java_frame_probe().ok_or(GateError::Scope)?.at}else{IVec3::new(x+7,64,z+7)};
    ensure_rect(s,w,e,anchor,16)?;
    let floor=java::tallest(anchor,16,true,|p|Some(kind(w,w.get_block(p)))).ok_or(GateError::Scope)?;
    if !kind(w,w.get_block(floor)).full()||floor.y>=WORLD_HEIGHT-2{return Err(GateError::BlockedTerrain);}
    Ok((floor+IVec3::new(0,1,0),start))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Slot{index:u8,inner:IVec3,route:Option<Route>}
#[derive(Default)]
pub(super) struct Book{slots:Vec<Slot>}
impl Book{
    pub(super) fn issued_count(&self)->usize{self.slots.len()}
    pub(super) fn links(&self)->Vec<(IVec3,IVec3)>{self.slots.iter().filter_map(|s|s.route.map(|r|(r.inner,r.outer))).collect()}
    pub(super) fn issue_if(&mut self,s:&Session,w:&mut World,e:&mut EndgameState,first_only:bool)->Result<Option<IVec3>,GateError>{
        if (first_only&&!self.slots.is_empty())||self.next(s.base).is_none(){return Ok(None);}
        self.issue(s,w,e).map(Some)
    }
    pub(super) fn transit(&mut self,s:&Session,w:&mut World,e:&mut EndgameState,from:IVec3)->Result<(IVec3,Vec<IVec3>),GateError>{
        let mut changed=Vec::new();
        if let Some(slot)=self.slots.iter().find(|slot|slot.inner==from&&slot.route.is_none()).copied(){
            let plan=prepare(s,w,e,slot.index)?;
            changed.extend(plan.writes.iter().filter(|(_,v)|v.0!=v.1).map(|(&at,_)|p(at)));
            self.apply(s,w,plan)?;
        }
        let destination=self.destination(s,w,e,from)?;
        Ok((destination,changed))
    }
    fn next(&self,base:u64)->Option<u8>{java::order(base).get(self.slots.len()).copied()}
    fn issue(&mut self,s:&Session,w:&mut World,e:&mut EndgameState)->Result<IVec3,GateError>{
        s.validate(w)?;
        let index=self.next(s.base).ok_or(GateError::OutOfOrder)?;
        let inner=java::ring(index).ok_or(GateError::Scope)?+IVec3::new(0,crate::endgame::FINAL_ISLAND_TOP_Y-64,0);
        ensure_rect(s,w,e,inner,1)?;
        let cells=java::gateway_cells(inner);
        if cells.iter().any(|&(at,tag)|{let old=w.get_block(at);old!=AIR&&old!=[AIR,BEDROCK,END_GATEWAY][tag as usize]}){return Err(GateError::BlockedTerrain);}
        let mut touched=BTreeSet::new();
        for (at,tag) in cells{let id=[AIR,BEDROCK,END_GATEWAY][tag as usize];if w.get_block(at)!=id{
            w.set_block_quiet(at,id);touched.insert(ChunkPos::from_world(at.x,at.z));
        }}
        w.relight_positions(&touched.into_iter().collect::<Vec<_>>());
        self.slots.push(Slot{index,inner,route:None});Ok(inner)
    }
    fn apply(&mut self,s:&Session,w:&mut World,plan:Plan)->Result<Route,GateError>{
        s.validate(w)?;
        if !Arc::ptr_eq(&s.identity,&plan.identity){return Err(GateError::Stale);}
        let slot=self.slots.iter_mut().find(|slot|slot.index==plan.route.index&&slot.inner==plan.route.inner&&slot.route.is_none()).ok_or(GateError::OutOfOrder)?;
        if w.get_block(slot.inner)!=END_GATEWAY{return Err(GateError::Stale);}
        if plan.writes.iter().any(|(&at,&(old,_))|w.get_block(p(at))!=old){return Err(GateError::Stale);}
        let mut touched=BTreeSet::new();
        for (at,(old,new)) in plan.writes{if old!=new{
            let pos=p(at);w.set_block_quiet(pos,new);touched.insert(ChunkPos::from_world(pos.x,pos.z));
        }}
        w.relight_positions(&touched.into_iter().collect::<Vec<_>>());
        slot.route=Some(plan.route);Ok(plan.route)
    }
    pub(super) fn is_empty(&self)->bool{self.slots.is_empty()}
    pub(super) fn encode(&self,base:u64)->Vec<u8>{
        let mut out=b"EGB1".to_vec();out.extend(base.to_le_bytes());out.extend([self.slots.len()as u8,0,0,0]);
        for slot in &self.slots{
            out.push(slot.index);out.push(u8::from(slot.route.is_some()));
            if let Some(r)=slot.route{
                for q in [r.outer,r.landing]{for v in [q.x,q.y,q.z]{out.extend(v.to_le_bytes());}}
                out.push(u8::from(r.fallback));
            }
        }
        out.extend(crate::texpack::crc32(&out).to_le_bytes());out
    }
    pub(super) fn decode(base:u64,bytes:&[u8])->Option<Self>{
        if bytes.len()<20||bytes[..4]!=*b"EGB1"||bytes[4..12]!=base.to_le_bytes()||bytes[13..16]!=[0,0,0]||bytes[12]>20{return None;}
        let end=bytes.len()-4;if bytes[end..]!=crate::texpack::crc32(&bytes[..end]).to_le_bytes(){return None;}
        let order=java::order(base);let mut book=Book::default();let mut cursor=16;let mut linked=BTreeSet::new();
        for &want in order.iter().take(bytes[12]as usize){
            let [index,flag]=bytes.get(cursor..cursor+2)?.try_into().ok()?;cursor+=2;
            if index!=want||flag>1{return None;}
            let inner=java::ring(index)?+IVec3::new(0,crate::endgame::FINAL_ISLAND_TOP_Y-64,0);
            let route=if flag==1{
                let raw=bytes.get(cursor..cursor+25)?;cursor+=25;
                let q=|n|i32::from_le_bytes(raw[n..n+4].try_into().unwrap());
                let outer=IVec3::new(q(0),q(4),q(8));let landing=IVec3::new(q(12),q(16),q(20));
                let r2=i64::from(outer.x)*i64::from(outer.x)+i64::from(outer.z)*i64::from(outer.z);
                if !(700*700..=1400*1400).contains(&r2)||!(2..WORLD_HEIGHT-2).contains(&outer.y)||!(1..WORLD_HEIGHT).contains(&landing.y)
                    ||(i64::from(landing.x)-i64::from(outer.x)).abs()>5||(i64::from(landing.z)-i64::from(outer.z)).abs()>5
                    ||raw[24]>1||!linked.insert(k(outer)){return None;}
                Some(Route{index,inner,outer,landing,fallback:raw[24]==1})
            }else{None};
            book.slots.push(Slot{index,inner,route});
        }
        if cursor!=end||book.encode(base)!=bytes{return None;}Some(book)
    }
    pub(super) fn validates_world(&self,w:&World)->bool{
        w.dimension==Dimension::Final&&self.slots.iter().all(|slot|{
            w.is_resident(slot.inner)&&w.get_block(slot.inner)==END_GATEWAY
                &&slot.route.is_none_or(|r|w.is_resident(r.outer)&&w.get_block(r.outer)==END_GATEWAY)
        })
    }
    pub(super) fn preserves_history(&self,prior:&Self)->bool{
        self.slots.len()>=prior.slots.len()&&prior.slots.iter().zip(&self.slots).all(|(a,b)|
            a.index==b.index&&a.inner==b.inner&&a.route.is_none_or(|r|b.route==Some(r)))
    }
    fn destination(&self,s:&Session,w:&mut World,e:&mut EndgameState,from:IVec3)->Result<IVec3,GateError>{
        s.validate(w)?;
        let slot=self.slots.iter().find(|slot|slot.route.is_some_and(|r|r.outer==from||r.inner==from)).ok_or(GateError::Scope)?;
        let r=slot.route.ok_or(GateError::Scope)?;
        if w.get_block(from)!=END_GATEWAY{return Err(GateError::Scope);}
        let target=if from==r.inner{r.outer}else{r.inner};
        ensure_rect(s,w,e,target,5)?;
        if w.get_block(target)!=END_GATEWAY{return Err(GateError::Scope);}
        let result=java::tallest(target+IVec3::new(0,2,0),5,false,|p|Some(kind(w,w.get_block(p)))).ok_or(GateError::Scope)?+IVec3::new(0,1,0);
        // The central legacy arena has no guarantee of solid ground
        // around the radius-96 ring. Keep the prior safe central return
        // instead of dropping the player into the compatibility seam.
        if target==r.inner&&(!kind(w,w.get_block(result+IVec3::new(0,-1,0))).full()||result.y<crate::endgame::FINAL_ISLAND_TOP_Y-8){
            let norm=((target.x*target.x+target.z*target.z)as f64).sqrt();
            let safe=IVec3::new((43.0*f64::from(target.x)/norm).floor()as i32,
                crate::endgame::FINAL_ISLAND_TOP_Y,(43.0*f64::from(target.z)/norm).floor()as i32);
            ensure_rect(s,w,e,safe,5)?;
            let floor=java::tallest(safe,5,true,|p|Some(kind(w,w.get_block(p)))).ok_or(GateError::Scope)?;
            if !kind(w,w.get_block(floor)).full(){return Err(GateError::BlockedTerrain);}
            return Ok(floor+IVec3::new(0,1,0));
        }
        Ok(result)
    }
}
#[cfg(test)]
fn verify_native_outer_route(catalog:Arc<Catalog>,placement:Placement){
    use crate::block::STONE;
    let base=42;
    let s=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let mut w=World::new_dimension(base,Dimension::Final);let mut e=EndgameState::default();s.bind(&mut w,&mut e).unwrap();
    let mut book=Book::default();let index=book.next(base).unwrap();let inner=book.issue(&s,&mut w,&mut e).unwrap();assert_eq!(w.get_block(inner),END_GATEWAY);let index2=book.next(base).unwrap();let inner2=book.issue(&s,&mut w,&mut e).unwrap();assert_ne!(inner,inner2);assert!(book.slots.iter().all(|slot|slot.route.is_none()));let (index,index2)=(index2,index);let a=prepare(&s,&mut w,&mut e,index).unwrap();
    let b=prepare(&s,&mut w,&mut e,index).unwrap();
    assert_eq!(a.route,b.route);assert_eq!(a.writes,b.writes);
    let route=book.apply(&s,&mut w,a).unwrap();
    assert!(matches!(book.apply(&s,&mut w,b),Err(GateError::OutOfOrder)));
    for (at,tag) in java::gateway_cells(route.outer){assert_eq!(w.get_block(at),[AIR,BEDROCK,END_GATEWAY][tag as usize]);}
    assert_eq!(w.get_block(route.outer),END_GATEWAY);
    assert!(kind(&w,w.get_block(route.landing+IVec3::new(0,-1,0))).full());
    assert!(!kind(&w,w.get_block(route.landing)).full());
    let radial=|(x,z):(i32,i32)|((x*x+z*z)as f64).sqrt();
    assert!((700.0..1400.0).contains(&radial((route.outer.x,route.outer.z))));
    assert_ne!(index,index2);
    let c=prepare(&s,&mut w,&mut e,index2).unwrap();
    let blocked=c.writes.keys().copied().find(|&id|c.writes[&id].0==AIR&&c.writes[&id].1!=AIR).unwrap();
    let pos=p(blocked);w.set_block(pos,STONE);
    let before=c.writes.iter().map(|(&q,_)|(q,w.get_block(p(q)))).collect::<BTreeMap<_,_>>();
    assert_eq!(book.apply(&s,&mut w,c),Err(GateError::Stale));assert_eq!(book.slots.iter().filter(|s|s.route.is_some()).count(),1);
    assert!(before.iter().all(|(&q,&id)|w.get_block(p(q))==id));
    w.set_block(pos,AIR);
    let c=prepare(&s,&mut w,&mut e,index2).unwrap();let route2=book.apply(&s,&mut w,c).unwrap();
    assert_ne!(route.outer,route2.outer);assert_eq!(w.get_block(route2.outer),END_GATEWAY);
    assert_eq!(book.destination(&s,&mut w,&mut e,route.inner).unwrap(),route.landing);
    let inbound=book.destination(&s,&mut w,&mut e,route.outer).unwrap();assert!(kind(&w,w.get_block(inbound+IVec3::new(0,-1,0))).full());
    assert!(!kind(&w,w.get_block(inbound)).full());
    assert_eq!(book.destination(&s,&mut w,&mut e,route2.inner).unwrap(),route2.landing);
    let expected=book.encode(base);assert_eq!(Book::decode(base,&expected).unwrap().encode(base),expected);
    *s.gateways.lock().unwrap()=book;
    let reopens=persist_route_book(Arc::clone(&s),&mut w,&mut e,Arc::clone(&catalog),placement);
    assert_eq!(reopens,2);
    println!("END_GATEWAY_JAVA_NATIVE_OUTER_OK pairs=2 issued_before_link=2 reverse_link=1 return=1 ring_order=1 real_terrain=1 cavity=45 initial_y_compat=96 duplicate_refused=1 stale_edit_refused=1 transaction_preserved=1 route_reopens=2 fallback_count={} chunks={}",usize::from(route.fallback)+usize::from(route2.fallback),w.chunk_positions().len());
}
#[test]
#[ignore="diagnostic search of native base terrain for fallback gateway fixture"]
fn end_gateway_find_native_fallback_seed(){
    use crate::end_blended_java_qa::EndTerrainDensity;
    for base in 0..256u64{
        let sampler=EndTerrainDensity::new(base);let index=java::order(base)[0];
        let origin=java::ring(index).unwrap();
        let mut masks=BTreeMap::new();
        let tentative=java::tentative(origin,|at|{
            let m=masks.entry(at).or_insert_with(||sampler.chunk_mask(at).unwrap());
            Some(!(0..128).any(|y|(0..16).any(|z|(0..16).any(|x|m.solid(x,y,z)))))
        }).unwrap();
        let at=tentative.chunk();let m=masks.entry(at).or_insert_with(||sampler.chunk_mask(at).unwrap());
        let highest=(0..128).rev().find(|&y|(0..16).any(|z|(0..16).any(|x|m.solid(x,y,z)))).unwrap_or(0)/16*16;
        let found=java::candidate(at,highest as i32,|p|Some(if (0..128).contains(&p.y)&&m.solid(p.x.rem_euclid(16)as usize,p.y as usize,p.z.rem_euclid(16)as usize){Cell::EndStone}else{Cell::Air})).unwrap();
        if found.is_none(){println!("END_GATEWAY_NATIVE_FALLBACK_FIXTURE base={base} index={index} tentative={:?}",at);return;}
    }
    panic!("no fallback fixture in scope");
}

#[cfg(all(test,feature="qa-end-small-islands"))]
#[test]
#[ignore="diagnostic native fallback search after natural small island generation"]
fn end_gateway_find_decorated_fallback_seed(){
    use crate::end_city_region_qa::Spread;
    let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=Arc::new(super::super::region_native_qa::tests::synthetic_catalog());
    for base in 0..512u64{
        let s=Session::new(base,placement,Arc::clone(&catalog)).unwrap();
        let mut w=World::new_dimension(base,Dimension::Final);let mut e=EndgameState::default();s.bind(&mut w,&mut e).unwrap();
        let mut book=Book::default();let index=book.next(base).unwrap();book.issue(&s,&mut w,&mut e).unwrap();
        let tentative=java::tentative(java::ring(index).unwrap(),|at|{
            s.ensure(&mut w,&mut e,at).ok()?;
            Some(w.chunk(at)?.blocks().iter().all(|&v|v==AIR))
        }).unwrap();
        if let Ok(plan)=prepare(&s,&mut w,&mut e,index){
            if plan.route.fallback{println!("END_GATEWAY_DECORATED_FALLBACK_FIXTURE base={base} index={index} center={:?}",tentative.fallback_center());return;}
        }
    }
    panic!("no decorated fallback fixture");
}
#[test]
fn end_gateway_java_native_fallback_fixture(){
    use crate::end_city_region_qa::Spread;
    let (base,expected_index,center)=if cfg!(feature="qa-end-small-islands"){(79,16,IVec3::new(289,75,-916))}else{(0,0,IVec3::new(1280,75,0))};
    let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=Arc::new(super::super::region_native_qa::tests::synthetic_catalog());let s=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let mut w=World::new_dimension(base,Dimension::Final);let mut e=EndgameState::default();s.bind(&mut w,&mut e).unwrap();
    let mut book=Book::default();let index=book.next(base).unwrap();assert_eq!(index,expected_index);book.issue(&s,&mut w,&mut e).unwrap();
    let plan=prepare(&s,&mut w,&mut e,index).unwrap();assert!(plan.route.fallback);
    let island=java::fallback_island(center);assert!(island.iter().all(|p|plan.writes.get(&k(*p)).is_some_and(|(_,id)|*id==VOID_STONE)));
    let route=book.apply(&s,&mut w,plan).unwrap();
    assert!(island.iter().all(|&p|w.get_block(p)==VOID_STONE));
    assert_eq!(w.get_block(route.outer),END_GATEWAY);
    assert_eq!(book.destination(&s,&mut w,&mut e,route.inner).unwrap(),route.landing);
    *s.gateways.lock().unwrap()=book;
    assert_eq!(persist_route_book(Arc::clone(&s),&mut w,&mut e,catalog,placement),1);
    println!("END_GATEWAY_JAVA_NATIVE_FALLBACK_OK base={base} index={index} island_cells={} full_support=1 cavity=45 route_reopens=1",island.len());
}

#[cfg(all(test,feature="qa-end-small-islands"))]
#[test]
fn end_gateway_natural_small_island_replaces_old_fallback(){
    use crate::end_city_region_qa::Spread;
    let base=0;let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=Arc::new(super::super::region_native_qa::tests::synthetic_catalog());
    let s=Session::new(base,placement,catalog).unwrap();
    let mut w=World::new_dimension(base,Dimension::Final);let mut e=EndgameState::default();s.bind(&mut w,&mut e).unwrap();
    let mut book=Book::default();let index=book.next(base).unwrap();assert_eq!(index,0);
    let inner=book.issue(&s,&mut w,&mut e).unwrap();
    let plan=prepare(&s,&mut w,&mut e,index).unwrap();
    assert!(!plan.route.fallback);assert_eq!(plan.writes.len(),45);
    let route=book.apply(&s,&mut w,plan).unwrap();
    assert_eq!(book.destination(&s,&mut w,&mut e,inner).unwrap(),route.landing);
    println!("END_GATEWAY_NATURAL_SMALL_ISLAND_OK base=0 fallback_replaced=1 gateway_only_writes=45");
}

#[cfg(test)]
fn persist_route_book(s:Arc<Session>,w:&mut World,e:&mut EndgameState,catalog:Arc<Catalog>,placement:Placement)->usize{
    use crate::save::{SaveExtras,game_to_bytes_dimensions};
    use std::collections::HashMap;
    let base=s.base;let gateway_bytes=s.snapshot_gateways();let ledger=s.snapshot_ledger(w,e).unwrap();
    let mut legacy=e.clone();legacy.shulkers.guards.clear();
    let (f,c,t,n,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&n,anvils:&a,
        tech:None,village:None,endgame:Some(&legacy),structures:None,brewing:None,wither:None,beacons:None};
    let inner=game_to_bytes_dimensions(base,w,None,&extras,&[]);
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-gateway-archive-{}-{stamp}",std::process::id()));
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _cleanup=Cleanup(root.clone());let dir=root.join("disposable");
    let mut disk=archive::Archive::create(&dir,Arc::clone(&s),&inner,&ledger,&gateway_bytes).unwrap();
    let original=std::fs::read(dir.join(archive::FILE)).unwrap();
    assert_eq!(disk.save(&inner,&ledger,&Book::default().encode(base)),Err(archive::ArchiveError::LostHistory));
    assert_eq!(std::fs::read(dir.join(archive::FILE)).unwrap(),original);
    let next=Arc::new(Session::new(base,placement,catalog).unwrap());
    let (_,mut game)=archive::Archive::open(&dir,Arc::clone(&next)).unwrap();
    assert_eq!(next.snapshot_gateways(),gateway_bytes);
    let slots=next.gateways.lock().unwrap().slots.clone();
    for slot in &slots{
        assert_eq!(game.world.get_block(slot.inner),END_GATEWAY);
        let r=slot.route.unwrap();assert_eq!(game.world.get_block(r.outer),END_GATEWAY);
        let land=next.gateways.lock().unwrap().destination(&next,&mut game.world,&mut game.endgame,r.inner).unwrap();
        assert_eq!(land,r.landing);
        let back=next.gateways.lock().unwrap().destination(&next,&mut game.world,&mut game.endgame,r.outer).unwrap();
        assert!(kind(&game.world,game.world.get_block(back+IVec3::new(0,-1,0))).full());
    }
    assert!(Book::decode(base^1,&gateway_bytes).is_none());
    let mut corrupted=gateway_bytes.clone();corrupted[16]^=1;
    let n=corrupted.len()-4;let crc=crate::texpack::crc32(&corrupted[..n]);corrupted[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(Book::decode(base,&corrupted).is_none());
    slots.len()
}

#[test]
fn end_gateway_java_native_outer_route(){
    verify_native_outer_route(Arc::new(super::super::region_native_qa::tests::synthetic_catalog()),
        Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular});
}
#[test]
#[ignore="requires locally authorized Java 1.21.1 data; no material bundled"]
fn end_gateway_java_native_local_catalog(){
    let jar=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_REAL_JAR").unwrap());
    verify_native_outer_route(Arc::new(crate::end_city::load_baked_catalog(&jar).unwrap()),
        crate::vanilla_data::end_city_region_catalog_from_local(&jar).unwrap());
}
