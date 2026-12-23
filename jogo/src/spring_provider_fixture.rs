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
                if let Err(reason)=compare_real_arrivals_window(seed,midpoint,6,prime,&original,&candidate,&footprint,reopened,reverse,STEPS+REGION_EXTRA_TICKS,cancelled) {
                    if reason==ArrivalFailure::Cancelled{return Err(Veto::Cancelled);}
                    println!("SPRING_PROVIDER_VETO seed={seed} neighbor={neighbor:?} prime={prime:?} reopened={reopened} reverse={reverse} reason={reason:?}");
                    return Err(Veto::Arrival{prime,reopened,reverse});
                }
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

#[cfg(test)]
#[path = "spring_multicohort_fixture.rs"]
mod spring_multicohort_fixture;
