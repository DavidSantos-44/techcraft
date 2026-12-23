//! Canal de provider regional experimental. Não prepara/cozinha terreno:
//! recebe somente decisões imutáveis, já certificadas fora deste worker.
//! Nenhum resultado Pending/Veto contém um chunk ou um fallback.
//! O App comum não instala este canal; a bancada usa o caminho real
//! plan/submit/receive/insert, sem ativar o piloto em mundos comuns.
#![allow(dead_code)] // só o perfil descartável dos testes instala o canal por ora.
use crate::chunk::{Chunk, ChunkPos};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, atomic::{AtomicBool,Ordering}, mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError}},
    thread::JoinHandle,
};

const MAX_IN_FLIGHT:usize=16;
const MAX_DECISIONS:usize=100; // dois tiles Ready + dois tiles Veto (bancada)
// Base exata da reconciliação Geral22. Certificados de outra receita
// nunca são reaproveitados por igualdade de seed, ainda nesta bancada.
pub(crate) const PROVIDER_RECIPE:[u8;40]=*b"79e9eabca0dd8a0c7d3c1b25a2aa095395b49376";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Identity {
    pub(crate) world:u128,
    pub(crate) seed:u64,
    pub(crate) profile_epoch:u64,
    pub(crate) recipe:[u8;40],
}

// Não há construtor público no jogo normal. Os testes primeiro executam
// a certificação real de 10 provas (fora do App), depois congelam snapshots.
pub(crate) struct Snapshot {
    identity:Identity,
    revision:u64,
    ready:HashMap<ChunkPos,Arc<Chunk>>,
    veto:HashSet<ChunkPos>,
}
impl Snapshot {
    #[cfg(any(test,feature="qa-spring-runtime-session"))]
    pub(crate) fn qa_certified(identity:Identity,revision:u64,ready:HashMap<ChunkPos,Arc<Chunk>>,veto:HashSet<ChunkPos>)->Arc<Self>{
        let snapshot=Arc::new(Self{identity,revision,ready,veto});
        assert!(snapshot.valid());snapshot
    }
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    pub(crate) fn qa_payload_bytes(&self)->usize {
        self.ready.values().map(|c|
            std::mem::size_of_val(c.blocks())+c.sky_light().len()+c.block_light().len()
        ).sum()
    }
    fn valid(&self)->bool {
        self.identity.world!=0&&self.identity.profile_epoch!=0&&self.identity.recipe==PROVIDER_RECIPE
            && self.ready.len()+self.veto.len()<=MAX_DECISIONS
            && self.ready.iter().all(|(pos,chunk)|chunk.pos==*pos&&!self.veto.contains(pos))
    }
    // Nenhuma reclassificação de Ready/Veto no mesmo perfil; uma
    // atualização só resolve posições antes desconhecidas. Identidade
    // e revisão são verificadas no worker, sem hash de terreno no frame.
    fn extends(&self, previous:&Self)->bool{
        self.valid()&&self.identity==previous.identity
            && previous.revision.checked_add(1)==Some(self.revision)
            && previous.ready.iter().all(|(pos,c)|self.ready.get(pos).is_some_and(|n|Arc::ptr_eq(c,n)))
            && previous.veto.iter().all(|pos|self.veto.contains(pos))
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Ticket{identity:Identity,stream_epoch:u64,serial:u64,pos:ChunkPos}
enum Decision{Ready(Chunk),Pending,Veto}
enum Message{
    Request(Ticket),
    Publish(Arc<Snapshot>),
}
enum Reply{
    Chunk{ticket:Ticket,revision:u64,decision:Decision},
    Publication{identity:Identity,revision:u64,accepted:bool},
}

#[derive(Clone)]
pub(crate) struct Publisher(SyncSender<Message>);
impl Publisher {
    /// Capacidade fixa; a prova nunca bloqueia plan_streaming nem enfileira
    /// arbitrariamente. Um produtor ocupado pode tentar de novo fora do frame.
    pub(crate) fn try_publish(&self,snapshot:Arc<Snapshot>)->bool{
        self.0.try_send(Message::Publish(snapshot)).is_ok()
    }
}

pub(crate) enum Event{
    Ready(Chunk),
    Pending(ChunkPos),
    Veto(ChunkPos),
    Retry(ChunkPos),
    Published,
    Ignored,
    Closed,
}

pub(crate) struct SpringLane {
    identity:Identity,
    epoch:u64,
    serial:u64,
    revision:u64,
    tx:SyncSender<Message>,
    rx:Receiver<Reply>,
    peeked:Option<Reply>,
    // Outstanding conta inclusive os cancelados até o retorno do worker;
    // latest é apenas a autorização corrente de inserção de cada posição.
    outstanding:HashMap<u64,Ticket>,
    latest:HashMap<ChunkPos,u64>,
    closed:bool,
    quit:Arc<AtomicBool>,
    worker:Option<JoinHandle<()>>,
}

impl SpringLane {
    pub(crate) fn new(snapshot:Arc<Snapshot>,stream_epoch:u64)->Option<(Self,Publisher)>{
        Self::new_with_demand(snapshot,stream_epoch,None)
    }

    // O gancho existe exclusivamente na bancada e recebe apenas pedidos
    // que o snapshot não consegue resolver; nunca executa prova no lane.
    pub(crate) fn new_with_demand(snapshot:Arc<Snapshot>,stream_epoch:u64,
        demand:Option<Box<dyn Fn(ChunkPos)+Send>>)->Option<(Self,Publisher)>{
        Self::new_inner(snapshot,stream_epoch,demand,0,None)
    }
    // Somente QA: a coorte já foi recomputada após reabrir SPR3.
    // A revisão persistida continua 1, a época/serial de transporte
    // pertencem à nova sessão, não à sessão que gravou o save.
    #[cfg(any(test,feature="qa-spring-runtime-persistence"))]
    pub(crate) fn new_restored(snapshot:Arc<Snapshot>,stream_epoch:u64)->Option<(Self,Publisher)>{
        Self::new_inner(snapshot,stream_epoch,None,1,None)
    }
    #[cfg(feature="qa-spring-runtime-session")]
    pub(crate) fn new_bounded(snapshot:Arc<Snapshot>,epoch:u64,demand:Box<dyn Fn(ChunkPos)+Send>,center:ChunkPos,east:ChunkPos)->Option<(Self,Publisher)>{
        if east!=center.offset(5,0)||!snapshot.veto.is_empty()||snapshot.ready.len()!=25
            ||!snapshot.ready.keys().all(|p|center.chebyshev(*p)<=2){return None;}
        Self::new_inner(snapshot,epoch,Some(demand),0,Some((center,east)))
    }
    #[cfg(feature="qa-spring-runtime-persistence")]
    pub(crate) fn new_bounded_restored(snapshot:Arc<Snapshot>,epoch:u64,center:ChunkPos,east:ChunkPos)->Option<(Self,Publisher)>{
        if east!=center.offset(5,0)||!snapshot.veto.is_empty()||snapshot.ready.len()!=50
            ||!snapshot.ready.keys().all(|p|center.chebyshev(*p)<=2||east.chebyshev(*p)<=2){return None;}
        Self::new_inner(snapshot,epoch,None,1,Some((center,east)))
    }
    fn new_inner(snapshot:Arc<Snapshot>,stream_epoch:u64,demand:Option<Box<dyn Fn(ChunkPos)+Send>>,
        initial_revision:u64,bounded:Option<(ChunkPos,ChunkPos)>)->Option<(Self,Publisher)>{
        if !snapshot.valid() || snapshot.revision!=initial_revision {return None;}
        let identity=snapshot.identity;
        let (tx,requests)=mpsc::sync_channel::<Message>(MAX_IN_FLIGHT+2);
        let (results,rx)=mpsc::sync_channel::<Reply>(MAX_IN_FLIGHT+2);
        let quit=Arc::new(AtomicBool::new(false));let quit_worker=Arc::clone(&quit);
        let worker=std::thread::Builder::new().name("qa-provider-nascentes".into()).spawn(move||{
            let mut current=snapshot;
            while !quit_worker.load(Ordering::Relaxed){
                let Ok(command)=requests.recv_timeout(std::time::Duration::from_millis(5))else{
                    continue;
                };
                let reply=match command{
                    Message::Request(ticket)=>{
                        let decision=if ticket.identity!=current.identity{
                            Decision::Veto
                        }else if let Some(c)=current.ready.get(&ticket.pos){
                            // A cópia potencialmente grande acontece somente
                            // no worker. A main consome o Chunk por movimento.
                            Decision::Ready(c.as_ref().clone())
                        }else if current.veto.contains(&ticket.pos)||bounded.is_some_and(|(center,east)|center.chebyshev(ticket.pos)>2&&east.chebyshev(ticket.pos)>2){Decision::Veto}
                        else{
                            if let Some(demand)=&demand{demand(ticket.pos);}
                            Decision::Pending
                        };
                        Reply::Chunk{ticket,revision:current.revision,decision}
                    }
                    Message::Publish(next)=>{
                        let accepted=next.extends(&current);
                        let reply=Reply::Publication{identity:next.identity,revision:next.revision,accepted};
                        if accepted{current=next;}reply
                    }
                };
                // Também limita a fila de respostas (inclusive acks de
                // publicações). Nenhuma resposta legítima se perde sob
                // pressão; sair não espera a main drenar a fila.
                let mut reply=reply;
                loop{
                    if quit_worker.load(Ordering::Relaxed){return;}
                    match results.try_send(reply){
                        Ok(())=>break,
                        Err(TrySendError::Full(value))=>{
                            reply=value;std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                        Err(TrySendError::Disconnected(_))=>return,
                    }
                }
            }
        }).ok()?;
        let publisher=Publisher(tx.clone());
        Some((Self{identity,epoch:stream_epoch,serial:0,revision:initial_revision,tx,rx,peeked:None,
            outstanding:HashMap::with_capacity(MAX_IN_FLIGHT),latest:HashMap::with_capacity(MAX_IN_FLIGHT),
            closed:false,quit,worker:Some(worker)},publisher))
    }

    pub(crate) fn room(&self)->usize {
        if self.closed {0}else{MAX_IN_FLIGHT-self.outstanding.len()}
    }
    pub(crate) fn in_flight(&self)->usize{self.outstanding.len()}
    pub(crate) fn terminal_for(&self,seed:u64)->bool{self.closed||seed!=self.identity.seed||self.serial==u64::MAX}
    pub(crate) fn is_closed(&self)->bool{self.closed}
    pub(crate) fn reset_epoch(&mut self,epoch:u64){
        self.epoch=epoch;self.latest.clear();
    }
    pub(crate) fn cancel(&mut self,pos:ChunkPos){self.latest.remove(&pos);}
    pub(crate) fn submit(&mut self,seed:u64,pos:ChunkPos)->bool {
        if self.room()==0||seed!=self.identity.seed||self.latest.contains_key(&pos){return false;}
        let Some(serial)=self.serial.checked_add(1)else{return false;};
        let ticket=Ticket{identity:self.identity,stream_epoch:self.epoch,serial,pos};
        if self.tx.try_send(Message::Request(ticket)).is_err(){return false;}
        self.serial=serial;self.outstanding.insert(serial,ticket);self.latest.insert(pos,serial);true
    }
    /// Um único peek, barato, quando não há pedidos em voo: uma publicação
    /// pode acordar o plano mesmo quando todo o tile está Pending.
    pub(crate) fn has_work(&mut self)->bool{
        if self.in_flight()>0||self.peeked.is_some(){return true;}
        if self.closed{return false;}
        match self.rx.try_recv(){
            Ok(result)=>{self.peeked=Some(result);true}
            Err(TryRecvError::Disconnected)=>true,
            Err(TryRecvError::Empty)=>false,
        }
    }
    fn receive(&mut self,reply:Reply)->Event{
        match reply{
            Reply::Publication{identity,revision,accepted}=>{
                if accepted&&identity==self.identity&&self.revision.checked_add(1)==Some(revision){
                    self.revision=revision;Event::Published
                }else{Event::Ignored}
            }
            Reply::Chunk{ticket,revision,decision}=>{
                // Uma resposta duplicada ou adulterada não libera outro
                // pedido legítimo de in_flight.
                if self.outstanding.get(&ticket.serial)!=Some(&ticket){return Event::Ignored;}
                self.outstanding.remove(&ticket.serial);
                if ticket.identity!=self.identity||ticket.stream_epoch!=self.epoch
                    ||self.latest.get(&ticket.pos)!=Some(&ticket.serial){return Event::Ignored;}
                self.latest.remove(&ticket.pos);
                match decision{
                    Decision::Ready(chunk) if chunk.pos==ticket.pos=>Event::Ready(chunk),
                    Decision::Ready(_)=>Event::Veto(ticket.pos),
                    Decision::Pending if revision<self.revision=>Event::Retry(ticket.pos),
                    Decision::Pending=>Event::Pending(ticket.pos),
                    Decision::Veto=>Event::Veto(ticket.pos),
                }
            }
        }
    }
    pub(crate) fn poll(&mut self)->Option<Event>{
        let reply=if let Some(reply)=self.peeked.take(){reply}else{
            if self.closed{return None;}
            match self.rx.try_recv(){
                Ok(reply)=>reply,
                Err(TryRecvError::Empty)=>return None,
                Err(TryRecvError::Disconnected)=>{
                    self.closed=true;self.outstanding.clear();self.latest.clear();
                    return Some(Event::Closed);
                }
            }
        };
        Some(self.receive(reply))
    }
}
impl Drop for SpringLane{
    fn drop(&mut self){
        // Este worker nunca roda a prova cara. Não aguardamos a thread
        // de certificação; somente a fila leve (recv timeout de 5ms).
        self.quit.store(true,Ordering::Relaxed);
        if let Some(worker)=self.worker.take(){let _=worker.join();}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn identity()->Identity{Identity{world:42,seed:0,profile_epoch:7,recipe:PROVIDER_RECIPE}}
    fn poll(lane:&mut SpringLane)->Event{
        let start=std::time::Instant::now();loop{if let Some(e)=lane.poll(){return e;}
            assert!(start.elapsed()<std::time::Duration::from_secs(3));std::thread::yield_now();}
    }
    #[test]
    fn provider_channel_retries_only_new_revision_and_rejects_stale(){
        let first=ChunkPos::new(0,0);let next=first.offset(1,0);let veto=first.offset(2,0);
        let c=Arc::new(Chunk::new(first));let identity=identity();
        let ready=HashMap::from([(first,Arc::clone(&c))]);
        let s=Snapshot::qa_certified(identity,0,ready.clone(),HashSet::new());
        let (mut lane,publisher)=SpringLane::new(s,1).unwrap();
        assert!(lane.submit(0,next));assert!(matches!(poll(&mut lane),Event::Pending(p) if p==next));
        assert_eq!(lane.in_flight(),0);
        let mut added=ready.clone();added.insert(next,Arc::new(Chunk::new(next)));
        // Foreign same seed, wrong recipe/profile epoch cannot replace.
        let wrong=Snapshot::qa_certified(Identity{world:43,..identity},1,added.clone(),HashSet::from([veto]));
        assert!(publisher.try_publish(wrong));assert!(matches!(poll(&mut lane),Event::Ignored));
        let wrong_epoch=Snapshot::qa_certified(Identity{profile_epoch:8,..identity},1,added.clone(),HashSet::from([veto]));
        assert!(publisher.try_publish(wrong_epoch));assert!(matches!(poll(&mut lane),Event::Ignored));
        let mut replaced=added.clone();replaced.insert(first,Arc::new(Chunk::new(first)));
        let wrong=Snapshot::qa_certified(identity,1,replaced,HashSet::from([veto]));
        assert!(publisher.try_publish(wrong));assert!(matches!(poll(&mut lane),Event::Ignored));
        let update=Snapshot::qa_certified(identity,1,added.clone(),HashSet::from([veto]));
        assert!(publisher.try_publish(Arc::clone(&update)));assert!(matches!(poll(&mut lane),Event::Published));
        assert!(publisher.try_publish(update));assert!(matches!(poll(&mut lane),Event::Ignored));
        assert!(lane.submit(0,next));assert!(matches!(poll(&mut lane),Event::Ready(c) if c.pos==next));
        assert!(lane.submit(0,veto));assert!(matches!(poll(&mut lane),Event::Veto(p) if p==veto));
        // Cancel and immediately request same position. Only second ticket
        // may enter; old reply consumes its own in_flight.
        assert!(lane.submit(0,first));lane.cancel(first);assert!(lane.submit(0,first));
        assert!(matches!(poll(&mut lane),Event::Ignored));assert_eq!(lane.in_flight(),1);
        assert!(matches!(poll(&mut lane),Event::Ready(c) if c.pos==first));
        assert!(lane.submit(0,first));lane.reset_epoch(2);assert!(lane.submit(0,first));
        assert!(matches!(poll(&mut lane),Event::Ignored));assert!(matches!(poll(&mut lane),Event::Ready(c) if c.pos==first));
        assert_eq!(lane.in_flight(),0);assert_eq!(lane.room(),MAX_IN_FLIGHT);
        println!("SPRING_RUNTIME_CHANNEL_OK pending=1 ready=3 veto=1 stale=2 publications=1 rejected=4 inflight=0");
    }

    #[test]
    fn provider_channel_bounds_tickets_and_exact_accounting(){
        let identity=identity();let s=Snapshot::qa_certified(identity,0,HashMap::new(),HashSet::new());
        let (mut lane,_publisher)=SpringLane::new(s,1).unwrap();
        for x in 0..MAX_IN_FLIGHT{assert!(lane.submit(0,ChunkPos::new(x as i32,0)));}
        assert_eq!(lane.room(),0);
        assert!(!lane.submit(0,ChunkPos::new(20,0)));
        let old=*lane.outstanding.get(&1).unwrap();
        let wrong=Ticket{identity:Identity{world:99,..identity},..old};
        assert!(matches!(lane.receive(Reply::Chunk{ticket:wrong,revision:0,decision:Decision::Pending}),Event::Ignored));
        assert_eq!(lane.in_flight(),MAX_IN_FLIGHT);
        for x in 0..MAX_IN_FLIGHT{assert!(matches!(poll(&mut lane),Event::Pending(p) if p.x==x as i32));}
        assert!(matches!(lane.receive(Reply::Chunk{ticket:old,revision:0,decision:Decision::Pending}),Event::Ignored));
        assert_eq!(lane.in_flight(),0);
        println!("SPRING_RUNTIME_BOUND_OK cap=16 over=1 wrong=1 duplicate=1 returned=16 inflight=0");
    }
}


#[cfg(test)]
#[test]
fn provider_geral22_recipe_rejects_previous_snapshot(){
    let identity=Identity{world:42,seed:0,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let old=Identity{recipe:*b"b4f5cbf4b20b36cede51a93cd3e07d84bcd22766",..identity};
    let snapshot=Arc::new(Snapshot{identity:old,revision:0,ready:HashMap::new(),veto:HashSet::new()});
    assert!(!snapshot.valid());assert!(SpringLane::new(snapshot,1).is_none());
    let snapshot=Snapshot::qa_certified(identity,0,HashMap::new(),HashSet::new());
    assert!(SpringLane::new(snapshot,1).is_some());
    println!("SPRING_GERAL22_SNAPSHOT_RECIPE_OK previous_refused=1 current=1");
}
