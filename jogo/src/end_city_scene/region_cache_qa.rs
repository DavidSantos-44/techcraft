//! On-demand region plan index, isolated QA. Immutable catalog, bounded
//! positive/negative cache and single-flight computation per live entry.
//! No save/session binding or ordinary streaming change. Ambiguous
//! overlapping regional plans fail visibly instead of painting a hole.
use super::*;
use super::{java_terrain_native_qa::JavaTerrain,region_native_qa::{JavaPlanError,Unsupported}};
use crate::{end_city_region_qa::Placement,end_city_layout_qa::Kind,end_outer_archipelago_qa as arch};
use std::sync::{Arc,Mutex,OnceLock,atomic::{AtomicUsize,Ordering}};
const REACH:i32=64;
const BUDGET:usize=24*1024*1024;
const MAX_ENTRIES:usize=128;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Error{InvalidScope,OverlappingPlans,ReachExceeded,UnsupportedJava(Unsupported),#[cfg(feature="qa-end-chorus-runtime")] Chorus}
type Resolved=Result<Option<Arc<EndCityWorkerPlan>>,Error>;
type Region=(i32,i32);
type Slot=Arc<OnceLock<Resolved>>;
struct Entry{slot:Slot,last:u64,weight:usize}
struct Cache{entries:BTreeMap<Region,Entry>,clock:u64,weight:usize}
pub(crate) struct Resolver{
    base:u64,terrain:u64,placement:Placement,catalog:Arc<Catalog>,
    carve:BTreeMap<&'static str,bool>,java:Option<Arc<JavaTerrain>>,
    cache:Mutex<Cache>,builds:AtomicUsize,entries:usize,
    #[cfg(feature="qa-end-chorus-runtime")]
    chorus:Mutex<Option<([u8;32],crate::end_chorus_java_qa::native_view::NativeBook)>>,
}
impl Resolver{
    fn new(base:u64,terrain:u64,placement:Placement,catalog:Arc<Catalog>,
        carve:impl Fn(Kind)->Option<bool>,entries:usize)->Option<Self>{
        if terrain!=crate::dimension::Dimension::Final.seed_for(base)||entries==0||entries>MAX_ENTRIES||placement.nearby_starts(base,ChunkPos::new(0,0),REACH).is_none(){return None;}
        let mut policy=BTreeMap::new();
        for kind in Kind::ALL{
            let v=catalog.get(kind.name())?;let [x,y,z]=v[0].dimensions();
            for (i,p) in v.iter().enumerate(){
                if p.dimensions()!=if i%2==0{[x,y,z]}else{[z,y,x]}{return None;}
                if p.pending.iter().any(|(p,_)|!v[i].banners.iter().any(|(pos,_)|p==pos)){return None;}
            }
            policy.insert(kind.name(),carve(kind)?);
        }
        Some(Self{base,terrain,placement,catalog,carve:policy,java:None,entries,builds:AtomicUsize::new(0),
            cache:Mutex::new(Cache{entries:BTreeMap::new(),clock:0,weight:0}),
            #[cfg(feature="qa-end-chorus-runtime")]
            chorus:Mutex::new(None)})
    }
    pub(crate) fn source_parts(&self)->(Placement,Arc<Catalog>){(self.placement,Arc::clone(&self.catalog))}
    pub(crate) fn matches_java_seed(&self,seed:u64)->bool{self.java.is_some()&&self.terrain==seed}
    pub(crate) fn new_java(base:u64,placement:Placement,catalog:Arc<Catalog>,entries:usize)->Option<Self>{
        let profile=Arc::new(JavaTerrain::new(base));
        let mut resolver=Self::new(base,profile.derived_seed(),placement,catalog,|k|Some(k.java_include_air()),entries)?;
        resolver.java=Some(profile);
        Some(resolver)
    }
    fn trim(&self,cache:&mut Cache){
        while cache.entries.len()>self.entries||cache.weight>BUDGET{
            let Some(key)=cache.entries.iter().min_by_key(|(k,e)|(e.last,**k)).map(|(&k,_)|k)else{break;};
            cache.weight=cache.weight.saturating_sub(cache.entries.remove(&key).unwrap().weight);
        }
    }
    fn weight(p:&EndCityWorkerPlan)->usize{
        // Conservative logical budget, not allocator/RSS measurement.
        // Includes each box's payload and generous per-record maps.
        p.writes.values().map(|cells|cells.len()*std::mem::size_of::<PreparedWrite>()+256).sum::<usize>()
        +p.frame_dependencies.values().map(|v|v.capacity()*std::mem::size_of::<crate::item_frame::ItemFrame>()+256).sum::<usize>()
        +p.treasure_markers.values().map(|v|v.capacity()*std::mem::size_of::<IVec3>()+256).sum::<usize>()
        +p.sentry_dependencies.values().map(|v|v.capacity()*std::mem::size_of::<SentryPlacement>()+256).sum::<usize>()
        +p.banners.len()*4096+4096
    }
    fn get(&self,region:Region,start:ChunkPos)->Resolved{
        if self.placement.start_from_world_seed(self.base,region)!=Some(start){return Err(Error::InvalidScope);}
        let slot={
            let mut cache=self.cache.lock().unwrap();cache.clock+=1;let last=cache.clock;
            let slot=if let Some(e)=cache.entries.get_mut(&region){e.last=last;Arc::clone(&e.slot)}
            else{let slot=Arc::new(OnceLock::new());cache.entries.insert(region,Entry{slot:Arc::clone(&slot),last,weight:0});slot};
            self.trim(&mut cache);slot
        };
        let result=slot.get_or_init(||{
            self.builds.fetch_add(1,Ordering::Relaxed);
            let plan=if let Some(profile)=&self.java{
                super::region_native_qa::plan_from_java_profile(profile,self.placement,region,&self.catalog)
                    .map_err(|e|match e{JavaPlanError::InvalidScope=>Error::InvalidScope,JavaPlanError::AcceptedButUnsupported(reason)=>Error::UnsupportedJava(reason)})?
            }else{
                #[cfg(test)]
                {super::region_native_qa::plan_from_region(self.base,self.terrain,self.placement,region,&self.catalog,|k|self.carve.get(k.name()).copied())}
                #[cfg(not(test))]
                {return Err(Error::InvalidScope);}
            };
            if let Some(p)=plan{
                let fits=|at:ChunkPos|(at.x-start.x).abs().max((at.z-start.z).abs())<=REACH;
                if !p.writes.keys().copied().chain(p.marker_chunks()).chain(p.sentry_chunks()).all(fits){return Err(Error::ReachExceeded);}
                Ok(Some(Arc::new(p)))
            }else{Ok(None)}
        }).clone();
        let weight=match &result{Ok(Some(p))=>Self::weight(p),_=>128};
        let mut cache=self.cache.lock().unwrap();
        if let Some(e)=cache.entries.get_mut(&region){
            if Arc::ptr_eq(&e.slot,&slot)&&e.weight==0{e.weight=weight;cache.weight+=weight;}
        }
        self.trim(&mut cache);result
    }
    #[cfg(feature="qa-end-java-runtime")]
    pub(crate) fn locate_city(&self,center:ChunkPos,want_ship:bool)->Result<(ChunkPos,Arc<EndCityWorkerPlan>),Error>{
        if !self.matches_java_seed(self.terrain){return Err(Error::InvalidScope);}
        let region=self.placement.region(center);
        let mut candidates=Vec::new();
        for dz in -10..=10{for dx in -10..=10{
            let r=(region.0+dx,region.1+dz);
            if let Some(at)=self.placement.start_from_world_seed(self.base,r){
                let ddx=i64::from(at.x)-i64::from(center.x);let ddz=i64::from(at.z)-i64::from(center.z);
                candidates.push((ddx*ddx+ddz*ddz,r,at));
            }
        }}
        candidates.sort_unstable();
        for (_,r,at) in candidates{
            if let Some(p)=self.get(r,at)?{if (!p.frame_dependencies.is_empty())==want_ship{return Ok((at,p));}}
        }
        Err(Error::ReachExceeded)
    }
    #[cfg(feature="qa-end-small-islands")]
    pub(crate) fn small_centers(&self,center:ChunkPos)->Result<Vec<IVec3>,Error>{
        self.java.as_ref().and_then(|v|v.small_centers(center)).ok_or(Error::InvalidScope)
    }
    pub(crate) fn plan_for_chunk(&self,at:ChunkPos)->Resolved{
        let mut selected=None;
        for (region,start) in self.placement.nearby_starts(self.base,at,REACH).ok_or(Error::InvalidScope)?{
            let Some(p)=self.get(region,start)?else{continue;};
            if !(p.writes.contains_key(&at)||p.has_markers_near(at)||p.sentry_dependencies.contains_key(&at)){continue;}
            if selected.is_some(){return Err(Error::OverlappingPlans);}
            selected=Some(p);
        }
        Ok(selected)
    }
    pub(crate) fn chunk(&self,at:ChunkPos)->Result<(Chunk,Option<Arc<EndCityWorkerPlan>>),Error>{
        let (chunk,owner)=self.base_chunk(at)?;
        #[cfg(feature="qa-end-chorus-runtime")]
        let chunk={
            let mut c=self.chorus.lock().unwrap();
            if let Some((source,book))=c.as_mut(){book.project(self.base,*source,self,chunk).ok_or(Error::Chorus)?}else{chunk}
        };
        Ok((chunk,owner))
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(crate) fn enable_chorus(&self,source:[u8;32])->bool{
        let mut c=self.chorus.lock().unwrap();if c.is_some()||self.java.is_none(){return false;}
        *c=Some((source,crate::end_chorus_java_qa::native_view::NativeBook::new(self.base,source)));true
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(crate) fn chorus_archive(&self)->Option<Vec<u8>>{self.chorus.lock().unwrap().as_ref().map(|(_,b)|b.archive())}
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(crate) fn restore_chorus(&self,bytes:&[u8])->bool{
        let mut c=self.chorus.lock().unwrap();let Some((source,book))=c.as_mut()else{return false;};
        if !book.empty(){return false;}
        let Some(next)=crate::end_chorus_java_qa::native_view::NativeBook::from_archive(self.base,*source,bytes)else{return false;};
        *book=next;true
    }
    pub(crate) fn base_chunk(&self,at:ChunkPos)->Result<(Chunk,Option<Arc<EndCityWorkerPlan>>),Error>{
        let plan=self.plan_for_chunk(at)?;
        let chunk=if let Some(p)=&plan{p.new_chunk(at)}
            else if let Some(profile)=&self.java{profile.generate(at).ok_or(Error::InvalidScope)?}
            else{
                #[cfg(test)]
                {arch::generate(self.terrain,at).ok_or(Error::InvalidScope)?}
                #[cfg(not(test))]
                {return Err(Error::InvalidScope);}
            };
        Ok((chunk,plan))
    }
    fn stats(&self)->(usize,usize,usize){
        let c=self.cache.lock().unwrap();(self.builds.load(Ordering::Relaxed),c.entries.len(),c.weight)
    }
}
#[test]
fn end_city_region_cache_bounded_deterministic_replay(){
    use crate::{dimension::Dimension,world::World};
    let base=42;let terrain=Dimension::Final.seed_for(base);
    let placement=Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular};
    let catalog=Arc::new(super::region_native_qa::tests::synthetic_catalog());
    let resolver=Arc::new(Resolver::new(base,terrain,placement,Arc::clone(&catalog),|k|Some(k.java_include_air()),128).unwrap());
    let mut found=[None,None];
    'outer:for rz in -22..=22{for rx in -22..=22{
        let start=placement.start_from_world_seed(base,(rx,rz)).unwrap();
        let Some(p)=resolver.get((rx,rz),start).unwrap()else{continue;};
        let slot=usize::from(!p.frame_dependencies.is_empty());
        if found[slot].is_none()&&((slot==0&&rx< -10)||(slot==1&&rx>10)){found[slot]=Some((start,p));}
        if found.iter().all(Option::is_some){break 'outer;}
    }}
    let (a,pa)=found[0].take().unwrap();let (b,pb)=found[1].take().unwrap();
    // Discover the geometry through a bounded per-chunk query, not a
    // pre-seeded list. Compare independent resolved plans and block bytes.
    let mut expected=Vec::new();
    for (start,p) in [(a,pa),(b,pb)]{
        let root=resolver.chunk(start).unwrap();assert!(root.1.is_some());
        assert_eq!(root.0.blocks(),p.new_chunk(start).blocks());
        let at=*p.writes.keys().next().unwrap();
        let result=resolver.chunk(at).unwrap();assert!(result.1.is_some());
        assert_eq!(result.0.blocks(),p.new_chunk(at).blocks());
        expected.push((at,p.new_chunk(at).blocks().to_vec()));
    }
    let center=ChunkPos::new(0,0);let (middle,plan)=resolver.chunk(center).unwrap();assert!(plan.is_none());
    assert_eq!(middle.blocks(),arch::generate(terrain,center).unwrap().blocks());
    // Positive and negative entries are reused across workers. The same
    // live slot is computed once; no duplicate region builds on warm pass.
    let (probe,region)= (a,placement.region(a));
    let before=resolver.stats().0;
    std::thread::scope(|scope|{
        for _ in 0..4{let r=Arc::clone(&resolver);scope.spawn(move||{
            for _ in 0..5{assert!(r.get(region,probe).unwrap().is_some());}
        });}
    });
    assert_eq!(resolver.stats().0,before);
    let cold=Arc::new(Resolver::new(base,terrain,placement,Arc::clone(&catalog),|k|Some(k.java_include_air()),128).unwrap());
    let barrier=Arc::new(std::sync::Barrier::new(4));
    std::thread::scope(|scope|{
        for _ in 0..4{let r=Arc::clone(&cold);let barrier=Arc::clone(&barrier);scope.spawn(move||{
            barrier.wait();assert!(r.get(region,probe).unwrap().is_some());
        });}
    });
    assert_eq!(cold.stats().0,1);
    let zero=(0,0);let start=placement.start_from_world_seed(base,zero).unwrap();
    assert!(cold.get(zero,start).unwrap().is_none());
    assert!(cold.get(zero,start).unwrap().is_none());assert_eq!(cold.stats().0,2);
    assert!(cold.get(zero,ChunkPos::new(i32::MAX,0)).is_err());
    assert!(Resolver::new(base,terrain^1,placement,Arc::clone(&catalog),|k|Some(k.java_include_air()),128).is_none());
    // Deliberately forged duplicate region ownership must fail closed.
    let p=cold.get(region,probe).unwrap().unwrap();
    let at=*p.writes.keys().next().unwrap();
    let other=placement.nearby_starts(base,at,REACH).unwrap().into_iter().find(|(r,_)|*r!=region).unwrap().0;
    {let mut cache=cold.cache.lock().unwrap();let slot=Arc::new(OnceLock::new());assert!(slot.set(Ok(Some(p))).is_ok());
        cache.entries.insert(other,Entry{slot,last:0,weight:128});cache.weight+=128;}
    assert!(matches!(cold.plan_for_chunk(at),Err(Error::OverlappingPlans)));
    // Make the indexed working set larger than capacity, forcing eviction.
    for n in 0..160{
        let reg=(350+n,400+n);let start=placement.start_from_world_seed(base,reg).unwrap();
        resolver.get(reg,start).unwrap();
    }
    let evicted=resolver.stats();assert!(evicted.1<=128&&evicted.2<=BUDGET);
    let mut world=World::new_dimension(base,Dimension::Final);
    for (at,bytes) in expected{
        let (chunk,plan)=resolver.chunk(at).unwrap();
        assert_eq!(chunk.blocks(),bytes);assert!(world.insert_generated_chunk(chunk));
        let owner=plan.unwrap();owner.install_markers_on_arrival(at,&mut world);
    }
    let replay=resolver.stats();assert!(replay.0>evicted.0&&replay.1<=128&&replay.2<=BUDGET);
    assert!(resolver.chunk(ChunkPos::new(i32::MAX,0)).is_err());
    println!("END_CITY_REGION_CACHE_OK far_regions=2 evicted=1 replay_exact=2 warm_rebuilds=0 cold_builds=1 negative_reused=1 overlap_refused=1 workers=4 entries={} logical_bytes={} cap_entries=128 cap_bytes={} invalid_scope_refused=1 synthetic=1",replay.1,replay.2,BUDGET);
}

fn verify_java_cache(catalog:Arc<Catalog>,placement:Placement){
    use crate::{dimension::Dimension,world::World};
    let base=42;
    let resolver=Arc::new(Resolver::new_java(base,placement,Arc::clone(&catalog),128).unwrap());
    let mut found=[None,None];
    'search:for rz in -8..=8{for rx in -8..=8{
        let region=(rx,rz);let start=placement.start_from_world_seed(base,region).unwrap();
        let Some(p)=resolver.get(region,start).unwrap()else{continue;};
        let i=usize::from(!p.frame_dependencies.is_empty());
        if found[i].is_none(){found[i]=Some((region,start,p));}
        if found.iter().all(Option::is_some){break 'search;}
    }}
    let mut expected=Vec::new();
    for (region,start,p) in found.into_iter().map(Option::unwrap){
        let at=*p.writes.keys().next().unwrap();
        for probe in [start,at]{
            let (chunk,plan)=resolver.chunk(probe).unwrap();
            assert!(plan.is_some());
            assert_eq!(chunk.blocks(),p.new_chunk(probe).blocks());
            expected.push((probe,chunk.blocks().to_vec()));
        }
        let cold=Arc::new(Resolver::new_java(base,placement,Arc::clone(&catalog),128).unwrap());
        let latch=Arc::new(std::sync::Barrier::new(4));
        std::thread::scope(|scope|{for _ in 0..4{
            let cold=Arc::clone(&cold);let latch=Arc::clone(&latch);
            scope.spawn(move||{latch.wait();assert!(cold.get(region,start).unwrap().is_some());});
        }});
        assert_eq!(cold.stats().0,1);
    }
    // A void away from the city and a central chunk both use native
    // Java profile, never the earlier synthetic archipelago.
    for at in [ChunkPos::new(0,0),ChunkPos::new(40,0)]{
        let (c,p)=resolver.chunk(at).unwrap();assert!(p.is_none());
        assert_eq!(c.blocks(),resolver.java.as_ref().unwrap().generate(at).unwrap().blocks());
    }
    let zero=(0,0);let start=placement.start_from_world_seed(base,zero).unwrap();
    let before=resolver.stats().0;assert!(resolver.get(zero,start).unwrap().is_none());
    let after=resolver.stats().0;assert!(after<=before+1);
    assert!(resolver.get(zero,start).unwrap().is_none());assert_eq!(resolver.stats().0,after);
    // Eviction and replay with no shared mutable generation state.
    let(mut built,mut absent,mut explicit_error)=(0,0,0);
    for n in 0..160{
        let region=(350+n,400+n);let at=placement.start_from_world_seed(base,region).unwrap();
        match resolver.get(region,at){Ok(Some(_))=>built+=1,Ok(None)=>absent+=1,Err(Error::UnsupportedJava(_))=>explicit_error+=1,e=>panic!("unexpected region result: {}",e.is_err())}
    }
    assert_eq!(built+absent+explicit_error,160);
    let evicted=resolver.stats();assert!(evicted.1<=128&&evicted.2<=BUDGET);
    let mut world=World::new_dimension(base,Dimension::Final);
    for (at,blocks) in expected{
        let (chunk,plan)=resolver.chunk(at).unwrap();assert_eq!(chunk.blocks(),blocks);
        if world.insert_generated_chunk(chunk){plan.unwrap().install_markers_on_arrival(at,&mut world);}
    }
    let replay=resolver.stats();assert!(replay.0>evicted.0&&replay.1<=128&&replay.2<=BUDGET);
    assert!(resolver.chunk(ChunkPos::new(i32::MAX,0)).is_err());
    // Explicit unsupported region errors survive the cache; don't
    // accidentally treat them as a negative entry when revisited.
    let (region,start)=placement.nearby_starts(base,ChunkPos::new(0,0),REACH).unwrap()[0];
    {let mut cache=resolver.cache.lock().unwrap();let slot=Arc::new(OnceLock::new());assert!(slot.set(Err(Error::UnsupportedJava(Unsupported::Catalog))).is_ok());if let Some(old)=cache.entries.insert(region,Entry{slot,last:0,weight:128}){cache.weight=cache.weight.saturating_sub(old.weight);}cache.weight+=128;}
    assert!(matches!(resolver.get(region,start),Err(Error::UnsupportedJava(Unsupported::Catalog))));
    println!("END_CITY_JAVA_REGION_CACHE_OK cities=2 probes=4 workers=4 cold_builds=1 negative_reused=1 eviction=1 replay=1 native_y=0 explicit_error_cached=1 eviction_built={built} eviction_absent={absent} eviction_errors={explicit_error} entries={} logical_bytes={} cap_bytes={BUDGET}",replay.1,replay.2);
}

#[test]
fn end_city_java_region_cache_native_replay(){
    verify_java_cache(Arc::new(super::region_native_qa::tests::synthetic_catalog()),
        Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular});
}
#[test]
#[ignore="requires locally authorized Java 1.21.1 data; no material bundled"]
fn end_city_java_region_cache_local_catalog(){
    let jar=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_REAL_JAR").unwrap());
    verify_java_cache(Arc::new(crate::end_city::load_baked_catalog(&jar).unwrap()),
        crate::vanilla_data::end_city_region_catalog_from_local(&jar).unwrap());
}

#[cfg(all(test,feature="qa-end-panorama"))]
#[test]
fn end_city_panorama_bounds_real_plan_without_terrain_fill(){
    use crate::end_city_region_qa::Spread;
    let base=42;let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let r=Resolver::new_java(base,placement,Arc::new(super::region_native_qa::tests::synthetic_catalog()),128).unwrap();
    let (at,plan)=r.locate_city(ChunkPos::new(-88,-90),true).unwrap();
    let (lo,hi,count)=plan.java_scenic_bounds().unwrap();assert!(lo.x<hi.x&&lo.y<hi.y&&lo.z<hi.z&&count>0);
    let mut actual=0;
    for (&cp,rows) in &plan.writes{
        let (ox,oz)=cp.origin();let chunk=r.base_chunk(cp).unwrap().0;
        for &((y,z,x),id)in rows.iter(){if id.is_air()||id==VOID_STONE{continue;}
            let p=IVec3::new(ox+x,y,oz+z);
            assert!((lo.x..=hi.x).contains(&p.x)&&(lo.y..=hi.y).contains(&p.y)&&(lo.z..=hi.z).contains(&p.z));
            assert_eq!(chunk.get(x,y,z),id);actual+=1;
        }
    }
    assert_eq!(actual,count);
    let frame=plan.java_frame_probe().unwrap();assert!(frame.at.x>=lo.x-1&&frame.at.x<=hi.x+1);
    println!("END_CITY_SCENIC_BOUNDS_OK city={},{} native_structure_cells={count} bounds={lo:?}..={hi:?} no_fake_fill=1 ship=1",at.x,at.z);
}
