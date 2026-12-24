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
    all_light:Option<Vec<u8>>,
    all_relit:Option<Vec<u8>>,
    all_blocks:Option<Vec<u16>>,
    qa_metrics:[usize;6],
    p50_us:f64,p95_us:f64,light_cpu_ms:f64,
    simulation_ms:f64,
    meta:Option<Vec<(Option<[u16;256]>,Option<[u128;60]>)>>,
    currents:Vec<(IVec3,BlockId,crate::math::Vec3)>,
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
    replay_mode(seed,positions,prime,cache,early,natural_mask,units,None)
}
fn replay_mode(seed:u64,positions:&[ChunkPos],prime:ChunkPos,cache:&HashMap<ChunkPos,Arc<Chunk>>,early:&[ChunkPos],natural_mask:bool,units:Option<usize>,mode:Option<u8>)->Replay{
    replay_order(seed,positions,prime,cache,early,natural_mask,units,mode,true,false,&[])
}
fn replay_order(seed:u64,positions:&[ChunkPos],prime:ChunkPos,cache:&HashMap<ChunkPos,Arc<Chunk>>,early:&[ChunkPos],natural_mask:bool,
    units:Option<usize>,mode:Option<u8>,reopened:bool,reverse:bool,points:&[IVec3])->Replay{
    let started=Instant::now();
    let edited:Vec<_>=early.iter().filter(|_|reopened).map(|p|{
        let mut c=cache[p].as_ref().clone();
        if natural_mask{c.edited=true;}else{assert!(c.edited);}
        c
    }).collect();
    let mut world=if edited.is_empty(){World::new(seed)}else{World::spring_probe_from_chunks(seed,edited)};
    if reopened{world=world_from_bytes(&world_to_bytes(&world)).unwrap();assert_eq!(world.chunk_count(),early.len());}
    let mut fluid=FluidSystem::new();
    if matches!(mode,Some(1|4)){fluid.qa_enable_canonical_light();}
    if mode==Some(4){world.qa_defer_arrival_light();}
    let initial:Vec<_>=tile_positions(prime).collect();
    for &pos in &initial{if !world.contains_chunk(pos){world.insert_chunk(cache[&pos].as_ref().clone());}}
    for &pos in &initial{
        if reopened{fluid.notify_primed_chunk_border(&world,pos);fluid.notify_reopened_chunk_interior(&world,pos);}
        else if matches!(mode,Some(1|4)){fluid.qa_arrival_light(&world,pos);}
    }
    let mut late:Vec<_>=positions.iter().copied().filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p|(p.chebyshev(prime),p.dist2(prime),p.x,p.z));
    if reverse{late.reverse();}
    let mut trace=Vec::new();let mut schedule=Vec::new();let mut ticks=0;let mut samples=Vec::new();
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
        let before=fluid.light_backlog();let step=Instant::now();
        let done=if let Some(units)=units{fluid.process_light_units_for_mesh(&mut world,Some(prime),units)}
            else{fluid.process_light(&mut world,Some(prime))};
        let after=fluid.light_backlog();
        if mode.is_some()&&(before!=0||after!=0||!done.is_empty()){samples.push(step.elapsed().as_secs_f64()*1e6);}
        if before!=0||after!=0||!done.is_empty(){schedule.push((tick,before,after,done.len()));}
        ticks+=1;
        if tick>=late.len()*5&&fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}
    }
    assert_eq!(world.chunk_count(),positions.len());
    assert!(fluid.spring_probe_quiescent()&&fluid.light_backlog()==0);
    let simulation_ms=started.elapsed().as_secs_f64()*1000.;
    let meta=mode.map(|_|positions.iter().map(|p|{let c=world.chunk(*p).unwrap();(c.river_columns().copied(),c.aquifer_perimeter().copied())}).collect());
    let currents=points.iter().map(|&p|(p,world.get_block(p),water_flow_direction(&world,p))).collect();
    let (light,blocks)=surface(&world,positions);
    let all_light=mode.map(|_|{
        let mut all=Vec::new();for &pos in positions{let c=world.chunk(pos).unwrap();
            all.extend(c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b));}
        all
    });
    let all_blocks=mode.map(|_|{let mut all=Vec::new();for &p in positions{all.extend(world.chunk(p).unwrap().blocks().iter().map(|b|b.0));}all});
    let qa_metrics=fluid.qa_canonical_metrics();let light_cpu_ms=samples.iter().sum::<f64>()/1000.;
    samples.sort_by(f64::total_cmp);
    let pct=|n:usize|samples.get(samples.len().saturating_sub(1)*n/100).copied().unwrap_or(0.);
    let (p50_us,p95_us)=(pct(50),pct(95));
    let t=Instant::now();world.relight_positions(positions);
    let full_ms=t.elapsed().as_secs_f64()*1000.;
    let (relit,blocks_after)=surface(&world,positions);
    let all_relit=mode.map(|_|{let mut all=Vec::new();for &p in positions{let c=world.chunk(p).unwrap();all.extend(c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b));}all});
    assert!(blocks==blocks_after,"relight alterou bloco");
    println!("SPRING_MULTI_LIGHT_REPLAY early={} natural_mask={} units={units:?} schedule={} ticks={ticks} surface={} full_ms={full_ms:.3} elapsed_ms={:.3}",early.len(),u8::from(natural_mask),schedule.len(),light.len(),started.elapsed().as_secs_f64()*1000.);
    Replay{light,blocks,relit,updates:trace,schedule,ticks,full_ms,all_light,all_relit,all_blocks,qa_metrics,p50_us,p95_us,light_cpu_ms,simulation_ms,meta,currents}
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


fn log_canonical(tag:&str,a:&Replay,b:&Replay){
    let diff=mismatch(a.all_light.as_ref().unwrap(),b.all_light.as_ref().unwrap()).len();
    let full_a=mismatch(a.all_light.as_ref().unwrap(),a.all_relit.as_ref().unwrap()).len();
    let full_b=mismatch(b.all_light.as_ref().unwrap(),b.all_relit.as_ref().unwrap()).len();
    println!("SPRING_CANONICAL_LIGHT_PAIR tag={tag} all_diff={diff} canonical_a={full_a} canonical_b={full_b} p50_1_us={:.3} p95_1_us={:.3} p50_32_us={:.3} p95_32_us={:.3} cpu_1_ms={:.3} cpu_32_ms={:.3} peak_1={} peak_32={} misses_1={} misses_32={} hits_1={} hits_32={} finals_1={} finals_32={} changed_1={} changed_32={} pending_peak_1={} pending_peak_32={} ticks={},{}",
        a.p50_us,a.p95_us,b.p50_us,b.p95_us,a.light_cpu_ms,b.light_cpu_ms,a.qa_metrics[0],b.qa_metrics[0],a.qa_metrics[1],b.qa_metrics[1],a.qa_metrics[2],b.qa_metrics[2],a.qa_metrics[3],b.qa_metrics[3],a.qa_metrics[4],b.qa_metrics[4],a.qa_metrics[5],b.qa_metrics[5],a.ticks,b.ticks);
}
fn canonical_pair_ok(a:&Replay,b:&Replay)->bool{
    assert!(a.updates==b.updates&&a.all_blocks==b.all_blocks);
    a.all_light==b.all_light&&a.all_light==a.all_relit&&b.all_light==b.all_relit
}
#[test]
#[ignore="scheduler canônico local, referência relight global exata, não ativa no App"]
fn multicohort_canonical_intrinsic_cache_light(){
    let initial=prepare_new_world(0).unwrap();let center=ChunkPos::from_world(initial.spawn().0,initial.spawn().2);
    let east=center.offset(5,0);let third=east.offset(5,0);
    let (mid,radius,_)=global_geometry(&[center,east,third]).unwrap();
    let positions:Vec<_>=(-radius..=radius).flat_map(|z|(-radius..=radius).map(move|x|mid.offset(x,z))).collect();
    let natural:HashMap<_,_>=positions.iter().map(|&p|(p,Arc::new(generate_chunk(0,p)))).collect();
    let baseline1=replay_mode(0,&positions,center,&natural,&[],false,Some(1),Some(0));
    let baseline32=replay_mode(0,&positions,center,&natural,&[],false,Some(32),Some(0));
    log_canonical("legacy",&baseline1,&baseline32);
    assert!(!canonical_pair_ok(&baseline1,&baseline32));
    let a=replay_mode(0,&positions,center,&natural,&[],false,Some(1),Some(1));
    let b=replay_mode(0,&positions,center,&natural,&[],false,Some(32),Some(1));
    log_canonical("natural",&a,&b);
    assert!(a.all_blocks==baseline1.all_blocks&&a.updates==baseline1.updates&&b.updates==baseline32.updates);
    let exact=canonical_pair_ok(&a,&b)&&a.all_light==baseline1.all_relit&&b.all_light==baseline32.all_relit;
    if !exact{println!("SPRING_CANONICAL_LIGHT_DIAGNOSTIC_OK exact=0 source_test=0 solver_unchanged=1 default_off=1");return;}
    drop(baseline1);drop(baseline32);drop(b);
    let mut provider=Provider::from_pilot(91,1,initial).unwrap();
    assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let plan=region_plan(0,third,tile_positions(third).map(|p|Arc::clone(&natural[&p])).collect()).unwrap().unwrap();
    let mut proposal=natural.clone();for (&p,c) in &provider.ready{proposal.insert(p,Arc::clone(c));}
    plan.apply(0,&mut proposal).unwrap();
    let mut early:Vec<_>=proposal.iter().filter_map(|(&p,c)|c.edited.then_some(p)).collect();early.sort_unstable();
    let c=replay_mode(0,&positions,center,&proposal,&early,false,Some(1),Some(1));
    let d=replay_mode(0,&positions,center,&proposal,&early,false,Some(32),Some(1));
    log_canonical("sources",&c,&d);
    assert!(c.updates==a.updates&&d.updates==a.updates&&c.blocks==a.blocks&&d.blocks==a.blocks);
    let mut footprint=HashMap::new();
    let per=(WORLD_HEIGHT*CHUNK_SIZE*CHUNK_SIZE)as usize;
    for (chunk_index,&pos) in positions.iter().enumerate(){
        for (i,(&before,&after)) in natural[&pos].blocks().iter().zip(proposal[&pos].blocks()).enumerate(){
            if before!=after{footprint.insert(chunk_index*per+i,(before.0,after.0));}
        }
    }
    let old=a.all_blocks.as_ref().unwrap();let changed=c.all_blocks.as_ref().unwrap();
    let mut writes=0;
    for (i,(&x,&y)) in old.iter().zip(changed).enumerate(){
        if let Some(&(expected_old,expected_new))=footprint.get(&i){
            assert_eq!((x,y),(expected_old,expected_new));writes+=1;
        }else{assert_eq!(x,y);}
    }
    assert_eq!(writes,footprint.len());
    let source_exact=canonical_pair_ok(&c,&d)&&a.light==c.light&&a.light==d.light;
    println!("SPRING_CANONICAL_LIGHT_DIAGNOSTIC_OK exact=1 source_exact={} writes={writes} early={} solver_unchanged=1 default_off=1",u8::from(source_exact),early.len());
}
#[test]
fn canonical_intrinsic_glowstone_removal_and_revision(){
    use crate::{block::{AIR,GLOWSTONE,SAND},falling_blocks::FallingRuntime};
    let (mut world,mut runtime,mut fluids)=(World::new(7),FallingRuntime::default(),FluidSystem::new());
    fluids.qa_enable_canonical_light();
    let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,0);
    world.insert_chunk(Chunk::new(a));world.insert_chunk(Chunk::new(b));
    let glow=IVec3::new(15,79,8);let neighbor=IVec3::new(14,79,8);let source=IVec3::new(16,84,8);let base=IVec3::new(16,78,8);
    world.set_block_quiet(glow,GLOWSTONE);world.set_block_quiet(source,SAND);world.set_block_quiet(base,STONE);
    world.relight_positions(&[a,b]);assert_eq!(world.get_light(neighbor).1,14);
    fluids.notify_external_voxel_light(&mut world,&[glow]);fluids.process_light_units_for_mesh(&mut world,Some(b),1);
    world.set_block_quiet(glow,AIR);fluids.notify_external_voxel_light(&mut world,&[glow]);runtime.notice(&world,source,true);
    for _ in 0..80{let step=runtime.advance(&mut world,0.05,|_|true);fluids.notify_external_voxel_light(&mut world,&step.changed);
        fluids.process_light_units_for_mesh(&mut world,Some(b),1);}
    assert_eq!(fluids.light_backlog(),0);assert_eq!(world.get_light(glow).1,0);assert_eq!(world.get_light(neighbor).1,0);
    assert_eq!(world.get_block(IVec3::new(16,79,8)),SAND);
    let sample=|w:&World|[a,b].iter().flat_map(|&p|{let c=w.chunk(p).unwrap();c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b)}).collect::<Vec<_>>();
    let before=sample(&world);world.relight_positions(&[a,b]);assert_eq!(before,sample(&world));
    println!("SPRING_CANONICAL_GLOW_OK neighbor=14>0 stale=0 final_exact=1");
}

/// Recertificação GLOBAL offline com candidato canônico. Mesmo contrato
/// do S6 (todos os miolos, frio, reabertura e ambas ordens) e também
/// referência canônica de luz TOTAL antes de qualquer relight diagnóstico.
/// Não admite em runtime se custo observado estoura orçamento.
#[test]
#[ignore="14 chegadas reais multicorte e frio/edição, scheduler canônico QA"]
fn multicohort_canonical_global_fourteen_arrivals(){canonical_global_fourteen_arrivals(1);}

#[test]
#[ignore="14 chegadas reais, no-sync headless, sem promover runtime"]
fn multicohort_canonical_global_nosync_fourteen_arrivals(){canonical_global_fourteen_arrivals(4);}

fn canonical_global_fourteen_arrivals(mode:u8){
    let identity=Identity{world:91,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let initial=prepare_new_world(0).unwrap();let center=ChunkPos::from_world(initial.spawn().0,initial.spawn().2);
    let east=center.offset(5,0);let third=east.offset(5,0);
    let mut provider=Provider::from_pilot(91,1,initial).unwrap();assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let started=Instant::now();
    let (mid,radius,cold)=global_geometry(&[center,east,third]).unwrap();
    let positions:Vec<_>=(-radius..=radius).flat_map(|z|(-radius..=radius).map(move|x|mid.offset(x,z))).collect();
    assert_eq!(positions.len(),361);
    let natural:HashMap<_,_>=positions.iter().map(|&p|(p,Arc::new(generate_chunk(0,p)))).collect();
    let plan=region_plan(0,third,tile_positions(third).map(|p|Arc::clone(&natural[&p])).collect()).unwrap().unwrap();
    let mut proposal=natural.clone();for (&p,c) in &provider.ready{proposal.insert(p,Arc::clone(c));}
    plan.apply(0,&mut proposal).unwrap();
    let mut early:Vec<_>=proposal.iter().filter_map(|(&p,c)|c.edited.then_some(p)).collect();early.sort_unstable();
    let mut footprint=HashMap::new();let mut point_set=HashSet::new();
    let per=(WORLD_HEIGHT*CHUNK_SIZE*CHUNK_SIZE)as usize;let n=CHUNK_SIZE as usize;
    for (index,&pos) in positions.iter().enumerate(){let (ox,oz)=pos.origin();
        for (i,(&a,&b)) in natural[&pos].blocks().iter().zip(proposal[&pos].blocks()).enumerate(){
            if a==b{continue;}assert!(is_water(b));let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
            footprint.insert(index*per+i,(p,a.0,b.0));
            for dy in -1..=1{for dz in -1..=1{for dx in -1..=1{point_set.insert(p+IVec3::new(dx,dy,dz));}}}
        }
    }
    let mut points:Vec<_>=point_set.into_iter().collect();points.sort_unstable_by_key(|p|(p.x,p.y,p.z));
    let touched:HashSet<_>=footprint.values().map(|(p,_,_)|*p).collect();
    let prep_ms=started.elapsed().as_secs_f64()*1000.;let mut simulation_ms=prep_ms;let mut checks=0;let mut peak=0;let mut max_p95:f64=0.;
    for prime in [center,east,third,cold]{
        for reopened in [false,true]{
            if prime==cold&&!reopened{continue;}
            for reverse in [false,true]{
                let units=if checks%2==0{1}else{32};
                let a=replay_order(0,&positions,prime,&natural,&[],false,Some(units),Some(mode),reopened,reverse,&points);
                let b=replay_order(0,&positions,prime,&proposal,&early,false,Some(units),Some(mode),reopened,reverse,&points);
                assert!(a.updates==b.updates,"histórico fluido divergente");
                assert!(b.updates.iter().flat_map(|(_,v)|v).all(|&(x,y,z,_)|!touched.contains(&IVec3::new(x,y,z))),"footprint moveu");
                assert!(a.meta==b.meta,"metadados rio/aquífero divergentes");
                assert!(a.light==b.light&&a.blocks==b.blocks,"superfície divergente");
                assert!(a.all_light==a.all_relit&&b.all_light==b.all_relit,"não canônico");
                for (i,(&x,&y)) in a.all_blocks.as_ref().unwrap().iter().zip(b.all_blocks.as_ref().unwrap()).enumerate(){
                    if let Some(&(_,old,new))=footprint.get(&i){assert_eq!((old,new),(x,y));}else{assert_eq!(x,y);}
                }
                for (&(p,id,flow),&(other,_,other_flow)) in a.currents.iter().zip(&b.currents){
                    assert_eq!(p,other);if !touched.contains(&p)&&is_water(id){assert_eq!(flow,other_flow);}
                }
                checks+=1;simulation_ms+=a.simulation_ms+b.simulation_ms;
                peak=peak.max(a.qa_metrics[0]).max(b.qa_metrics[0]);max_p95=max_p95.max(a.p95_us).max(b.p95_us);
                println!("SPRING_CANONICAL_GLOBAL_CHECK n={checks} prime={prime:?} reopened={reopened} reverse={reverse} units={units} writes={} ticks={},{} all_light_canonical=1",footprint.len(),a.ticks,b.ticks);
            }
        }
    }
    assert_eq!(checks,14);
    // O orçamento de admissão é conservador: se a própria simulação sem
    // comparação/cópia já excede o teto, runtime permanece Veto.
    let offline_ms=started.elapsed().as_secs_f64()*1000.;
    let budget_ok=offline_ms<=ADMISSION_BUDGET.as_secs_f64()*1000.;
    let mut ready=provider.ready.clone();
    ready.extend(tile_positions(third).map(|p|(p,Arc::clone(&proposal[&p]))));
    assert_eq!(ready.len(),75);
    let (mut lane,_)=SpringLane::new(Snapshot::qa_certified(identity,0,ready,HashSet::new()),1).unwrap();
    let poll=|lane:&mut SpringLane,p:ChunkPos|{
        assert!(lane.submit(0,p));let start=Instant::now();
        loop{if let Some(Event::Ready(c))=lane.poll(){break c;}assert!(start.elapsed()<Duration::from_secs(5));std::thread::sleep(Duration::from_millis(1));}
    };
    let mut world=World::new(0);
    assert!(world.insert_generated_chunk(poll(&mut lane,center)));
    let (x,z)=center.origin();let edit=IVec3::new(x+8,210,z+8);world.set_block_quiet(edit,crate::block::GLOWSTONE);
    assert!(!world.insert_generated_chunk(poll(&mut lane,center)));assert_eq!(world.get_block(edit),crate::block::GLOWSTONE);
    let cold_chunk=poll(&mut lane,third);let expected=cold_chunk.clone();
    assert!(world.insert_generated_chunk(cold_chunk));assert!(world.remove_chunk(third).is_some());
    assert!(exact(&expected,&poll(&mut lane,third)));
    // Se caro, a única decisão autorizada à sessão continua sem terceiro.
    if !budget_ok{
        let veto=tile_positions(third).collect();
        let (mut runtime,_)=SpringLane::new(Snapshot::qa_certified(identity,0,provider.ready.clone(),veto),1).unwrap();
        assert!(runtime.submit(0,third));let waited=Instant::now();
        loop{if let Some(event)=runtime.poll(){assert!(matches!(event,Event::Veto(p)if p==third));break;}assert!(waited.elapsed()<Duration::from_secs(5));}
    }
    println!("SPRING_CANONICAL_GLOBAL_OK checks=14 writes={} offline_ready=3 cold_exact=1 edit_wins=1 full_light=1 solver_unchanged=1 budget_ok={} simulation_ms={simulation_ms:.3} offline_ms={offline_ms:.3} budget_ms=25000 peak_cache_bytes={peak} max_p95_us={max_p95:.3} runtime_admitted=0 mode={mode}",footprint.len(),u8::from(budget_ok));
}


#[test]
#[ignore="QA remoção exclusivamente headless de relight síncrono duplicado, 10 pares"]
fn multicohort_canonical_defer_sync_ab(){
    let initial=prepare_new_world(0).unwrap();let center=ChunkPos::from_world(initial.spawn().0,initial.spawn().2);
    let east=center.offset(5,0);let third=east.offset(5,0);
    let mut provider=Provider::from_pilot(91,1,initial).unwrap();assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let (mid,radius,cold)=global_geometry(&[center,east,third]).unwrap();
    let positions:Vec<_>=(-radius..=radius).flat_map(|z|(-radius..=radius).map(move|x|mid.offset(x,z))).collect();
    let natural:HashMap<_,_>=positions.iter().map(|&p|(p,Arc::new(generate_chunk(0,p)))).collect();
    let plan=region_plan(0,third,tile_positions(third).map(|p|Arc::clone(&natural[&p])).collect()).unwrap().unwrap();
    let mut proposal=natural.clone();for (&p,c) in &provider.ready{proposal.insert(p,Arc::clone(c));}
    plan.apply(0,&mut proposal).unwrap();
    let mut early:Vec<_>=proposal.iter().filter_map(|(&p,c)|c.edited.then_some(p)).collect();early.sort_unstable();
    let mut base=Vec::new();let mut defer=Vec::new();let mut base_p95=Vec::new();let mut defer_p95=Vec::new();
    let mut misses=(0,0);let mut peak=0;let mut tail=0;
    for run in 0..10{
        let prime=[center,east,third,cold][run%4];let reverse=run%2==1;
        let (cache,edits)=if run%2==0{(&natural,&[][..])}else{(&proposal,early.as_slice())};
        let a=replay_order(0,&positions,prime,cache,edits,false,Some(1),Some(1),true,reverse,&[]);
        let b=replay_order(0,&positions,prime,cache,edits,false,Some(1),Some(4),true,reverse,&[]);
        assert!(a.updates==b.updates&&a.all_blocks==b.all_blocks&&a.meta==b.meta);
        assert!(a.all_light==a.all_relit&&b.all_light==b.all_relit&&a.all_light==b.all_light);
        base.push(a.simulation_ms);defer.push(b.simulation_ms);base_p95.push(a.p95_us);defer_p95.push(b.p95_us);
        misses.0+=a.qa_metrics[1];misses.1+=b.qa_metrics[1];peak=peak.max(b.qa_metrics[0]);
        tail=tail.max(b.ticks.saturating_sub(a.ticks));
        println!("SPRING_DEFER_SYNC_PAIR n={} base_cpu_ms={:.3} defer_cpu_ms={:.3} base_sim_ms={:.3} defer_sim_ms={:.3} misses={},{} p95_us={:.3},{:.3} exact=1",run+1,a.light_cpu_ms,b.light_cpu_ms,a.simulation_ms,b.simulation_ms,a.qa_metrics[1],b.qa_metrics[1],a.p95_us,b.p95_us);
    }
    for values in [&mut base,&mut defer,&mut base_p95,&mut defer_p95]{values.sort_by(f64::total_cmp);}
    let (a,b)=(base[4],defer[4]);let (p95_a,p95_b)=(base_p95[4],defer_p95[4]);
    let accept=b<=a*0.85&&p95_b<=p95_a*1.10&&peak<=9*1024*1024&&tail<=60;
    println!("SPRING_DEFER_SYNC_DIAGNOSTIC_OK pairs=10 exact=1 median_sim_ms={a:.3},{b:.3} median_p95_us={p95_a:.3},{p95_b:.3} misses={},{} peak_bytes={peak} tail={tail} accept={} headless_only=1",misses.0,misses.1,u8::from(accept));
}
