//! Produtor descartável, limitado a uma coorte axial certificada.
//! Uma solicitação Pending do lane inicia o trabalho; nenhum trabalho de
//! geração/prova/descriptor ocorre na thread interativa ou no lane.
//! A sessão só aceita resultados da própria identidade; cancelamento
//! impede entrega, sem aguardar a prova; cancelamento cooperativo preserva Ready anterior.
use super::*;
use super::spring_cohort_profile_fixture::Descriptor;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
use super::spring_cohort_profile_fixture::{CohortError,pack,unpack,require_same};
use crate::spring_runtime::{Identity,Snapshot,Publisher,PROVIDER_RECIPE};
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
use crate::{spring_runtime::SpringLane,spring_profile_fixture::ProfileIdentity};
use std::sync::{atomic::{AtomicU8,AtomicBool,AtomicUsize,Ordering},mpsc};
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
use std::sync::{atomic::AtomicU64,Mutex};
use std::time::Instant;

// Mesmo que a sessão seja abandonada no meio da prova, outra sessão
// não pode criar uma segunda prova (a atual pode terminar sem publicar).
static PROOF_WORKER:AtomicBool=AtomicBool::new(false);
struct Permit;
impl Drop for Permit{fn drop(&mut self){PROOF_WORKER.store(false,Ordering::Release);}}
impl Permit{
    fn acquire()->Option<Self>{PROOF_WORKER.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).ok().map(|_|Self)}
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const MAX_SPR3:usize=34*1024*1024;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
#[derive(Debug,PartialEq,Eq)]
pub(crate) enum RestoreError{Header,Identity,Revision,Checksum,Inner(CohortError),Admission,Cancelled,Busy,Worker,World}

#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
fn pack_spr3(identity:Identity,d:&Descriptor,world:&World)->Option<Vec<u8>>{
    pack_spr3_payload(identity,d,&world_to_bytes(world))
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
fn pack_spr3_payload(identity:Identity,d:&Descriptor,payload:&[u8])->Option<Vec<u8>>{
    if identity.world==0||identity.profile_epoch==0||identity.recipe!=PROVIDER_RECIPE{return None;}
    let inner=pack(ProfileIdentity{world_id:identity.world,seed:identity.seed},d,payload).ok()?;
    let mut bytes=b"SPR3".to_vec();
    bytes.extend_from_slice(&identity.profile_epoch.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    bytes.extend_from_slice(&inner);
    bytes.extend_from_slice(crate::updater::sha256_hex(&bytes).as_bytes());
    Some(bytes)
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
fn decode_spr3(raw:&[u8],identity:Identity)->Result<(Descriptor,&[u8]),RestoreError>{
    // Validação dos bytes e da identidade antes de qualquer prova de
    // geração. O checksum é integridade, não autenticação contra quem
    // pode reescrever o save e recalcular digest.
    if identity.world==0||identity.profile_epoch==0||identity.recipe!=PROVIDER_RECIPE{return Err(RestoreError::Identity);}
    if raw.len()<84||raw.len()>MAX_SPR3||!raw.starts_with(b"SPR3"){return Err(RestoreError::Header);}
    let (body,digest)=raw.split_at(raw.len()-64);
    if body[4..12]!=identity.profile_epoch.to_le_bytes(){return Err(RestoreError::Identity);}
    if body[12..20]!=1u64.to_le_bytes(){return Err(RestoreError::Revision);}
    if crate::updater::sha256_hex(body).as_bytes()!=digest{return Err(RestoreError::Checksum);}
    unpack(&body[20..],ProfileIdentity{world_id:identity.world,seed:identity.seed}).map_err(RestoreError::Inner)
}

// Certificado em RAM, propriedade da bancada de uma sessão. Nenhum
// lookup por hash apenas: exige identidade, descriptor e TODOS os bytes
// SPR3 iguais ao documento previamente validado e provado. Não armazena
// World mutável. Só o worker toca o mutex; cancelar apenas muda epoch.
// Após encerrar o processo/cache, nenhuma confiança é restaurada do disco.
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
const MAX_CACHED_RAW:usize=8*1024*1024;
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
struct CertificateEntry{
    epoch:u64,identity:Identity,descriptor:Descriptor,raw:Vec<u8>,snapshot:Arc<Snapshot>,
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
struct CertificateCache{
    epoch:AtomicU64,slot:Mutex<Option<CertificateEntry>>,
    hits:AtomicUsize,misses:AtomicUsize,inserts:AtomicUsize,evictions:AtomicUsize,
    payload:AtomicUsize,peak_payload:AtomicUsize,
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
impl CertificateCache{
    fn new()->Arc<Self>{
        Arc::new(Self{epoch:AtomicU64::new(1),slot:Mutex::new(None),hits:AtomicUsize::new(0),
            misses:AtomicUsize::new(0),inserts:AtomicUsize::new(0),evictions:AtomicUsize::new(0),
            payload:AtomicUsize::new(0),peak_payload:AtomicUsize::new(0)})
    }
    fn invalidate(&self){let _=self.epoch.fetch_update(Ordering::AcqRel,Ordering::Acquire,|x|x.checked_add(1));}
    fn epoch(&self)->u64{self.epoch.load(Ordering::Acquire)}
    fn lookup(&self,epoch:u64,identity:Identity,d:&Descriptor,raw:&[u8])->Option<Arc<Snapshot>>{
        let mut slot=self.slot.lock().ok()?;
        if self.epoch()==epoch&&slot.as_ref().is_some_and(|e|
            e.epoch==epoch&&e.identity==identity&&e.descriptor==*d&&e.raw==raw){
            self.hits.fetch_add(1,Ordering::Relaxed);
            return slot.as_ref().map(|e|Arc::clone(&e.snapshot));
        }
        self.misses.fetch_add(1,Ordering::Relaxed);
        if slot.take().is_some(){self.evictions.fetch_add(1,Ordering::Relaxed);}
        self.payload.store(0,Ordering::Release);
        None
    }
    fn insert_proven(&self,epoch:u64,identity:Identity,d:&Descriptor,raw:&[u8],snapshot:&Arc<Snapshot>){
        if raw.len()>MAX_CACHED_RAW{return;}
        let Ok(mut slot)=self.slot.lock()else{return;};
        if self.epoch()!=epoch||epoch==u64::MAX{return;}
        let bytes=raw.len()+snapshot.qa_payload_bytes();
        if slot.replace(CertificateEntry{epoch,identity,descriptor:d.clone(),raw:raw.to_vec(),snapshot:Arc::clone(snapshot)}).is_some(){
            self.evictions.fetch_add(1,Ordering::Relaxed);
        }
        self.inserts.fetch_add(1,Ordering::Relaxed);
        self.payload.store(bytes,Ordering::Release);
        self.peak_payload.fetch_max(bytes,Ordering::Relaxed);
    }
    fn stats(&self)->[usize;6]{
        [self.hits.load(Ordering::Relaxed),self.misses.load(Ordering::Relaxed),
            self.inserts.load(Ordering::Relaxed),self.evictions.load(Ordering::Relaxed),
            self.payload.load(Ordering::Acquire),self.peak_payload.load(Ordering::Relaxed)]
    }
}

// Recuperação independente do objeto Produced (QA). O slot persistido
// ainda é SPR3/SPR2/DVXL intacto, a prova pesada e os checksums ocorrem
// numa thread e o resultado não entra no lane antes da verificação.
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
pub(crate) struct Restored {
    identity:Identity, descriptor:Descriptor, pub(crate) world:World,
    snapshot:Arc<Snapshot>, cancelled:Arc<AtomicBool>, pub(crate) proof_ms:f64, cache_hit:bool,
    #[cfg(feature="qa-spring-runtime-persistence")] verified_raw:Vec<u8>,
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
impl Restored{
    fn lane(&self,expected:Identity,stream_epoch:u64)->Option<(SpringLane,Publisher)>{
        if expected!=self.identity||self.cancelled.load(Ordering::Acquire){return None;}
        SpringLane::new_restored(Arc::clone(&self.snapshot),stream_epoch)
    }
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn bounded_lane(&self,expected:Identity,epoch:u64)->Option<SpringLane>{
        if expected!=self.identity||self.cancelled.load(Ordering::Acquire){return None;}
        SpringLane::new_bounded_restored(Arc::clone(&self.snapshot),epoch,self.descriptor.center(),self.descriptor.neighbor()).map(|(lane,_)|lane)
    }
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn center(&self)->ChunkPos{self.descriptor.center()}
    /// O payload exato pertence à prova concluída, não é reconstruído
    /// pelo World incompleto nem lido de um arquivo que mudou.
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn verified_game_payload(&self,raw:&[u8])->Option<&[u8]>{
        if self.cancelled.load(Ordering::Acquire)||self.verified_raw!=raw{return None;}
        let (descriptor,payload)=decode_spr3(&self.verified_raw,self.identity).ok()?;
        (descriptor==self.descriptor).then_some(payload)
    }
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn repack_full_game(&self,payload:&[u8])->Option<Vec<u8>>{
        if self.cancelled.load(Ordering::Acquire){return None;}
        let game=crate::save::game_from_bytes(payload).ok()?;
        if game.base_seed!=self.identity.seed||game.dimension!=Dimension::Overworld||game.player.is_none(){return None;}
        let raw=pack_spr3_payload(self.identity,&self.descriptor,payload)?;
        let (d,inner)=decode_spr3(&raw,self.identity).ok()?;
        (d==self.descriptor&&inner==payload).then_some(raw)
    }
    pub(crate) fn pack(&self)->Option<Vec<u8>>{pack_spr3(self.identity,&self.descriptor,&self.world)}
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
pub(crate) struct Restore {
    identity:Identity, cancelled:Arc<AtomicBool>, proof_started:Arc<AtomicBool>,
    results:mpsc::Receiver<Result<Restored,RestoreError>>, taken:bool, cache:Option<Arc<CertificateCache>>,
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
impl Restore {
    pub(crate) fn start(raw:Vec<u8>,identity:Identity)->Result<Self,RestoreError>{
        Self::start_inner(raw,identity,None)
    }
    fn start_cached(raw:Vec<u8>,identity:Identity,cache:Arc<CertificateCache>)->Result<Self,RestoreError>{
        Self::start_inner(raw,identity,Some(cache))
    }
    fn start_inner(raw:Vec<u8>,identity:Identity,cache:Option<Arc<CertificateCache>>)->Result<Self,RestoreError>{
        if raw.len()<84||raw.len()>MAX_SPR3{return Err(RestoreError::Header);}
        if identity.world==0||identity.profile_epoch==0||identity.recipe!=PROVIDER_RECIPE{return Err(RestoreError::Identity);}
        let permit=Permit::acquire().ok_or(RestoreError::Busy)?;
        let cancelled=Arc::new(AtomicBool::new(false));let stopped=Arc::clone(&cancelled);
        let proof_started=Arc::new(AtomicBool::new(false));let started=Arc::clone(&proof_started);
        let (send,results)=mpsc::sync_channel(1);
        let cache_worker=cache.clone();
        let cache_epoch=cache_worker.as_ref().map(|c|c.epoch()).unwrap_or(0);
        std::thread::Builder::new().name("qa-spring-restore".into()).spawn(move||{
            let _permit=permit;
            let check=||if stopped.load(Ordering::Acquire){Err(RestoreError::Cancelled)}else{Ok(())};
            let restore=||->Result<Restored,RestoreError>{
                check()?;
                let (descriptor,inner)=decode_spr3(&raw,identity)?;
                let world=world_from_bytes(inner).map_err(|_|RestoreError::World)?;
                check()?;
                if let Some(cache)=&cache_worker{
                    if let Some(snapshot)=cache.lookup(cache_epoch,identity,&descriptor,&raw){
                        check()?;
                        return Ok(Restored{identity,descriptor,world,snapshot,cancelled:Arc::clone(&stopped),proof_ms:0.,cache_hit:true,#[cfg(feature="qa-spring-runtime-persistence")] verified_raw:raw});
                    }
                }
                started.store(true,Ordering::Release);
                let start=Instant::now();
                let initial=prepare_new_world(identity.seed).map_err(|_|RestoreError::Admission)?;
                check()?;
                let mut provider=Provider::from_pilot(identity.world,identity.profile_epoch,initial).ok_or(RestoreError::Admission)?;
                if provider.center!=descriptor.center(){return Err(RestoreError::Admission);}
                match provider.try_neighbor_cancellable(descriptor.neighbor(),&||stopped.load(Ordering::Acquire)){
                    Some(Ok(10))=>(),
                    Some(Err(Veto::Cancelled))=>return Err(RestoreError::Cancelled),
                    _=>return Err(RestoreError::Admission),
                }
                check()?;
                require_same(&provider,&descriptor).map_err(RestoreError::Inner)?;
                check()?;
                let snapshot=Snapshot::qa_certified(identity,1,provider.ready,HashSet::new());
                if let Some(cache)=&cache_worker{
                    check()?;cache.insert_proven(cache_epoch,identity,&descriptor,&raw,&snapshot);
                }
                Ok(Restored{identity,descriptor,world,snapshot,cancelled:Arc::clone(&stopped),
                    proof_ms:start.elapsed().as_secs_f64()*1000.,cache_hit:false,#[cfg(feature="qa-spring-runtime-persistence")] verified_raw:raw})
            };
            let result=restore();
            if !stopped.load(Ordering::Acquire){let _=send.try_send(result);}
        }).map_err(|_|RestoreError::Worker)?;
        Ok(Self{identity,cancelled,proof_started,results,taken:false,cache})
    }
    pub(crate) fn take(&mut self,expected:Identity)->Option<Result<Restored,RestoreError>>{
        if self.taken||expected!=self.identity||self.cancelled.load(Ordering::Acquire){return None;}
        let result=self.results.try_recv().ok()?;
        self.taken=true;Some(result)
    }
    pub(crate) fn cancel(&self){
        if !self.cancelled.swap(true,Ordering::AcqRel){
            if let Some(cache)=&self.cache{cache.invalidate();}
        }
    }
}
#[cfg(any(test,feature="qa-spring-runtime-persistence"))]
impl Drop for Restore{fn drop(&mut self){if !self.taken{self.cancel();}}}

pub(crate) struct Produced {
    snapshot:Arc<Snapshot>,
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    descriptor:Option<Descriptor>,
    identity:Identity,
    cancelled:Arc<AtomicBool>,
    pub(crate) proof_ms:f64,
    pub(crate) ready:bool,
}
impl Produced {
    pub(crate) fn publish(&self,publisher:&Publisher)->bool{!self.cancelled.load(Ordering::Acquire)&&publisher.try_publish(Arc::clone(&self.snapshot))}
    // Executar fora do frame. Esta é associação QA a um DVXL, não save comum.
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    pub(crate) fn pack(&self,world:&World)->Option<Vec<u8>>{
        pack_spr3(self.identity,self.descriptor.as_ref()?,world)
    }
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn pack_full_game(&self,payload:&[u8])->Option<Vec<u8>>{
        if self.cancelled.load(Ordering::Acquire){return None;}
        let game=crate::save::game_from_bytes(payload).ok()?;
        if game.base_seed!=self.identity.seed||game.dimension!=Dimension::Overworld||game.player.is_none(){return None;}
        pack_spr3_payload(self.identity,self.descriptor.as_ref()?,payload)
    }
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    pub(crate) fn reopen(&self,raw:&[u8],identity:Identity)->Option<World>{
        if !self.verifies(raw,identity){return None;}
        let (_,inner)=unpack(&raw[20..raw.len()-64],ProfileIdentity{world_id:identity.world,seed:identity.seed}).ok()?;
        world_from_bytes(inner).ok()
    }
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    pub(crate) fn verifies(&self,raw:&[u8],identity:Identity)->bool{
        if identity!=self.identity{return false;}
        let Some(expected)=self.descriptor.as_ref()else{return false;};
        decode_spr3(raw,identity).is_ok_and(|(d,_)|d==*expected)
    }
}
pub(crate) struct Producer{
    identity:Identity,
    center:ChunkPos,
    state:Arc<AtomicU8>,
    cancelled:Arc<AtomicBool>,
    requests:mpsc::SyncSender<()>,
    results:mpsc::Receiver<Produced>,
    accepted:Arc<AtomicUsize>,
    duplicate:Arc<AtomicUsize>,
}
impl Producer {
    pub(crate) fn new(identity:Identity,initial:PreparedSpringWorld)->Option<(Self,Arc<Snapshot>)>{
        if identity.seed!=initial.seed || identity.recipe!=PROVIDER_RECIPE{return None;}
        let mut provider=Provider::from_pilot(identity.world,identity.profile_epoch,initial)?;
        let permit=Permit::acquire()?;
        let center=provider.center.offset(5,0); // única coorte comprovada nesta bancada
        let first=Snapshot::qa_certified(identity,0,provider.ready.clone(),HashSet::new());
        let state=Arc::new(AtomicU8::new(0));let cancelled=Arc::new(AtomicBool::new(false));
        let stopped=Arc::clone(&cancelled);let stage=Arc::clone(&state);
        let (requests,rx)=mpsc::sync_channel(1);let (tx,results)=mpsc::sync_channel(1);
        std::thread::Builder::new().name("qa-spring-proof".into()).spawn(move||{
            let _permit=permit;
            if rx.recv().is_err()||stopped.load(Ordering::Acquire){return;}
            stage.store(3,Ordering::Release); // prova realmente iniciada
            let start=Instant::now();
            let Some(decision)=provider.try_neighbor_cancellable(center,&||stopped.load(Ordering::Acquire))else{return;};
            if stopped.load(Ordering::Acquire)||decision==Err(Veto::Cancelled){return;}
            let ready=decision==Ok(10);
            let descriptor=if ready {Descriptor::from_provider(&provider).ok()}else{None};
            // Se a associação falhar, não publicar artefato parcialmente certificado.
            if ready&&descriptor.is_none(){return;}
            let veto=if ready{HashSet::new()}else{tile_positions(center).collect()};
            let snapshot=Snapshot::qa_certified(identity,1,provider.ready,veto);
            let proof_ms=start.elapsed().as_secs_f64()*1000.;
            if !stopped.load(Ordering::Acquire){
                stage.store(2,Ordering::Release);
                let _=tx.try_send(Produced{snapshot,#[cfg(any(test,feature="qa-spring-runtime-persistence"))] descriptor,identity,cancelled:Arc::clone(&stopped),proof_ms,ready});
            }
        }).ok()?;
        Some((Self{identity,center,state,cancelled,requests,results,accepted:Arc::new(AtomicUsize::new(0)),
            duplicate:Arc::new(AtomicUsize::new(0))},first))
    }
    pub(crate) fn demand(&self)->Box<dyn Fn(ChunkPos)+Send>{
        let center=self.center;let state=Arc::clone(&self.state);
        let cancelled=Arc::clone(&self.cancelled);let requests=self.requests.clone();
        let accepted=Arc::clone(&self.accepted);let duplicate=Arc::clone(&self.duplicate);
        Box::new(move|pos|{
            if cancelled.load(Ordering::Acquire)||center.chebyshev(pos)>2{return;}
            if state.compare_exchange(0,1,Ordering::AcqRel,Ordering::Acquire).is_err(){
                duplicate.fetch_add(1,Ordering::Relaxed);return;
            }
            if requests.try_send(()).is_ok(){accepted.fetch_add(1,Ordering::Relaxed);}
        })
    }
    pub(crate) fn take(&self,expected:Identity)->Option<Produced>{
        if self.cancelled.load(Ordering::Acquire)||expected!=self.identity{return None;}
        self.results.try_recv().ok().filter(|p|p.identity==expected)
    }
    pub(crate) fn stats(&self)->(usize,usize){
        (self.accepted.load(Ordering::Relaxed),self.duplicate.load(Ordering::Relaxed))
    }
    pub(crate) fn cancel(&self){
        if !self.cancelled.swap(true,Ordering::AcqRel)&&self.state.load(Ordering::Acquire)==0{
            let _=self.requests.try_send(()); // acorda worker ocioso para terminar
        }
    }
}
impl Drop for Producer{fn drop(&mut self){self.cancel();}}

#[test]
#[ignore="cancelar worker QA em execução e recuperar a licença global"]
fn provider_background_cancel_live_worker_releases_permit(){
    let initial=prepare_new_world(0).unwrap();
    let identity=Identity{world:42,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let (producer,_snapshot)=Producer::new(identity,initial.clone()).unwrap();
    let pos=producer.center;producer.demand()(pos);
    let start=Instant::now();
    while producer.state.load(Ordering::Acquire)!=3{
        assert!(start.elapsed()<std::time::Duration::from_secs(5));
        std::thread::yield_now();
    }
    let cancel=Instant::now();
    producer.cancel();
    let cancel_ms=cancel.elapsed().as_secs_f64()*1000.;
    while PROOF_WORKER.load(Ordering::Acquire){
        assert!(cancel.elapsed()<std::time::Duration::from_secs(5));
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let exit_ms=cancel.elapsed().as_secs_f64()*1000.;
    assert!(producer.take(identity).is_none());
    assert!(producer.take(Identity{world:43,..identity}).is_none());
    let foreign=Identity{world:43,..identity};
    let (next,_)=Producer::new(foreign,initial).unwrap();
    assert!(next.take(identity).is_none());
    next.cancel();
    while PROOF_WORKER.load(Ordering::Acquire){
        assert!(cancel.elapsed()<std::time::Duration::from_secs(5));
        std::thread::yield_now();
    }
    println!("SPRING_COOPERATIVE_WORKER_OK started=1 cancelled=1 stale=1 next_world=1 cap=1 cancel_ms={cancel_ms:.4} worker_exit_ms={exit_ms:.3}");
}

#[test]
#[ignore="SPR3 reata em worker independente, duas reaberturas reais e negativas"]
fn provider_spr3_independent_restore_two_reopens(){
    use crate::spring_runtime::Event;
    let identity=Identity{world:42,seed:0,profile_epoch:7,recipe:PROVIDER_RECIPE};
    let initial=prepare_new_world(0).unwrap();
    let center=ChunkPos::from_world(initial.spawn.0,initial.spawn.2);let east=center.offset(5,0);
    let removed:Vec<_>=initial.written_blocks().iter().filter_map(|&(x,y,z,b,a)|
        (matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
    assert_eq!(removed.len(),2);
    let mut world=World::new(0);
    for chunk in initial.initial_chunks(){world.insert_chunk(chunk.clone());}
    for &p in &removed{world.set_block(p,AIR);}
    let (ox,oz)=center.origin();let edit=IVec3::new(ox+4,210,oz+4);
    world.set_block(edit,crate::block::GLOWSTONE);
    let wait_free=||{
        let start=Instant::now();
        while PROOF_WORKER.load(Ordering::Acquire){
            assert!(start.elapsed()<std::time::Duration::from_secs(15));std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    let (producer,_snapshot)=Producer::new(identity,initial).unwrap();producer.demand()(east);
    let start=Instant::now();
    let produced=loop{
        if let Some(p)=producer.take(identity){break p;}
        assert!(start.elapsed()<std::time::Duration::from_secs(180));std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert!(produced.ready);
    let raw=produced.pack(&world).unwrap();
    // Documento internamente consistente, mas descriptor falso: depois
    // da prova integral deverá falhar em require_same, não publicar.
    let false_raw=pack_spr3(identity,&produced.descriptor.as_ref().unwrap().qa_wrong_footprint(),&world).unwrap();
    let original=raw.clone();
    drop(produced);drop(producer);drop(world);wait_free();
    let receive=|r:&mut Restore,expected:Identity|{
        let start=Instant::now();
        loop{
            assert!(r.take(Identity{world:44,..expected}).is_none());
            if let Some(result)=r.take(expected){return result;}
            assert!(start.elapsed()<std::time::Duration::from_secs(180));std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let reject=|bytes:Vec<u8>,expected:Identity,expected_err:RestoreError,proof:bool|{
        let mut r=match Restore::start(bytes,expected){
            Ok(r)=>r,
            Err(e)=>{assert_eq!(e,expected_err);assert!(!proof);return;}
        };
        match receive(&mut r,expected){Err(e)=>assert_eq!(e,expected_err),Ok(_)=>panic!("publicou perfil inválido")}
        assert_eq!(r.proof_started.load(Ordering::Acquire),proof);drop(r);wait_free();
    };
    use crate::spring_profile_fixture::EnvelopeError;
    reject(raw.clone(),Identity{world:43,..identity},RestoreError::Inner(CohortError::Inner(EnvelopeError::WrongIdentity)),false);
    reject(raw.clone(),Identity{seed:1,..identity},RestoreError::Inner(CohortError::Inner(EnvelopeError::WrongIdentity)),false);
    reject(raw.clone(),Identity{profile_epoch:8,..identity},RestoreError::Identity,false);
    reject(raw.clone(),Identity{recipe:[0;40],..identity},RestoreError::Identity,false);
    let mut bad=raw.clone();bad[30]^=1;reject(bad,identity,RestoreError::Checksum,false);
    reject(raw[..raw.len()-1].to_vec(),identity,RestoreError::Checksum,false);
    let mut bad=raw.clone();bad[12..20].copy_from_slice(&2u64.to_le_bytes());
    bad.truncate(bad.len()-64);bad.extend_from_slice(crate::updater::sha256_hex(&bad).as_bytes());
    reject(bad,identity,RestoreError::Revision,false);
    let mut bad=raw.clone();bad[0..4].copy_from_slice(b"SPR1");
    reject(bad,identity,RestoreError::Header,false);
    reject(false_raw,identity,RestoreError::Inner(CohortError::ProofMismatch),true);
    // A recuperação e o produtor compartilham licença global. Cancelar
    // enquanto prepara o piloto não dá nenhum resultado utilizável.
    let mut cancelled=Restore::start(raw.clone(),identity).unwrap();
    assert!(matches!(Restore::start(raw.clone(),identity),Err(RestoreError::Busy)));
    let started_at=Instant::now();
    while !cancelled.proof_started.load(Ordering::Acquire){
        assert!(started_at.elapsed()<std::time::Duration::from_secs(5));std::thread::yield_now();
    }
    cancelled.cancel();assert!(cancelled.take(identity).is_none());drop(cancelled);wait_free();

    let drain=|restored:&mut Restored,lane:&mut SpringLane|{
        let mut fluid=FluidSystem::new();let mut arrived=0;let mut blocked=0;
        let poll=|lane:&mut SpringLane|{
            let start=Instant::now();
            loop{if let Some(e)=lane.poll(){return e;}assert!(start.elapsed()<std::time::Duration::from_secs(10));std::thread::yield_now();}
        };
        let mut positions:Vec<_>=tile_positions(center).chain(tile_positions(east)).collect();positions.sort_unstable();positions.reverse();
        for p in positions{
            assert!(lane.submit(0,p));
            let c=match poll(lane){Event::Ready(c)=>c,_=>panic!("Ready certificado ausente")};
            if restored.world.insert_generated_chunk(c){arrived+=1;}
            else{blocked+=1;fluid.notify_reopened_chunk_interior(&restored.world,p);}
            fluid.notify_primed_chunk_border(&restored.world,p);
        }
        assert_eq!(arrived+blocked,50);assert_eq!(restored.world.chunk_count(),50);
        assert_eq!(lane.in_flight(),0);assert!(!lane.submit(1,center));
        let unknown=east.offset(5,0);assert!(lane.submit(0,unknown));
        assert!(matches!(poll(lane),Event::Pending(p) if p==unknown));assert!(!restored.world.contains_chunk(unknown));
        let mut ticks=0;
        for _ in 0..1200{
            ticks+=1;fluid.tick(&mut restored.world,0.05);fluid.process_light(&mut restored.world,Some(center));
            if fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}
        }
        assert!(fluid.spring_probe_quiescent()&&fluid.light_backlog()==0);
        for &p in &removed{assert!(!is_water(restored.world.get_block(p)));}
        assert_eq!(restored.world.get_block(edit),crate::block::GLOWSTONE);
        (arrived,blocked,ticks)
    };
    let mut r=Restore::start(raw.clone(),identity).unwrap();
    let mut first=receive(&mut r,identity).unwrap();drop(r);wait_free();
    assert!(first.lane(Identity{world:43,..identity},2).is_none());
    let (mut lane,_publish)=first.lane(identity,2).unwrap();
    let (arrived1,blocked1,ticks1)=drain(&mut first,&mut lane);
    let stale=Arc::clone(&first.snapshot);
    let (x,z)=east.origin();let second_edit=IVec3::new(x+8,210,z+8);
    first.world.set_block(second_edit,crate::block::GLOWSTONE);
    let raw2=first.pack().unwrap();let first_ms=first.proof_ms;drop(lane);drop(first);

    let mut r=Restore::start(raw2,identity).unwrap();
    let mut second=receive(&mut r,identity).unwrap();drop(r);wait_free();
    let (mut lane,publish)=second.lane(identity,3).unwrap();
    assert!(publish.try_publish(stale));let start=Instant::now();
    loop{
        if let Some(e)=lane.poll(){assert!(matches!(e,Event::Ignored));break;}
        assert!(start.elapsed()<std::time::Duration::from_secs(5));std::thread::yield_now();
    }
    let (arrived2,blocked2,ticks2)=drain(&mut second,&mut lane);
    assert_eq!(second.world.get_block(second_edit),crate::block::GLOWSTONE);
    assert_eq!(raw,original);assert!(blocked1>=1&&blocked2>=blocked1);
    println!("SPRING_RESTORE_INDEPENDENT_OK reopens=2 certified=50 invalid_early=8 mismatch=1 cancelled=1 busy=1 stale=1 unknown=2 removed=2 edits=2 original=1 arrived={arrived1},{arrived2} blocked={blocked1},{blocked2} ticks={ticks1},{ticks2} proof_ms={first_ms:.3},{:.3}",second.proof_ms);
}

#[test]
#[ignore="cache RAM de certificado verdadeiro, dois hits e edição/revisão/cancelamento"]
fn provider_certificate_cache_reopen_exact_raw_only(){
    let identity=Identity{world:42,seed:0,profile_epoch:7,recipe:PROVIDER_RECIPE};
    let initial=prepare_new_world(0).unwrap();let center=ChunkPos::from_world(initial.spawn.0,initial.spawn.2);
    let east=center.offset(5,0);let (ox,oz)=center.origin();let edit=IVec3::new(ox+4,210,oz+4);
    let removed:Vec<_>=initial.written_blocks().iter().filter_map(|&(x,y,z,b,a)|
        (matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
    let mut world=World::new(0);
    for chunk in initial.initial_chunks(){world.insert_chunk(chunk.clone());}
    for &p in &removed{world.set_block(p,AIR);}
    world.set_block(edit,crate::block::GLOWSTONE);
    let (producer,_)=Producer::new(identity,initial).unwrap();producer.demand()(east);
    let start=Instant::now();
    let produced=loop{
        if let Some(p)=producer.take(identity){break p;}
        assert!(start.elapsed()<std::time::Duration::from_secs(180));std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let raw=produced.pack(&world).unwrap();
    assert!(raw.len()<MAX_CACHED_RAW);
    drop(produced);drop(producer);drop(world);
    let wait_free=||{
        let start=Instant::now();while PROOF_WORKER.load(Ordering::Acquire){
            assert!(start.elapsed()<std::time::Duration::from_secs(15));std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };wait_free();
    let cache=CertificateCache::new();
    let reopen=|raw:Vec<u8>,expected_hit:bool|{
        let t=Instant::now();let mut r=Restore::start_cached(raw,identity,Arc::clone(&cache)).unwrap();
        let restored=loop{
            if let Some(result)=r.take(identity){break result.unwrap();}
            assert!(t.elapsed()<std::time::Duration::from_secs(180));std::thread::sleep(std::time::Duration::from_millis(2));
        };
        let ms=t.elapsed().as_secs_f64()*1000.;
        assert_eq!(restored.cache_hit,expected_hit);
        assert_eq!(r.proof_started.load(Ordering::Acquire),!expected_hit);
        assert_eq!(restored.world.get_block(edit),crate::block::GLOWSTONE);
        for &p in &removed{assert!(!is_water(restored.world.get_block(p)));}
        let before=world_to_bytes(&restored.world);
        drop(r);wait_free();
        (restored,ms,before)
    };
    let (first,miss1,first_bytes)=reopen(raw.clone(),false);
    let (mut second,hit1,second_bytes)=reopen(raw.clone(),true);
    assert_eq!(first_bytes,second_bytes);assert!(Arc::ptr_eq(&first.snapshot,&second.snapshot));
    assert_eq!(cache.stats()[..4],[1,1,1,0]);
    assert_eq!(cache.stats()[4],raw.len()+first.snapshot.qa_payload_bytes());
    assert!(second.lane(identity,2).is_some());
    // Edição muda o raw: certificado anterior não é reutilizado, mesmo
    // descriptor/identidade. Após prova, novo raw pode ser reaberto.
    let edit2=IVec3::new(ox+5,210,oz+5);
    second.world.set_block(edit2,crate::block::GLOWSTONE);
    let edited_raw=second.pack().unwrap();assert_ne!(raw,edited_raw);
    drop(first);drop(second);
    let (third,miss2,third_bytes)=reopen(edited_raw.clone(),false);
    let (fourth,hit2,fourth_bytes)=reopen(edited_raw.clone(),true);
    assert_eq!(third_bytes,fourth_bytes);assert!(Arc::ptr_eq(&third.snapshot,&fourth.snapshot));
    assert_eq!(fourth.world.get_block(edit2),crate::block::GLOWSTONE);
    assert_eq!(cache.stats()[..4],[2,2,2,1]);
    assert_eq!(cache.stats()[4],edited_raw.len()+fourth.snapshot.qa_payload_bytes());
    let peak=cache.stats()[5];
    // Revisão incompatível e mesma seed/outro mundo não devem usar o slot.
    let mut bad=edited_raw.clone();bad[12..20].copy_from_slice(&2u64.to_le_bytes());
    bad.truncate(bad.len()-64);bad.extend_from_slice(crate::updater::sha256_hex(&bad).as_bytes());
    let mut invalid=Restore::start_cached(bad,identity,Arc::clone(&cache)).unwrap();
    let t=Instant::now();loop{
        if let Some(result)=invalid.take(identity){assert!(matches!(result,Err(RestoreError::Revision)));break;}
        assert!(t.elapsed()<std::time::Duration::from_secs(5));std::thread::yield_now();
    }
    assert!(!invalid.proof_started.load(Ordering::Acquire));drop(invalid);wait_free();
    let foreign=Identity{world:43,..identity};
    let foreign_raw=pack_spr3(foreign,&fourth.descriptor,&fourth.world).unwrap();
    drop(third);drop(fourth);
    let mut other=Restore::start_cached(foreign_raw,foreign,Arc::clone(&cache)).unwrap();
    let t=Instant::now();
    while !other.proof_started.load(Ordering::Acquire){
        assert!(t.elapsed()<std::time::Duration::from_secs(5));std::thread::yield_now();
    }
    assert_eq!(cache.stats()[..4],[2,3,2,2]);assert_eq!(cache.stats()[4],0);
    other.cancel();assert!(other.take(foreign).is_none());drop(other);wait_free();
    // Cache de processo novo/descartado: sem dados persistidos de confiança.
    let fresh=CertificateCache::new();
    let mut cold=Restore::start_cached(edited_raw,identity,Arc::clone(&fresh)).unwrap();
    let t=Instant::now();while !cold.proof_started.load(Ordering::Acquire){
        assert!(t.elapsed()<std::time::Duration::from_secs(5));std::thread::yield_now();
    }
    assert_eq!(fresh.stats()[..4],[0,1,0,0]);cold.cancel();assert!(cold.take(identity).is_none());drop(cold);wait_free();
    assert!(hit1<miss1&&hit2<miss2);
    println!("SPRING_CERTIFICATE_CACHE_OK cap=1 hits=2 misses=3 edits_invalidate=1 revision_refused=1 foreign_miss=1 cancel=2 fresh_miss=1 peak_payload_bytes={peak} miss_ms={miss1:.3},{miss2:.3} hit_ms={hit1:.3},{hit2:.3}");
}

#[test]
fn provider_geral22_spr2_spr3_recipe_rejects_old_bytes(){
    let identity=Identity{world:42,seed:0,profile_epoch:7,recipe:PROVIDER_RECIPE};
    let profile=ProfileIdentity{world_id:identity.world,seed:identity.seed};
    // O cabeçalho antigo é recusado antes do descriptor ou de prova.
    let mut previous=vec![0u8;142];previous[..4].copy_from_slice(b"SPR2");previous[4]=1;
    previous[5..45].copy_from_slice(b"b4f5cbf4b20b36cede51a93cd3e07d84bcd22766");
    let digest=crate::updater::sha256_hex(&previous);previous.extend_from_slice(digest.as_bytes());
    assert_eq!(unpack(&previous,profile),Err(CohortError::Recipe));
    let mut wrapped=b"SPR3".to_vec();wrapped.extend_from_slice(&identity.profile_epoch.to_le_bytes());
    wrapped.extend_from_slice(&1u64.to_le_bytes());wrapped.extend_from_slice(&previous);
    let digest=crate::updater::sha256_hex(&wrapped);wrapped.extend_from_slice(digest.as_bytes());
    assert_eq!(decode_spr3(&wrapped,identity),Err(RestoreError::Inner(CohortError::Recipe)));
    println!("SPRING_GERAL22_SPR2_SPR3_RECIPE_OK previous_refused=2 digest_valid=1 no_proof=1");
}
