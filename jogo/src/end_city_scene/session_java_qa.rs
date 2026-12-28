//! Test-only fallible streaming session. Deliberately not the legacy
//! infallible ensure_chunk path. A generation answer includes its
//! session identity and resolved owner, and never silently substitutes
//! ordinary End geometry when a local catalog or layout is unsupported.
use super::{*,region_cache_qa::{Resolver,Error as ResolveError}};
use crate::{dimension::Dimension,world::World,endgame::EndgameState,end_city_region_qa::Placement};
use std::{sync::{Arc,Mutex,mpsc::{channel,Sender,Receiver}},collections::BTreeSet,thread::JoinHandle};
mod ledger;
pub(crate) mod archive;
pub(crate) mod gateway;
#[cfg(feature="qa-end-java-runtime")]
pub(crate) mod scope;
use ledger::Ledger;
const IN_FLIGHT:usize=16;
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(crate) enum Error{WrongWorld,ForeignSession,Resolve(ResolveError),QueueFull,Duplicate,Closed,LegacyCapacity,SyncUnavailable}
pub(crate) struct Session{
    resolver:Arc<Resolver>,
    profile:Arc<EndCityWorkerPlan>,
    identity:Arc<()>,
    seed:u64,
    base:u64,
    source:[u8;32],
    ledger:Mutex<Ledger>,
    gateways:Mutex<gateway::Book>,
}
pub(crate) struct Prepared{
    identity:Arc<()>,chunk:Chunk,owner:Option<Arc<EndCityWorkerPlan>>,
}
impl Session{
    pub(crate) fn new(base:u64,placement:Placement,catalog:Arc<Catalog>)->Option<Self>{
        let source=archive::catalog_identity(placement,&catalog);
        let resolver=Arc::new(Resolver::new_java(base,placement,catalog,128)?);
        #[cfg(feature="qa-end-chorus-runtime")]
        if !resolver.enable_chorus(source){return None;}
        Some(Self{resolver,
            profile:Arc::new(EndCityWorkerPlan::java_terrain_qa(base)),
            identity:Arc::new(()),seed:Dimension::Final.seed_for(base),base,source,ledger:Mutex::new(Ledger::default()),gateways:Mutex::new(gateway::Book::default())})
    }
    pub(crate) fn from_local(base:u64,jar:&std::path::Path)->Result<Self,String>{
        let catalog=Arc::new(crate::end_city::load_baked_catalog(jar)?);
        let placement=crate::vanilla_data::end_city_region_catalog_from_local(jar)?;
        Self::new(base,placement,catalog).ok_or_else(||"Catálogo local do End inválido".into())
    }
    pub(crate) fn base_seed(&self)->u64{self.base}
    pub(crate) fn fresh(&self)->Option<Self>{
        let (placement,catalog)=self.resolver.source_parts();
        let fresh=Self::new(self.base,placement,catalog)?;
        (fresh.source==self.source).then_some(fresh)
    }
    pub(crate) fn resolver(&self)->Arc<Resolver>{Arc::clone(&self.resolver)}
    pub(crate) fn validate(&self,world:&World)->Result<(),Error>{
        if world.dimension!=Dimension::Final||world.seed!=self.seed||!world.matches_end_city_plan(&self.profile)||!world.matches_java_sync(&self.resolver){return Err(Error::WrongWorld);}
        if world.java_sync_error().is_some(){return Err(Error::SyncUnavailable);}
        Ok(())
    }
    pub(crate) fn check_capacity<'a>(&self,world:&World,end:&EndgameState,plans:impl IntoIterator<Item=&'a EndCityWorkerPlan>)->Result<(),Error>{
        let plans=plans.into_iter().collect::<Vec<_>>();
        self.ledger.lock().unwrap().capacity(world,end,plans.iter().copied())?;
        let mut frames=world.item_frames().iter().map(|f|(f.at.x,f.at.y,f.at.z)).collect::<BTreeSet<_>>();
        let mut treasures=world.ship_treasures().iter().map(|r|(r.at.x,r.at.y,r.at.z)).collect::<BTreeSet<_>>();
        for plan in plans{
            frames.extend(plan.frame_dependencies.values().flatten().map(|f|(f.at.x,f.at.y,f.at.z)));
            treasures.extend(plan.treasure_markers.values().flatten().map(|p|(p.x,p.y-1,p.z)));
        }
        if frames.len()>crate::item_frame::MAX_LEGACY_FRAMES||treasures.len()>crate::ship_treasure::MAX_SHIP_TREASURES{return Err(Error::LegacyCapacity);}
        Ok(())
    }
    /// Resolve all resident edited owners before touching the world.
    /// Reopening cannot silently bind a different source to a live session.
    pub(crate) fn bind(&self,world:&mut World,end:&mut EndgameState)->Result<(),Error>{
        if world.dimension!=Dimension::Final||world.seed!=self.seed{return Err(Error::WrongWorld);}
        if world.java_sync_error().is_some(){return Err(Error::SyncUnavailable);}
        let mut owners=Vec::new();
        for at in world.chunk_positions(){
            if let Some(p)=self.resolver.plan_for_chunk(at).map_err(Error::Resolve)?{owners.push((at,p));}
        }
        self.check_capacity(world,end,owners.iter().map(|(_,p)|p.as_ref()))?;
        if !world.bind_end_city_plan(Arc::clone(&self.profile))||!world.bind_java_sync(Arc::clone(&self.resolver),&self.profile){return Err(Error::WrongWorld);}
        #[cfg(feature="visual-shulker-astra")] self.ledger.lock().unwrap().bind_dormant(end)?;
        for (at,p) in owners{p.install_markers_on_arrival(at,world);self.ledger.lock().unwrap().arrive(world,end,&p,at)?;}
        #[cfg(feature="visual-shulker-astra")] for at in world.chunk_positions(){self.ledger.lock().unwrap().reactivate_at(world,end,at)?;}
        Ok(())
    }
    pub(crate) fn flush_sync(&self,world:&mut World,end:&mut EndgameState)->Result<(),Error>{
        self.validate(world)?;
        let pending=world.java_sync_pending();
        if let Err(e)=self.check_capacity(world,end,pending.iter().map(|(_,p)|p.as_ref())){
            world.fail_java_sync(pending.first().map_or(ChunkPos::new(0,0),|(at,_)|*at),format!("{e:?}"));return Err(e);
        }
        for (at,owner) in pending{
            if let Err(e)=self.ledger.lock().unwrap().arrive(world,end,&owner,at){world.fail_java_sync(at,format!("{e:?}"));return Err(e);}
        }
        self.ledger.lock().unwrap().capture(world,end)
    }
    pub(crate) fn retain_active(&self,world:&World,end:&mut EndgameState,active:impl FnMut(ChunkPos)->bool)->Result<(),Error>{
        self.validate(world)?;self.ledger.lock().unwrap().capture_where(world,end,active)
    }
    pub(crate) fn activate_resident(&self,world:&mut World,end:&mut EndgameState,at:ChunkPos)->Result<(),Error>{
        self.validate(world)?;
        if !world.contains_chunk(at){return Err(Error::WrongWorld);}
        if let Some(owner)=self.resolver.plan_for_chunk(at).map_err(Error::Resolve)?{
            self.check_capacity(world,end,Some(owner.as_ref()))?;
            owner.install_markers_on_arrival(at,world);
            self.ledger.lock().unwrap().arrive(world,end,&owner,at)?;
        }
        #[cfg(feature="visual-shulker-astra")] self.ledger.lock().unwrap().reactivate_at(world,end,at)?;
        Ok(())
    }
    pub(crate) fn prepare(&self,at:ChunkPos)->Result<Prepared,Error>{
        let (chunk,owner)=self.resolver.chunk(at).map_err(Error::Resolve)?;
        Ok(Prepared{identity:Arc::clone(&self.identity),chunk,owner})
    }
    pub(crate) fn install(&self,world:&mut World,end:&mut EndgameState,p:Prepared)->Result<bool,Error>{
        self.validate(world)?;
        if !Arc::ptr_eq(&p.identity,&self.identity){return Err(Error::ForeignSession);}
        let at=p.chunk.pos;
        if world.contains_chunk(at){return Ok(false);}
        self.check_capacity(world,end,p.owner.iter().map(Arc::as_ref))?;
        if !world.insert_generated_chunk(p.chunk){return Ok(false);}
        if let Some(owner)=p.owner{owner.install_markers_on_arrival(at,world);self.ledger.lock().unwrap().arrive(world,end,&owner,at)?;}
        #[cfg(feature="visual-shulker-astra")] self.ledger.lock().unwrap().reactivate_at(world,end,at)?;
        Ok(true)
    }
    pub(crate) fn issue_gateway(&self,world:&mut World,end:&mut EndgameState,first_only:bool)->Result<Option<IVec3>,gateway::GateError>{
        self.gateways.lock().unwrap().issue_if(self,world,end,first_only)
    }
    pub(crate) fn travel_gateway(&self,world:&mut World,end:&mut EndgameState,from:IVec3)->Result<(IVec3,Vec<IVec3>),gateway::GateError>{
        self.gateways.lock().unwrap().transit(self,world,end,from)
    }
    #[cfg(feature="qa-end-java-runtime")]
    pub(crate) fn locate_city(&self,world:&mut World,end:&mut EndgameState,center:ChunkPos,want_ship:bool)->Result<(IVec3,ChunkPos),gateway::GateError>{
        gateway::city_landing(self,world,end,center,want_ship)
    }
    #[cfg(feature="qa-end-small-islands")]
    pub(crate) fn locate_small_island(&self,world:&mut World,end:&mut EndgameState,center:ChunkPos)->Result<Option<IVec3>,Error>{
        self.validate(world)?;
        let candidates=self.resolver.small_centers(center).map_err(Error::Resolve)?;
        for floor in candidates{
            self.ensure(world,end,ChunkPos::from_world(floor.x,floor.z))?;
            if world.get_block(floor)==VOID_STONE&&world.get_block(floor+IVec3::new(0,1,0)).is_air()
                &&world.get_block(floor+IVec3::new(0,2,0)).is_air(){
                return Ok(Some(floor+IVec3::new(0,1,0)));
            }
        }
        Ok(None)
    }
    pub(crate) fn gateway_links(&self)->Vec<(IVec3,IVec3)>{self.gateways.lock().unwrap().links()}
    pub(crate) fn snapshot_gateways(&self)->Vec<u8>{self.gateways.lock().unwrap().encode(self.base)}
    pub(crate) fn restore_gateways(&self,bytes:&[u8])->Result<(),Error>{
        let decoded=gateway::Book::decode(self.base,bytes).ok_or(Error::ForeignSession)?;
        let mut state=self.gateways.lock().unwrap();if !state.is_empty(){return Err(Error::ForeignSession);}
        *state=decoded;Ok(())
    }
    pub(crate) fn snapshot_ledger(&self,world:&mut World,end:&mut EndgameState)->Result<Vec<u8>,Error>{
        self.flush_sync(world,end)?;let ledger=self.ledger.lock().unwrap();Ok(ledger.encode())
    }
    pub(crate) fn restore_ledger(&self,bytes:&[u8])->Result<(),Error>{
        let loaded=Ledger::decode(bytes).ok_or(Error::ForeignSession)?;
        loaded.verify_owners(&self.resolver)?;
        let mut old=self.ledger.lock().unwrap();if old.len()!=0{return Err(Error::ForeignSession);}
        *old=loaded;Ok(())
    }
    pub(crate) fn cleanup_untracked(&self,world:&mut World,end:&mut EndgameState,center:ChunkPos,margin:i32)->Result<usize,Error>{
        self.validate(world)?;
        let leaving=world.chunk_positions().into_iter().filter(|&at|at.chebyshev(center)>margin&&world.chunk(at).is_some_and(|c|!c.edited)).collect::<Vec<_>>();
        let count=leaving.len();for at in leaving{world.remove_chunk(at);}
        self.ledger.lock().unwrap().capture(world,end)?;Ok(count)
    }
    pub(crate) fn unload(&self,world:&mut World,end:&mut EndgameState,at:ChunkPos)->Result<bool,Error>{
        self.validate(world)?;
        if world.chunk(at).is_some_and(|c|c.edited){return Ok(false);}
        let removed=world.remove_chunk(at).is_some();
        self.ledger.lock().unwrap().capture(world,end)?;Ok(removed)
    }
    pub(crate) fn ensure(&self,world:&mut World,end:&mut EndgameState,at:ChunkPos)->Result<bool,Error>{
        self.validate(world)?;
        if world.contains_chunk(at){return Ok(false);}
        self.install(world,end,self.prepare(at)?)
    }
}
pub(crate) struct Pool{
    tx:Option<Sender<ChunkPos>>,
    rx:Receiver<(ChunkPos,Result<Prepared,Error>)>,
    pending:BTreeSet<ChunkPos>,workers:Vec<JoinHandle<()>>,
}
impl Pool{
    pub(crate) fn new(session:Arc<Session>,workers:usize)->Self{
        let (tx,requests)=channel();let requests=Arc::new(Mutex::new(requests));
        let (results,rx)=channel();let mut handles=vec![];
        for _ in 0..workers.clamp(1,4){
            let (s,req,send)=(Arc::clone(&session),Arc::clone(&requests),results.clone());
            handles.push(std::thread::spawn(move||loop{
                let Ok(at)=req.lock().unwrap().recv()else{break;};
                if send.send((at,s.prepare(at))).is_err(){break;}
            }));
        }
        Self{tx:Some(tx),rx,pending:BTreeSet::new(),workers:handles}
    }
    pub(crate) fn submit(&mut self,at:ChunkPos)->Result<(),Error>{
        if self.pending.contains(&at){return Err(Error::Duplicate);}
        if self.pending.len()>=IN_FLIGHT{return Err(Error::QueueFull);}
        self.tx.as_ref().ok_or(Error::Closed)?.send(at).map_err(|_|Error::Closed)?;
        self.pending.insert(at);Ok(())
    }
    pub(crate) fn in_flight(&self)->usize{self.pending.len()}
    pub(crate) fn recv(&mut self)->Option<(ChunkPos,Result<Prepared,Error>)>{
        let p=self.rx.try_recv().ok()?;
        assert!(self.pending.remove(&p.0));
        Some(p)
    }
}
impl Drop for Pool{
    fn drop(&mut self){self.tx.take();for h in self.workers.drain(..){let _=h.join();}}
}
#[cfg(test)]
fn verify_session(catalog:Arc<Catalog>,placement:Placement,expect_capacity:bool){
    use crate::{block::STONE,item::{ItemRegistry,ItemStack,ITEM_DIAMOND},save::{game_to_bytes_dimensions,game_from_bytes,SaveExtras},
        ship_treasure::{open_ship_treasure,Outcome}};
    use std::{collections::HashMap,time::{Instant,Duration}};
    let base=42;
    let session=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let mut world=World::new_dimension(base,Dimension::Final);let mut end=EndgameState::default();
    assert!(matches!(session.ensure(&mut world,&mut end,ChunkPos::new(0,0)),Err(Error::WrongWorld)));
    session.bind(&mut world,&mut end).unwrap();
    assert!(world.has_ship_only_progression());
    let mut found=[None,None];
    'search:for rz in -8..=8{for rx in -8..=8{
        let at=placement.start_from_world_seed(base,(rx,rz)).unwrap();
        let Some(plan)=session.resolver.plan_for_chunk(at).unwrap()else{continue;};
        let i=usize::from(!plan.frame_dependencies.is_empty());if found[i].is_none(){found[i]=Some(plan);}
        if found.iter().all(Option::is_some){break 'search;}
    }}
    let plans=found.into_iter().map(Option::unwrap).collect::<Vec<_>>();
    session.check_capacity(&world,&end,plans.iter().map(Arc::as_ref)).unwrap();
    let chests_expected=plans.iter().map(|p|p.treasure_markers.values().map(Vec::len).sum::<usize>()).sum::<usize>();
    let sentries_expected=plans.iter().flat_map(|p|p.sentry_dependencies.values().flatten().map(|s|(s.marker.x,s.marker.y,s.marker.z))).collect::<BTreeSet<_>>().len();
    let mut at=plans.iter().flat_map(|p|p.writes.keys().copied().chain(p.marker_chunks()).chain(p.sentry_chunks())).collect::<Vec<_>>();
    at.sort_unstable();at.dedup();
    assert!(at.len()>IN_FLIGHT,"session test needs more than one batch, got {}",at.len());
    let edit_at=at[0];let (x,z)=edit_at.origin();let edit=IVec3::new(x,250,z);
    let mut pool=Pool::new(Arc::clone(&session),3);
    // Late asynchronous response cannot overwrite synch generation/edit.
    pool.submit(edit_at).unwrap();assert_eq!(pool.submit(edit_at),Err(Error::Duplicate));
    session.ensure(&mut world,&mut end,edit_at).unwrap();world.set_block(edit,STONE);
    let mut queued=1;let mut sent=1;
    for &pos in &at[1..IN_FLIGHT]{pool.submit(pos).unwrap();queued+=1;sent+=1;}
    assert_eq!(pool.submit(at[IN_FLIGHT]),Err(Error::QueueFull));
    let deadline=Instant::now()+Duration::from_secs(30);
    let mut late=0;
    while queued>0{
        let Some((pos,p))=pool.recv()else{assert!(Instant::now()<deadline);std::thread::yield_now();continue;};
        queued-=1;let p=p.unwrap();assert_eq!(p.chunk.pos,pos);
        let inserted=session.install(&mut world,&mut end,p).unwrap();
        if pos==edit_at{assert!(!inserted);late+=1;}else{assert!(inserted);}
        if sent<at.len(){pool.submit(at[sent]).unwrap();queued+=1;sent+=1;}
    }
    assert_eq!(late,1);assert_eq!(world.get_block(edit),STONE);
    assert_eq!(world.item_frames().len(),1);assert_eq!(world.ship_treasures().len(),chests_expected);assert_eq!(end.shulkers.guards.len(),sentries_expected);
    if expect_capacity{assert!(sentries_expected>crate::shulker::CAP);}
    let killed=end.shulkers.records().next().map(|r|r.marker);if let Some(guard)=end.shulkers.guards.first_mut(){assert!(guard.hurt(1000.0,false));assert_eq!(guard.health,0.0);}
    let ledger_bytes=session.snapshot_ledger(&mut world,&mut end).unwrap();let gateway_bytes=session.snapshot_gateways();
    let mut forged=ledger_bytes.clone();
    forged[0]^=1;assert!(Ledger::decode(&forged).is_none());
    if killed.is_some(){
        // CRC-correct, canonical, valid coordinates but no city owner.
        let mut forged=b"ESL1".to_vec();forged.extend(1u32.to_le_bytes());
        let mut row=ledger_bytes[8..32].to_vec();
        for (i,v) in [0i32,64,0].into_iter().enumerate(){row[i*4..i*4+4].copy_from_slice(&v.to_le_bytes());}
        forged.extend(row);forged.extend(crate::texpack::crc32(&forged).to_le_bytes());
        let forged=Ledger::decode(&forged).unwrap();assert!(matches!(forged.verify_owners(&session.resolver),Err(Error::ForeignSession)));
    }

    assert_eq!(session.ledger.lock().unwrap().len(),sentries_expected);
    let mut legacy_end=end.clone();legacy_end.shulkers.guards.clear();
    assert!(legacy_end.shulkers.bolts.is_empty());
    let frame=world.item_frames()[0];assert!(frame.is_supported(&world));
    assert!(world.take_frame_elytra(frame.at));assert!(!world.take_frame_elytra(frame.at));
    let chest=world.ship_treasures()[0].at;
    let items=ItemRegistry::new();let mut chests=HashMap::new();
    assert_eq!(open_ship_treasure(&mut world,&mut chests,chest,&items,|_|Some(vec![ItemStack::new(&items,ITEM_DIAMOND,1)])),Outcome::Filled(1));
    let (f,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:Some(&legacy_end),structures:None,brewing:None,wither:None,beacons:None};
    let inner=game_to_bytes_dimensions(base,&world,None,&extras,&[]);
    #[cfg(not(feature="qa-end-chorus-runtime"))]
    assert!(game_from_bytes(&inner).unwrap().endgame.shulkers.guards.is_empty());
    #[cfg(feature="qa-end-chorus-runtime")]
    {
        use crate::end_chorus_java_qa::state_id as c;
        let claims=world.chunks().filter(|ch|ch.edited).any(|ch|ch.blocks().iter().any(|&b|c::registered(b)));
        if claims{assert!(matches!(game_from_bytes(&inner),Err(crate::save::SaveError::CorruptChunk)));}
        assert!(c::with_private_read(||game_from_bytes(&inner)).unwrap().endgame.shulkers.guards.is_empty());
    }
    let next=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("techcraft-ejw-stream-{}-{stamp}",std::process::id()));
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _cleanup=Cleanup(root.clone());let dir=root.join("disposable");
    let mut disk=archive::Archive::create(&dir,Arc::clone(&session),&inner,&ledger_bytes,&gateway_bytes).unwrap();
    let (mut stale,mut game)=archive::Archive::open(&dir,Arc::clone(&next)).unwrap();
    let original=std::fs::read(dir.join(archive::FILE)).unwrap();assert!(game_from_bytes(&original).is_err());
    if killed.is_some(){
        let empty=Ledger::default().encode();
        assert_eq!(disk.save(&inner,&empty,&gateway_bytes),Err(archive::ArchiveError::LostHistory));
        assert_eq!(std::fs::read(dir.join(archive::FILE)).unwrap(),original);
        let mut resurrect=ledger_bytes.clone();
        let marker=killed.unwrap();
        for raw in resurrect[8..ledger_bytes.len()-4].chunks_exact_mut(24){
            let v=|n|i32::from_le_bytes(raw[n..n+4].try_into().unwrap());
            if (v(0),v(4),v(8))==(marker.x,marker.y,marker.z){raw[14..18].copy_from_slice(&1.0f32.to_le_bytes());}
        }
        let n=resurrect.len()-4;let crc=crate::texpack::crc32(&resurrect[..n]);resurrect[n..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(disk.save(&inner,&resurrect,&gateway_bytes),Err(archive::ArchiveError::LostHistory));
        assert_eq!(std::fs::read(dir.join(archive::FILE)).unwrap(),original);
    }
    // Old generation answers cannot enter a fresh session, even with same seed.
    let old= session.prepare(at[1]).unwrap();
    assert!(matches!(next.install(&mut game.world,&mut game.endgame,old),Err(Error::ForeignSession)));
    let mut foreign=World::new_dimension(base+1,Dimension::Final);
    assert!(matches!(next.bind(&mut foreign,&mut game.endgame),Err(Error::WrongWorld)));
    for &pos in &at{next.ensure(&mut game.world,&mut game.endgame,pos).unwrap();}
    assert_eq!(game.world.get_block(edit),STONE);assert!(!game.world.take_frame_elytra(frame.at));
    assert_eq!(open_ship_treasure(&mut game.world,&mut game.chests,chest,&items,|_|panic!("loot twice")),Outcome::AlreadyResolved);
    assert_eq!(game.chests.get(&chest).unwrap().slots.iter().flatten().copied().collect::<Vec<_>>(),[ItemStack::new(&items,ITEM_DIAMOND,1)]);
    if sentries_expected>0{
        // The game keeps edited chunks in World even when streaming
        // removes them from the active simulation radius. The active
        // set, not mere residence, owns the live sentry vector.
        let active_before=game.endgame.shulkers.records().collect::<Vec<_>>();
        next.retain_active(&game.world,&mut game.endgame,|_|false).unwrap();
        assert!(game.endgame.shulkers.guards.is_empty());
        assert_eq!(next.ledger.lock().unwrap().len(),sentries_expected);
        for &pos in &at{next.activate_resident(&mut game.world,&mut game.endgame,pos).unwrap();}
        let after=game.endgame.shulkers.records().collect::<Vec<_>>();
        assert_eq!(after.len(),active_before.len());
        assert!(active_before.iter().all(|r|after.contains(r)));
    }
    let mut dormant=0;
    if sentries_expected>0{
        let row=game.endgame.shulkers.records().find(|r|r.health>0.0&&crate::shulker::SentryPlacement{marker:r.marker,dy:r.dy,side:r.side}.cells().is_some_and(|(p,_)|{
            let q=ChunkPos::from_world(p.x,p.z);game.world.chunk(q).is_some_and(|c|!c.edited)
        })).unwrap();
        let (p,_)=crate::shulker::SentryPlacement{marker:row.marker,dy:row.dy,side:row.side}.cells().unwrap();
        let q=ChunkPos::from_world(p.x,p.z);
        assert!(next.unload(&mut game.world,&mut game.endgame,q).unwrap());
        assert!(!game.endgame.shulkers.records().any(|r|r.marker==row.marker));
        assert_eq!(next.ledger.lock().unwrap().record(row.marker),Some(row));
        assert!(next.ensure(&mut game.world,&mut game.endgame,q).unwrap());
        assert!(game.endgame.shulkers.records().any(|r|r==row));dormant=1;
    }
    let reload=at.iter().copied().find(|&p|p!=edit_at&&game.world.chunk(p).is_some_and(|c|!c.edited)).unwrap();
    assert!(next.unload(&mut game.world,&mut game.endgame,reload).unwrap());
    assert!(next.ensure(&mut game.world,&mut game.endgame,reload).unwrap());
    assert_eq!(game.world.item_frames().len(),1);assert_eq!(game.world.ship_treasures().len(),chests_expected);assert_eq!(game.endgame.shulkers.guards.len(),sentries_expected-usize::from(killed.is_some()));
    if let Some(marker)=killed{assert!(next.ledger.lock().unwrap().record(marker).is_some_and(|s|s.health==0.0));assert!(!game.endgame.shulkers.records().any(|s|s.marker==marker));}
    // Persist the stream again, including a second independent edit,
    // then reopen with a fresh session. The entire ledger and inner
    // native inventory/chunks advance in one file transaction.
    let edit2=edit+IVec3::new(1,0,0);game.world.set_block(edit2,STONE);
    let ledger2=next.snapshot_ledger(&mut game.world,&mut game.endgame).unwrap();
    let mut end2=game.endgame.clone();end2.shulkers.guards.clear();
    let extras2=SaveExtras{furnaces:&f,chests:&game.chests,button_timers:&t,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:Some(&end2),structures:None,brewing:None,wither:None,beacons:None};
    let inner2=game_to_bytes_dimensions(base,&game.world,None,&extras2,&[]);
    disk.save(&inner2,&ledger2,&gateway_bytes).unwrap();
    assert_eq!(stale.save(&inner,&ledger_bytes,&gateway_bytes),Err(archive::ArchiveError::Stale));
    let third=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
    #[allow(unused_mut,unused_variables)] let (mut latest_archive,mut again)=archive::Archive::open(&dir,Arc::clone(&third)).unwrap();
    for &pos in &at{third.ensure(&mut again.world,&mut again.endgame,pos).unwrap();}
    assert_eq!(again.world.get_block(edit),STONE);assert_eq!(again.world.get_block(edit2),STONE);
    assert!(!again.world.take_frame_elytra(frame.at));
    assert_eq!(open_ship_treasure(&mut again.world,&mut again.chests,chest,&items,|_|panic!("loot twice")),Outcome::AlreadyResolved);
    assert_eq!(again.endgame.shulkers.guards.len(),sentries_expected-usize::from(killed.is_some()));
    assert_eq!(third.ledger.lock().unwrap().len(),sentries_expected);
    #[cfg(feature="visual-shulker-astra")] if sentries_expected>1 {
        // Generated marker ownership, real archive writer, and actual
        // fresh-session reactivation; the ordinary ESL1 test above was
        // left byte-for-byte and ran before this new positive witness.
        let idx=again.endgame.shulkers.guards.iter().position(|g|g.health>0.).unwrap();
        let owner=again.endgame.shulkers.records().nth(idx).unwrap();
        again.endgame.shulkers.guards[idx].tint=3;
        let ext=again.endgame.shulkers.extensions();assert_eq!(ext.len(),1);
        let extended=third.snapshot_ledger(&mut again.world,&mut again.endgame).unwrap();
        assert_eq!(&extended[..4],b"ESL2");
        let parsed=Ledger::decode(&extended).unwrap();parsed.verify_owners(&third.resolver).unwrap();
        assert_eq!(parsed.record(owner.marker),Some(owner));assert_eq!(parsed.encode(),extended);
        // Modify a valid canonical owner face while leaving the tint/current
        // support map untouched. Structurally valid, but source must refuse.
        let mut forged=extended.clone();let count=u32::from_le_bytes(forged[4..8].try_into().unwrap())as usize;
        let mut changed=false;
        for raw in forged[8..8+count*24].chunks_exact_mut(24){
            let coord=|n|i32::from_le_bytes(raw[n..n+4].try_into().unwrap());
            if IVec3::new(coord(0),coord(4),coord(8))==owner.marker{raw[13]=(raw[13]+1)%6;changed=true;break;}
        }
        assert!(changed);let n=forged.len()-4;let crc=crate::texpack::crc32(&forged[..n]);forged[n..].copy_from_slice(&crc.to_le_bytes());
        let parsed=Ledger::decode(&forged).unwrap();assert_eq!(parsed.verify_owners(&third.resolver),Err(Error::ForeignSession));
        let before=std::fs::read(dir.join(archive::FILE)).unwrap();
        assert!(latest_archive.save(&inner2,&forged,&gateway_bytes).is_err());assert_eq!(std::fs::read(dir.join(archive::FILE)).unwrap(),before);
        latest_archive.save(&inner2,&extended,&gateway_bytes).unwrap();
        let fresh=Arc::new(Session::new(base,placement,Arc::clone(&catalog)).unwrap());
        let (_,mut cold)=archive::Archive::open(&dir,Arc::clone(&fresh)).unwrap();
        for &pos in &at{fresh.ensure(&mut cold.world,&mut cold.endgame,pos).unwrap();}
        assert_eq!(cold.endgame.shulkers.extensions(),ext);
        assert_eq!(cold.endgame.shulkers.records().filter(|r|r.marker==owner.marker).collect::<Vec<_>>(),[owner]);
        fresh.retain_active(&cold.world,&mut cold.endgame,|_|false).unwrap();assert!(cold.endgame.shulkers.guards.is_empty());
        for &pos in &at{fresh.activate_resident(&mut cold.world,&mut cold.endgame,pos).unwrap();}
        assert_eq!(cold.endgame.shulkers.extensions(),ext);
        assert_eq!(cold.endgame.shulkers.records().filter(|r|r.marker==owner.marker).collect::<Vec<_>>(),[owner]);
        if let Some(path)=std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS"){
            std::fs::write(std::path::PathBuf::from(path).join("generated-esl2.bin"),extended).unwrap();
        }
        println!("SHULKER_ESL2_GENERATED_OWNER_OK real_source=1 canonical_owner=1 foreign_refused=1 unchanged_after_refusal=1 actual_archive_cold=1 inactive_reactivate=1 no_duplicate=1");
    }
    println!("END_CITY_JAVA_STREAM_ARCHIVE_OK cities=2 atomic=1 reopens=2 stale=1 old_reader=1 records={sentries_expected} history_loss_refused={} resurrection_refused={} ledger_native_preserved=1",usize::from(killed.is_some()),usize::from(killed.is_some()));
    println!("END_CITY_JAVA_SESSION_STREAM_OK cities={} chunks={} workers=3 max_in_flight={IN_FLIGHT} duplicate_refused=1 late_edit=1 native_reopen=1 old_session_refused=1 wrong_seed_refused=1 loot_once=1 elytra_once=1 unload_reload=1 chests={chests_expected} sentries={sentries_expected} no_sentry_respawn=1 ledger_bytes={} legacy_sentry_cap_unchanged={} dormant_exact={dormant} forged_owner_refused={} inactive_resident_exact={}",plans.len(),at.len(),ledger_bytes.len(),crate::shulker::CAP,usize::from(killed.is_some()),usize::from(sentries_expected>0));
}

#[test]
fn end_city_java_native_session_stream_and_reopen(){
    verify_session(Arc::new(super::region_native_qa::tests::synthetic_catalog()),
        Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular},false);
}
#[test]
#[ignore="requires locally authorized Java 1.21.1 data; no material bundled"]
fn end_city_java_native_session_local_catalog(){
    let jar=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_REAL_JAR").unwrap());
    verify_session(Arc::new(crate::end_city::load_baked_catalog(&jar).unwrap()),
        crate::vanilla_data::end_city_region_catalog_from_local(&jar).unwrap(),true);
}

#[test]
fn end_city_java_native_session_synthetic_many_sentries(){
    use crate::vanilla_structure::{Template,TemplateCell,TemplateState};
    let mut catalog=super::region_native_qa::tests::synthetic_catalog();
    let size=[10,4,10];
    let palette=vec![
        TemplateState{name:"minecraft:purpur_block".into(),properties:Default::default()},
        TemplateState{name:"minecraft:structure_block".into(),properties:[("mode".into(),"data".into())].into()},
    ];
    let mut cells=(0..10).flat_map(|x|(0..10).map(move|z|TemplateCell{pos:[x,0,z],state:0,marker:None})).collect::<Vec<_>>();
    for x in 2..8{for z in 2..8{cells.push(TemplateCell{pos:[x,1,z],state:1,marker:Some("Sentry".into())});}}
    let t=Template{size,palette,cells,banners:BTreeMap::new(),entities:vec![]};
    let a=t.rotated_clockwise();let b=a.rotated_clockwise();let c=b.rotated_clockwise();
    catalog.insert("base_floor".into(),[t,a,b,c].map(|t|BakedPiece::compile(&t).unwrap()));
    verify_session(Arc::new(catalog),Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular},true);
}

#[test]
fn end_city_java_runtime_world_sync_boundary(){
    use crate::{block::{STONE,AIR},end_city_region_qa::Spread};
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let catalog=Arc::new(super::region_native_qa::tests::synthetic_catalog());
    let session=Session::new(base,placement,catalog).unwrap();
    let mut w=World::new_dimension(base,Dimension::Final);let mut e=EndgameState::default();session.bind(&mut w,&mut e).unwrap();
    let mut chosen=None;
    'find:for z in -8..=8{for x in -8..=8{
        let start=placement.start_from_world_seed(base,(x,z)).unwrap();
        if let Some(plan)=session.resolver.plan_for_chunk(start).unwrap(){if !plan.frame_dependencies.is_empty(){chosen=Some(plan);break 'find;}}
    }}
    let plan=chosen.unwrap();let mut positions=plan.writes.keys().copied().chain(plan.marker_chunks()).collect::<Vec<_>>();positions.sort_unstable();positions.dedup();
    let expected_chunk=|at|{
        let base=plan.new_chunk(at);
        #[cfg(not(feature="qa-end-chorus-runtime"))]
        {base}
        #[cfg(feature="qa-end-chorus-runtime")]
        {
            let projected=session.resolver.chunk(at).unwrap().0;
            assert!(base.blocks().iter().zip(projected.blocks()).all(|(&a,&b)|a==b||(a==AIR&&crate::end_chorus_java_qa::state_id::registered(b))));
            projected
        }
    };
    for at in positions.iter().skip(1){
        let expected=expected_chunk(*at);let c=w.ensure_chunk(*at);assert!(c.blocks()==expected.blocks(),"native sync must match complete projected terrain");
    }
    let at=positions[0];let (x,z)=at.origin();let edit=IVec3::new(x,250,z);
    let old=expected_chunk(at);assert!(!w.contains_chunk(at));
    w.set_block(edit,STONE);assert!(w.contains_chunk(at));assert_eq!(w.get_block(edit),STONE);
    let mut expected=old;expected.set(0,250,0,STONE);assert_eq!(w.chunk(at).unwrap().blocks(),expected.blocks());
    session.flush_sync(&mut w,&mut e).unwrap();assert_eq!(w.item_frames().len(),1);assert!(w.item_frames()[0].is_supported(&w));
    let bad=ChunkPos::new(crate::dimension::WORLD_LIMIT/16+2,0);let n=w.chunk_positions().len();
    assert_eq!(w.ensure_chunk(bad).pos,bad);assert!(!w.contains_chunk(bad));assert_eq!(w.chunk_positions().len(),n);
    assert!(w.java_sync_error().is_some());assert_eq!(session.flush_sync(&mut w,&mut e),Err(Error::SyncUnavailable));
    let old=w.get_block(edit);w.set_block(edit,AIR);assert_eq!(w.get_block(edit),old);
    assert!(session.snapshot_ledger(&mut w,&mut e).is_err());
    let mut normal=World::new_dimension(base,Dimension::Final);let normal_seed=normal.seed;let normal_chunk=normal.ensure_chunk(ChunkPos::new(0,0));
    assert_eq!(normal_chunk.blocks(),crate::generation::generate_final_chunk(normal_seed,ChunkPos::new(0,0)).blocks());
    assert!(normal.java_sync_error().is_none());
    println!("END_JAVA_WORLD_SYNC_OK native_chunks={} sync_edit_preserved=1 arrival_markers=1 invalid_scope_scratch_not_resident=1 edit_refused_after_error=1 save_refused=1 ordinary_unchanged=1",n);
}
