//! Fixture de provider regional — incluída somente na bancada de testes.
//! Um par canônico de tiles contíguos é uma unidade atômica de admissão.
//! NÃO prova interação entre dois pares distintos nem integra App/save.
use super::*;
use crate::spring_terrain_cache::{PureTerrainProfile, RegionalTerrainCache, CacheStats};
use crate::spring_profile_fixture::{FixtureSlot,ProfileIdentity,EnvelopeError};
use std::time::Instant;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
struct PairKey {west:i32,z:i32}
impl PairKey {
    fn of(tile:Tile)->Self {Self{west:tile.x.div_euclid(2)*2,z:tile.z}}
    fn tiles(self)->[Tile;2] {[Tile{x:self.west,z:self.z},Tile{x:self.west+1,z:self.z}]}
    fn center(self)->ChunkPos {self.tiles()[0].owner().offset(2,0)}
    fn contains(self,pos:ChunkPos)->bool {self.tiles().contains(&Tile::of(pos))}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Session {world:u128,seed:u64,epoch:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Lease {session:Session,key:PairKey,serial:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Veto {NoPlan,Seam,Pending,Current,History,Footprint,Light,Metadata,Block}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Failed {InvalidHalo,Identity,Codec,Worker,Internal}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Decision {Ready,Veto(Veto)}
#[derive(Clone)]
struct Terminal {
    lease:Lease,key:PairKey,decision:Decision,planned:usize,sources:usize,writes:Vec<(i32,i32,i32,BlockId,BlockId)>,
    chunks:Vec<Arc<Chunk>>,checks:usize,attempted:usize,selection:Vec<(Tile,SelectionStats)>,stats:CacheStats,worker_ms:f64,
}
impl Terminal {
    fn chunk(&self,pos:ChunkPos)->Option<&Arc<Chunk>> {self.chunks.iter().find(|c|c.pos==pos)}
    fn valid_for(&self,lease:Lease)->bool {
        if self.lease!=lease || self.key!=lease.key || self.chunks.len()!=50 || self.planned>2 || self.sources>4
            || self.attempted>24 || self.stats.peak_entries>169 {return false;}
        let unique:HashSet<_>=self.chunks.iter().map(|c|c.pos).collect();
        if unique.len()!=50 || !unique.iter().all(|&p|self.key.contains(p)){return false;}
        match self.decision {
            Decision::Ready=>self.planned>0 && self.checks==6 && !self.writes.is_empty()
                && self.writes.len()<=2*(WET_BUDGET+2)
                && self.writes.iter().all(|&(x,y,z,_,id)|{
                    let pos=ChunkPos::from_world(x,z);
                    (0..WORLD_HEIGHT).contains(&y) && is_water(id)
                        && self.key.tiles().iter().any(|t|t.owner().chebyshev(pos)<2)
                        && self.chunk(pos).is_some_and(|c|c.edited)
                }),
            Decision::Veto(_)=>self.writes.is_empty() && self.chunks.iter().all(|c|!c.edited),
        }
    }
}
enum State {Empty,Pending(Lease),Terminal(Terminal)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Request {Start(Lease),Pending(Lease),Ready,Veto(Veto),Busy}
/// Um único trabalho em voo e só um par terminal retido. Um par fora
/// do cache pode ser recomputado (puro); nunca vira fallback do chunk
/// vivo. Não faz I/O. O chamador só vê volumes após admissão do par.
struct Provider {session:Session,sequence:u64,state:State}
impl Provider {
    fn new(session:Session)->Self {Self{session,sequence:0,state:State::Empty}}
    fn request(&mut self,tile:Tile)->Request {
        let key=PairKey::of(tile);
        match &self.state {
            State::Pending(lease) if lease.key==key=>return Request::Pending(*lease),
            State::Pending(_)=>return Request::Busy,
            State::Terminal(t) if t.key==key=>return match t.decision{Decision::Ready=>Request::Ready,Decision::Veto(v)=>Request::Veto(v)},
            _=>(),
        }
        self.sequence=self.sequence.checked_add(1).expect("contador da fixture");
        let lease=Lease{session:self.session,key,serial:self.sequence};self.state=State::Pending(lease);Request::Start(lease)
    }
    fn complete(&mut self,lease:Lease,result:Result<Terminal,Failed>)->bool {
        if !matches!(self.state,State::Pending(p) if p==lease) || lease.session!=self.session {return false;}
        match result {
            Ok(t) if t.valid_for(lease)=>{self.state=State::Terminal(t);true},
            Ok(_)=>false,
            Err(_)=>{self.state=State::Empty;true}, // falha transitória não é veto
        }
    }
    fn abandon(&mut self){self.state=State::Empty;}
    fn chunk(&self,pos:ChunkPos)->Option<&Arc<Chunk>> {
        match &self.state {State::Terminal(t) if t.key.contains(pos)=>t.chunk(pos),_=>None}
    }
    fn terminal(&self)->Option<&Terminal>{match &self.state{State::Terminal(t)=>Some(t),_=>None}}
}
fn veto_arrival(e:ArrivalFailure)->Result<Veto,Failed> {
    // O primeiro testemunho de Current pode depender de HashSet no
    // piloto; a decisão persistível usa classe, não coordenada casual.
    Ok(match e {
        ArrivalFailure::MissingChunk(_)=>return Err(Failed::InvalidHalo),
        ArrivalFailure::SaveCodec=>return Err(Failed::Codec),
        ArrivalFailure::FootprintMoved{..}=>Veto::Footprint,
        ArrivalFailure::History{..}=>Veto::History,
        ArrivalFailure::Pending{..}=>Veto::Pending,
        ArrivalFailure::SurfaceLight{..}=>Veto::Light,
        ArrivalFailure::WaterMetadata{..}=>Veto::Metadata,
        ArrivalFailure::Current{..}=>Veto::Current,
        ArrivalFailure::FinalBlock{..}=>Veto::Block,
    })
}
fn same_chunk(a:&Chunk,b:&Chunk) {
    assert_eq!((a.pos,a.edited,a.dirty,a.reopened_flow_mask,a.reopened_flow_cursor),(b.pos,b.edited,b.dirty,b.reopened_flow_mask,b.reopened_flow_cursor));
    assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
    assert_eq!(a.river_columns(),b.river_columns());assert_eq!(a.aquifer_perimeter(),b.aquifer_perimeter());
}
fn run_worker(lease:Lease,inverse:bool)->Result<Terminal,Failed> {
    run_worker_selected(lease,inverse,None)
}
// Seleção de tile apenas para diagnóstico de causa do veto, nunca usada
// pelo provider. Mesmo halo, regras e prova; não procura outra boca.
fn run_worker_selected(lease:Lease,inverse:bool,selected:Option<Tile>)->Result<Terminal,Failed> {
    run_worker_guard(lease,inverse,selected,false)
}
fn run_worker_guard(lease:Lease,inverse:bool,selected:Option<Tile>,guard:bool)->Result<Terminal,Failed> {
    let start=Instant::now();let seed=lease.session.seed;let key=lease.key;
    let mut cache=RegionalTerrainCache::new(PureTerrainProfile::new(seed),169);
    let mut tiles=key.tiles();if inverse {tiles.reverse();}
    let mut plans=Vec::new();let mut selection=Vec::new();let mut base=HashMap::new();
    for tile in tiles {
        let chunks=cache.square(tile.owner(),2);
        for c in &chunks {if base.insert(c.pos,Arc::clone(c)).is_some(){return Err(Failed::Identity);}}
        if selected.is_none_or(|s|s==tile) {
            let (plan,stats)=tile_plan_measured(seed,tile,chunks,guard).map_err(|_|Failed::InvalidHalo)?;
            selection.push((tile,stats));if let Some(plan)=plan{plans.push(plan);}
        }
    }
    assert_eq!(base.len(),50);
    let planned=plans.len();let sources=plans.iter().map(|p|p.spring.proof.sites.len()).sum();
    selection.sort_unstable_by_key(|(tile,_)|*tile);
    let attempted=selection.iter().map(|(_,s)|s.considered).sum::<usize>();
    assert!(planned<=2&&sources<=4&&attempted<=24);
    // Guardar os 50 volumes de origem. Mesmo um veto guarda os 50
    // chunk handles puros para materializar o par sem reprogramar jobs.
    let mut output:Vec<_>=base.values().cloned().collect();output.sort_unstable_by_key(|c|c.pos);
    let finish=|decision,checks,writes,chunks,stats|Terminal{lease,key,decision,planned,sources,writes,chunks,checks,attempted,selection:selection.clone(),stats,worker_ms:start.elapsed().as_secs_f64()*1000.};
    if plans.is_empty() {return Ok(finish(Decision::Veto(Veto::NoPlan),0,vec![],output,cache.stats()));}
    let mut writes:Vec<_>=plans.iter().flat_map(|p|p.spring.proof.writes.iter().copied()).collect();writes.sort_unstable_by_key(|&(x,y,z,_,_)|(x,y,z));
    let footprint:HashMap<_,_>=writes.iter().map(|&(x,y,z,_,id)|(IVec3::new(x,y,z),id)).collect();
    if footprint.len()!=writes.len(){return Err(Failed::Identity);}
    for tile in tiles {for c in cache.square(tile.owner(),3) {base.entry(c.pos).or_insert(c);}}
    assert_eq!(base.len(),84);
    let ordered:Vec<_>=plans.iter().collect();
    let mut prepared=match stage_surrounded_regions(seed,&base,&ordered) {
        Ok(p)=>p,
        Err(SeamError::BudgetExhausted(_))=>return Ok(finish(Decision::Veto(Veto::Pending),0,vec![],output,cache.stats())),
        Err(SeamError::BorderDrift{..})=>return Ok(finish(Decision::Veto(Veto::Seam),0,vec![],output,cache.stats())),
        Err(SeamError::MissingOuter(_))=>return Err(Failed::InvalidHalo),
        Err(SeamError::Plan(_))=>return Err(Failed::Identity),
    };
    // Quadrado 13x13 contém os dois tiles e as diagonais externas;
    // o recorte cabe no cache de volumes puro (cap=169).
    let center=key.center();
    for c in cache.square(center,6) {
        if let Some(prior)=base.get(&c.pos) {
            if !Arc::ptr_eq(prior,&c) {return Err(Failed::Identity);}
        }else{prepared.insert(c.pos,Arc::clone(&c));base.insert(c.pos,c);}
    }
    assert_eq!(base.len(),169);assert_eq!(prepared.len(),169);assert_eq!(cache.stats().generated,169);
    // Nenhuma troca no anel dos dois tiles ou fora do par, mesmo em
    // terreno que já continha água/lava natural.
    for (&pos,c) in &base {
        if key.tiles().iter().all(|t|t.owner().chebyshev(pos)>=2) {assert!(Arc::ptr_eq(c,&prepared[&pos]));}
    }
    let mut checks=0;
    // Ambas as ordens, tanto fresco como salvo. Depois tudo editado
    // inicialmente frio (prime 4 chunks ao norte/sul do eixo do par).
    for (reopened,cold) in [(false,false),(true,false),(true,true)] {
        let prime=if cold {center.offset(0,4)}else{center};
        if cold {assert!(prepared.values().filter(|c|c.edited).all(|c|c.pos.chebyshev(prime)>2));}
        for reverse in [false,true] {
            if let Err(e)=compare_real_arrivals(seed,center,6,prime,&base,&prepared,&footprint,reopened,reverse) {
                println!("SPRING_PROVIDER_VETO_WITNESS seed_signed={} pair=({},{}) reopened={reopened} cold={cold} reverse={reverse} reason={e:?}",seed as i64,key.west,key.z);
                let reason=veto_arrival(e)?;return Ok(finish(Decision::Veto(reason),checks,vec![],output,cache.stats()));
            }
            checks+=1;
        }
    }
    let chunks=output.iter().map(|c|Arc::clone(&prepared[&c.pos])).collect();
    Ok(finish(Decision::Ready,checks,writes,chunks,cache.stats()))
}

#[test]
fn provider_pendente_dedup_falha_transitoria_e_resultado_velho() {
    let session=Session{world:50,seed:0,epoch:1};let mut p=Provider::new(session);
    let west=Tile{x:-2,z:-1};let east=Tile{x:-1,z:-1};
    assert_eq!(PairKey::of(west),PairKey::of(east));assert_eq!(PairKey::of(east).west,-2);
    let Request::Start(first)=p.request(east) else{panic!("primeiro job")};
    assert_eq!(p.request(west),Request::Pending(first));assert_eq!(p.request(Tile{x:2,z:-1}),Request::Busy);
    assert!(p.chunk(west.owner()).is_none());
    assert!(!p.complete(Lease{session:Session{world:51,..session},..first},Err(Failed::Worker)));
    assert!(!p.complete(Lease{session:Session{epoch:0,..session},..first},Err(Failed::Worker)));
    assert_eq!(p.request(east),Request::Pending(first));
    assert!(p.complete(first,Err(Failed::Worker)));
    let Request::Start(second)=p.request(west) else{panic!("falha deve permitir retry")};
    assert_ne!(first,second);assert!(!p.complete(first,Err(Failed::Worker)));
    p.abandon();assert!(!p.complete(second,Err(Failed::Worker)));
    let Request::Start(third)=p.request(east) else{panic!("retry cancelado")};assert_ne!(second,third);
    let incomplete=Terminal{lease:third,key:third.key,decision:Decision::Veto(Veto::NoPlan),planned:0,sources:0,writes:vec![],chunks:vec![],checks:0,attempted:0,selection:vec![],stats:CacheStats::default(),worker_ms:0.};
    assert!(!p.complete(third,Ok(incomplete)));assert_eq!(p.request(west),Request::Pending(third));
    assert!(p.chunk(west.owner()).is_none());
    println!("SPRING_PROVIDER_LEASE_OK dedup=1 busy=1 stale=4 retry=2 incomplete=1 no_publication=1");
}

// As referências conhecidas não fabricam bocas: são tiles canônicos de
// terreno puro já usados na bancada (0,5,7,23). As outras seeds usam
// o par canônico do spawn seco comum, sem mover spawn nem criar fonte.
const SEEDS:[u64;10]=[0,1,5,7,23,123456789,(-1i64) as u64,(-7i64) as u64,i64::MIN as u64,10972397103727567392];
fn sample_key(seed:u64)->PairKey {
    match seed {
        0|5|7=>PairKey{west:2,z:0},23=>PairKey{west:0,z:1},_=>{
            let spawn=find_dry_spawn(seed).expect("amostra de spawn seco");
            PairKey::of(Tile::of(ChunkPos::from_world(spawn.0,spawn.2)))
        }
    }
}
#[test]
#[ignore="matriz de provider experimental: duas ordens por seed real"]
fn provider_multi_tile_matriz_inversa_sem_publicacao_parcial() {
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Scratch(std::env::temp_dir().join(format!("tc-provider-fixture-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    std::fs::create_dir_all(&root.0).unwrap();
    let mut ready=0;let mut veto=0;let mut two_plans=0;let mut both_ready=0;let mut checks=0;let mut roundtrips=0;let mut edited_roundtrips=0;
    for seed in SEEDS {
        let key=sample_key(seed);let [west,east]=key.tiles();let session=Session{world:100,seed,epoch:1};
        let mut a=Provider::new(session);let mut b=Provider::new(session);
        let Request::Start(la)=a.request(west) else{panic!("worker A")};
        let Request::Start(lb)=b.request(east) else{panic!("worker B")};
        assert_eq!(la.key,lb.key);assert_eq!(a.request(east),Request::Pending(la));assert_eq!(b.request(west),Request::Pending(lb));
        // Mundo real de controle editado não é uma dependência de worker.
        let mut control=World::new(seed);let pos=west.owner();let (x,z)=pos.origin();
        control.set_block(IVec3::new(x,50,z),STONE);let before=world_to_bytes(&control);
        let control_path=root.0.join(format!("controle-{seed}.dvxl"));std::fs::write(&control_path,&before).unwrap();
        assert!(a.chunk(pos).is_none()&&b.chunk(pos).is_none());
        let ta=run_worker(la,false).expect("worker A sem erro transitório");let tb=run_worker(lb,true).expect("worker B sem erro transitório");
        assert_eq!((ta.decision,ta.planned,ta.sources,ta.checks,ta.writes.as_slice()),(tb.decision,tb.planned,tb.sources,tb.checks,tb.writes.as_slice()));
        assert_eq!(ta.chunks.len(),50);assert_eq!(tb.chunks.len(),50);
        for (c,d) in ta.chunks.iter().zip(&tb.chunks) {same_chunk(c,d);}
        for t in [&ta,&tb] {assert!(t.stats.generated<=169&&t.stats.peak_entries<=169&&t.attempted<=24);}
        two_plans+=usize::from(ta.planned==2);checks+=ta.checks;
        match ta.decision {Decision::Ready=>{ready+=1;both_ready+=usize::from(ta.planned==2);assert_eq!(ta.checks,6);assert!(!ta.writes.is_empty());},Decision::Veto(_)=>{veto+=1;assert!(ta.writes.is_empty());assert!(ta.chunks.iter().all(|c|!c.edited));}}
        println!("SPRING_PROVIDER_CASE seed_signed={} pair=({},{}) decision={:?} plans={} sources={} writes={} checks={} generated={} peak={} worker_forward_ms={:.3} worker_reverse_ms={:.3}",seed as i64,key.west,key.z,ta.decision,ta.planned,ta.sources,ta.writes.len(),ta.checks,ta.stats.generated,ta.stats.peak_entries,ta.worker_ms,tb.worker_ms);
        let mut forged=ta.clone();forged.lease.session.world+=1;
        assert!(!a.complete(la,Ok(forged))); // mesmo wrapper, resposta de outra instância
        assert_eq!(a.request(east),Request::Pending(la));assert!(a.chunk(pos).is_none());
        let mut duplicate=ta.clone();duplicate.chunks[1]=Arc::clone(&duplicate.chunks[0]);
        assert!(!a.complete(la,Ok(duplicate)));assert!(a.chunk(pos).is_none());
        assert!(a.complete(la,Ok(ta)));assert!(b.complete(lb,Ok(tb)));
        assert!(!a.complete(la,Err(Failed::Worker))); // duplicado tardio
        let terminal=a.terminal().unwrap();
        for tile in [east,west] {for dz in -2..=2 {for dx in -2..=2 {
            let p=tile.owner().offset(dx,dz);assert!(a.chunk(p).is_some()&&b.chunk(p).is_some());
        }}}
        assert_eq!(terminal.key,key);assert!(a.chunk(west.owner().offset(-3,0)).is_none());
        // Tenta inserir o chunk preparado/regenerado em slot editado
        // somente para provar a rejeição normal; bytes de controle intactos.
        assert!(!control.insert_generated_chunk(a.chunk(pos).unwrap().as_ref().clone()));
        assert_eq!(world_to_bytes(&control),before);
        assert_eq!(std::fs::read(&control_path).unwrap(),before);
        // Usa o envelope persistente real da bancada anterior, com um
        // identificador de perfil distinto do piloto centrado no spawn.
        // Nenhuma publicação de perfil no jogo: arquivo scratch apenas.
        let dir=root.0.join(format!("par-{seed}")).join("mundo-nascentes-perfil-piloto");
        std::fs::create_dir_all(&dir).unwrap();let identity=ProfileIdentity::pair(session.world,seed);
        let slot=FixtureSlot::new(&dir,identity).unwrap();
        let mut prepared_world=World::new(seed);prepared_world.insert_chunks_batch(terminal.chunks.iter().map(|c|c.as_ref().clone()).collect());
        let payload=world_to_bytes(&prepared_world);slot.save(&payload).unwrap();
        assert_eq!(slot.read().unwrap(),payload);
        let wrong=FixtureSlot::new(&dir,ProfileIdentity::spawn(session.world,seed)).unwrap();assert_eq!(wrong.read(),Err(EnvelopeError::WrongIdentity));
        let restored=world_from_bytes(&slot.read().unwrap()).unwrap();
        let edited:Vec<_>=terminal.chunks.iter().filter(|c|c.edited).collect();assert_eq!(restored.chunk_count(),edited.len());
        for c in edited {assert_eq!(restored.chunk(c.pos).unwrap().blocks(),c.blocks());edited_roundtrips+=1;}
        roundtrips+=1;assert_eq!(std::fs::read(&control_path).unwrap(),before);
        // Oráculo independente do cache para publicação: todo chunk
        // vetado é terreno natural exato; no Ready só os writes mudam.
        let writes:HashMap<_,_>=terminal.writes.iter().map(|&(x,y,z,b,a)|(IVec3::new(x,y,z),(b,a))).collect();
        for c in &terminal.chunks {
            let original=generate_chunk(seed,c.pos);
            if terminal.decision!=Decision::Ready {same_chunk(c,&original);continue;}
            let (ox,oz)=c.pos.origin();let n=CHUNK_SIZE as usize;
            for (i,(&b,&a)) in original.blocks().iter().zip(c.blocks()).enumerate() {
                let p=IVec3::new(ox+(i%n) as i32,(i/(n*n)) as i32,oz+(i/n%n) as i32);
                assert_eq!(writes.get(&p).copied().unwrap_or((b,b)),(b,a));
            }
        }
    }
    assert_eq!(ready+veto,SEEDS.len());assert!(two_plans>0,"amostra precisa exercitar proposta de dois tiles reais");
    println!("SPRING_PROVIDER_MATRIX_OK seeds={} ready={ready} veto={veto} pairs_two_plans={two_plans} pairs_both_ready={both_ready} checks_forward={checks} cap=169 terminal_chunks=50 jobs=1 control_unchanged=10 profile_roundtrips={roundtrips} edited_roundtrips={edited_roundtrips}",SEEDS.len());
}

#[test]
#[ignore="diagnóstico dos três pares reais vetados com dois planos, sem selecionar novo plano"]
fn provider_diagnostica_vetos_corrente_por_tile() {
    let mut each_ready=0;let mut each_veto=0;let mut both_ready=0;
    for (seed,key) in [(5,PairKey{west:2,z:0}),(23,PairKey{west:0,z:1}),(123456789,PairKey{west:4,z:-2})] {
        let lease=Lease{session:Session{world:101,seed,epoch:1},key,serial:1};
        // Primeiro reproduzir a recusa do par inteiro; depois só os
        // mesmos dois planos individualmente, em terreno/base iguais.
        let both=run_worker(lease,false).expect("par conhecido");
        assert_eq!(both.planned,2);assert_eq!(both.decision,Decision::Veto(Veto::Current));
        let [west,east]=key.tiles();let a=run_worker_selected(lease,false,Some(west)).expect("tile oeste");let b=run_worker_selected(lease,true,Some(east)).expect("tile leste");
        assert_eq!(a.planned,1);assert_eq!(b.planned,1);assert_eq!(a.sources+b.sources,both.sources);
        each_ready+=usize::from(a.decision==Decision::Ready)+usize::from(b.decision==Decision::Ready);
        each_veto+=usize::from(a.decision!=Decision::Ready)+usize::from(b.decision!=Decision::Ready);
        both_ready+=usize::from(a.decision==Decision::Ready&&b.decision==Decision::Ready);
        println!("SPRING_PROVIDER_ISOLATION_CASE seed={seed} pair=({},{}) combined={:?} west={:?} east={:?} west_checks={} east_checks={}",key.west,key.z,both.decision,a.decision,b.decision,a.checks,b.checks);
    }
    println!("SPRING_PROVIDER_ISOLATION_OK pairs=3 tiles_ready={each_ready} tiles_veto={each_veto} both_individual_ready={both_ready} combined_veto=3");
}

// Triagem experimental separada. O provider e o piloto normais deste
// ramo ainda chamam guard=false; a alternativa só é exercitada aqui.
#[test]
fn guarda_corrente_negativo_e_boca_isolada() {
    use crate::block::WATER_FLOWING;
    let mut c=Chunk::new(ChunkPos::new(0,0));
    let old_at=IVec3::new(8,42,8);let next=IVec3::new(9,42,8);
    c.set(8,42,8,WATER);c.set(8,41,8,STONE);c.set(9,41,8,STONE);
    let before=World::spring_probe_from_chunks(0,vec![c.clone()]);
    c.set(9,42,8,WATER_FLOWING);let after=World::spring_probe_from_chunks(0,vec![c.clone()]);
    assert_ne!(water_flow_direction(&before,old_at),water_flow_direction(&after,old_at));
    assert!(prior_current_veto(&before,&after,&[(next.x,next.y,next.z,AIR,WATER_FLOWING)]));
    c.set(9,42,8,AIR);c.set(13,42,13,WATER);let isolated=World::spring_probe_from_chunks(0,vec![c]);
    assert_eq!(water_flow_direction(&before,old_at),water_flow_direction(&isolated,old_at));
    assert!(!prior_current_veto(&before,&isolated,&[(13,42,13,AIR,WATER)]));
    println!("SPRING_EARLY_GUARD_NEGATIVE_OK changed=1 isolated=1");
}
fn exact_terminal(a:&Terminal,b:&Terminal) {
    assert_eq!((a.decision,a.planned,a.sources,a.checks,a.writes.as_slice()),(b.decision,b.planned,b.sources,b.checks,b.writes.as_slice()));
    assert_eq!(a.chunks.len(),b.chunks.len());for (a,b) in a.chunks.iter().zip(&b.chunks){same_chunk(a,b);}
}
fn check_budget(t:&Terminal) {
    assert!(t.selection.iter().all(|(_,s)|s.considered<=TRY_BUDGET&&s.solved<=s.considered&&s.repeated_solves<=2*s.solved&&s.current_veto<=s.solved));
    assert!(t.stats.generated<=169&&t.stats.peak_entries<=169&&t.attempted<=24);
    if t.decision==Decision::Ready {assert_eq!((t.stats.generated,t.checks),(169,6));assert!(t.valid_for(t.lease));}
}
fn show_stats(t:&Terminal)->(usize,usize,usize,usize,usize) {
    t.selection.iter().fold((0,0,0,0,0),|(a,b,c,d,e),(_,s)|(a+s.candidates,b+s.considered,c+s.solved,d+s.repeated_solves,e+s.current_veto))
}
#[test]
#[ignore="comparação de referências antiga/nova; não alterar piloto aprovado"]
fn guarda_corrente_preserva_referencias_exatas() {
    let seed=0;let spawn=find_dry_spawn(seed).expect("spawn referência");
    let start=Instant::now();let (a,sa)=prepare_for_spawn_measured(seed,spawn,false).expect("piloto original");let old=start.elapsed().as_secs_f64()*1000.;
    let start=Instant::now();let (b,sb)=prepare_for_spawn_measured(seed,spawn,true).expect("triagem preserva piloto");let new=start.elapsed().as_secs_f64()*1000.;
    assert_eq!((a.seed(),a.spawn(),a.written_blocks(),a.source_count(),a.arrival_checks()),(b.seed(),b.spawn(),b.written_blocks(),b.source_count(),b.arrival_checks()));
    assert_eq!(a.written_blocks().len(),93);assert_eq!(a.arrival_checks(),6);
    for (x,y) in a.initial_chunks().iter().zip(b.initial_chunks()){same_chunk(x,y);}
    assert!(sa.considered<=TRY_BUDGET&&sb.considered<=TRY_BUDGET);
    println!("SPRING_EARLY_GUARD_REFERENCE_PILOT_OK seed=0 writes=93 checks=6 old_considered={} new_considered={} guard_veto={} old_ms={old:.3} new_ms={new:.3}",sa.considered,sb.considered,sb.current_veto);
    let mut exact=1;
    for (i,(seed,key,writes)) in [(0,PairKey{west:2,z:0},59),(7,PairKey{west:2,z:0},21),((-1i64) as u64,PairKey{west:4,z:-1},24)].into_iter().enumerate() {
        let lease=Lease{session:Session{world:102,seed,epoch:1},key,serial:1};
        let (old,new)=if i%2==0 {(run_worker_guard(lease,false,None,false).unwrap(),run_worker_guard(lease,true,None,true).unwrap())}
            else{let n=run_worker_guard(lease,false,None,true).unwrap();(run_worker_guard(lease,true,None,false).unwrap(),n)};
        check_budget(&old);check_budget(&new);
        if old.decision!=Decision::Ready || old.writes.len()!=writes || new.decision!=old.decision || new.writes!=old.writes || new.sources!=old.sources {
            println!("SPRING_EARLY_GUARD_REFERENCE_PAIR_DIFF seed_signed={} old={:?} new={:?} old_writes={} new_writes={} old_considered={} new_considered={} guard_veto={} old_ms={:.3} new_ms={:.3}",seed as i64,old.decision,new.decision,old.writes.len(),new.writes.len(),old.attempted,new.attempted,show_stats(&new).4,old.worker_ms,new.worker_ms);
            continue;
        }
        exact_terminal(&old,&new);exact+=1;
        println!("SPRING_EARLY_GUARD_REFERENCE_PAIR_OK seed_signed={} writes={writes} checks=6 old_considered={} new_considered={} guard_veto={} old_ms={:.3} new_ms={:.3}",seed as i64,old.attempted,new.attempted,show_stats(&new).4,old.worker_ms,new.worker_ms);
    }
    println!("SPRING_EARLY_GUARD_REFERENCES_RESULT pilot=1 pairs=3 exact={exact}");
    assert_eq!(exact,4,"referência alterada ou instável; não promover");
    println!("SPRING_EARLY_GUARD_REFERENCES_OK pilot=1 pairs=3 exact=4");
}
#[test]
#[ignore="cinco vetos individuais conhecidos; mesma janela de 12 tentativas"]
fn guarda_corrente_cinco_vetos_individuais_ab() {
    let cases=[(5,PairKey{west:2,z:0},2),(5,PairKey{west:2,z:0},3),(23,PairKey{west:0,z:1},0),(23,PairKey{west:0,z:1},1),(123456789,PairKey{west:4,z:-2},5)];
    let mut new_safe=0;let mut old_total=0.;let mut new_total=0.;let mut guard_veto=0;
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=Scratch(std::env::temp_dir().join(format!("tc-guard-spring-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    std::fs::create_dir_all(&root.0).unwrap();
    for (i,(seed,key,x)) in cases.into_iter().enumerate() {
        let tile=Tile{x,z:key.z};let lease=Lease{session:Session{world:103,seed,epoch:1},key,serial:1};
        let mut control=World::new(seed);let (ox,oz)=tile.owner().origin();control.set_block(IVec3::new(ox,55,oz),STONE);
        let bytes=world_to_bytes(&control);let path=root.0.join(format!("controle-{i}.dvxl"));std::fs::write(&path,&bytes).unwrap();
        let (old,new)=if i%2==0 {(run_worker_guard(lease,false,Some(tile),false).unwrap(),run_worker_guard(lease,false,Some(tile),true).unwrap())}
            else{let new=run_worker_guard(lease,false,Some(tile),true).unwrap();(run_worker_guard(lease,false,Some(tile),false).unwrap(),new)};
        assert_eq!(old.decision,Decision::Veto(Veto::Current));assert_eq!(old.planned,1);
        check_budget(&old);check_budget(&new);
        let inv=run_worker_guard(lease,true,Some(tile),true).unwrap();check_budget(&inv);exact_terminal(&new,&inv);assert_eq!(new.selection,inv.selection);
        let (oc,ot,os,orr,_)=show_stats(&old);let (nc,nt,ns,nrr,nv)=show_stats(&new);assert_eq!(oc,nc);
        assert!(ot<=TRY_BUDGET&&nt<=TRY_BUDGET);guard_veto+=nv;
        if new.decision==Decision::Ready {new_safe+=1;assert_eq!(new.checks,6);assert!(!new.writes.is_empty());}
        assert!(!control.insert_generated_chunk(new.chunk(tile.owner()).unwrap().as_ref().clone()));
        assert_eq!(world_to_bytes(&control),bytes);assert_eq!(std::fs::read(&path).unwrap(),bytes);
        old_total+=old.worker_ms;new_total+=new.worker_ms;
        println!("SPRING_EARLY_GUARD_CASE seed={seed} tile=({x},{}) old={:?} new={:?} candidates={oc} considered_old={ot} considered_new={nt} solved_old={os} solved_new={ns} repeated_old={orr} repeated_new={nrr} early_veto={nv} new_writes={} new_checks={} old_ms={:.3} new_ms={:.3} inverse_ms={:.3}",key.z,old.decision,new.decision,new.writes.len(),new.checks,old.worker_ms,new.worker_ms,inv.worker_ms);
    }
    assert!(guard_veto>0,"a guarda não interceptou nenhuma proposta nos vetos conhecidos");
    println!("SPRING_EARLY_GUARD_MATRIX_OK cases=5 new_safe={new_safe} early_veto={guard_veto} control_unchanged=5 inverse_exact=5 old_total_ms={old_total:.3} new_total_ms={new_total:.3}");
}
#[test]
#[ignore="recomposição experimental dos mesmos três pares, sem escolher novas seeds"]
fn guarda_corrente_tres_pares_reais_ab() {
    let mut ready=0;let mut both_ready=0;
    for (seed,key) in [(5,PairKey{west:2,z:0}),(23,PairKey{west:0,z:1}),(123456789,PairKey{west:4,z:-2})] {
        let lease=Lease{session:Session{world:104,seed,epoch:1},key,serial:1};
        let a=run_worker_guard(lease,false,None,true).unwrap();let b=run_worker_guard(lease,true,None,true).unwrap();
        check_budget(&a);check_budget(&b);exact_terminal(&a,&b);assert_eq!(a.selection,b.selection);
        if a.decision==Decision::Ready {ready+=1;both_ready+=usize::from(a.planned==2);}
        println!("SPRING_EARLY_GUARD_PAIR seed={seed} old=Veto(Current) new={:?} plans={} sources={} writes={} checks={} considered={} early_veto={} worker_ms={:.3} inverse_ms={:.3}",a.decision,a.planned,a.sources,a.writes.len(),a.checks,a.attempted,show_stats(&a).4,a.worker_ms,b.worker_ms);
    }
    println!("SPRING_EARLY_GUARD_PAIRS_OK pairs=3 ready={ready} both_ready={both_ready} inverse_exact=3");
}

#[test]
#[ignore="diagnóstico isolado da escolha, não da chegada de luz"]
fn guarda_corrente_referencias_selecao_sem_chegada() {
    let mut exact=0;
    for (seed,key) in [(0,PairKey{west:2,z:0}),(7,PairKey{west:2,z:0}),((-1i64) as u64,PairKey{west:4,z:-1})] {
        for tile in key.tiles() {
            let base=tile_base(seed,tile);let (a,sa)=tile_plan_measured(seed,tile,base.clone(),false).unwrap();let (b,sb)=tile_plan_measured(seed,tile,base,true).unwrap();
            let same=match (&a,&b) {(None,None)=>true,(Some(a),Some(b))=>a.spring.proof==b.spring.proof,_=>false};
            exact+=usize::from(same);
            println!("SPRING_EARLY_GUARD_SELECT_CASE seed_signed={} tile=({},{}) same={} old_writes={} new_writes={} old_considered={} new_considered={} early_veto={}",seed as i64,tile.x,tile.z,same,a.as_ref().map_or(0,|p|p.spring.proof.writes.len()),b.as_ref().map_or(0,|p|p.spring.proof.writes.len()),sa.considered,sb.considered,sb.current_veto);
        }
    }
    println!("SPRING_EARLY_GUARD_SELECT_OK tiles=6 exact={exact}");
}
