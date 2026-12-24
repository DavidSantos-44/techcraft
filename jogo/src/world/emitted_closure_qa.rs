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
struct Node{pos:ChunkPos,blocks:Vec<BlockId>,old:Vec<u8>,emit:Vec<usize>,outside:[Option<Vec<u8>>;4],next:Vec<u8>}
struct Captured{footprint:Vec<(ChunkPos,bool)>,nodes:Vec<Node>}
#[derive(Default)]
pub(crate) struct Timing{pub capture_us:Vec<u128>,pub worker_us:Vec<u128>,pub commit_us:Vec<u128>,pub groups:Vec<usize>,pub changed:usize}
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
fn capture(world:&World,changes:&[ChunkPos])->Captured{
    let set=footprint(changes);
    let footprint=set.iter().map(|p|(*p,world.contains_chunk(*p))).collect();
    let nodes=set.iter().filter_map(|p|{
        let c=world.chunk(*p)?;
        let emit=c.section_summaries().iter().enumerate().filter_map(|(s,su)|(su.emissive!=0).then_some(s)).collect();
        let outside=std::array::from_fn(|d|{let (dx,dz)=D[d];let np=p.offset(dx,dz);
            if set.contains(&np){None}else{world.chunk(np).map(|n|face(n,d^1))}});
        Some(Node{pos:*p,blocks:c.blocks().to_vec(),old:c.block_light().to_vec(),emit,outside,next:vec![0;VOL]})
    }).collect();
    Captured{footprint,nodes}
}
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
    data
}
fn validate(world:&World,data:&Captured)->bool{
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
fn publish(world:&mut World,data:&mut Captured)->Option<usize>{
    if !validate(world,data){return None}
    let mut n=0;
    for node in &mut data.nodes{
        if node.old==node.next{continue}
        let c=world.chunks.get_mut(&node.pos).unwrap();
        c.qa_exchange_emitted(&mut node.next);
        world.bump_external_light_revision(node.pos);
        n+=1;
    }Some(n)
}
/// Headless only. Proof blocks on worker, but records capture, compute and
/// validated atomic publish separately. Does not claim frame scheduling.
pub(crate) fn close(world:&mut World,changes:&[ChunkPos],timing:&mut Timing){
    if changes.is_empty(){return}
    let t=Instant::now();let data=capture(world,changes);
    timing.capture_us.push(t.elapsed().as_micros());timing.groups.push(data.nodes.len());
    let (mut data,worker)=std::thread::spawn(move||{let t=Instant::now();let d=solve(data);(d,t.elapsed().as_micros())}).join().unwrap();
    timing.worker_us.push(worker);let t=Instant::now();
    timing.changed+=publish(world,&mut data).expect("immutable headless closure changed while proof blocked");
    // Transfer old buffers off main as S23; no main deallocation.
    std::thread::spawn(move||drop(data)).join().unwrap();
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
    let mut stale=solve(capture(&world,&[b]));world.set_block_quiet(at,AIR);
    assert!(publish(&mut world,&mut stale).is_none());
    close(&mut world,&[b],&mut t);oracle(&world);assert_eq!(world.get_light(IVec3::new(15,100,16)).1,0);
    world.set_block(at,GLOWSTONE);close(&mut world,&[b],&mut t);oracle(&world);
    assert_eq!(world.get_light(IVec3::new(15,100,16)).1,14);
    world.remove_chunk(b);close(&mut world,&[b],&mut t);oracle(&world);
    assert_eq!(world.get_light(IVec3::new(15,100,16)).1,0);
    println!("EMITTED_CLOSURE_GLOW_OK source14_to0=2 stale_refused=1 diagonal=1 cold=1 exact=1");
}
