//! QA structural: hold one departure, retain valid light until atomic
//! removal, preserve edited and reentered resident, no global relight live.
use crate::{world::World,chunk::{Chunk,ChunkPos},dimension::Dimension,block::{GLOWSTONE,STONE,AIR},
    math::IVec3,streaming::{ChunkStreamer,StreamConfig},generation::generate_chunk,
    spring_runtime::{Identity,PROVIDER_RECIPE},spring_departure_txn_qa::{DepartureLane,DepartureStage}};
use std::time::{Instant,Duration};
fn identity()->Identity{Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE}}
fn sample(w:&World)->Vec<(ChunkPos,Vec<u8>)>{
    let mut out:Vec<_>=w.chunks().map(|c|(c.pos,c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b).collect())).collect();
    out.sort_by_key(|e|e.0);out
}
fn setup(extra:bool)->(World,ChunkStreamer,ChunkPos,ChunkPos,ChunkPos){
    let a=ChunkPos::new(0,0);let b=a.offset(1,0);let saved=b.offset(1,0);let c=saved.offset(1,0);
    let mut world=World::new(0);let mut source=Chunk::new(b);source.set(0,79,8,GLOWSTONE);
    for chunk in [Chunk::new(a),source,Chunk::new(saved)]{world.insert_chunk(chunk);}
    if extra{world.insert_chunk(Chunk::new(c));}
    world.set_block(IVec3::new(32,106,8),STONE);
    let all:Vec<_>=world.chunks().map(|c|c.pos).collect();world.relight_positions(&all);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:9});
    stream.qa_hold_departures();stream.prime_resident_only(&world,b,2);
    (world,stream,a,b,saved)
}
fn stage(w:&World,s:&ChunkStreamer,p:ChunkPos,serial:u64,times:&mut Vec<f64>)->DepartureStage{
    let mut lane=DepartureLane::Idle;let start=Instant::now();
    let t=Instant::now();assert!(lane.submit(identity(),serial,w,s,p));times.push(t.elapsed().as_secs_f64()*1000.);
    assert!(!lane.submit(identity(),serial,w,s,p));
    loop{assert!(w.contains_chunk(p)&&!s.is_active(p));let capturing=lane.capturing();let t=Instant::now();
        lane.advance(w);if capturing{times.push(t.elapsed().as_secs_f64()*1000.);}
        if let Some(stage)=lane.take(){return stage;}
        assert!(start.elapsed()<Duration::from_secs(25));std::thread::sleep(Duration::from_micros(250));
    }
}
#[test]
fn canonical_departure_transaction_hold_remove_reentry_edit(){
    let (mut world,mut stream,a,b,saved)=setup(true);let old_glow=IVec3::new(16,79,8);let watched=IVec3::new(15,79,8);
    assert_eq!(world.get_light(watched).1,14);let before=sample(&world);let mut captures=Vec::new();let mut commits=Vec::new();let mut workers=Vec::new();
    let plan=stream.plan(&mut world,a.offset(-1,0),9);
    assert!(plan.unloaded.contains(&b)&&plan.unloaded.contains(&saved));assert!(plan.load_requests.is_empty());
    assert_eq!(stream.qa_departure_pending(),Some(b));assert!(!stream.is_active(b)&&world.contains_chunk(b));
    assert!(stream.is_active(saved.offset(1,0)),"segundo não editado só sai depois do primeiro");
    assert!(world.contains_chunk(saved)&&world.chunk(saved).unwrap().edited);
    assert!(before==sample(&world));assert_eq!(world.get_light(watched).1,14);
    let ready=stage(&world,&stream,b,1,&mut captures);workers.push(ready.worker_ms);
    assert!(world.contains_chunk(b)&&before==sample(&world));
    let t=Instant::now();assert!(ready.commit(identity(),1,&mut world,&mut stream));commits.push(t.elapsed().as_secs_f64()*1000.);
    assert!(!world.contains_chunk(b)&&!stream.is_active(b));assert_eq!(world.get_block(old_glow),AIR);assert_eq!(world.get_light(watched).1,0);
    assert_eq!(world.get_block(IVec3::new(32,106,8)),STONE);
    let before=sample(&world);let all:Vec<_>=world.chunks().map(|c|c.pos).collect();world.relight_positions(&all);assert!(before==sample(&world));
    // Segundo não editado só é retido depois do commit anterior.
    stream.plan(&mut world,a.offset(-1,0),0);assert_eq!(stream.qa_departure_pending(),Some(saved.offset(1,0)));
    // Reentrada antes de commit: chunk nunca deixou World, luz antiga
    // continua válida, reativação normal e token velho não remove.
    let (mut world,mut stream,a,b,_)=setup(false);stream.plan(&mut world,a.offset(-1,0),0);
    let old=stage(&world,&stream,b,1,&mut captures);let plan=stream.plan(&mut world,a,9);
    assert!(plan.loaded.contains(&b)&&stream.is_active(b)&&world.contains_chunk(b));
    let exact=sample(&world);assert!(!old.commit(identity(),1,&mut world,&mut stream));assert!(exact==sample(&world));assert_eq!(world.get_light(watched).1,14);
    // Edição concorrente torna autoritativo mesmo fora do raio.
    let (mut world,mut stream,a,b,_)=setup(false);stream.plan(&mut world,a.offset(-1,0),0);
    let old=stage(&world,&stream,b,1,&mut captures);world.set_block(old_glow,STONE);
    let exact=sample(&world);assert!(!old.commit(identity(),1,&mut world,&mut stream));assert!(exact==sample(&world));
    assert_eq!(world.get_block(old_glow),STONE);assert!(world.chunk(b).unwrap().edited);
    stream.plan(&mut world,a.offset(-1,0),0);assert!(world.contains_chunk(b));assert_ne!(stream.qa_departure_pending(),Some(b));
    // Cancel worker sem bloquear nem aceitar segundo trabalho.
    let (world,mut stream,a,b,_)=setup(false);let mut world=world;stream.plan(&mut world,a.offset(-1,0),0);
    let mut lane=DepartureLane::Idle;assert!(lane.submit(identity(),1,&world,&stream,b));
    for _ in 0..12{lane.advance(&world);}assert!(lane.busy());lane.cancel();assert!(!lane.submit(identity(),2,&world,&stream,b));
    let start=Instant::now();while lane.busy(){assert!(lane.take().is_none());lane.advance(&world);assert!(start.elapsed()<Duration::from_secs(25));}
    assert!(world.contains_chunk(b));assert_eq!(world.get_light(watched).1,14);
    // Terreno natural, 10 saídas reais com halo completo e luz integral.
    let p=ChunkPos::new(10,2);
    for _ in 0..10{
        let mut w=World::new(0);
        for dz in -2i32..=2{for dx in -2i32..=2{if dx.abs()+dz.abs()<=2{w.insert_chunk(generate_chunk(0,p.offset(dx,dz)));}}}
        let pos:Vec<_>=w.chunks().map(|c|c.pos).collect();w.relight_positions(&pos);
        let mut s=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:9});
        s.qa_hold_departures();assert_eq!(s.prime_resident_only(&w,p,0),vec![p]);
        s.plan(&mut w,p.offset(-3,0),0);assert_eq!(s.qa_departure_pending(),Some(p));assert!(w.contains_chunk(p));
        let prepared=stage(&w,&s,p,1,&mut captures);workers.push(prepared.worker_ms);
        let t=Instant::now();assert!(prepared.commit(identity(),1,&mut w,&mut s));commits.push(t.elapsed().as_secs_f64()*1000.);
        assert!(!w.contains_chunk(p));let before=sample(&w);let all:Vec<_>=w.chunks().map(|c|c.pos).collect();w.relight_positions(&all);assert!(before==sample(&w),"saída natural luz total");
    }
    for v in [&mut captures,&mut commits,&mut workers]{v.sort_by(f64::total_cmp);}
    let p95=|v:&[f64]|v[(v.len()-1)*95/100];let worker=*workers.last().unwrap();
    println!("SPRING_DEPARTURE_TXN_OK held=1 queue=1 before_light=14 after_light=0 no_provisional=1 edited=1 reentry=1 stale=1 cancel=1 natural=10 full_light=1 capture_p95_ms={:.4} commit_p95_ms={:.4} worker_max_ms={worker:.4} budget_ok={} test_only=1",p95(&captures),p95(&commits),u8::from(p95(&captures).max(p95(&commits))<=0.5&&worker<=25000.));
}
