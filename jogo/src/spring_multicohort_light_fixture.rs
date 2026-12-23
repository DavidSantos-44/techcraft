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
    qa_metrics:[usize;4],
    p50_us:f64,p95_us:f64,light_cpu_ms:f64,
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
    if let Some(mode)=mode{fluid.qa_set_light_mode(mode);}
    let initial:Vec<_>=tile_positions(prime).collect();
    for &pos in &initial{if !world.contains_chunk(pos){world.insert_chunk(cache[&pos].as_ref().clone());}}
    for &pos in &initial{fluid.notify_primed_chunk_border(&world,pos);fluid.notify_reopened_chunk_interior(&world,pos);}
    let mut late:Vec<_>=positions.iter().copied().filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p|(p.chebyshev(prime),p.dist2(prime),p.x,p.z));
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
    let (light,blocks)=surface(&world,positions);
    let all_light=mode.map(|_|{
        let mut all=Vec::new();for &pos in positions{let c=world.chunk(pos).unwrap();
            all.extend(c.sky_light().iter().zip(c.block_light()).map(|(&s,&b)|(s<<4)|b));}
        all
    });
    let qa_metrics=fluid.qa_light_metrics();let light_cpu_ms=samples.iter().sum::<f64>()/1000.;
    samples.sort_by(f64::total_cmp);
    let pct=|n:usize|samples.get(samples.len().saturating_sub(1)*n/100).copied().unwrap_or(0.);
    let (p50_us,p95_us)=(pct(50),pct(95));
    let t=Instant::now();world.relight_positions(positions);
    let full_ms=t.elapsed().as_secs_f64()*1000.;
    let (relit,blocks_after)=surface(&world,positions);
    assert!(blocks==blocks_after,"relight alterou bloco");
    println!("SPRING_MULTI_LIGHT_REPLAY early={} natural_mask={} units={units:?} schedule={} ticks={ticks} surface={} full_ms={full_ms:.3} elapsed_ms={:.3}",early.len(),u8::from(natural_mask),schedule.len(),light.len(),started.elapsed().as_secs_f64()*1000.);
    Replay{light,blocks,relit,updates:trace,schedule,ticks,full_ms,all_light,qa_metrics,p50_us,p95_us,light_cpu_ms}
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

// Candidato test-only: 1 estágio atômico de phase2, 2 também revoga
// rascunhos que leram um bloco cujo fluido mudou a classe luminosa.
#[test]
#[ignore="relight candidato com agendas 1/32, água e blocos intactos"]
fn multicohort_light_atomic_invalidation_candidate(){
    let seed=0;let center=ChunkPos::new(10,2);let mid=center.offset(5,0);let radius=9;
    let positions:Vec<_>=(-radius..=radius).flat_map(|z|(-radius..=radius).map(move|x|mid.offset(x,z))).collect();
    let natural:HashMap<_,_>=positions.iter().map(|&p|(p,Arc::new(generate_chunk(seed,p)))).collect();
    let mut accepted=None;
    let legacy1=replay_mode(seed,&positions,center,&natural,&[],false,Some(1),Some(0));
    let legacy32=replay_mode(seed,&positions,center,&natural,&[],false,Some(32),Some(0));
    assert!(legacy1.blocks==legacy32.blocks&&legacy1.updates==legacy32.updates);
    let baseline_diff=mismatch(legacy1.all_light.as_ref().unwrap(),legacy32.all_light.as_ref().unwrap()).len();
    let baseline_surface=mismatch(&legacy1.light,&legacy32.light).len();
    assert!(baseline_diff>0&&baseline_surface>0,"controle conhecido deve diferir");
    println!("SPRING_LIGHT_CANDIDATE_BASE all_diff={baseline_diff} surface_diff={baseline_surface} p50_1_us={:.3} p95_1_us={:.3} p50_32_us={:.3} p95_32_us={:.3} cpu_1_ms={:.3} cpu_32_ms={:.3} peak_1={} peak_32={} invalid_1={} invalid_32={}",
        legacy1.p50_us,legacy1.p95_us,legacy32.p50_us,legacy32.p95_us,legacy1.light_cpu_ms,legacy32.light_cpu_ms,legacy1.qa_metrics[0],legacy32.qa_metrics[0],legacy1.qa_metrics[1],legacy32.qa_metrics[1]);
    for mode in [1,2]{
        let a=replay_mode(seed,&positions,center,&natural,&[],false,Some(1),Some(mode));
        let b=replay_mode(seed,&positions,center,&natural,&[],false,Some(32),Some(mode));
        assert!(a.updates==b.updates&&a.updates==legacy1.updates&&a.blocks==b.blocks&&a.blocks==legacy1.blocks);
        let diff=mismatch(a.all_light.as_ref().unwrap(),b.all_light.as_ref().unwrap()).len();
        let surface_diff=mismatch(&a.light,&b.light).len();
        let canonical_a=mismatch(&a.light,&legacy1.relit).len();let canonical_b=mismatch(&b.light,&legacy1.relit).len();
        println!("SPRING_LIGHT_CANDIDATE_RESULT mode={mode} all_diff={diff} surface_diff={surface_diff} canonical_a={canonical_a} canonical_b={canonical_b} p50_1_us={:.3} p95_1_us={:.3} p50_32_us={:.3} p95_32_us={:.3} cpu_1_ms={:.3} cpu_32_ms={:.3} peak_1={} peak_32={} invalid_1={} invalid_32={} publish_1={} publish_32={} ticks={},{}",
            a.p50_us,a.p95_us,b.p50_us,b.p95_us,a.light_cpu_ms,b.light_cpu_ms,a.qa_metrics[0],b.qa_metrics[0],a.qa_metrics[1],b.qa_metrics[1],a.qa_metrics[3],b.qa_metrics[3],a.ticks,b.ticks);
        if diff==0&&canonical_a==0&&canonical_b==0&&accepted.is_none(){accepted=Some(mode);}
    }
    println!("SPRING_LIGHT_CANDIDATE_DIAGNOSTIC_OK accepted={} baseline_diff={baseline_diff} solver_unchanged=1 default_off=1",accepted.unwrap_or(0));
}
#[test]
fn light_atomic_invalidation_glowstone_and_water_clock(){
    use crate::{block::{AIR,GLOWSTONE,SAND},falling_blocks::FallingRuntime};
    for mode in [0,1,2]{
        let (mut world,mut runtime,mut fluids)=(World::new(7),FallingRuntime::default(),FluidSystem::new());
        fluids.qa_set_light_mode(mode);
        let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,0);
        world.insert_chunk(Chunk::new(a));world.insert_chunk(Chunk::new(b));
        let glow=IVec3::new(15,79,8);let source=IVec3::new(16,84,8);let base=IVec3::new(16,78,8);
        world.set_block_quiet(glow,GLOWSTONE);world.set_block_quiet(source,SAND);world.set_block_quiet(base,STONE);
        world.relight_positions(&[a,b]);assert_eq!(world.get_light(glow).1,15);
        assert_eq!(world.get_light(IVec3::new(16,79,7)).1,13);
        fluids.notify_external_voxel_light(&mut world,&[glow]);fluids.process_light_units_for_mesh(&mut world,Some(b),1);
        world.set_block_quiet(glow,AIR);fluids.notify_external_voxel_light(&mut world,&[glow]);runtime.notice(&world,source,true);
        for _ in 0..80{let step=runtime.advance(&mut world,0.05,|_|true);
            fluids.notify_external_voxel_light(&mut world,&step.changed);fluids.process_light_units_for_mesh(&mut world,Some(b),1);}
        assert_eq!(fluids.light_backlog(),0);assert_eq!(world.get_block(IVec3::new(16,79,8)),SAND);assert_eq!(world.get_light(glow).1,0);
        let sample=|w:&World|(14..=17).flat_map(|x|(77..86).map(move|y|w.get_light(IVec3::new(x,y,8)))).collect::<Vec<_>>();
        let before=sample(&world);world.relight_positions(&[a,b]);assert_eq!(sample(&world),before);
    }
    println!("SPRING_LIGHT_CANDIDATE_GLOW_OK modes=3 removed=1 no_resurrection=1 final_exact=1");
}
