//! QA only: batch final-light worker for canonical fluid relight.
//! No queue or App integration; one clone/frame, immutable snapshot keys,
//! staged metadata validation. The live queue must retain failed targets.
use crate::{chunk::{Chunk,ChunkPos},dimension::Dimension,world::World,spring_runtime::{Identity,PROVIDER_RECIPE}};
use std::{collections::{HashMap,HashSet,VecDeque},sync::Arc,time::{Instant,Duration}};

type Channels=(Vec<u8>,Vec<u8>);
const CAP:usize=64;
const BATCH:usize=8;
fn deps(p:ChunkPos)->[ChunkPos;5]{[p,p.offset(1,0),p.offset(-1,0),p.offset(0,1),p.offset(0,-1)]}
fn valid_world(identity:Identity,world:&World)->bool{
    identity.world!=0&&identity.profile_epoch!=0&&identity.recipe==PROVIDER_RECIPE&&identity.seed==world.seed&&world.dimension==Dimension::Overworld
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Witness{pos:ChunkPos,revision:Option<u64>,stamp:Option<u64>,edited:bool}
impl Witness{
    fn read(world:&World,pos:ChunkPos)->Option<Self>{
        let revision=world.external_light_revision(pos);
        match world.chunk(pos){
            None=>Some(Self{pos,revision,stamp:None,edited:false}),
            Some(c)=>Some(Self{pos,revision,stamp:Some(c.qa_pin_raw_stamp()?),edited:c.edited}),
        }
    }
    fn matches(self,world:&World)->bool{
        world.external_light_revision(self.pos)==self.revision&&match world.chunk(self.pos){
            None=>self.stamp.is_none(),
            Some(c)=>self.stamp.is_some()&&c.qa_get_raw_stamp()==self.stamp&&c.pos==self.pos&&c.edited==self.edited,
        }
    }
}
#[derive(Clone)]
struct Entry{witness:Witness,raw:Option<Arc<Chunk>>}
struct Cache{identity:Identity,epoch:u64,raw:HashMap<ChunkPos,Entry>,lru:VecDeque<ChunkPos>,hits:usize,misses:usize,peak:usize,evictions:usize}
enum Read{Ready(Entry,bool),NeedClone,Veto}
impl Cache{
    fn new(identity:Identity,epoch:u64)->Self{Self{identity,epoch,raw:HashMap::new(),lru:VecDeque::new(),hits:0,misses:0,peak:0,evictions:0}}
    fn touch(&mut self,p:ChunkPos){if let Some(i)=self.lru.iter().position(|x|*x==p){self.lru.remove(i);}self.lru.push_back(p);}
    fn get(&mut self,world:&World,p:ChunkPos,can_clone:bool)->Read{
        let Some(witness)=Witness::read(world,p)else{return Read::Veto};
        if witness.stamp.is_none(){return Read::Ready(Entry{witness,raw:None},false);}
        if let Some(e)=self.raw.get(&p).filter(|e|e.witness==witness).cloned(){
            self.hits+=1;self.touch(p);return Read::Ready(e,false);
        }
        if !can_clone{return Read::NeedClone;}
        let raw=Arc::new(world.chunk(p).unwrap().clone());
        let e=Entry{witness,raw:Some(raw)};
        if !self.raw.contains_key(&p)&&self.raw.len()==CAP{
            let old=self.lru.pop_front().unwrap();self.raw.remove(&old).unwrap();self.evictions+=1;
        }
        self.raw.insert(p,e.clone());self.touch(p);self.misses+=1;self.peak=self.peak.max(self.raw.len());
        Read::Ready(e,true)
    }
}
struct Capture{identity:Identity,epoch:u64,targets:Vec<ChunkPos>,needed:Vec<ChunkPos>,entries:HashMap<ChunkPos,Entry>,next:usize}
impl Capture{
    fn new(identity:Identity,epoch:u64,world:&World,targets:Vec<ChunkPos>)->Option<Self>{
        if !valid_world(identity,world)||targets.is_empty()||targets.len()>BATCH{return None;}
        let mut seen=HashSet::new();let mut needed=Vec::new();let mut target_seen=HashSet::new();
        for &p in &targets{
            if !target_seen.insert(p)||!world.contains_chunk(p){return None;}
            for d in deps(p){if seen.insert(d){needed.push(d);}}
        }
        Some(Self{identity,epoch,targets,needed,entries:HashMap::new(),next:0})
    }
    /// One raw clone max; hits and missing neighbors metadata-only.
    /// A stale witness at commit rejects, including silent direct edits.
    fn step(&mut self,cache:&mut Cache,world:&World)->Option<(bool,usize)>{
        if cache.identity!=self.identity||cache.epoch!=self.epoch||!valid_world(self.identity,world){return None;}
        let mut copies=0;
        while let Some(&p)=self.needed.get(self.next){
            match cache.get(world,p,copies==0){
                Read::Ready(e,copy)=>{copies+=usize::from(copy);self.entries.insert(p,e);self.next+=1;}
                Read::NeedClone=>break,
                Read::Veto=>return None,
            }
        }
        Some((self.next==self.needed.len(),copies))
    }
    fn compute(self)->Batch{
        assert_eq!(self.next,self.needed.len());let start=Instant::now();
        let mut w=World::spring_probe_from_chunks(self.identity.seed,self.entries.values().filter_map(|e|e.raw.as_ref().map(|c|c.as_ref().clone())).collect());
        let mut drafts=HashMap::new();
        for &p in &self.needed{if let Some(d)=w.qa_intrinsic_light(p){drafts.insert(p,d);}}
        let mut scratch=(Vec::new(),Vec::new());let mut finals=VecDeque::new();
        for &pos in &self.targets{
            assert!(w.contains_chunk(pos));w.relight_chunk_phase2_compare(pos,&drafts,&mut scratch);
            let c=w.chunk(pos).unwrap();
            let witnesses=deps(pos).map(|p|self.entries[&p].witness);
            finals.push_back(Stage{identity:self.identity,epoch:self.epoch,pos,witnesses,light:(c.sky_light().to_vec(),c.block_light().to_vec())});
        }
        // Drop raw snapshots and drafts on worker before publishing.
        drop(w);drop(drafts);drop(self.entries);drop(scratch);
        Batch{finals,worker_ms:start.elapsed().as_secs_f64()*1000.}
    }
}
struct Batch{finals:VecDeque<Stage>,worker_ms:f64}
struct Stage{identity:Identity,epoch:u64,pos:ChunkPos,witnesses:[Witness;5],light:Channels}
impl Stage{
    // False/None means keep pending or discard missing target by caller.
    // No writes on rejected identity, order, or any stale witness.
    fn valid(&self,identity:Identity,epoch:u64,expected:ChunkPos,world:&World)->bool{
        identity==self.identity&&epoch==self.epoch&&expected==self.pos&&valid_world(identity,world)
            &&self.witnesses.iter().all(|w|w.matches(world))
    }
    fn commit(self,identity:Identity,epoch:u64,expected:ChunkPos,world:&mut World)->Option<bool>{
        if !self.valid(identity,epoch,expected,world){return None;}
        world.qa_publish_fluid_light(self.pos,self.light)
    }
    fn commit_swap(self,identity:Identity,epoch:u64,expected:ChunkPos,world:&mut World)->Option<()>{
        if !self.valid(identity,epoch,expected,world){return None;}
        world.qa_publish_fluid_light_swap(self.pos,self.light)
    }
}
fn run_capture(mut cap:Capture,cache:&mut Cache,world:&World,frame:&mut Vec<f64>,copies:&mut usize)->Batch{
    loop{
        let t=Instant::now();let (done,n)=cap.step(cache,world).unwrap();frame.push(t.elapsed().as_secs_f64()*1000.);
        assert!(n<=1);*copies+=n;if done{break;}
    }
    let worker=std::thread::spawn(move||cap.compute());let start=Instant::now();
    while !worker.is_finished(){assert!(start.elapsed()<Duration::from_secs(25));std::thread::sleep(Duration::from_micros(100));}
    worker.join().unwrap()
}
fn identity(seed:u64)->Identity{Identity{world:777,seed,profile_epoch:1,recipe:PROVIDER_RECIPE}}
fn pct(v:&mut [f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}

#[test]
#[ignore="QA natural 169 exact, bounded snapshot capture/worker/commit FIFO"]
fn canonical_fluid_worker_batch_seed7_full169(){
    let (mut live,_,_,late,footprint,center)=crate::spring_pilot::qa_issue152_app_inputs();
    let missing:Vec<_>=late.into_iter().filter(|(p,_)|!live.contains_chunk(*p)).map(|(_,c)|c.as_ref().clone()).collect();
    live.insert_chunks_batch(missing);assert_eq!(live.chunk_count(),169);
    let mut positions:Vec<_>=live.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut reference=World::spring_probe_from_chunks(7,live.chunks().cloned().collect());
    reference.relight_positions(&positions);

    let metadata:Vec<_>=positions.iter().map(|&p|{let c=live.chunk(p).unwrap();(p,c.dirty,c.edited,live.external_light_revision(p))}).collect();
    let mut timings=[[0.;2];2];
    for (case,reset_light) in [false,true].into_iter().enumerate(){for (mode,swap) in [false,true].into_iter().enumerate(){
        // A/B correctness oracle outside measured commit. In second
        // pass, adversarial stale channels require real exchanges.
        if reset_light{for &p in &positions{
            let c=live.ensure_chunk(p);let len=c.blocks().len();
            c.exchange_light(&mut (vec![0;len],vec![0;len]));
        }}
        let expected_changed=live.chunks().filter(|c|{
            let b=reference.chunk(c.pos).unwrap();c.sky_light()!=b.sky_light()||c.block_light()!=b.block_light()
        }).count();
        if reset_light{assert!(expected_changed>0);}
        let id=identity(7);let mut cache=Cache::new(id,1);let mut captures=Vec::new();let mut commits=Vec::new();let mut workers=Vec::new();let mut backlogs=Vec::new();
        let mut copies=0;let mut fifo=VecDeque::from(positions.clone());let mut published=0;let mut changed=0;
        while !fifo.is_empty(){
            let targets:Vec<_>=fifo.iter().take(BATCH).copied().collect();
            let cap=Capture::new(id,1,&live,targets.clone()).unwrap();
            let mut batch=run_capture(cap,&mut cache,&live,&mut captures,&mut copies);workers.push(batch.worker_ms);
            assert_eq!(batch.finals.len(),targets.len());
            while !batch.finals.is_empty(){
                let mut checked=Vec::with_capacity(4);let t=Instant::now();
                for _ in 0..4{let Some(stage)=batch.finals.pop_front()else{break;};let expected=*fifo.front().unwrap();
                    assert_eq!(stage.pos,expected);
                    if swap{stage.commit_swap(id,1,expected,&mut live).expect("snapshot estável swap");}
                    else{changed+=usize::from(stage.commit(id,1,expected,&mut live).expect("snapshot estável compare"));}
                    published+=1;fifo.pop_front();checked.push(expected);
                }
                // Do not charge test oracle full-array comparisons to
                // runtime commit. Keep the exact same equality asserts.
                commits.push(t.elapsed().as_secs_f64()*1000.);
                for expected in checked{
                    let a=live.chunk(expected).unwrap();let b=reference.chunk(expected).unwrap();assert!(a.sky_light()==b.sky_light()&&a.block_light()==b.block_light());
                }
                backlogs.push(fifo.len()as f64);
            }
        }
        assert_eq!(published,169);if !swap{assert_eq!(changed,expected_changed);}assert!(fifo.is_empty()&&cache.peak<=CAP&&cache.hits>0&&copies==cache.misses);
        for c in live.chunks(){let b=reference.chunk(c.pos).unwrap();assert!(c.blocks()==b.blocks()&&c.sky_light()==b.sky_light()&&c.block_light()==b.block_light());}
        for (&p,&id) in &footprint{assert_eq!(live.get_block(p),id);}
        for &(p,dirty,edited,rev) in &metadata{let c=live.chunk(p).unwrap();assert_eq!((c.dirty,c.edited,live.external_light_revision(p)),(dirty,edited,rev));}
        let cap95=pct(&mut captures,95);let cap_max=pct(&mut captures,100);let commit95=pct(&mut commits,95);let commit_max=pct(&mut commits,100);let worker95=pct(&mut workers,95);let backlog95=pct(&mut backlogs,95);
        timings[case][mode]=commit95;
        let payload_bytes=169*crate::chunk::WORLD_HEIGHT as usize*crate::chunk::CHUNK_SIZE as usize*crate::chunk::CHUNK_SIZE as usize*2;
        println!("SPRING_FLUID_WORKER_SWAP_AB chunks=169 reset_light={reset_light} swap={swap} writes={} published={published} changed_oracle={expected_changed} payload_bytes={payload_bytes} fifo=1 exact=1 copy_limit=1 copies={copies} cache_hits={} cache_peak={} evictions={} capture_frames={} capture_p95_ms={cap95:.4} capture_max_ms={cap_max:.4} commit_frames={} commit_p95_ms={commit95:.4} commit_max_ms={commit_max:.4} batches={} worker_p95_ms={worker95:.4} backlog_p95={backlog95:.0} final_backlog=0 test_only=1",footprint.len(),cache.hits,cache.peak,cache.evictions,captures.len(),commits.len(),workers.len());
    }}
    println!("SPRING_FLUID_WORKER_SWAP_AB_OK exact=1 metadata=1 notifications=169 natural_compare_p95={:.4} natural_swap_p95={:.4} dense_compare_p95={:.4} dense_swap_p95={:.4} natural_budget_ok={} dense_budget_ok={}",timings[0][0],timings[0][1],timings[1][0],timings[1][1],u8::from(timings[0][1]<=0.5),u8::from(timings[1][1]<=0.5));
}

#[test]
fn canonical_fluid_worker_batch_stale_order_and_source_removal(){
    use crate::{block::{AIR,GLOWSTONE,STONE},math::IVec3};
    let pos=ChunkPos{x:0,z:0};let neighbor=pos.offset(1,0);
    let mut w=World::new(7);w.insert_chunks_batch(deps(pos).iter().map(|&p|Chunk::new(p)).collect());
    let id=identity(7);let mut cache=Cache::new(id,1);let mut frames=Vec::new();let mut copies=0;
    let source=IVec3::new(16,230,8);let watch=IVec3::new(15,230,8);w.set_block(source,GLOWSTONE);assert_eq!(w.get_light(watch).1,14);
    let take=|cache:&mut Cache,w:&World,frames:&mut Vec<f64>,copies:&mut usize|{
        run_capture(Capture::new(id,1,w,vec![pos]).unwrap(),cache,w,frames,copies).finals.pop_front().unwrap()
    };
    let before=take(&mut cache,&w,&mut frames,&mut copies);
    w.ensure_chunk(neighbor).set(0,230,8,AIR); // silent direct raw edit, revision can be unchanged
    assert_eq!(w.get_light(watch).1,14);
    assert_eq!(before.commit_swap(id,1,pos,&mut w),None);assert_eq!(w.get_light(watch).1,14);
    let fresh=take(&mut cache,&w,&mut frames,&mut copies);
    assert_eq!(fresh.commit_swap(id,1,pos,&mut w),Some(()));assert_eq!(w.get_light(watch).1,0);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);let mut other=id;other.world+=1;
    assert_eq!(stage.commit_swap(other,1,pos,&mut w),None);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);assert_eq!(stage.commit_swap(id,2,pos,&mut w),None);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);assert_eq!(stage.commit_swap(id,1,neighbor,&mut w),None);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);w.ensure_chunk(pos).set(8,230,8,STONE);
    assert_eq!(stage.commit_swap(id,1,pos,&mut w),None);assert_eq!(w.get_block(IVec3::new(8,230,8)),STONE);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);w.remove_chunk(neighbor);
    assert_eq!(stage.commit_swap(id,1,pos,&mut w),None);
    let stage=take(&mut cache,&w,&mut frames,&mut copies);let mut recreated=Chunk::new(neighbor);recreated.edited=true;w.insert_chunk(recreated);
    assert_eq!(stage.commit_swap(id,1,pos,&mut w),None);
    let fresh=take(&mut cache,&w,&mut frames,&mut copies);assert!(fresh.commit_swap(id,1,pos,&mut w).is_some());
    println!("SPRING_FLUID_WORKER_STALE_OK source14to0=1 quiet=1 identity=1 epoch=1 fifo=1 target_edit=1 absent=1 replacement=1 cache_hits={} no_partial=1",cache.hits);
}
