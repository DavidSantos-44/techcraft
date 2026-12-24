//! QA: terceira coorte somente com prova GLOBAL de todas as fontes e
//! chegada. Pares certificados isolados não são componíveis por hipótese.
//! Custo máximo e cache limitado; nenhuma alteração no solver aprovado.
use super::*;
use crate::spring_runtime::{Identity,Snapshot,SpringLane,Event,PROVIDER_RECIPE};
use std::{collections::VecDeque,time::{Instant,Duration},sync::{atomic::{AtomicBool,AtomicUsize,Ordering},mpsc}};
const CACHE_CAP:usize=169;
const WINDOW_CAP:usize=361;
const ADMISSION_BUDGET:Duration=Duration::from_secs(25);
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
struct TileKey{i:i32,j:i32}
fn key_of(origin:ChunkPos,p:ChunkPos)->Option<TileKey>{
    let i=(i64::from(p.x)-i64::from(origin.x)+2).div_euclid(5);
    let j=(i64::from(p.z)-i64::from(origin.z)+2).div_euclid(5);
    if i.abs()>2||j.abs()>2{return None;}
    Some(TileKey{i:i as i32,j:j as i32})
}
fn owner(origin:ChunkPos,key:TileKey)->Option<ChunkPos>{
    Some(ChunkPos::new(origin.x.checked_add(key.i.checked_mul(5)?)?,origin.z.checked_add(key.j.checked_mul(5)?)?))
}
fn exact(a:&Chunk,b:&Chunk)->bool{
    a.pos==b.pos&&a.blocks()==b.blocks()&&a.sky_light()==b.sky_light()&&a.block_light()==b.block_light()
        &&a.river_columns()==b.river_columns()&&a.aquifer_perimeter()==b.aquifer_perimeter()
}
fn bytes(c:&Chunk)->usize{std::mem::size_of_val(c.blocks())+c.sky_light().len()+c.block_light().len()}
struct NaturalCache{seed:u64,map:HashMap<ChunkPos,Arc<Chunk>>,hits:usize,misses:usize,peak:usize,peak_bytes:usize}
impl NaturalCache{
    fn new(seed:u64)->Self{Self{seed,map:HashMap::new(),hits:0,misses:0,peak:0,peak_bytes:0}}
    // Capture hits BEFORE misses evict older keys. Geometry/proof order
    // is untouched; cache belongs exclusively to worker.
    fn window(&mut self,positions:&[ChunkPos],pinned:&[Arc<Chunk>],cancel:&dyn Fn()->bool)->Option<HashMap<ChunkPos,Arc<Chunk>>>{
        let mut result:HashMap<_,_>=pinned.iter().map(|c|(c.pos,Arc::clone(c))).collect();
        for &p in positions{
            if cancel(){return None;}
            if result.contains_key(&p){continue;}
            if let Some(c)=self.map.get(&p){result.insert(p,Arc::clone(c));self.hits+=1;}
        }
        for &p in positions{
            if cancel(){return None;}
            if result.contains_key(&p){continue;}
            let c=Arc::new(generate_chunk(self.seed,p));self.misses+=1;
            result.insert(p,c);
        }
        // Retém a última janela (até cap), nunca os hits antigos à
        // custa da janela atual. Uma prova cancelada não troca cache.
        self.map=positions.iter().rev().take(CACHE_CAP).map(|p|(*p,Arc::clone(&result[p]))).collect();
        self.peak=self.peak.max(self.map.len());
        self.peak_bytes=self.peak_bytes.max(self.map.values().map(|c|bytes(c)).sum());
        Some(result)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ThirdVeto{Geometry,Window,Overlap,Arrival,Deadline}
struct Admission{third:Result<HashMap<ChunkPos,Arc<Chunk>>,ThirdVeto>,checks:usize,window:usize,ms:f64,hits:usize,misses:usize,cache_peak:usize,cache_bytes:usize}
fn global_geometry(owners:&[ChunkPos])->Option<(ChunkPos,i32,ChunkPos)>{
    let (minx,maxx)=(owners.iter().map(|p|p.x).min()?,owners.iter().map(|p|p.x).max()?);
    let (minz,maxz)=(owners.iter().map(|p|p.z).min()?,owners.iter().map(|p|p.z).max()?);
    let mid=ChunkPos::new(minx+(maxx-minx)/2,minz+(maxz-minz)/2);
    let radius=owners.iter().map(|p|p.chebyshev(mid)as i32).max()?+4;
    if ((2*radius+1)as usize).pow(2)>WINDOW_CAP{return None;}
    let cold=(-radius+2..=radius-2).flat_map(|dz|(-radius+2..=radius-2).map(move|dx|mid.offset(dx,dz)))
        .filter(|p|owners.iter().all(|q|p.chebyshev(*q)>=4))
        .min_by_key(|p|(p.chebyshev(mid),p.z,p.x))?;
    Some((mid,radius,cold))
}
fn global_admit(seed:u64,owners:&[ChunkPos],third:ChunkPos,ready:&HashMap<ChunkPos,Arc<Chunk>>,
    plan:SpringPlan,mut cache:NaturalCache,precheck_ms:f64,stop:&AtomicBool)->Admission{
    let start=Instant::now();let mut checks=0;let mut window=0;
    let cancel=||stop.load(Ordering::Acquire)||precheck_ms+start.elapsed().as_secs_f64()*1000.>=ADMISSION_BUDGET.as_secs_f64()*1000.;
    let result=(||{
        let mut owners=owners.to_vec();owners.push(third);
        let Some((mid,radius,cold))=global_geometry(&owners)else{return Err(ThirdVeto::Window);};
        let positions:Vec<_>=(-radius..=radius).flat_map(|dz|(-radius..=radius).map(move|dx|mid.offset(dx,dz))).collect();
        window=positions.len();
        // Old plan/base pointers remain pinned. No equality shortcut for
        // SpringPlan::validate (requires pointer identity of all 25).
        let original=cache.window(&positions,&plan.base,&cancel).ok_or(ThirdVeto::Deadline)?;
        let mut candidate=original.clone();
        for (&p,c) in ready{if !original.contains_key(&p){return Err(ThirdVeto::Overlap);}candidate.insert(p,Arc::clone(c));}
        plan.apply(seed,&mut candidate).map_err(|_|ThirdVeto::Overlap)?;
        let mut footprint=HashMap::new();let n=CHUNK_SIZE as usize;
        for &pos in &positions{
            if cancel(){return Err(ThirdVeto::Deadline);}
            let natural=&original[&pos];let current=&candidate[&pos];
            let (ox,oz)=pos.origin();
            for (i,(&a,&b)) in natural.blocks().iter().zip(current.blocks()).enumerate(){
                if a==b{continue;}
                if !is_water(b)||!owners.iter().any(|owner|owner.chebyshev(pos)<2){return Err(ThirdVeto::Overlap);}
                let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                if footprint.insert(p,b).is_some(){return Err(ThirdVeto::Overlap);}
            }
        }
        if footprint.is_empty(){return Err(ThirdVeto::Geometry);}
        // Todos os miolos (incluindo os dois antigos) são reavaliados na
        // mesma prova; frio/reabertura/ordem inversa igualmente.
        for prime in owners.iter().copied().chain([cold]){
            for reopened in [false,true]{
                if prime==cold&&!reopened{continue;}
                for reverse in [false,true]{
                    if cancel(){return Err(ThirdVeto::Deadline);}
                    let tested=compare_real_arrivals_window(seed,mid,radius,prime,&original,&candidate,&footprint,reopened,reverse,STEPS+REGION_EXTRA_TICKS,&cancel);
                    if tested==Err(ArrivalFailure::Cancelled){return Err(ThirdVeto::Deadline);}
                    if let Err(reason)=tested{
                        println!("SPRING_MULTI_VETO prime={prime:?} reopened={reopened} reverse={reverse} reason={reason:?}");
                        return Err(ThirdVeto::Arrival);
                    }
                    checks+=1;
                }
            }
        }
        if checks!=14||cancel(){return Err(ThirdVeto::Deadline);}
        Ok(tile_positions(third).map(|p|(p,Arc::clone(&candidate[&p]))).collect())
    })();
    Admission{third:result,checks,window,ms:precheck_ms+start.elapsed().as_secs_f64()*1000.,hits:cache.hits,misses:cache.misses,cache_peak:cache.peak,cache_bytes:cache.peak_bytes}
}
#[test]
fn multicohort_tile_planner_exact_signed_boundaries(){
    let origin=ChunkPos::new(-11,7);let mut unique=HashSet::new();
    for j in -2..=2{for i in -2..=2{
        let k=TileKey{i,j};let c=owner(origin,k).unwrap();
        for p in tile_positions(c){assert_eq!(key_of(origin,p),Some(k));assert!(unique.insert(p));}
    }}
    assert_eq!(unique.len(),625);
    for p in [origin.offset(-13,0),origin.offset(13,0),origin.offset(0,-13),origin.offset(0,13),ChunkPos::new(i32::MIN,i32::MAX)]{
        assert!(key_of(origin,p).is_none());
    }
    let mut queued=VecDeque::new();let mut seen=HashSet::new();
    for tile in [TileKey{i:1,j:0},TileKey{i:1,j:0},TileKey{i:0,j:1},TileKey{i:0,j:1},TileKey{i:-1,j:0}]{
        if seen.insert(tile){queued.push_back(tile);}
    }
    assert_eq!(queued.into_iter().collect::<Vec<_>>(),vec![TileKey{i:1,j:0},TileKey{i:0,j:1},TileKey{i:-1,j:0}]);
    let owners=[(TileKey{i:0,j:0},0u8),(TileKey{i:1,j:0},0),(TileKey{i:1,j:1},1),(TileKey{i:-1,j:0},2)];
    // 0 Ready, 1 Pending, 2 Veto; fora do recorte autorizado é Veto.
    let indexed:HashMap<_,_>=owners.into_iter().collect();
    let positions:Vec<_>=(-16..=16).flat_map(|z|(-16..=16).map(move|x|origin.offset(x,z))).collect();
    let scan=|p|owners.iter().find_map(|(k,v)|(owner(origin,*k).unwrap().chebyshev(p)<=2).then_some(*v)).unwrap_or(2);
    let fast=|p|key_of(origin,p).and_then(|k|indexed.get(&k)).copied().unwrap_or(2);
    assert!(positions.iter().all(|&p|scan(p)==fast(p)));
    let start=Instant::now();let mut sum=0u64;for _ in 0..100{for &p in &positions{sum+=std::hint::black_box(scan(p))as u64;}}
    let scan_ms=start.elapsed().as_secs_f64()*1000.;
    let start=Instant::now();let mut check=0u64;for _ in 0..100{for &p in &positions{check+=std::hint::black_box(fast(p))as u64;}}
    let fast_ms=start.elapsed().as_secs_f64()*1000.;assert_eq!(sum,check);
    println!("SPRING_MULTI_PLANNER_AB_OK positions={} repeats=100 decisions=exact scan_ms={scan_ms:.3} indexed_ms={fast_ms:.3}",positions.len());
    println!("SPRING_MULTI_PLANNER_OK tiles=25 positions=625 outside=5 dedup=2 order=1");
}

#[test]
#[ignore="terceira coorte real exact + orçamento diagnóstico, não instala no App"]
fn multicohort_real_third_budget_and_exact_cache(){
    let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let initial=prepare_new_world(0).unwrap();let center=ChunkPos::from_world(initial.spawn.0,initial.spawn.2);
    let east=center.offset(5,0);let mut provider=Provider::from_pilot(91,1,initial).unwrap();
    assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let stable=provider.ready.clone();assert_eq!(stable.len(),50);
    let candidates=[center.offset(-5,0),center.offset(0,5),center.offset(0,-5),east.offset(5,0),east.offset(0,5),east.offset(0,-5)];
    let mut cache=NaturalCache::new(0);let mut proposals=0;let mut no_plan=0;let mut selected=None;
    for third in candidates{
        let start=Instant::now();
        let coords:Vec<_>=tile_positions(third).collect();
        let base=cache.window(&coords,&[],&||false).unwrap();
        let plan=region_plan(0,third,coords.iter().map(|p|Arc::clone(&base[p])).collect()).unwrap();
        let elapsed=start.elapsed().as_secs_f64()*1000.;
        // Cache read exact and no re-generation on immediate repeat.
        let before=cache.misses;let repeated=cache.window(&coords,&[],&||false).unwrap();
        assert_eq!(before,cache.misses);
        assert!(coords.iter().all(|p|Arc::ptr_eq(&base[p],&repeated[p])&&exact(&base[p],&generate_chunk(0,*p))));
        let has_plan=plan.is_some();
        if let Some(plan)=plan{proposals+=1;if selected.is_none(){selected=Some((third,plan,elapsed));}}
        else{no_plan+=1;}
        println!("SPRING_MULTI_SCREEN third={third:?} proposal={} ms={elapsed:.3}",u8::from(has_plan));
    }
    assert_eq!(proposals+no_plan,6);assert!(cache.peak<=CACHE_CAP);
    // A/B real de TRÊS janelas consecutivas, 5 pares alternando a
    // ordem, todos os chunks comparados. Não é FPS nem prova de fluxo.
    let windows:Vec<Vec<ChunkPos>>=[center,east,east.offset(0,5)].into_iter().map(|c|
        (-6..=6).flat_map(|z|(-6..=6).map(move|x|c.offset(x,z))).collect()).collect();
    let mut direct_times=Vec::new();let mut cache_times=Vec::new();let mut peak_bytes=0;
    for round in 0..5{
        let direct=||->(Vec<HashMap<ChunkPos,Arc<Chunk>>>,f64){
            let start=Instant::now();let maps=windows.iter().map(|coords|coords.iter().map(|&p|(p,Arc::new(generate_chunk(0,p)))).collect()).collect();
            (maps,start.elapsed().as_secs_f64()*1000.)
        };
        let cached=||->(Vec<HashMap<ChunkPos,Arc<Chunk>>>,f64,NaturalCache){
            let mut ab=NaturalCache::new(0);let start=Instant::now();
            let maps=windows.iter().map(|coords|ab.window(coords,&[],&||false).unwrap()).collect();
            (maps,start.elapsed().as_secs_f64()*1000.,ab)
        };
        let ((baseline,direct_ms),(reused,cache_ms,ab))=if round%2==0{(direct(),cached())}else{let c=cached();(direct(),c)};
        for i in 0..windows.len(){assert!(windows[i].iter().all(|p|exact(&baseline[i][p],&reused[i][p])));}
        assert_eq!(ab.hits,208);assert_eq!(ab.misses,299);assert_eq!(ab.peak,169);
        peak_bytes=peak_bytes.max(ab.peak_bytes);direct_times.push(direct_ms);cache_times.push(cache_ms);
        println!("SPRING_MULTI_CACHE_SAMPLE round={round} direct_ms={direct_ms:.3} cache_ms={cache_ms:.3}");
    }
    direct_times.sort_by(f64::total_cmp);cache_times.sort_by(f64::total_cmp);
    let gain=1.-cache_times[2]/direct_times[2];
    println!("SPRING_MULTI_CACHE_AB_OK rounds=5 direct_calls=507 cache_calls=299 hits=208 exact=2535 peak=169 bytes={peak_bytes} direct_p50_ms={:.3} cache_p50_ms={:.3} gain_pct={:.2}",direct_times[2],cache_times[2],gain*100.);
    let Some((third,plan,precheck_ms))=selected else{
        println!("SPRING_MULTI_NO_PROPOSAL_OK proposals=0 veto=6 stable=50 no_fallback=1");return;
    };
    let initial=Snapshot::qa_certified(identity,0,stable.clone(),HashSet::new());
    let (request_tx,request_rx)=mpsc::sync_channel(1);
    let (done_tx,done_rx)=mpsc::sync_channel(1);
    let requested=Arc::new(AtomicBool::new(false));let asked=Arc::clone(&requested);let dedup=Arc::new(AtomicUsize::new(0));let dup=Arc::clone(&dedup);
    let stop=Arc::new(AtomicBool::new(false));let cancelled=Arc::clone(&stop);
    let demand=Box::new(move|pos:ChunkPos|{
        if third.chebyshev(pos)>2{return;}
        if asked.swap(true,Ordering::AcqRel){dup.fetch_add(1,Ordering::Relaxed);return;}
        let _=request_tx.try_send(());
    });
    let stable_worker=stable.clone();
    let worker=std::thread::spawn(move||{
        if request_rx.recv().is_ok(){
            let result=global_admit(0,&[center,east],third,&stable_worker,plan,cache,precheck_ms,&cancelled);
            let _=done_tx.send(result);
        }
    });
    let (mut lane,publisher)=SpringLane::new_with_demand(initial,1,Some(demand)).unwrap();
    let poll=|lane:&mut SpringLane|{
        let start=Instant::now();loop{if let Some(event)=lane.poll(){return event;}assert!(start.elapsed()<Duration::from_secs(5));std::thread::sleep(Duration::from_millis(1));}
    };
    assert!(lane.submit(0,third));assert!(matches!(poll(&mut lane),Event::Pending(p)if p==third));
    assert!(lane.submit(0,third.offset(1,0)));assert!(matches!(poll(&mut lane),Event::Pending(p)if p==third.offset(1,0)));
    let mut world=World::new(0);
    assert!(lane.submit(0,center));let Event::Ready(first)=poll(&mut lane)else{panic!("old ready lost");};
    assert!(world.insert_generated_chunk(first));
    let (x,z)=center.origin();let at=IVec3::new(x+8,210,z+8);world.set_block_quiet(at,crate::block::GLOWSTONE);
    assert!(!world.contains_chunk(third));
    let result=done_rx.recv_timeout(Duration::from_secs(60)).unwrap();worker.join().unwrap();
    assert!(requested.load(Ordering::Acquire)&&dedup.load(Ordering::Relaxed)==1);
    let Admission{third:decision,checks,window,ms,hits,misses,cache_peak,cache_bytes}=result;
    assert!(cache_peak<=CACHE_CAP&&window<=WINDOW_CAP);
    let (third_ready,veto,mut combined,reason)=match decision{
        Ok(chunks)=>{assert_eq!(checks,14);assert!(ms<=ADMISSION_BUDGET.as_secs_f64()*1000.);assert_eq!(chunks.len(),25);let mut combined=stable.clone();combined.extend(chunks);(25,HashSet::new(),combined,"Ready".to_owned())}
        Err(reason)=>(0,tile_positions(third).collect(),stable.clone(),format!("{reason:?}")),
    };
    assert!(stable.iter().all(|(p,c)|Arc::ptr_eq(c,&combined[p])));
    let published=Snapshot::qa_certified(identity,1,std::mem::take(&mut combined),veto);
    assert!(publisher.try_publish(published));assert!(matches!(poll(&mut lane),Event::Published));
    assert!(lane.submit(0,third));let event=poll(&mut lane);
    if third_ready==25{
        let Event::Ready(c)=event else{panic!("third ready missing");};let cold=c.clone();
        assert!(world.insert_generated_chunk(c));assert!(world.remove_chunk(third).is_some());
        assert!(lane.submit(0,third));let Event::Ready(c)=poll(&mut lane)else{panic!("cold missing");};assert!(exact(&cold,&c));
    }else{
        assert!(matches!(event,Event::Veto(p)if p==third));assert!(!world.contains_chunk(third));
        assert!(lane.submit(0,third));assert!(matches!(poll(&mut lane),Event::Veto(p)if p==third));
    }
    assert!(lane.submit(0,center));let Event::Ready(c)=poll(&mut lane)else{panic!("old ready lost");};
    assert!(!world.insert_generated_chunk(c));assert_eq!(world.get_block(at),crate::block::GLOWSTONE);
    println!("SPRING_MULTI_THIRD_OK ready={third_ready} terminal={} reason={reason} checks={checks} window={window} admission_ms={ms:.3} budget_ms=25000 initial=50 edits=1 cold_or_veto=1 jobs=1 dedup=1 cache_hits={hits} cache_misses={misses} cache_peak={cache_peak} cache_bytes={cache_bytes}",25-third_ready);
}

#[path = "spring_multicohort_light_fixture.rs"]
mod spring_multicohort_light_fixture;

#[path = "spring_arrival_txn_fixture.rs"]
mod spring_arrival_txn_fixture;
