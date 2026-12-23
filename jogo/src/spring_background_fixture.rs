//! Produtor descartável, limitado a uma coorte axial certificada.
//! Uma solicitação Pending do lane inicia o trabalho; nenhum trabalho de
//! geração/prova/descriptor ocorre na thread interativa ou no lane.
//! A sessão só aceita resultados da própria identidade; cancelamento
//! impede entrega, sem aguardar a prova (não há interrupção interna ainda).
use super::*;
use super::spring_cohort_profile_fixture::{Descriptor,pack,unpack};
use crate::{spring_runtime::{Identity,Snapshot,Publisher,PROVIDER_RECIPE},spring_profile_fixture::ProfileIdentity};
use std::sync::{atomic::{AtomicU8,AtomicBool,AtomicUsize,Ordering},mpsc};
use std::time::Instant;

// Mesmo que a sessão seja abandonada no meio da prova, outra sessão
// não pode criar uma segunda prova (a atual pode terminar sem publicar).
static PROOF_WORKER:AtomicBool=AtomicBool::new(false);
struct Permit;
impl Drop for Permit{fn drop(&mut self){PROOF_WORKER.store(false,Ordering::Release);}}
impl Permit{
    fn acquire()->Option<Self>{PROOF_WORKER.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).ok().map(|_|Self)}
}
pub(crate) struct Produced {
    snapshot:Arc<Snapshot>,
    descriptor:Option<Descriptor>,
    identity:Identity,
    cancelled:Arc<AtomicBool>,
    pub(crate) proof_ms:f64,
    pub(crate) ready:bool,
}
impl Produced {
    pub(crate) fn publish(&self,publisher:&Publisher)->bool{!self.cancelled.load(Ordering::Acquire)&&publisher.try_publish(Arc::clone(&self.snapshot))}
    // Executar fora do frame. Esta é associação QA a um DVXL, não save comum.
    pub(crate) fn pack(&self,world:&World)->Option<Vec<u8>>{
        let d=self.descriptor.as_ref()?;
        let inner=pack(ProfileIdentity{world_id:self.identity.world,seed:self.identity.seed},d,&world_to_bytes(world)).ok()?;
        let mut bytes=b"SPR3".to_vec();
        bytes.extend_from_slice(&self.identity.profile_epoch.to_le_bytes());
        bytes.extend_from_slice(&1u64.to_le_bytes()); // única revisão certificada
        bytes.extend_from_slice(&inner);
        bytes.extend_from_slice(crate::updater::sha256_hex(&bytes).as_bytes());
        Some(bytes)
    }
    pub(crate) fn reopen(&self,raw:&[u8],identity:Identity)->Option<World>{
        if !self.verifies(raw,identity){return None;}
        let (_,inner)=unpack(&raw[20..raw.len()-64],ProfileIdentity{world_id:identity.world,seed:identity.seed}).ok()?;
        world_from_bytes(inner).ok()
    }
    pub(crate) fn verifies(&self,raw:&[u8],identity:Identity)->bool{
        if identity!=self.identity{return false;}
        let Some(expected)=self.descriptor.as_ref()else{return false;};
        if raw.len()<84||raw.len()>34*1024*1024{return false;}
        let (body,digest)=raw.split_at(raw.len()-64);
        if &body[..4]!=b"SPR3"||body[4..12]!=identity.profile_epoch.to_le_bytes()
            ||body[12..20]!=1u64.to_le_bytes()||crate::updater::sha256_hex(body).as_bytes()!=digest{return false;}
        unpack(&body[20..],ProfileIdentity{world_id:identity.world,seed:identity.seed}).is_ok_and(|(d,_)|d==*expected)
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
            let start=Instant::now();
            let Some(decision)=provider.try_neighbor(center)else{return;};
            if stopped.load(Ordering::Acquire){return;}
            let ready=decision==Ok(10);
            let descriptor=if ready {Descriptor::from_provider(&provider).ok()}else{None};
            // Se a associação falhar, não publicar artefato parcialmente certificado.
            if ready&&descriptor.is_none(){return;}
            let veto=if ready{HashSet::new()}else{tile_positions(center).collect()};
            let snapshot=Snapshot::qa_certified(identity,1,provider.ready,veto);
            let proof_ms=start.elapsed().as_secs_f64()*1000.;
            if !stopped.load(Ordering::Acquire){
                stage.store(2,Ordering::Release);
                let _=tx.try_send(Produced{snapshot,descriptor,identity,cancelled:Arc::clone(&stopped),proof_ms,ready});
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
