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
fn one(r:&Reference,case:Case,reopened:bool,cold:bool,reverse:bool,schedule:RelightProbeSchedule,repetition:usize)->(Result<(),ArrivalFailure>,RelightProbeMetrics) {
    let empty=HashMap::new();
    let (a,b,footprint,archive_control)=match case {
        Case::Spring=>(&r.original,&r.prepared,&r.footprint,false),
        Case::ArchivedNatural=>(&r.original,&r.archived_natural,&empty,false),
        Case::IdenticalArchived=>(&r.archived_natural,&r.archived_natural,&empty,true),
    };
    let prime=if cold {r.center.offset(0,4)}else{r.center};
    let mut metrics=RelightProbeMetrics::default();let start=Instant::now();
    let outcome=compare_real_arrivals_probe(7,r.center,6,prime,a,b,footprint,reopened,reverse,
        RelightProbeConfig{schedule,archive_control,capture:true,canonical_on_difference:true},&mut metrics);
    let ms=start.elapsed().as_secs_f64()*1000.;
    println!("SPRING_RELIGHT_CASE case={case:?} reopen={reopened} cold={cold} reverse={reverse} budget={} rep={repetition} outcome={outcome:?} ticks={} backlog_diff={} net_diff={} peak={}/{} final={}/{} net_drain={}/{} surface_cells={} sky={} block={} witness={:?} canonical_cells={:?} units={}/{} light_ms={:.3}/{:.3} arrival_ms={:.3}/{:.3} ms={ms:.3}",
        label(schedule),metrics.ticks,metrics.backlog_diff_ticks,metrics.net_drain_diff_ticks,metrics.left_peak,metrics.right_peak,metrics.left_final,metrics.right_final,metrics.left_net_drain,metrics.right_net_drain,metrics.surface_cells,metrics.surface_sky,metrics.surface_block,metrics.witness,metrics.canonical_cells,metrics.left_units,metrics.right_units,metrics.left_light_ms,metrics.right_light_ms,metrics.left_arrival_ms,metrics.right_arrival_ms);
    if matches!(outcome,Err(ArrivalFailure::SurfaceLight{..})) || (matches!(case,Case::Spring)&&!reopened&&reverse&&matches!(schedule,RelightProbeSchedule::Units{left:1,right:4}|RelightProbeSchedule::Units{left:4,right:1})) {
        println!("SPRING_RELIGHT_CORNER_TRACE case={case:?} reopen={reopened} cold={cold} reverse={reverse} budget={} transitions={:?}",label(schedule),metrics.target_trace);
    }
    (outcome,metrics)
}
#[test]
#[ignore="diagnóstico relight: 55 simulações reais, sem alterar a prova original"]
fn seed7_relight_cold_matriz_controles_e_unidades() {
    let r=reference();let mut total=0;let mut ok=0;let mut light=0;let mut other=0;let mut no_spring_light=0;let mut identical_light=0;
    let mut canonical_equal=0;let mut canonical_diff=0;
    let mut witness_outside=0;let mut backlog_nonzero=0;let mut units=0u64;let mut light_ms=0.;let mut arrival_ms=0.;
    let mut classify=|case:Case,outcome:Result<(),ArrivalFailure>,m:RelightProbeMetrics| {
        total+=1;
        backlog_nonzero+=usize::from(m.left_final!=0||m.right_final!=0);
        units+=m.left_units+m.right_units;light_ms+=m.left_light_ms+m.right_light_ms;arrival_ms+=m.left_arrival_ms+m.right_arrival_ms;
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
                let (result,m)=one(&r,case,true,true,reverse,schedule,0);classify(case,result,m);
            }
            if matches!(case,Case::Spring) {
                let (result,m)=one(&r,case,false,false,true,schedule,0);classify(case,result,m);
            }
        }
        // Três observações de orçamento real cold reverse por cenário,
        // sem rerodar até passar e sem escolher o resultado favorável.
        for rep in 1..=2 {let (result,m)=one(&r,case,true,true,true,RelightProbeSchedule::Wall,rep);classify(case,result,m);}
    }
    assert_eq!(total,55);assert_eq!(ok+light+other,total);assert_eq!(canonical_equal+canonical_diff,light);
    println!("SPRING_RELIGHT_MATRIX_OK cases={total} ok={ok} light={light} other={other} no_spring_light={no_spring_light} identical_light={identical_light} outside={witness_outside} canonical_equal={canonical_equal} canonical_diff={canonical_diff} edited={}",r.edited);
    println!("SPRING_RELIGHT_COST cases={total} units={units} light_cpu_ms={light_ms:.3} arrival_cpu_ms={arrival_ms:.3} backlog_nonzero={backlog_nonzero}");
}

#[test]
#[ignore="reprodução dirigida dos oito cenários RED de agenda assimétrica"]
fn seed7_reluz_oito_cenarios_assimetricos() {
    let r=reference();let mut ok=0;let mut light=0;let mut other=0;let mut backlog=0;
    for case in [Case::Spring,Case::ArchivedNatural,Case::IdenticalArchived] {
        for schedule in [RelightProbeSchedule::Units{left:1,right:4},RelightProbeSchedule::Units{left:4,right:1}] {
            let (result,m)=one(&r,case,true,true,true,schedule,0);
            backlog+=usize::from(m.left_final!=0||m.right_final!=0);
            match result{Ok(())=>ok+=1,Err(ArrivalFailure::SurfaceLight{..})=>light+=1,Err(_)=>other+=1}
            if matches!(case,Case::Spring){let (result,m)=one(&r,case,false,false,true,schedule,0);
                backlog+=usize::from(m.left_final!=0||m.right_final!=0);
                match result{Ok(())=>ok+=1,Err(ArrivalFailure::SurfaceLight{..})=>light+=1,Err(_)=>other+=1}
            }
        }
    }
    assert_eq!(ok+light+other,8);
    println!("SPRING_RELIGHT_TARGET_OK cases=8 ok={ok} light={light} other={other} backlog_nonzero={backlog}");
    if cfg!(feature="qa-relight-seams"){assert_eq!((ok,light,other,backlog),(8,0,0,0));}
    else {assert_eq!((ok,light,other,backlog),(0,8,0,0));}
}
