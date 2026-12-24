//! QA only. Block light has max level 15 and each edge costs >=1.
//! Changed chunk footprints can affect at most 14 horizontal cells,
//! therefore resident 3x3 around each arrival/removal is sufficient.
//! The exterior face boundary is immutable if prior block light is
//! canonical. No runtime/default path or skylight solver is changed.
use super::*;
use crate::chunk::{class_table,classify,SECTION_VOLUME,WORLD_HEIGHT};
use std::collections::{BTreeMap,BTreeSet};
use std::time::Instant;
const VOL:usize=16*16*WORLD_HEIGHT as usize;
const D:[(i32,i32);4]=[(1,0),(-1,0),(0,1),(0,-1)];
const DIRS:[(i32,i32,i32);6]=[(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)];
struct Node{pos:ChunkPos,stamp:(u64,u64),revision:u64,blocks:std::sync::Arc<Vec<BlockId>>,old:Vec<u8>,emit:Vec<usize>,outside:[Option<Vec<u8>>;4],outside_witness:[Option<((u64,u64),u64)>;4],next:Vec<u8>,changed:bool}
struct Captured{epoch:u64,footprint:Vec<(ChunkPos,bool)>,nodes:Vec<Node>,_cache_retired:Vec<std::sync::Arc<Vec<BlockId>>>}
#[derive(Default)]
pub(crate) struct Timing{pub capture_us:Vec<u128>,pub worker_us:Vec<u128>,pub commit_us:Vec<u128>,pub groups:Vec<usize>,pub changed:usize,pub cache_hits:usize,pub cache_misses:usize,cache:BlockCache,worker:Option<Worker>}
fn edge_index(dir:usize,y:usize,t:usize)->usize{
    let (x,z)=match dir{0=>(15,t),1=>(0,t),2=>(t,15),_=>(t,0)};
    y*256+z*16+x
}
fn face(c:&Chunk,dir:usize)->Vec<u8>{
    (0..WORLD_HEIGHT as usize).flat_map(|y|(0..16).map(move|t|c.block_light()[edge_index(dir,y,t)])).collect()
}
fn footprint(changes:&[ChunkPos])->BTreeSet<ChunkPos>{
    changes.iter().flat_map(|p|(-1..=1).flat_map(move|dz|(-1..=1).map(move|dx|p.offset(dx,dz)))).collect()
}
const CACHE_MAX:usize=64;
#[derive(Default)]
struct BlockCache{entries:std::collections::VecDeque<(ChunkPos,u64,std::sync::Arc<Vec<BlockId>>)>,retired:Vec<std::sync::Arc<Vec<BlockId>>>,hits:usize,misses:usize}
impl BlockCache{
    fn get(&mut self,c:&Chunk,raw:u64)->std::sync::Arc<Vec<BlockId>>{
        if let Some(i)=self.entries.iter().position(|(p,s,_)|*p==c.pos&&*s==raw){
            let entry=self.entries.remove(i).unwrap();let result=entry.2.clone();self.entries.push_back(entry);self.hits+=1;return result
        }
        if let Some(i)=self.entries.iter().position(|(p,_,_)|*p==c.pos){self.retired.push(self.entries.remove(i).unwrap().2);}
        let data=std::sync::Arc::new(c.blocks().to_vec());self.misses+=1;
        self.entries.push_back((c.pos,raw,data.clone()));if self.entries.len()>CACHE_MAX{self.retired.push(self.entries.pop_front().unwrap().2);}
        data
    }
}
fn capture_cached(world:&World,changes:&[ChunkPos],cache:&mut BlockCache)->Captured{
    let set=footprint(changes);
    let footprint=set.iter().map(|p|(*p,world.contains_chunk(*p))).collect();
    let nodes=set.iter().filter_map(|p|{
        let c=world.chunk(*p)?;
        let emit=c.section_summaries().iter().enumerate().filter_map(|(s,su)|(su.emissive!=0).then_some(s)).collect();
        let outside=std::array::from_fn(|d|{let (dx,dz)=D[d];let np=p.offset(dx,dz);
            if set.contains(&np){None}else{world.chunk(np).map(|n|face(n,d^1))}});
        let outside_witness=std::array::from_fn(|d|{let (dx,dz)=D[d];let np=p.offset(dx,dz);if set.contains(&np){None}else{world.chunk(np).map(|n|(n.qa_pin_emission_stamp().expect("pinned external"),world.external_light_revision(np).unwrap()))}});
        let stamp=c.qa_pin_emission_stamp().expect("pinned group");
        Some(Node{pos:*p,stamp,revision:world.external_light_revision(*p).unwrap(),blocks:cache.get(c,stamp.0),old:c.block_light().to_vec(),emit,outside,outside_witness,next:Vec::new(),changed:false})
    }).collect();
    Captured{epoch:world.external_light_epoch(),footprint,nodes,_cache_retired:std::mem::take(&mut cache.retired)}
}
fn capture(world:&World,changes:&[ChunkPos])->Captured{capture_cached(world,changes,&mut BlockCache::default())}
fn seed(nodes:&mut [Node])->Vec<Vec<(usize,usize)>>{
    let table=class_table();let mut buckets:Vec<Vec<(usize,usize)>>=(0..16).map(|_|Vec::new()).collect();
    for (n,node) in nodes.iter_mut().enumerate(){
        for &s in &node.emit {for i in s*SECTION_VOLUME..(s+1)*SECTION_VOLUME{
            let e=classify(table,node.blocks[i]).emission;
            assert!(e<=15);
            if e>0{node.next[i]=e;buckets[e as usize].push((n,i));}
        }}
        for d in 0..4{if let Some(face)=&node.outside[d]{
            for y in 0..WORLD_HEIGHT as usize{for t in 0..16{
                let l=face[y*16+t];if l<=1{continue}
                let i=edge_index(d,y,t);let class=classify(table,node.blocks[i]);
                if class.opaque{continue}
                let v=l.saturating_sub(class.light_attenuation.max(1));
                if v>node.next[i]{node.next[i]=v;buckets[v as usize].push((n,i));}
            }}
        }}
    }buckets
}
fn solve(mut data:Captured)->Captured{
    for node in &mut data.nodes {node.next=vec![0;VOL];}
    let table=class_table();
    let map:BTreeMap<_,_>=data.nodes.iter().enumerate().map(|(n,node)|(node.pos,n)).collect();
    let side:Vec<[Option<usize>;4]>=data.nodes.iter().map(|node|std::array::from_fn(|d|{let (dx,dz)=D[d];map.get(&node.pos.offset(dx,dz)).copied()})).collect();
    let mut q=seed(&mut data.nodes);
    for level in (2..=15u8).rev(){while let Some((n,i))=q[level as usize].pop(){
        if data.nodes[n].next[i]!=level{continue}
        let x=(i%16) as i32;let z=((i/16)%16)as i32;let y=(i/256)as i32;
        for (dx,dy,dz) in DIRS{
            let (nx,ny,nz)=(x+dx,y+dy,z+dz);if !(0..WORLD_HEIGHT).contains(&ny){continue}
            let nn=if nx==16{side[n][0]}else if nx==-1{side[n][1]}else if nz==16{side[n][2]}else if nz==-1{side[n][3]}else{Some(n)};
            let Some(nn)=nn else{continue};
            let ni=Chunk::cell_index(nx.rem_euclid(16),ny,nz.rem_euclid(16));
            let c=classify(table,data.nodes[nn].blocks[ni]);if c.opaque{continue}
            let v=level.saturating_sub(c.light_attenuation.max(1));
            if v>data.nodes[nn].next[ni]{data.nodes[nn].next[ni]=v;q[v as usize].push((nn,ni));}
        }
    }}
    for node in &mut data.nodes {node.changed=node.old!=node.next;}
    data
}
fn validate_raw(world:&World,data:&Captured)->bool{
    let set:BTreeSet<_>=data.footprint.iter().map(|(p,_)|*p).collect();
    if data.footprint.iter().any(|(p,was)|world.contains_chunk(*p)!=*was){return false}
    for node in &data.nodes{
        let Some(c)=world.chunk(node.pos)else{return false};
        if c.blocks()!=node.blocks.as_slice()||c.block_light()!=node.old.as_slice(){return false}
        for d in 0..4{
            let (dx,dz)=D[d];let p=node.pos.offset(dx,dz);if set.contains(&p){continue}
            match (&node.outside[d],world.chunk(p)){
                (None,None)=>{},(Some(old),Some(c))=>{if (0..WORLD_HEIGHT as usize).any(|y|(0..16).any(|t|old[y*16+t]!=c.block_light()[edge_index(d^1,y,t)])){return false}},
                _=>return false
            }
        }
    }true
}
fn validate_stamp(world:&World,data:&Captured)->bool{
    if world.external_light_epoch()!=data.epoch{return false}
    if data.footprint.iter().any(|(p,was)|world.contains_chunk(*p)!=*was){return false}
    for node in &data.nodes{
        let Some(c)=world.chunk(node.pos)else{return false};
        if c.pos!=node.pos||c.qa_get_emission_stamp()!=Some(node.stamp)||world.external_light_revision(node.pos)!=Some(node.revision){return false}
        for d in 0..4{
            let (dx,dz)=D[d];let p=node.pos.offset(dx,dz);
            if data.footprint.binary_search_by_key(&p,|(p,_)|*p).is_ok(){continue}
            match (node.outside_witness[d],world.chunk(p)){
                (None,None)=>{},(Some((stamp,rev)),Some(c)) if c.pos==p&&c.qa_get_emission_stamp()==Some(stamp)&&world.external_light_revision(p)==Some(rev)=>{},
                _=>return false
            }
        }
    }true
}
fn publish(world:&mut World,data:&mut Captured)->Option<usize>{
    if !validate_stamp(world,data){return None}
    let mut n=0;
    for node in &mut data.nodes{
        if !node.changed{continue}
        let c=world.chunks.get_mut(&node.pos).unwrap();
        c.qa_exchange_emitted(&mut node.next);
        world.bump_external_light_revision(node.pos);
        n+=1;
    }Some(n)
}
enum Work{Solve(Captured),Retire(Captured),Stop}
struct Worker{tx:std::sync::mpsc::SyncSender<Work>,rx:std::sync::mpsc::Receiver<(Captured,u128)>,handle:Option<std::thread::JoinHandle<()>>}
impl Worker{
    fn new()->Self{
        let (tx,rx)=std::sync::mpsc::sync_channel::<Work>(1);
        let (out,results)=std::sync::mpsc::sync_channel(1);
        let handle=std::thread::spawn(move||while let Ok(job)=rx.recv(){match job{
            Work::Solve(data)=>{let t=Instant::now();let data=solve(data);let us=t.elapsed().as_micros();if out.send((data,us)).is_err(){break}},
            Work::Retire(data)=>drop(data),Work::Stop=>break
        }});
        Self{tx,rx:results,handle:Some(handle)}
    }
}
impl Drop for Worker{fn drop(&mut self){let _=self.tx.send(Work::Stop);if let Some(h)=self.handle.take(){let _=h.join();}}}
/// Headless only. Actual worker is persistent with single-entry FIFO.
/// Capture includes non-blocking dispatch, publish includes full stamp
/// validation, swaps and non-blocking retirement. Wait for result is only
/// test harness, not counted as a frame or claim of production scheduling.
pub(crate) fn close(world:&mut World,changes:&[ChunkPos],timing:&mut Timing){
    if changes.is_empty(){return}
    let worker=timing.worker.get_or_insert_with(Worker::new);
    let t=Instant::now();let data=capture_cached(world,changes,&mut timing.cache);
    timing.cache_hits=timing.cache.hits;timing.cache_misses=timing.cache.misses;
    timing.groups.push(data.nodes.len());
    assert!(worker.tx.try_send(Work::Solve(data)).is_ok(),"bounded worker dispatch busy; timing veto");
    timing.capture_us.push(t.elapsed().as_micros());
    let (mut data,us)=worker.rx.recv().unwrap();
    timing.worker_us.push(us);let t=Instant::now();
    timing.changed+=publish(world,&mut data).expect("immutable headless closure changed while proof blocked");
    assert!(worker.tx.try_send(Work::Retire(data)).is_ok(),"bounded retirement busy; timing veto");
    timing.commit_us.push(t.elapsed().as_micros());
}
/// Independent sparse oracle: global immutable source BFS, used only at
/// sampled QA checkpoints; never invoked by candidate or game.
pub(crate) fn oracle(world:&World){
    use std::collections::HashMap;
    let table=class_table();let mut levels=HashMap::<IVec3,u8>::new();let mut q=Vec::new();
    for c in world.chunks(){let (ox,oz)=c.pos.origin();
        for (s,su) in c.section_summaries().iter().enumerate(){if su.emissive==0{continue}
            for i in s*SECTION_VOLUME..(s+1)*SECTION_VOLUME{let e=classify(table,c.blocks()[i]).emission;if e==0{continue}
                let p=IVec3::new(ox+(i%16)as i32,(i/256)as i32,oz+((i/16)%16)as i32);levels.insert(p,e);q.push(p);
            }
        }
    }
    while let Some(p)=q.pop(){let l=levels[&p];if l<=1{continue}
        for (dx,dy,dz) in DIRS{let n=p+IVec3::new(dx,dy,dz);
            if !(0..WORLD_HEIGHT).contains(&n.y)||!world.contains_chunk(ChunkPos::from_world(n.x,n.z)){continue}
            let c=classify(table,world.get_block(n));if c.opaque{continue}
            let v=l.saturating_sub(c.light_attenuation.max(1));if v>levels.get(&n).copied().unwrap_or(0){levels.insert(n,v);q.push(n);}
        }
    }
    for c in world.chunks(){let (ox,oz)=c.pos.origin();
        for (i,&actual) in c.block_light().iter().enumerate(){let p=IVec3::new(ox+(i%16)as i32,(i/256)as i32,oz+((i/16)%16)as i32);
            assert_eq!(actual,levels.get(&p).copied().unwrap_or(0),"emitted oracle at {p:?}");}
    }
}
#[test]
fn emitted_closure_glowstone_stale_and_cold(){
    use crate::block::{AIR,GLOWSTONE};
    let mut world=World::new(0);let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,1);
    for p in [a,a.offset(1,0),a.offset(0,1),b]{world.insert_chunk(Chunk::new(p));}
    let at=IVec3::new(16,100,16);world.set_block(at,GLOWSTONE);
    let mut t=Timing::default();close(&mut world,&[b],&mut t);oracle(&world);
    assert_eq!(world.get_light(IVec3::new(15,100,16)).1,14);
    let mut cache=BlockCache::default();let c=world.chunk(b).unwrap();let s=c.qa_pin_emission_stamp().unwrap();let first=cache.get(c,s.0);let second=cache.get(c,s.0);assert!(std::sync::Arc::ptr_eq(&first,&second)&&cache.hits==1&&cache.misses==1);
    let mut stale=solve(capture(&world,&[b]));assert!(validate_raw(&world,&stale)&&validate_stamp(&world,&stale));world.set_block_quiet(at,AIR);
    let c=world.chunk(b).unwrap();let next=cache.get(c,c.qa_pin_emission_stamp().unwrap().0);assert!(!std::sync::Arc::ptr_eq(&first,&next)&&first[Chunk::cell_index(0,100,0)]==GLOWSTONE&&next[Chunk::cell_index(0,100,0)]==AIR&&cache.misses==2);
    assert!(!validate_raw(&world,&stale)&&!validate_stamp(&world,&stale));assert!(publish(&mut world,&mut stale).is_none());
    close(&mut world,&[b],&mut t);oracle(&world);assert_eq!(world.get_light(IVec3::new(15,100,16)).1,0);
    world.set_block(at,GLOWSTONE);close(&mut world,&[b],&mut t);oracle(&world);
    assert_eq!(world.get_light(IVec3::new(15,100,16)).1,14);
    world.remove_chunk(b);close(&mut world,&[b],&mut t);oracle(&world);
    assert_eq!(world.get_light(IVec3::new(15,100,16)).1,0);
    // Direct mutable emitted bytes (no world revision) must invalidate.
    let mut direct=solve(capture(&world,&[b]));let before=world.chunks.get(&a).unwrap().block_light()[0];
    world.chunks.get_mut(&a).unwrap().block_light_mut()[0]=before^1;
    assert!(!validate_raw(&world,&direct)&&!validate_stamp(&world,&direct)&&publish(&mut world,&mut direct).is_none());
    world.chunks.get_mut(&a).unwrap().block_light_mut()[0]=before;oracle(&world);
    // External source-face mutation with no epoch change.
    let outside=a.offset(-1,0);world.insert_chunk(Chunk::new(outside));close(&mut world,&[outside],&mut t);
    let mut external=solve(capture(&world,&[b]));let i=edge_index(0,100,0);
    let old=world.chunks.get(&outside).unwrap().block_light()[i];
    world.chunks.get_mut(&outside).unwrap().block_light_mut()[i]=old^1;
    assert!(!validate_raw(&world,&external)&&!validate_stamp(&world,&external)&&publish(&mut world,&mut external).is_none());
    world.chunks.get_mut(&outside).unwrap().block_light_mut()[i]=old;oracle(&world);
    // Same bytes/new resident incarnation, even if raw comparison passes.
    let mut replaced=solve(capture(&world,&[b]));let clone=world.chunk(a).unwrap().clone();
    world.insert_chunk(clone);assert!(!validate_stamp(&world,&replaced)&&publish(&mut world,&mut replaced).is_none());
    println!("EMITTED_CLOSURE_GLOW_OK source14_to0=2 stale_refused=4 diagonal=1 cold=1 exact=1 stamp=1");

}
