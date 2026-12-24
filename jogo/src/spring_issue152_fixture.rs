//! Diagnóstico opt-in do relight de seed7. Nenhum caminho de jogo utiliza
//! esses budgets artificiais. Veto original não é alterado por diagnóstico.
use super::*;
use crate::spring_terrain_cache::{PureTerrainProfile,RegionalTerrainCache};
use std::time::Instant;

struct Reference {
    original:HashMap<ChunkPos,Arc<Chunk>>,
    prepared:HashMap<ChunkPos,Arc<Chunk>>,
    archived_natural:HashMap<ChunkPos,Arc<Chunk>>,
    footprint:HashMap<IVec3,BlockId>,center:ChunkPos,edited:usize,
}
fn reference()->Reference {
    let seed=7;let tiles=[Tile{x:2,z:0},Tile{x:3,z:0}];let center=tiles[0].owner().offset(2,0);
    let mut cache=RegionalTerrainCache::new(PureTerrainProfile::new(seed),169);
    let mut original=HashMap::new();let mut plans=Vec::new();
    for tile in tiles {
        let base=cache.square(tile.owner(),2);
        for c in &base {assert!(original.insert(c.pos,Arc::clone(c)).is_none());}
        if let Some(p)=tile_plan(seed,tile,base).unwrap(){plans.push(p);}
    }
    assert_eq!(plans.len(),1);assert_eq!(plans[0].tile,tiles[0]);
    let writes=&plans[0].spring.proof.writes;assert_eq!(writes.len(),21);
    let sources:Vec<_>=plans[0].spring.proof.sites.iter().map(|m|m.origin).collect();
    assert_eq!(sources.len(),2);assert!(sources.contains(&IVec3::new(184,30,59))&&sources.contains(&IVec3::new(217,29,61)));
    let footprint=writes.iter().map(|&(x,y,z,_,id)|(IVec3::new(x,y,z),id)).collect();
    for tile in tiles {for c in cache.square(tile.owner(),3){original.entry(c.pos).or_insert(c);}}
    let mut prepared=stage_surrounded_regions(seed,&original,&[&plans[0]]).unwrap();
    for c in cache.square(center,6){if let Some(p)=original.get(&c.pos){assert!(Arc::ptr_eq(p,&c));}else{prepared.insert(c.pos,Arc::clone(&c));original.insert(c.pos,c);}}
    assert_eq!(original.len(),169);assert_eq!(prepared.len(),169);
    // Controle negativo: mesmos IDs, marcas e luz original, só setar
    // edited nos chunks que seriam persistidos pela proposta, para o
    // codec deixá-los residentes frios antes da chegada. Nenhuma nascente.
    let mut archived_natural=original.clone();let mut edited=0;
    for c in prepared.values().filter(|c|c.edited) {
        let mut base=original[&c.pos].as_ref().clone();
        assert!(!base.edited);base.edited=true;edited+=1;
        archived_natural.insert(c.pos,Arc::new(base));
    }
    assert!(edited>0);
    for (pos,c) in &original {
        let b=&archived_natural[pos];assert_eq!(c.blocks(),b.blocks());
        assert_eq!(c.river_columns(),b.river_columns());assert_eq!(c.aquifer_perimeter(),b.aquifer_perimeter());
        assert_eq!(c.sky_light(),b.sky_light());assert_eq!(c.block_light(),b.block_light());
    }
    println!("SPRING_RELIGHT_REFERENCE seed=7 writes=21 sources=2 edited={edited} chunks=169");
    Reference{original,prepared,archived_natural,footprint,center,edited}
}
#[derive(Clone,Copy,Debug)]
enum Case {Spring,ArchivedNatural,IdenticalArchived}
fn schedules()->[RelightProbeSchedule;7] {
    [RelightProbeSchedule::Wall,
        RelightProbeSchedule::Units{left:1,right:1},RelightProbeSchedule::Units{left:2,right:2},
        RelightProbeSchedule::Units{left:4,right:4},RelightProbeSchedule::Units{left:8,right:8},
        RelightProbeSchedule::Units{left:1,right:4},RelightProbeSchedule::Units{left:4,right:1}]
}
fn label(schedule:RelightProbeSchedule)->String {
    match schedule {RelightProbeSchedule::Wall=>"wall".into(),RelightProbeSchedule::Units{left,right}=>format!("{left}x{right}")}
}
fn one(r:&Reference,case:Case,reopened:bool,cold:bool,reverse:bool,schedule:RelightProbeSchedule,repetition:usize,canonical:bool,no_border:bool,predictive:bool)->(Result<(),ArrivalFailure>,RelightProbeMetrics) {
    let empty=HashMap::new();
    let (a,b,footprint,archive_control)=match case {
        Case::Spring=>(&r.original,&r.prepared,&r.footprint,false),
        Case::ArchivedNatural=>(&r.original,&r.archived_natural,&empty,false),
        Case::IdenticalArchived=>(&r.archived_natural,&r.archived_natural,&empty,true),
    };
    let prime=if cold {r.center.offset(0,4)}else{r.center};
    let mut metrics=RelightProbeMetrics::default();let start=Instant::now();
    let outcome=compare_real_arrivals_probe(7,r.center,6,prime,a,b,footprint,reopened,reverse,
        RelightProbeConfig{schedule,archive_control,capture:true,canonical_on_difference:true,canonical,no_border,predictive},&mut metrics);
    let ms=start.elapsed().as_secs_f64()*1000.;
    println!("SPRING_RELIGHT_CASE canonical={canonical} case={case:?} reopen={reopened} cold={cold} reverse={reverse} budget={} rep={repetition} outcome={outcome:?} ticks={} backlog_diff={} net_diff={} peak={}/{} final={}/{} net_drain={}/{} surface_cells={} sky={} block={} witness={:?} canonical_cells={:?} ms={ms:.3}",
        label(schedule),metrics.ticks,metrics.backlog_diff_ticks,metrics.net_drain_diff_ticks,metrics.left_peak,metrics.right_peak,metrics.left_final,metrics.right_final,metrics.left_net_drain,metrics.right_net_drain,metrics.surface_cells,metrics.surface_sky,metrics.surface_block,metrics.witness,metrics.canonical_cells);
    (outcome,metrics)
}
fn matrix(canonical:bool,no_border:bool,predictive:bool)->(usize,usize,usize,usize) {
    let r=reference();let mut total=0;let mut ok=0;let mut light=0;let mut other=0;let mut no_spring_light=0;let mut identical_light=0;
    let mut canonical_equal=0;let mut canonical_diff=0;
    let mut witness_outside=0;let mut total_cpu=0.;let mut total_units=0;let mut full_exact=0;

    let mut classify=|case:Case,outcome:Result<(),ArrivalFailure>,m:RelightProbeMetrics| {
        total+=1;total_cpu+=m.cpu_ms;total_units+=m.units;
        assert_eq!((m.left_final,m.right_final),(0,0),"backlog não zerou");
        if m.full_exact{full_exact+=1;}
        match outcome {
            Ok(())=>{ok+=1;assert_eq!(m.surface_cells,0);}
            Err(ArrivalFailure::SurfaceLight{at})=>{
                light+=1;assert!(m.surface_cells>0);assert!(m.witness.is_some());
                if !matches!(case,Case::Spring){no_spring_light+=1;}
                if matches!(case,Case::IdenticalArchived){identical_light+=1;}
                if !r.footprint.contains_key(&at){witness_outside+=1;}
                match m.canonical_cells {Some(0)=>canonical_equal+=1,Some(_)=>canonical_diff+=1,None=>panic!("diagnóstico de relight canônico ausente")}
            }
            Err(_)=>other+=1,
        }
    };
    // A referência falhou em cold reverse Windows e fresh reverse Linux.
    // Ambos os recortes e as duas ordens frias são cobertos pela matriz.
    for case in [Case::Spring,Case::ArchivedNatural,Case::IdenticalArchived] {
        for schedule in schedules() {
            for reverse in [false,true] {
                let (result,m)=one(&r,case,true,true,reverse,schedule,0,canonical,no_border,predictive);classify(case,result,m);
            }
            if matches!(case,Case::Spring) {
                let (result,m)=one(&r,case,false,false,true,schedule,0,canonical,no_border,predictive);classify(case,result,m);
            }
        }
        // Três observações de orçamento real cold reverse por cenário,
        // sem rerodar até passar e sem escolher o resultado favorável.
        for rep in 1..=2 {let (result,m)=one(&r,case,true,true,true,RelightProbeSchedule::Wall,rep,canonical,no_border,predictive);classify(case,result,m);}
    }
    assert_eq!(total,55);assert_eq!(ok+light+other,total);assert_eq!(canonical_equal+canonical_diff,light);
    println!("SPRING_RELIGHT_MATRIX_OK canonical={canonical} cases={total} ok={ok} light={light} other={other} no_spring_light={no_spring_light} identical_light={identical_light} outside={witness_outside} canonical_equal={canonical_equal} canonical_diff={canonical_diff} edited={} final=0/0 cpu_ms={total_cpu:.3} units={total_units} full_exact={full_exact}",r.edited);
    (ok,light,other,full_exact)
}

#[test]
#[ignore="issue152 RED e GREEN, mesmas 55 entradas, sem alterar orçamento"]
fn seed7_issue152_legacy_and_canonical_matrix(){
    let red=matrix(false,false,false);let green=matrix(true,false,false);
    println!("SPRING_ISSUE152_CHECK legacy={red:?} canonical={green:?}");
    assert!(red.1>0&&red.2==0,"RED original não reproduzido na base atual");
    assert_eq!(green,(55,0,0,55),"matriz canônica não fechou");
}


#[derive(Clone,Copy,Debug,Default)]
enum RelightProbeSchedule {#[default] Wall, Units{left:usize,right:usize}}
#[derive(Clone,Copy,Debug,Default)]
struct RelightProbeConfig {schedule:RelightProbeSchedule,archive_control:bool,capture:bool,canonical_on_difference:bool,canonical:bool,no_border:bool,predictive:bool}
#[derive(Clone,Copy,Debug)]
struct RelightSurfaceWitness {at:IVec3,left:(u8,u8),right:(u8,u8),left_id:BlockId,right_id:BlockId}
#[derive(Debug,Default)]
struct RelightProbeMetrics {
    ticks:usize,backlog_diff_ticks:usize,net_drain_diff_ticks:usize,left_peak:usize,right_peak:usize,
    left_final:usize,right_final:usize,left_net_drain:i64,right_net_drain:i64,
    surface_cells:usize,surface_sky:usize,surface_block:usize,witness:Option<RelightSurfaceWitness>,
    canonical_cells:Option<usize>,
    cpu_ms:f64,units:usize,full_exact:bool,
}
fn surface_probe(a:&World,b:&World,positions:&[ChunkPos])->(usize,usize,usize,Option<RelightSurfaceWitness>) {
    let mut cells=0;let mut sky=0;let mut block=0;let mut first=None;
    for &pos in positions {
        let (Some(ca),Some(cb))=(a.chunk(pos),b.chunk(pos)) else{continue;};
        let (ox,oz)=pos.origin();
        for y in 112..WORLD_HEIGHT {for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
            let l=ca.light(x,y,z);let r=cb.light(x,y,z);
            if l!=r {cells+=1;sky+=usize::from(l.0!=r.0);block+=usize::from(l.1!=r.1);
                if first.is_none(){first=Some(RelightSurfaceWitness{at:IVec3::new(ox+x,y,oz+z),left:l,right:r,left_id:ca.get(x,y,z),right_id:cb.get(x,y,z)});}
            }
        }}}
    }
    (cells,sky,block,first)
}
fn compare_real_arrivals_probe(
    seed:u64, origin:ChunkPos, radius:i32, prime:ChunkPos,
    original:&HashMap<ChunkPos, Arc<Chunk>>,
    prepared:&HashMap<ChunkPos, Arc<Chunk>>,
    footprint:&HashMap<IVec3,BlockId>, reopened:bool, reverse:bool,
    config:RelightProbeConfig, metrics:&mut RelightProbeMetrics,
)->Result<(),ArrivalFailure> {
    let initial:Vec<_>=(-2..=2).flat_map(|dz|(-2..=2).map(move |dx|prime.offset(dx,dz))).collect();
    if let Some(&pos)=initial.iter().find(|p|!original.contains_key(p) || !prepared.contains_key(p)) {
        return Err(ArrivalFailure::MissingChunk(pos));
    }
    let mut late:Vec<_>=(-radius..=radius).flat_map(|dz|(-radius..=radius)
        .map(move |dx|origin.offset(dx,dz))).filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p| (p.chebyshev(prime),p.dist2(prime),p.x,p.z));
    if reverse {late.reverse();}
    // Reabrir pelo codec real conserva a máscara de derivados e a
    // proveniência dos aquíferos. Não usamos Chunk::from_blocks como
    // substituto do save aqui.
    let make = |chunks:&HashMap<ChunkPos, Arc<Chunk>>, candidate:bool| {
        let mut w=World::new(seed);
        let mut fluid=FluidSystem::new();
        if config.predictive{assert!(config.canonical&&config.no_border);fluid.qa_enable_canonical_light_predictive_no_border();}
        else if config.no_border{assert!(config.canonical);fluid.qa_enable_canonical_light_no_border();}
        else if config.canonical{fluid.qa_enable_canonical_light();}
        if reopened {
            if candidate || config.archive_control {
                let edited:Vec<_>=chunks.values().filter(|c|c.edited).map(|c|c.as_ref().clone()).collect();
                if edited.is_empty() {return None;}
                w=World::spring_probe_from_chunks(seed,edited);
                w=world_from_bytes(&world_to_bytes(&w)).ok()?;
            } else {
                w=world_from_bytes(&world_to_bytes(&w)).ok()?;
            }
            for &pos in &initial {
                if !w.contains_chunk(pos) {w.insert_chunk(chunks[&pos].as_ref().clone());}
            }
            for &pos in &initial {
                fluid.notify_primed_chunk_border(&w,pos);
                fluid.notify_reopened_chunk_interior(&w,pos);
            }
        } else {
            for &pos in &initial {w.insert_chunk(chunks[&pos].as_ref().clone());}
            if config.canonical{for &pos in &initial{fluid.qa_arrival_light(&w,pos);}}
        }
        Some((w,fluid))
    };
    let (mut a,mut fa)=make(original,false).ok_or(ArrivalFailure::SaveCodec)?;
    let (mut b,mut fb)=make(prepared,true).ok_or(ArrivalFailure::SaveCodec)?;
    let arrive=|world:&mut World,fluid:&mut FluidSystem,cache:&HashMap<ChunkPos,Arc<Chunk>>,pos:ChunkPos|{
        if world.insert_generated_chunk(cache[&pos].as_ref().clone()) {
            fluid.notify_chunk_border(world,pos);
        } else if fluid.notify_reopened_chunk_interior(world,pos) {
            fluid.notify_primed_chunk_border(world,pos);
        }
    };
    let updates=|points:Vec<IVec3>,w:&World| {
        let mut v:Vec<_>=points.into_iter().map(|p|(p.x,p.y,p.z,w.get_block(p).0)).collect();
        v.sort_unstable(); v.dedup(); v
    };
    let mut settled=false;
    let mut count=0;
    // O limite da prova original (1.200 ticks) começa depois da
    // última chegada. No recorte frio, 144 regiões entram em ~720
    // ticks; usar 1.200 totais encurtava a janela de estabilização
    // para <500, tanto no terreno original quanto no candidato.
    let horizon=late.len()*5+STEPS;
    for tick in 0..horizon {
        if tick%5==0 {
            if let Some(&pos)=late.get(tick/5) {
                arrive(&mut a,&mut fa,original,pos);
                arrive(&mut b,&mut fb,prepared,pos);
            }
        }
        let left=fa.tick(&mut a,0.05);
        let right=fb.tick(&mut b,0.05);
        // O histórico de cada bloco por tick precisa ser igual, não
        // basta a contagem de água. Não é permitido reativar a nascente.
        if let Some(&at)=right.iter().find(|p|footprint.contains_key(p)) {
            return Err(ArrivalFailure::FootprintMoved {tick,at});
        }
        let expected=updates(left,&a);let actual=updates(right,&b);
        if expected!=actual {
            let first=expected.iter().zip(&actual).find(|(a,b)|a!=b).map(|(a,b)|*a.min(b))
                .or_else(||expected.get(actual.len()).or_else(||actual.get(expected.len())).copied());
            return Err(ArrivalFailure::History {tick,baseline:expected.len(),candidate:actual.len(),first});
        }
        let prior=if config.capture{(fa.light_backlog(),fb.light_backlog())}else{(0,0)};
        let light_start=Instant::now();
        match config.schedule {
            RelightProbeSchedule::Wall=>{fa.process_light(&mut a,Some(prime));fb.process_light(&mut b,Some(prime));}
            RelightProbeSchedule::Units{left,right}=>{fa.process_light_units_for_mesh(&mut a,Some(prime),left);fb.process_light_units_for_mesh(&mut b,Some(prime),right);}
        }
        metrics.cpu_ms+=light_start.elapsed().as_secs_f64()*1000.;
        metrics.units=fa.qa_relight_units()+fb.qa_relight_units();
        count+=1;
        if config.capture {
            let post=(fa.light_backlog(),fb.light_backlog());
            metrics.ticks=count;metrics.left_peak=metrics.left_peak.max(prior.0).max(post.0);metrics.right_peak=metrics.right_peak.max(prior.1).max(post.1);
            metrics.left_final=post.0;metrics.right_final=post.1;
            metrics.backlog_diff_ticks+=usize::from(post.0!=post.1);
            // Drenagem líquida da fila, não contador de unidades executadas:
            // invalidação de revisão pode devolver unidades ao backlog.
            let net=(prior.0 as i64-post.0 as i64,prior.1 as i64-post.1 as i64);
            metrics.left_net_drain+=net.0;metrics.right_net_drain+=net.1;
            metrics.net_drain_diff_ticks+=usize::from(net.0!=net.1);
        }
        if tick>=late.len()*5 && fa.spring_probe_quiescent() && fb.spring_probe_quiescent()
            && fa.light_backlog()==0 && fb.light_backlog()==0 {
            settled=true; break;
        }
    }
    if !settled || count==0 {
        return Err(ArrivalFailure::Pending {
            ticks:count,late_chunks:late.len(),baseline_fluid:fa.pending(),candidate_fluid:fb.pending(),
            baseline_light:fa.light_backlog(),candidate_light:fb.light_backlog(),
            baseline_quiescent:fa.spring_probe_quiescent(),candidate_quiescent:fb.spring_probe_quiescent(),
        });
    }
    if config.capture {
        let mut positions:Vec<_>=original.keys().copied().collect();positions.sort_unstable();
        let (cells,sky,block,witness)=surface_probe(&a,&b,&positions);
        metrics.surface_cells=cells;metrics.surface_sky=sky;metrics.surface_block=block;metrics.witness=witness;
        // Diagnóstico apenas: cópias separadas. Nunca muda a/b que serão
        // julgados pelo veto original, mesmo que a recomputação os iguale.
        if cells>0 && config.canonical_on_difference {
            let mut left=World::spring_probe_from_chunks(seed,a.chunks().cloned().collect());
            let mut right=World::spring_probe_from_chunks(seed,b.chunks().cloned().collect());
            left.relight_positions(&positions);right.relight_positions(&positions);
            metrics.canonical_cells=Some(surface_probe(&left,&right,&positions).0);
        }
    }
    for &pos in original.keys() {
        let ca=a.chunk(pos).ok_or(ArrivalFailure::MissingChunk(pos))?;
        let cb=b.chunk(pos).ok_or(ArrivalFailure::MissingChunk(pos))?;
        let (ox,oz)=pos.origin();
        // As correntes de rios naturais e a proveniência das bordas
        // não são IDs de blocos: precisam sobreviver inclusive ao codec.
        if ca.river_columns().unwrap_or(&[0;256])!=cb.river_columns().unwrap_or(&[0;256])
            || ca.aquifer_perimeter().unwrap_or(&[0;60])!=cb.aquifer_perimeter().unwrap_or(&[0;60]) {
            return Err(ArrivalFailure::WaterMetadata {chunk:pos});
        }
        // A nascente está abaixo do Y interno 60. Preserva inclusive
        // a luz que chega à água de superfície e ao relevo (SEA_LEVEL=127).
        for y in 112..WORLD_HEIGHT { for z in 0..CHUNK_SIZE { for x in 0..CHUNK_SIZE {
            if ca.light(x,y,z)!=cb.light(x,y,z) {return Err(ArrivalFailure::SurfaceLight {at:IVec3::new(ox+x,y,oz+z)});}
        }}}
        for (i,(&x,&y)) in ca.blocks().iter().zip(cb.blocks()).enumerate() {
            let n=CHUNK_SIZE as usize;
            let p=IVec3::new(ox+(i%n) as i32,(i/(n*n)) as i32,oz+(i/n%n) as i32);
            if let Some(&expected)=footprint.get(&p) {
                if y!=expected || x!=original[&pos].get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE)) {return Err(ArrivalFailure::FinalBlock {at:p});}
            } else if x!=y {
                return Err(ArrivalFailure::FinalBlock {at:p});
            }
        }
    }
    // O vetor de fluxo lê vizinhos laterais, diagonais e acima/abaixo.
    // Fora da vizinhança da proposta, terreno e metadados iguais já
    // tornam os vetores iguais. Aqui cobrimos também a água anterior
    // que talvez pudesse ter uma direção diferente sem mudar o bloco.
    let mut neighborhood=HashSet::new();
    for &p in footprint.keys() {
        for dy in -1..=1 {for dz in -1..=1 {for dx in -1..=1 {
            neighborhood.insert(p+IVec3::new(dx,dy,dz));
        }}}
    }
    for at in neighborhood {
        if !footprint.contains_key(&at) && is_water(a.get_block(at))
            && water_flow_direction(&a,at)!=water_flow_direction(&b,at) {
            return Err(ArrivalFailure::Current {at});
        }
    }
    // A matriz antiga exige superfície igual. O candidato canônico
    // também deve coincidir bit a bit com sua própria recomputação
    // integral em cópias descartáveis, antes de qualquer recomputação
    // do mundo julgado. Nunca muda o resultado da matriz antiga.
    if config.canonical{
        let mut positions:Vec<_>=original.keys().copied().collect();positions.sort_unstable();
        for live in [&a,&b]{
            let mut reference=World::spring_probe_from_chunks(seed,live.chunks().cloned().collect());
            reference.relight_positions(&positions);
            for &pos in &positions{
                let before=live.chunk(pos).unwrap();let after=reference.chunk(pos).unwrap();
                assert!(before.sky_light()==after.sky_light()&&before.block_light()==after.block_light(),
                    "luz total divergente {pos:?}");
            }
        }
        metrics.full_exact=true;
    }
    Ok(())
}


/// Fixture App: duas reaberturas independentes do mesmo save de seed7,
/// até os cursores do codec; os chunks tardios são os mesmos da matriz.
#[cfg(test)]
pub(crate) fn qa_issue152_app_inputs()->(World,World,Vec<ChunkPos>,Vec<(ChunkPos,Arc<Chunk>)>,HashMap<IVec3,BlockId>,ChunkPos){
    let r=reference();let prime=r.center.offset(0,4);
    let initial:Vec<_>=(-2..=2).flat_map(|dz|(-2..=2).map(move |dx|prime.offset(dx,dz))).collect();
    let mut late:Vec<_>=r.prepared.keys().copied().filter(|p|!initial.contains(p)).collect();
    late.sort_unstable_by_key(|p|(p.chebyshev(prime),p.dist2(prime),p.x,p.z));late.reverse();
    let edited:Vec<_>=r.prepared.values().filter(|c|c.edited).map(|c|c.as_ref().clone()).collect();
    let archive=world_to_bytes(&World::spring_probe_from_chunks(7,edited));
    let open=||{
        let mut w=world_from_bytes(&archive).unwrap();
        for &p in &initial{if !w.contains_chunk(p){w.insert_chunk(r.prepared[&p].as_ref().clone());}}
        w
    };
    let a=open();let b=open();
    let late=late.into_iter().map(|p|(p,Arc::clone(&r.prepared[&p]))).collect();
    (a,b,initial,late,r.footprint,prime)
}

#[test]
#[ignore="Same issue152 55 cases, canonical intrinsic omission only QA"]
fn seed7_issue152_intrinsic_no_border_matrix(){
    let result=matrix(true,true,false);
    assert_eq!(result,(55,0,0,55));
    println!("SPRING_INTRINSIC_NO_BORDER_MATRIX_OK cases=55 full_exact=55 final=0/0");
}

#[test]
#[ignore="Same issue152 55 cases, predictive wall admission QA no-border"]
fn seed7_issue152_predictive_no_border_matrix(){
    let result=matrix(true,true,true);assert_eq!(result,(55,0,0,55));
    println!("SPRING_PREDICTIVE_MATRIX_OK cases=55 full_exact=55 final=0/0");
}
