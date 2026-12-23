//! Fornecedor regional experimental. O resultado anterior do piloto fica
//! imutável: um vizinho só pode ser autorizado pela prova conjunta, inclusive
//! reabertura, duas ordens de chegada e uma primeira região fria.
//! Nenhum chunk é inventado para Pending/Veto; não há fallback silencioso.
use super::*;
use crate::dimension::Dimension;

// Apenas observação da prova: no máximo uma cadência de lava já definida
// pelo solver. Não altera o relógio nem o orçamento do jogo.
const REGION_EXTRA_TICKS:usize=30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Veto {
    Cancelled,
    NoContainedSpring,
    InvalidHalo,
    Overlap,
    Arrival { prime: ChunkPos, reopened: bool, reverse: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    world: u128,
    seed: u64,
    epoch: u64,
    pos: ChunkPos,
}

#[derive(Debug, PartialEq, Eq)]
enum Status {
    Ready,
    Pending,
    Veto(Veto),
    WrongIdentity,
}

struct Response {
    request: Request,
    chunk: Arc<Chunk>,
}

struct Provider {
    world: u128,
    seed: u64,
    epoch: u64,
    center: ChunkPos,
    initial: PreparedSpringWorld,
    ready: HashMap<ChunkPos, Arc<Chunk>>,
    attempted: Option<(ChunkPos, Result<usize, Veto>)>,
}

fn tile_positions(center: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (-2..=2).flat_map(move |dz| (-2..=2).map(move |dx| center.offset(dx,dz)))
}

impl Provider {
    fn from_pilot(world: u128, epoch: u64, initial: PreparedSpringWorld) -> Option<Self> {
        if world == 0 || epoch == 0 || initial.arrival_checks != 6 { return None; }
        let center = ChunkPos::from_world(initial.spawn.0,initial.spawn.2);
        let ready: HashMap<_,_> = initial.chunks.iter().map(|c|(c.pos,Arc::new(c.clone()))).collect();
        if ready.len()!=25 || !tile_positions(center).all(|p|ready.contains_key(&p)) { return None; }
        Some(Self { world, seed: initial.seed, epoch, center, initial, ready, attempted: None })
    }
    fn request(&self,pos:ChunkPos)->Request { Request {world:self.world,seed:self.seed,epoch:self.epoch,pos} }
    fn status(&self, req: Request)->Status {
        if req!=self.request(req.pos) {return Status::WrongIdentity;}
        if self.ready.contains_key(&req.pos) {return Status::Ready;}
        if let Some((center, Err(reason)))=self.attempted {
            if center.chebyshev(req.pos)<=2 {return Status::Veto(reason);}
        }
        Status::Pending
    }
    fn get(&self, req: Request)->Option<Response> {
        if self.status(req)!=Status::Ready {return None;}
        Some(Response{request:req,chunk:Arc::clone(self.ready.get(&req.pos)?)})
    }
    /// O resultado só entra se ainda corresponder à requisição vigente.
    /// World mantém a precedência de alterações persistidas pelo jogador.
    fn publish(&self,w:&mut World,current:Request,response:Response)->bool {
        current==self.request(current.pos) && current==response.request
            && w.seed==self.seed && w.dimension==Dimension::Overworld
            && response.chunk.pos==current.pos
            && self.ready.get(&current.pos).is_some_and(|c|Arc::ptr_eq(c,&response.chunk))
            && w.insert_generated_chunk(response.chunk.as_ref().clone())
    }
    /// Limite desta bancada: uma expansão axial por perfil. Depois disso,
    /// outras regiões continuam Pending, não reutilizam uma prova parcial.
    /// Chamar apenas em worker; a operação é cara e gera uma janela de 169 chunks.
    fn try_neighbor(&mut self, center:ChunkPos)->Option<Result<usize,Veto>> {
        self.try_neighbor_cancellable(center,&||false)
    }
    fn try_neighbor_cancellable(&mut self,center:ChunkPos,cancelled:&dyn Fn()->bool)->Option<Result<usize,Veto>> {
        if cancelled(){return Some(Err(Veto::Cancelled));}
        let x = self.center.x.abs_diff(center.x);
        let z = self.center.z.abs_diff(center.z);
        if !matches!((x,z),(5,0)|(0,5)) {return None;}
        if let Some((attempted,result))=self.attempted {
            return (attempted==center).then_some(result);
        }
        let result = certify_neighbor(&self.initial,self.center,center,cancelled)
            .and_then(|(count,chunks)|{
                if cancelled(){return Err(Veto::Cancelled);}
                // Verificar todos os slots antes de trocar qualquer handle.
                if chunks.len()!=25 || !tile_positions(center).all(|p|chunks.contains_key(&p))
                    || chunks.keys().any(|p|self.ready.contains_key(p)) {return Err(Veto::Overlap);}
                self.ready.extend(chunks); Ok(count)
            });
        if result!=Err(Veto::Cancelled){self.attempted=Some((center,result));}
        Some(result)
    }
}

thread_local!{
    static BORDER_CASES:std::cell::RefCell<Option<Vec<(usize,[f64;6])>>> = const{std::cell::RefCell::new(None)};
    static WORKER_CASES:std::cell::RefCell<Option<Vec<f64>>> = const{std::cell::RefCell::new(None)};
}
fn certify_neighbor(initial:&PreparedSpringWorld,center:ChunkPos,neighbor:ChunkPos,cancelled:&dyn Fn()->bool)
    ->Result<(usize,HashMap<ChunkPos,Arc<Chunk>>),Veto>
{
    let midpoint=ChunkPos::new(center.x+(neighbor.x-center.x)/2,center.z+(neighbor.z-center.z)/2);
    let cold=if center.x!=neighbor.x {midpoint.offset(0,4)} else {midpoint.offset(4,0)};
    let seed=initial.seed;
    let mut surrounding=Vec::with_capacity(25);
    for p in tile_positions(neighbor){
        if cancelled(){return Err(Veto::Cancelled);}
        surrounding.push(Arc::new(generate_chunk(seed,p)));
    }
    let mut original:HashMap<_,_>=surrounding.iter().map(|c|(c.pos,Arc::clone(c))).collect();
    if cancelled(){return Err(Veto::Cancelled);}
    let plan=region_plan(seed,neighbor,surrounding).map_err(|_|Veto::InvalidHalo)?;
    if cancelled(){return Err(Veto::Cancelled);}
    let plan=plan.ok_or(Veto::NoContainedSpring)?;
    // Não aloca a janela de prova fria se não há proposta no vizinho.
    for dz in -6..=6 {for dx in -6..=6 {
        if cancelled(){return Err(Veto::Cancelled);}
        let pos=midpoint.offset(dx,dz);
        original.entry(pos).or_insert_with(||Arc::new(generate_chunk(seed,pos)));
    }}
    // Os próprios halos de seleção pertencem a tiles distintas; somente
    // o miolo 3x3 recebe escrita. O piloto anterior não é recalculado.
    if plan.ready.iter().any(|(p,_)|neighbor.chebyshev(*p)>=2) {return Err(Veto::Overlap);}
    let mut candidate=original.clone();
    for chunk in &initial.chunks {
        if center.chebyshev(chunk.pos)>2 {return Err(Veto::Overlap);}
        candidate.insert(chunk.pos,Arc::new(chunk.clone()));
    }
    if cancelled(){return Err(Veto::Cancelled);}
    plan.apply(seed,&mut candidate).map_err(|_|Veto::InvalidHalo)?;
    if cancelled(){return Err(Veto::Cancelled);}
    let mut footprint=HashMap::new();
    for &(x,y,z,b,a) in initial.writes.iter().chain(&plan.proof.writes) {
        let pos=ChunkPos::from_world(x,z);
        if original[&pos].get(x.rem_euclid(CHUNK_SIZE),y,z.rem_euclid(CHUNK_SIZE))!=b
            || footprint.insert(IVec3::new(x,y,z),a).is_some() {return Err(Veto::Overlap);}
    }
    let mut checks=0;
    // A prova da chegada começa de ambos os lados. A terceira primeira
    // região é fria para AMBOS os miolos, inclusive com os saves reais.
    for prime in [center,neighbor,cold] {
        for reopened in [false,true] {
            if prime==cold && !reopened {continue;}
            for reverse in [false,true] {
                let profile=BORDER_CASES.with(|v|v.borrow().is_some());
                let start=if profile{crate::light::qa_light_profile_values()}else{None};
                let worker_start=WORKER_CASES.with(|v|v.borrow().is_some()).then(std::time::Instant::now);
                if let Err(reason)=compare_real_arrivals_window(seed,midpoint,6,prime,&original,&candidate,&footprint,reopened,reverse,STEPS+REGION_EXTRA_TICKS,cancelled) {
                    if reason==ArrivalFailure::Cancelled{return Err(Veto::Cancelled);}
                    println!("SPRING_PROVIDER_VETO seed={seed} neighbor={neighbor:?} prime={prime:?} reopened={reopened} reverse={reverse} reason={reason:?}");
                    return Err(Veto::Arrival{prime,reopened,reverse});
                }
                if let Some((count,old))=start{
                    let (new_count,new)=crate::light::qa_light_profile_values().unwrap();
                    BORDER_CASES.with(|v|v.borrow_mut().as_mut().unwrap().push((new_count-count,std::array::from_fn(|i|new[i]-old[i]))));
                }
                if let Some(t)=worker_start{WORKER_CASES.with(|v|v.borrow_mut().as_mut().unwrap().push(t.elapsed().as_secs_f64()*1000.));}
                checks+=1;
            }
        }
    }
    assert_eq!(checks,10);
    println!("SPRING_PROVIDER_PAIR_OK seed={seed} checks={checks} chunks=169 sources={} writes={} neighbor_writes={}",initial.sites+plan.proof.sites.len(),footprint.len(),plan.proof.writes.len());
    Ok((checks,tile_positions(neighbor).map(|p|(p,Arc::clone(&candidate[&p]))).collect()))
}

#[test]
#[ignore="preparação regional real (não altera streaming comum)"]
fn provider_regional_reabre_sem_dry_fallback_e_sem_republicar_edicao() {
    let initial=prepare_new_world(0).expect("piloto seed 0 admitido");
    let mut provider=Provider::from_pilot(42,1,initial).unwrap();
    let center=provider.center;
    let east=center.offset(5,0);
    let west=center.offset(-5,0);
    let stable=provider.ready.clone();
    assert_eq!(provider.ready.len(),25);
    assert_eq!(provider.status(provider.request(east)),Status::Pending);
    assert!(provider.get(provider.request(east)).is_none());
    assert!(provider.try_neighbor(center.offset(1,0)).is_none());
    // Identidade e posição têm de ser exatamente as da requisição.
    let req=provider.request(center);
    for wrong in [Request{world:43,..req},Request{seed:1,..req},Request{epoch:2,..req}] {
        assert_eq!(provider.status(wrong),Status::WrongIdentity);
        assert!(provider.get(wrong).is_none());
    }
    let result=provider.try_neighbor(east).unwrap();
    assert_eq!(result,Ok(10),"a coorte seed 0 leste tem prova conjunta real");
    assert_eq!(provider.try_neighbor(east),Some(result));
    assert!(provider.try_neighbor(west).is_none());
    assert_eq!(provider.status(provider.request(west)),Status::Pending);
    assert!(stable.iter().all(|(p,c)|Arc::ptr_eq(c,&provider.ready[p])));
    let (ready,veto,checks)=match result {
        Ok(n)=>{
            assert_eq!(n,10);
            assert_eq!(provider.ready.len(),50);
            assert!(tile_positions(east).all(|p|provider.status(provider.request(p))==Status::Ready));
            (25,0,n)
        },
        Err(reason)=>{
            println!("SPRING_PROVIDER_REFUSED reason={reason:?}");
            assert_eq!(provider.ready.len(),25);
            for p in tile_positions(east) {
                assert_eq!(provider.status(provider.request(p)),Status::Veto(reason));
                assert!(provider.get(provider.request(p)).is_none());
            }
            (0,25,0)
        }
    };
    let mut w=World::new(provider.seed);
    let source=provider.initial.writes.iter().find_map(|&(x,y,z,b,a)|
        (matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).unwrap();
    let src=ChunkPos::from_world(source.x,source.z);
    let src_req=provider.request(src);
    assert!(!provider.publish(&mut w,Request{epoch:2,..src_req},provider.get(src_req).unwrap()));
    assert!(!provider.publish(&mut w,provider.request(west),provider.get(src_req).unwrap()));
    assert_eq!(w.chunk_count(),0);
    // Exercita a inserção utilizada no streaming real e a máscara de
    // reabertura DVXL, nunca a força a sobrescrever chunk já editado.
    assert!(provider.publish(&mut w,src_req,provider.get(src_req).unwrap()));
    assert_eq!(w.get_block(source),WATER);
    w.set_block(source,AIR);
    let saved=world_to_bytes(&w);
    let mut w=world_from_bytes(&saved).unwrap();
    let bytes=w.chunk(src).unwrap().blocks().to_vec();
    assert!(!provider.publish(&mut w,src_req,provider.get(src_req).unwrap()));
    assert_eq!(w.chunk(src).unwrap().blocks(),bytes);
    assert_eq!(w.get_block(source),AIR);
    let mut ordered:Vec<_>=provider.ready.keys().copied().filter(|p|*p!=src).collect();
    ordered.sort_unstable_by_key(|p|(p.z,p.x));
    ordered.reverse();
    for p in ordered {let req=provider.request(p);assert!(provider.publish(&mut w,req,provider.get(req).unwrap()));}
    assert_eq!(w.get_block(source),AIR);
    assert_eq!(w.chunk_count(),25+ready);
    println!("SPRING_PROVIDER_STATE_OK initial=25 adjacent_ready={ready} adjacent_veto={veto} checks={checks} pending=25 identity_refused=3 stale_refused=2 edited_wins=1 reopen=1 initial_unchanged=25");
}

#[test]
#[ignore="matriz real de outros vizinhos cardinais; primeira admissão ou nenhum"]
fn provider_regional_matriz_cardinal() {
    let mut accepted = None;
    for (dx,dz) in [(-5,0),(0,-5),(0,5)] {
        let initial=prepare_new_world(0).expect("piloto seed 0");
        let center=ChunkPos::from_world(initial.spawn.0,initial.spawn.2);
        let mut provider=Provider::from_pilot(100+(dx+5) as u128*11+(dz+5) as u128,1,initial).unwrap();
        let neighbor=center.offset(dx,dz);
        let before=provider.ready.clone();
        let result=provider.try_neighbor(neighbor).unwrap();
        assert!(before.iter().all(|(p,c)|Arc::ptr_eq(c,&provider.ready[p])));
        println!("SPRING_PROVIDER_CARDINAL dx={dx} dz={dz} result={result:?}");
        if let Ok(checks)=result {
            assert_eq!(checks,10);
            assert_eq!(provider.ready.len(),50);
            let mut w=World::new(provider.seed);
            let mut arrived=0;
            let mut order:Vec<_>=provider.ready.keys().copied().collect();
            order.sort_unstable_by_key(|p| (p.z,p.x));
            order.reverse();
            for p in order {
                let req=provider.request(p);
                assert!(provider.publish(&mut w,req,provider.get(req).unwrap()));arrived+=1;
            }
            assert_eq!(arrived,50);
            let before:HashMap<_,_>=w.chunks().filter(|c|c.edited).map(|c|(c.pos,c.blocks().to_vec())).collect();
            let bytes=world_to_bytes(&w);
            let mut restored=world_from_bytes(&bytes).unwrap();
            let mut protected=0;
            for &p in provider.ready.keys() {
                let req=provider.request(p);
                if before.contains_key(&p) {
                    assert!(!provider.publish(&mut restored,req,provider.get(req).unwrap()));protected+=1;
                } else {
                    assert!(provider.publish(&mut restored,req,provider.get(req).unwrap()));
                }
            }
            assert_eq!(restored.chunk_count(),50);
            assert_eq!(protected,before.len());
            assert!(before.iter().all(|(p,ids)|restored.chunk(*p).unwrap().blocks()==ids));
            println!("SPRING_PROVIDER_READY_REOPEN_OK dx={dx} dz={dz} arrived={arrived} edited_protected={protected} checks={checks}");
            accepted=Some((dx,dz));break;
        } else {
            assert_eq!(provider.ready.len(),25);
            assert!(tile_positions(neighbor).all(|p|matches!(provider.status(provider.request(p)),Status::Veto(_)) && provider.get(provider.request(p)).is_none()));
        }
    }
    println!("SPRING_PROVIDER_CARDINAL_COMPLETE accepted={accepted:?}");
}

#[cfg(feature="render")]
pub(super) fn app_ready_pair()->(PreparedSpringWorld,HashMap<ChunkPos,Arc<Chunk>>,HashMap<IVec3,BlockId>) {
    let mut provider=Provider::from_pilot(91,1,prepare_new_world(0).unwrap()).unwrap();
    let east=provider.center.offset(5,0);
    assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    let mut footprint=HashMap::new();
    for (pos,c) in &provider.ready {
        let natural=generate_chunk(provider.seed,*pos);
        let (ox,oz)=pos.origin();let n=CHUNK_SIZE as usize;
        for (i,(&b,&a)) in natural.blocks().iter().zip(c.blocks()).enumerate() {
            if a!=b {
                let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                assert!(is_water(a));assert!(footprint.insert(p,a).is_none());
            }
        }
    }
    assert_eq!(footprint.len(),155);
    (provider.initial,provider.ready,footprint)
}

#[path = "spring_cohort_profile_fixture.rs"]
mod spring_cohort_profile_fixture;

#[path = "spring_background_fixture.rs"]
pub(crate) mod spring_background_fixture;


#[test]
#[ignore="cancelamento cooperativo no começo e durante prova real"]
fn provider_cancellation_never_caches_partial_or_veto(){
    let mut provider=Provider::from_pilot(42,1,prepare_new_world(0).unwrap()).unwrap();
    let east=provider.center.offset(5,0);
    let before=provider.ready.clone();
    let calls=std::cell::Cell::new(0usize);
    let start=std::time::Instant::now();
    assert_eq!(provider.try_neighbor_cancellable(east,&||{
        calls.set(calls.get()+1);calls.get()>=230
    }),Some(Err(Veto::Cancelled)));
    assert_eq!(calls.get(),230);
    let elapsed=start.elapsed().as_secs_f64()*1000.;
    assert_eq!(provider.ready.len(),25);assert!(provider.attempted.is_none());
    assert!(provider.ready.iter().all(|(p,c)|Arc::ptr_eq(c,&before[p])));
    assert!(tile_positions(east).all(|p|provider.status(provider.request(p))==Status::Pending));
    assert_eq!(provider.try_neighbor(east),Some(Ok(10)));
    assert_eq!(provider.ready.len(),50);
    let mut veto=Provider::from_pilot(43,1,prepare_new_world(0).unwrap()).unwrap();
    assert_eq!(veto.try_neighbor(veto.center.offset(-5,0)),Some(Err(Veto::NoContainedSpring)));
    assert_eq!(veto.ready.len(),25);
    println!("SPRING_COOPERATIVE_CANCEL_OK checkpoints=230 pending=25 immutable=25 retry=50 genuine_veto=1 cancelled_work_ms={elapsed:.3}");
}

#[test]
fn provider_final_slices_exact_first_error() {
    let pos=ChunkPos::new(-2,3);let (ox,oz)=pos.origin();
    let p=|x,y,z|IVec3::new(ox+x,y,oz+z);
    let mut original_chunk=Chunk::new(pos);
    original_chunk.set(3,4,5,STONE);
    original_chunk.set(4,4,5,STONE);
    let original=HashMap::from([(pos,Arc::new(original_chunk.clone()))]);
    let footprint=HashMap::from([(p(3,4,5),WATER),(p(4,4,5),WATER),
        (p(0,-1,0),WATER),(p(0,WORLD_HEIGHT,0),WATER)]);
    let mut candidate=original_chunk.clone();
    candidate.set(3,4,5,WATER);candidate.set(4,4,5,WATER);
    let world=|c:Chunk|World::spring_probe_from_chunks(0,vec![c]);
    let check=|a:Chunk,b:Chunk,expected:Result<(),ArrivalFailure>|{
        let a=world(a);let b=world(b);
        let old=verify_final_arrivals(&a,&b,&original,&footprint,false,&||false);
        let new=verify_final_arrivals(&a,&b,&original,&footprint,true,&||false);
        assert_eq!(old,new);assert_eq!(new,expected);
    };
    check(original_chunk.clone(),candidate.clone(),Ok(()));
    for xyz in [(0,0,0),(2,4,5),(3,4,5),(4,4,5),(5,4,5),(15,WORLD_HEIGHT-1,15)] {
        let (x,y,z)=xyz;let mut bad=candidate.clone();bad.set(x,y,z,DIRT);
        check(original_chunk.clone(),bad,Err(ArrivalFailure::FinalBlock{at:p(x,y,z)}));
    }
    let mut a=original_chunk.clone();a.set(3,4,5,DIRT);
    let mut b=candidate.clone();b.set(5,4,5,DIRT);
    check(a,b,Err(ArrivalFailure::FinalBlock{at:p(3,4,5)}));
    let mut b=candidate;b.set(2,4,5,DIRT);b.set(3,4,5,DIRT);
    check(original_chunk,b,Err(ArrivalFailure::FinalBlock{at:p(2,4,5)}));
    println!("SPRING_FINAL_SLICES_EXACT_OK correct=1 errors=8 adjacent=2 out_of_y=2 negative_chunk=1");
}

#[test]
#[ignore="A/B final de dez chegadas reais na janela 169; solver inalterado"]
fn provider_final_slices_ab_ten_real_arrivals(){
    use std::time::Instant;
    let mut provider=Provider::from_pilot(42,1,prepare_new_world(0).unwrap()).unwrap();
    let center=provider.center.offset(5,0);
    FINAL_VERIFY_AB.with(|v|*v.borrow_mut()=Some(Vec::new()));
    let start=Instant::now();
    assert_eq!(provider.try_neighbor(center),Some(Ok(10)));
    let total_ms=start.elapsed().as_secs_f64()*1000.;
    let pairs=FINAL_VERIFY_AB.with(|v|v.borrow_mut().take().unwrap());
    assert_eq!(pairs.len(),10);assert_eq!(provider.ready.len(),50);
    let mut old:Vec<_>=pairs.iter().map(|p|p.0).collect();
    let mut new:Vec<_>=pairs.iter().map(|p|p.1).collect();
    old.sort_by(f64::total_cmp);new.sort_by(f64::total_cmp);
    let old_p50=(old[4]+old[5])/2.;let new_p50=(new[4]+new[5])/2.;
    let gain=1.-new_p50/old_p50;
    for (i,(a,b)) in pairs.iter().enumerate(){println!("SPRING_FINAL_SLICES_PAIR case={i} old_ms={a:.3} new_ms={b:.3}");}
    println!("SPRING_FINAL_SLICES_CPU_OK cases=10 chunks=169 old_p50_ms={old_p50:.3} new_p50_ms={new_p50:.3} gain_pct={:.2} old_max_ms={:.3} new_max_ms={:.3} combined_proof_ms={total_ms:.3}",gain*100.,old[9],new[9]);
    assert!(gain>=0.15,"ganho mínimo de 15% apenas no verificador final");
    assert!(new[9]<=old[9],"sem piorar pior amostra");
}

#[test]
#[ignore="perfil interno de relight durante prova seed0"]
fn provider_proof_light_hotspot(){
    use crate::light::{qa_light_profile_start,qa_light_profile_finish};
    let mut p=Provider::from_pilot(42,1,prepare_new_world(0).unwrap()).unwrap();
    qa_light_profile_start();
    let t=std::time::Instant::now();
    assert_eq!(p.try_neighbor(p.center.offset(5,0)),Some(Ok(10)));
    let total=t.elapsed().as_secs_f64()*1000.;
    let (calls,times)=qa_light_profile_finish();
    for (name,ms) in ["reset","sky_seed","emissive_seed","border_seed","sky_propagate","block_propagate"].into_iter().zip(times){
        println!("SPRING_LIGHT_HOTSPOT phase={name} ms={ms:.3}");
    }
    println!("SPRING_LIGHT_HOTSPOT_OK calls={calls} full_proof_ms={total:.3}");
}

#[test]
#[ignore="A/B seed_border de dez chegadas reais mais veto"]
fn provider_border_seed_ab_ten_arrivals(){
    use crate::light::{qa_light_profile_start,qa_light_profile_finish,qa_border_fast};
    let run=|fast:bool|{
        let mut p=Provider::from_pilot(42,1,prepare_new_world(0).unwrap()).unwrap();
        qa_border_fast(fast);qa_light_profile_start();
        BORDER_CASES.with(|v|*v.borrow_mut()=Some(Vec::new()));
        BORDER_TRACE.with(|v|*v.borrow_mut()=Some(Vec::new()));
        let t=std::time::Instant::now();
        assert_eq!(p.try_neighbor(p.center.offset(5,0)),Some(Ok(10)));
        let total=t.elapsed().as_secs_f64()*1000.;
        let stats=qa_light_profile_finish();qa_border_fast(false);
        let cases=BORDER_CASES.with(|v|v.borrow_mut().take().unwrap());
        let trace=BORDER_TRACE.with(|v|v.borrow_mut().take().unwrap());
        assert_eq!(cases.len(),10);assert_eq!(trace.len(),10);
        (p,cases,trace,stats,total)
    };
    let (a,old,a_trace,a_stats,a_ms)=run(false);
    let (b,new,b_trace,b_stats,b_ms)=run(true);
    assert_eq!(a.ready.len(),50);assert_eq!(b.ready.len(),50);
    for (pos,aa) in &a.ready{
        let bb=&b.ready[pos];assert_eq!(aa.blocks(),bb.blocks());assert_eq!(aa.sky_light(),bb.sky_light());
        assert_eq!(aa.block_light(),bb.block_light());assert_eq!(aa.river_columns(),bb.river_columns());
        assert_eq!(aa.aquifer_perimeter(),bb.aquifer_perimeter());
    }
    let p50=|rows:Vec<(usize,[f64;6])>|{let mut v:Vec<_>=rows.iter().map(|a|a.1[3]).collect();v.sort_by(f64::total_cmp);(v[4]+v[5])/2.};
    let (old,new)=(p50(old),p50(new));let gain=1.-new/old;
    let trace_equal=a_trace==b_trace;
    println!("SPRING_BORDER_AB old_p50_ms={old:.3} new_p50_ms={new:.3} gain_pct={:.2} old_calls={} new_calls={} old_proof_ms={a_ms:.3} new_proof_ms={b_ms:.3} trace_equal={trace_equal}",gain*100.,a_stats.0,b_stats.0);
    let mut veto=Provider::from_pilot(43,1,prepare_new_world(0).unwrap()).unwrap();
    qa_border_fast(true);
    assert_eq!(veto.try_neighbor(veto.center.offset(-5,0)),Some(Err(Veto::NoContainedSpring)));
    qa_border_fast(false);assert_eq!(veto.ready.len(),25);
    println!("SPRING_BORDER_VETO_OK ready=25");
    assert!(gain>=0.15);assert!(trace_equal);
}
