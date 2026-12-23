//! S7 causal: diagnóstico do SurfaceLight multicorte; sem mudar solver,
//! luz, certificação ou política de admissão. C carrega exatamente os
//! mesmos chunks editados de B, mas com terreno natural sem novas fontes.
use super::*;
const SURFACE_MIN:i32=112;
struct Replay{
    light:Vec<u8>,
    blocks:Vec<u16>,
    relit:Vec<u8>,
    updates:Vec<(usize,Vec<(i32,i32,i32,u16)>)>,
    schedule:Vec<(usize,usize,usize,usize)>,
    ticks:usize,
    full_ms:f64,
}
fn surface(w:&World,positions:&[ChunkPos])->(Vec<u8>,Vec<u16>){
    let cap=positions.len()*((WORLD_HEIGHT-SURFACE_MIN)*CHUNK_SIZE*CHUNK_SIZE)as usize;
    let mut light=Vec::with_capacity(cap);let mut blocks=Vec::with_capacity(cap);
    for &pos in positions{
        let chunk=w.chunk(pos).unwrap();
        for y in SURFACE_MIN..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            let (sky,block)=chunk.light(x,y,z);
            light.push((sky<<4)|block);blocks.push(chunk.get(x,y,z).0);
        }}}
    }
    (light,blocks)
}
fn replay(seed:u64,positions:&[ChunkPos],prime:ChunkPos,cache:&HashMap<ChunkPos,Arc<Chunk>>,early:&[ChunkPos],natural_mask:bool,units:Option<usize>)->Replay{
    let started=Instant::now();
    let edited:Vec<_>=early.iter().map(|p|{
        let mut c=cache[p].as_ref().clone();
        if natural_mask{c.edited=true;}else{assert!(c.edited);}
        c
    }).collect();
    let mut world=if edited.is_empty(){World::new(seed)}else{World::spring_probe_from_chunks(seed,edited)};
    world=world_from_bytes(&world_to_bytes(&world)).unwrap();
    assert_eq!(world.chunk_count(),early.len());
    let mut fluid=FluidSystem::new();
    let initial:Vec<_>=tile_positions(prime).collect();
    for &pos in &initial{if !world.contains_chunk(pos){world.insert_chunk(cache[&pos].as_ref().clone());}}
    for &pos in &initial{fluid.notify_primed_chunk_border(&world,pos);fluid.notify_reopened_chunk_interior(&world,pos);}
    let mut late:Vec<_>=positions.iter().copied().filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p|(p.chebyshev(prime),p.dist2(prime),p.x,p.z));
    let mut trace=Vec::new();let mut schedule=Vec::new();let mut ticks=0;
    for tick in 0..late.len()*5+STEPS+REGION_EXTRA_TICKS{
        if tick%5==0{if let Some(&pos)=late.get(tick/5){
            if world.insert_generated_chunk(cache[&pos].as_ref().clone()){fluid.notify_chunk_border(&world,pos);}
            else if fluid.notify_reopened_chunk_interior(&world,pos){fluid.notify_primed_chunk_border(&world,pos);}
        }}
        let changed=fluid.tick(&mut world,0.05);
        if !changed.is_empty(){
            let mut v:Vec<_>=changed.into_iter().map(|p|(p.x,p.y,p.z,world.get_block(p).0)).collect();
            v.sort_unstable();v.dedup();trace.push((tick,v));
        }
        let before=fluid.light_backlog();
        let done=if let Some(units)=units{fluid.process_light_units_for_mesh(&mut world,Some(prime),units)}
            else{fluid.process_light(&mut world,Some(prime))};
        let after=fluid.light_backlog();
        if before!=0||after!=0||!done.is_empty(){schedule.push((tick,before,after,done.len()));}
        ticks+=1;
        if tick>=late.len()*5&&fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}
    }
    assert_eq!(world.chunk_count(),positions.len());
    assert!(fluid.spring_probe_quiescent()&&fluid.light_backlog()==0);
    let (light,blocks)=surface(&world,positions);
    let t=Instant::now();world.relight_positions(positions);
    let full_ms=t.elapsed().as_secs_f64()*1000.;
    let (relit,blocks_after)=surface(&world,positions);
    assert!(blocks==blocks_after,"relight alterou bloco");
    println!("SPRING_MULTI_LIGHT_REPLAY early={} natural_mask={} units={units:?} schedule={} ticks={ticks} surface={} full_ms={full_ms:.3} elapsed_ms={:.3}",early.len(),u8::from(natural_mask),schedule.len(),light.len(),started.elapsed().as_secs_f64()*1000.);
    Replay{light,blocks,relit,updates:trace,schedule,ticks,full_ms}
}
fn at_index(positions:&[ChunkPos],index:usize)->IVec3{
    let n=CHUNK_SIZE as usize;
    let per=(WORLD_HEIGHT-SURFACE_MIN)as usize*n*n;let (ox,oz)=positions[index/per].origin();let i=index%per;
    IVec3::new(ox+(i%n)as i32,SURFACE_MIN+(i/(n*n))as i32,oz+(i/n%n)as i32)
}
fn mismatch(a:&[u8],b:&[u8])->HashSet<usize>{
    assert_eq!(a.len(),b.len());
    a.iter().zip(b).enumerate().filter_map(|(i,(x,y))|(x!=y).then_some(i)).collect()
}
#[test]
#[ignore="reprodução causal SurfaceLight da terceira coorte, sem alterar iluminação"]
fn multicohort_surface_light_order_codec_or_sources(){
    let initial=prepare_new_world(0).unwrap();
    let center=ChunkPos::from_world(initial.spawn.0,initial.spawn.2);
    let east=center.offset(5,0);let third=east.offset(5,0);
    let mut provider=Provider::from_pilot(91,1,initial).unwrap();
    assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let (mid,radius,_)=global_geometry(&[center,east,third]).unwrap();
    let positions:Vec<_>=(-radius..=radius).flat_map(|z|(-radius..=radius).map(move|x|mid.offset(x,z))).collect();
    assert_eq!(positions.len(),361);
    let natural:HashMap<_,_>=positions.iter().map(|&p|(p,Arc::new(generate_chunk(0,p)))).collect();
    let plan=region_plan(0,third,tile_positions(third).map(|p|Arc::clone(&natural[&p])).collect()).unwrap().unwrap();
    let mut proposed=natural.clone();for (&p,c) in &provider.ready{proposed.insert(p,Arc::clone(c));}
    plan.apply(0,&mut proposed).unwrap();
    let mut early:Vec<_>=proposed.iter().filter_map(|(&p,c)|c.edited.then_some(p)).collect();early.sort_unstable();
    assert!(!early.is_empty());
    // Sem alterar qualquer bloco natural no controle C. Marcador edited
    // só simula o conjunto residente no mesmo codec/ordem de B.
    assert!(early.iter().all(|p|!natural[p].edited));
    // Primeiro reproduz a própria prova intercalada, com o orçamento de
    // tempo real atual. SurfaceLight pode oscilar conforme agendamento;
    // aceitação eventual não é licença para promover terceiro tile.
    let mut footprint=HashMap::new();let n=CHUNK_SIZE as usize;
    for &pos in &positions{let (ox,oz)=pos.origin();
        for (i,(&a,&b)) in natural[&pos].blocks().iter().zip(proposed[&pos].blocks()).enumerate(){
            if a!=b{footprint.insert(IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32),b);}
        }
    }
    let original=compare_real_arrivals_window(0,mid,radius,center,&natural,&proposed,&footprint,true,false,STEPS+REGION_EXTRA_TICKS,&||false);
    assert!(original.is_ok()||matches!(original,Err(ArrivalFailure::SurfaceLight{..})));
    println!("SPRING_MULTI_LIGHT_ORIGINAL result={original:?}");
    let baseline=replay(0,&positions,center,&natural,&[],false,None);
    let candidate=replay(0,&positions,center,&proposed,&early,false,None);
    let control=replay(0,&positions,center,&natural,&early,true,None);
    assert!(baseline.blocks==candidate.blocks&&baseline.blocks==control.blocks,"surface block mismatch");
    assert!(baseline.updates==candidate.updates,"fluid history mismatch, outro defeito");
    let ab=mismatch(&baseline.light,&candidate.light);
    let ac=mismatch(&baseline.light,&control.light);
    let cb=mismatch(&control.light,&candidate.light);
    let intersection=ab.intersection(&ac).count();
    let first=ab.iter().min().copied();
    let first_detail=first.map(|i|(at_index(&positions,i),baseline.light[i],candidate.light[i],control.light[i]));
    let full_ab=mismatch(&baseline.relit,&candidate.relit).len();
    let full_ac=mismatch(&baseline.relit,&control.relit).len();
    let full_cb=mismatch(&control.relit,&candidate.relit).len();
    println!("SPRING_MULTI_LIGHT_TIMED early={} window=361 ab={} ac={} cb={} overlap={} history_ac_equal={} schedule_ab_equal={} first={first_detail:?} full_ab={full_ab} full_ac={full_ac} full_cb={full_cb} ticks={},{},{} relight_ms={:.3},{:.3},{:.3}",
        early.len(),ab.len(),ac.len(),cb.len(),intersection,u8::from(baseline.updates==control.updates),u8::from(baseline.schedule==candidate.schedule),
        baseline.ticks,candidate.ticks,control.ticks,baseline.full_ms,candidate.full_ms,control.full_ms);
    drop(baseline);drop(candidate);drop(control);
    // Mesmo terreno natural, mesmo save vazio, mesma chegada; apenas
    // quantas unidades de luz por tick. Se divergir, fonte não é causa.
    let a1=replay(0,&positions,center,&natural,&[],false,Some(1));
    let a32=replay(0,&positions,center,&natural,&[],false,Some(32));
    assert!(a1.blocks==a32.blocks&&a1.updates==a32.updates);
    let schedule_diff=mismatch(&a1.light,&a32.light);
    let schedule_full=mismatch(&a1.relit,&a32.relit).len();
    let schedule_first=schedule_diff.iter().min().map(|&i|(at_index(&positions,i),a1.light[i],a32.light[i]));
    println!("SPRING_MULTI_LIGHT_SCHEDULE units=1,32 schedule_equal={} surface_diff={} full_diff={schedule_full} history_equal=1 first={schedule_first:?}",u8::from(a1.schedule==a32.schedule),schedule_diff.len());
    drop(a32);
    let c1=replay(0,&positions,center,&natural,&early,true,Some(1));
    let b1=replay(0,&positions,center,&proposed,&early,false,Some(1));
    assert!(a1.blocks==c1.blocks&&a1.blocks==b1.blocks);
    let ac1=mismatch(&a1.light,&c1.light);let ab1=mismatch(&a1.light,&b1.light);let cb1=mismatch(&c1.light,&b1.light);
    let fixed_full_ab=mismatch(&a1.relit,&b1.relit).len();
    let fixed_full_ac=mismatch(&a1.relit,&c1.relit).len();
    let fixed_full_cb=mismatch(&c1.relit,&b1.relit).len();
    println!("SPRING_MULTI_LIGHT_FIXED units=1 ab={} ac={} cb={} overlap={} full_ab={fixed_full_ab} full_ac={fixed_full_ac} full_cb={fixed_full_cb} history_ab_equal={} history_ac_equal={}",
        ab1.len(),ac1.len(),cb1.len(),ab1.intersection(&ac1).count(),u8::from(a1.updates==b1.updates),u8::from(a1.updates==c1.updates));
    let reproduced=matches!(original,Err(ArrivalFailure::SurfaceLight{..}))||!ab.is_empty()||!ab1.is_empty();
    println!("SPRING_MULTI_LIGHT_DIAGNOSTIC_OK reproduced={} natural_schedule_diff={} timed_ab={} fixed_ab={} fixed_ac={} fixed_cb={} no_solver_change=1",
        u8::from(reproduced),schedule_diff.len(),ab.len(),ab1.len(),ac1.len(),cb1.len());
}
