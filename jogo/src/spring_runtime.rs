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
pub(crate) const PROVIDER_RECIPE:[u8;40]=*b"b4f5cbf4b20b36cede51a93cd3e07d84bcd22766";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Identity {
    pub(crate) world:u128,
    pub(crate) seed:u64,
    pub(crate) profile_epoch:u64,
    pub(crate) recipe:[u8;40],
}

/// Admissibilidade somente do perfil QA. Não consulta terreno procedural
/// nem faz swap, não autoriza fallback, não cria chunk e não confunde ar
/// com ausência. Uma posição existente prevalece sobre decisão de uma
/// coorte, inclusive por edição anterior. O dono do App deve verificar
/// também a identidade do save/perfil antes de usar este resultado.
#[derive(Debug,PartialEq,Eq)]
pub(crate) enum ReturnAdmission {
    Ready,
    Pending(Vec<ChunkPos>),
    Veto,
}
fn return_footprint(spawn:crate::math::Vec3)->Option<(crate::math::Aabb,Vec<ChunkPos>)>{
    use crate::{math::{Aabb,Vec3},physics::{PLAYER_HALF_WIDTH,PLAYER_HEIGHT},chunk::WORLD_HEIGHT};
    if ![spawn.x,spawn.y,spawn.z].into_iter().all(f32::is_finite)
        || spawn.x.abs()>29_999_983. || spawn.z.abs()>29_999_983.
        || spawn.y<0.2 || spawn.y+PLAYER_HEIGHT>=WORLD_HEIGHT as f32 {return None;}
    let body=Aabb{min:spawn-Vec3::new(PLAYER_HALF_WIDTH,0.,PLAYER_HALF_WIDTH),
        max:spawn+Vec3::new(PLAYER_HALF_WIDTH,PLAYER_HEIGHT,PLAYER_HALF_WIDTH)};
    let min=body.min.block_pos();
    let max=(body.max-Vec3::new(1e-4,1e-4,1e-4)).block_pos();
    // World::own_collision_boxes lê os vizinhos para braços de cerca
    // e muro, inclusive nas caixas da célula abaixo. A borda precisa
    // dessa dependência mesmo se o corpo não cruzar o chunk.
    let a=ChunkPos::from_world(min.x-1,min.z-1);let b=ChunkPos::from_world(max.x+1,max.z+1);
    let mut positions=Vec::with_capacity(4);
    for z in a.z..=b.z{for x in a.x..=b.x{positions.push(ChunkPos::new(x,z));}}
    Some((body,positions))
}

pub(crate) fn end_return_admission(world:Option<&crate::world::World>,seed:u64,
    spawn:crate::math::Vec3,known_veto:impl Fn(ChunkPos)->bool)->ReturnAdmission{
    use crate::{dimension::Dimension,math::{Aabb,Vec3},physics::aabb_collides};
    use ReturnAdmission::*;
    let Some(world)=world else {return Veto;};
    if world.dimension!=Dimension::Overworld || world.seed!=seed{return Veto;}
    let Some((body,positions))=return_footprint(spawn)else{return Veto;};
    let mut missing=Vec::with_capacity(4);
    for p in positions{
        if !world.contains_chunk(p){
            if known_veto(p){return Veto;}
            missing.push(p);
        }
    }
    if !missing.is_empty(){return Pending(missing);}
    // Verificação somente de admissibilidade do destino existente.
    // Um spawn inválido exige a política vanilla de recuperação, não
    // inventar outro piso/posição enquanto este projeto é experimental.
    let support=Aabb{min:body.min-Vec3::new(0.,0.2,0.),
        max:Vec3::new(body.max.x,body.min.y,body.max.z)};
    if aabb_collides(world,body)||!aabb_collides(world,support){return Veto;}
    Ready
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
    #[cfg(test)]
    pub(crate) fn qa_certified(identity:Identity,revision:u64,ready:HashMap<ChunkPos,Arc<Chunk>>,veto:HashSet<ChunkPos>)->Arc<Self>{
        let snapshot=Arc::new(Self{identity,revision,ready,veto});
        assert!(snapshot.valid());snapshot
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
        if !snapshot.valid() || snapshot.revision!=0 {return None;}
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
                        }else if current.veto.contains(&ticket.pos){Decision::Veto}
                        else{Decision::Pending};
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
        Some((Self{identity,epoch:stream_epoch,serial:0,revision:0,tx,rx,peeked:None,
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
#[test]
fn provider_end_return_admission_pure(){
    use crate::{block::STONE,dimension::Dimension,math::Vec3,world::World,save::world_to_bytes};
    use ReturnAdmission::*;
    let seed=7;
    let spawn=Vec3::new(15.85,81.,15.85);
    let cp=ChunkPos::new(0,0);let e=cp.offset(1,0);let s=cp.offset(0,1);let se=cp.offset(1,1);
    let floor=|p:ChunkPos|{let mut c=Chunk::new(p);for x in 0..16{for z in 0..16{c.set(x,80,z,STONE);}}c.edited=true;c};
    let mut w=World::new(seed);w.insert_chunk(floor(cp));
    let before=world_to_bytes(&w);
    assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|false),Pending(vec![e,s,se]));
    assert_eq!(end_return_admission(Some(&w),seed,Vec3::new(14.95,81.,8.5),|_|false),Pending(vec![e]));
    assert_eq!(end_return_admission(Some(&w),seed,spawn,|p|p==s),Veto);
    assert_eq!(end_return_admission(Some(&w),seed+1,spawn,|_|false),Veto);
    assert_eq!(end_return_admission(None,seed,spawn,|_|false),Veto);
    let end=World::new_dimension(seed,Dimension::Final);
    assert_eq!(end_return_admission(Some(&end),end.seed,spawn,|_|false),Veto);
    for bad in [Vec3::new(f32::NAN,81.,8.),Vec3::new(30_000_000.,81.,8.),Vec3::new(1.,-1.,1.),Vec3::new(1.,255.,1.)]{
        assert_eq!(end_return_admission(Some(&w),seed,bad,|_|false),Veto);}
    assert_eq!(world_to_bytes(&w),before);assert_eq!(w.chunk_count(),1);
    w.insert_chunk(floor(e));assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|false),Pending(vec![s,se]));
    w.insert_chunk(floor(s));assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|false),Pending(vec![se]));
    w.insert_chunk(floor(se));let all=world_to_bytes(&w);
    assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|false),Ready);
    // Edição residente prevalece sobre o certificado antigo.
    assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|true),Ready);
    assert_eq!(world_to_bytes(&w),all);assert_eq!(w.chunk_count(),4);
    w.set_block_quiet(spawn.block_pos(),STONE);
    assert_eq!(end_return_admission(Some(&w),seed,spawn,|_|false),Veto);
    assert_eq!(end_return_admission(Some(&w),seed,Vec3::new(8.5,150.,8.5),|_|false),Veto);
    println!("SPRING_END_RETURN_ADMISSION_OK pending=3,2,1 ready=1 veto=1 invalid=9 resident_wins=1 unchanged=1");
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


/// Bancada exclusivamente de testes: não instala receptor para o End,
/// não faz swap e não altera o formato de save. A associação da sessão,
/// a serial/autorização de cada ticket e o orçamento de inserção ainda
/// precisam ser conectados no App real.
#[cfg(test)]
mod return_stage_fixture {
    use super::*;
    use crate::{world::World,math::{Vec3,IVec3},dimension::Dimension};
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    struct Key{identity:Identity,epoch:u64,spawn:[u32;3]}
    impl Key{
        fn new(identity:Identity,epoch:u64,p:Vec3)->Self{
            Self{identity,epoch,spawn:[p.x.to_bits(),p.y.to_bits(),p.z.to_bits()]}
        }
        fn spawn(self)->Vec3{let [x,y,z]=self.spawn;Vec3::new(f32::from_bits(x),f32::from_bits(y),f32::from_bits(z))}
    }
    struct Stage{
        key:Key,revision:u64,positions:Vec<ChunkPos>,
        staged:HashMap<ChunkPos,Arc<Chunk>>,terminal:bool,
    }
    impl Stage{
        fn start(world:&World,key:Key,snapshot:&Snapshot)->Option<Self>{
            if world.dimension!=Dimension::Overworld||world.seed!=key.identity.seed
                ||snapshot.identity!=key.identity||!snapshot.valid(){return None;}
            let (_,positions)=return_footprint(key.spawn())?;
            if positions.len()>4{return None;}
            let mut stage=Self{key,revision:snapshot.revision,positions,staged:HashMap::new(),terminal:false};
            stage.capture(world,snapshot);Some(stage)
        }
        fn capture(&mut self,world:&World,snapshot:&Snapshot){
            for &pos in &self.positions{
                // Mesmo seed não é identidade. A autoridade residente
                // prevalece; uma prova antiga não substitui a edição.
                if world.contains_chunk(pos){continue;}
                if snapshot.veto.contains(&pos){self.terminal=true;self.staged.clear();return;}
                if let Some(c)=snapshot.ready.get(&pos){self.staged.entry(pos).or_insert_with(||Arc::clone(c));}
            }
        }
        fn observe(&mut self,world:&World,key:Key,snapshot:&Snapshot)->bool{
            if self.terminal||key!=self.key||world.seed!=key.identity.seed||world.dimension!=Dimension::Overworld
                ||snapshot.identity!=key.identity||!snapshot.valid()
                ||self.revision.checked_add(1)!=Some(snapshot.revision)
                ||!self.staged.iter().all(|(p,c)|snapshot.ready.get(p).is_some_and(|n|Arc::ptr_eq(c,n))){
                return false;
            }
            self.revision=snapshot.revision;self.capture(world,snapshot);true
        }
        fn commit(self,world:&mut World,key:Key)->Result<Vec<ChunkPos>,ReturnAdmission>{
            use ReturnAdmission::*;
            if self.terminal||key!=self.key||world.seed!=key.identity.seed||world.dimension!=Dimension::Overworld{return Err(Veto);}
            let mut missing=Vec::new();
            let mut overlay=Vec::new();
            for p in &self.positions{
                if let Some(c)=world.chunk(*p){overlay.push(c.clone());}
                else if let Some(c)=self.staged.get(p){overlay.push((**c).clone());}
                else{missing.push(*p);}
            }
            if !missing.is_empty(){return Err(Pending(missing));}
            // Somente o estado de colisão do corpo+halo. Iluminação
            // do overlay não é usada, nem copiada para o mundo vivo.
            let overlay=World::spring_probe_from_chunks(key.identity.seed,overlay);
            let admission=end_return_admission(Some(&overlay),key.identity.seed,key.spawn(),|_|false);
            if admission!=Ready{return Err(admission);}
            // Commit em bancada sem concorrência. O caminho real
            // precisará provar orçamento e atomicidade da inserção.
            let mut inserted=Vec::new();
            for p in self.positions{
                if !world.contains_chunk(p){
                    let chunk=self.staged.get(&p).expect("overlay provou posição").as_ref().clone();
                    if world.insert_generated_chunk(chunk){inserted.push(p);}
                }
            }
            Ok(inserted)
        }
    }

    #[test]
    fn provider_end_return_stage_identity_abort_and_commit(){
        use crate::{block::{STONE,DIRT},save::{world_to_bytes,world_from_bytes}};
        use ReturnAdmission::*;
        let cp=ChunkPos::new(0,0);let e=cp.offset(1,0);let s=cp.offset(0,1);let se=cp.offset(1,1);
        let identity=Identity{world:77,seed:7,profile_epoch:2,recipe:PROVIDER_RECIPE};
        let spawn=Vec3::new(15.85,81.,15.85);let key=Key::new(identity,3,spawn);
        let floor=|p:ChunkPos|{let mut c=Chunk::new(p);for x in 0..16{for z in 0..16{c.set(x,80,z,STONE);}}c.edited=true;c};
        let mut w=World::new(identity.seed);w.insert_chunk(floor(cp));
        let bytes=world_to_bytes(&w);
        let first=Snapshot::qa_certified(identity,0,HashMap::from([(cp,Arc::new(floor(cp))),(e,Arc::new(floor(e)))]),HashSet::new());
        let mut ready=first.ready.clone();ready.insert(s,Arc::new(floor(s)));
        let second=Snapshot::qa_certified(identity,1,ready.clone(),HashSet::new());
        let mut stage=Stage::start(&w,key,&first).unwrap();
        assert_eq!(stage.positions.len(),4);assert_eq!(stage.staged.len(),1);
        let wrong=Key::new(Identity{world:78,..identity},3,spawn);
        let stale=Key::new(identity,2,spawn);
        let moved=Key::new(identity,3,spawn+Vec3::new(0.,0.,0.1));
        assert!(!stage.observe(&w,wrong,&second));assert!(!stage.observe(&w,stale,&second));assert!(!stage.observe(&w,moved,&second));
        assert!(!stage.observe(&w,key,&first));
        let future=Snapshot::qa_certified(identity,2,ready.clone(),HashSet::new());
        assert!(!stage.observe(&w,key,&future));
        let other=Snapshot::qa_certified(wrong.identity,1,ready.clone(),HashSet::new());
        assert!(!stage.observe(&w,key,&other));
        let mut replaced=ready.clone();replaced.insert(e,Arc::new(floor(e)));
        let foreign_chunk=Snapshot::qa_certified(identity,1,replaced,HashSet::new());
        assert!(!stage.observe(&w,key,&foreign_chunk));
        assert!(stage.observe(&w,key,&second));assert_eq!(stage.staged.len(),2);
        assert_eq!(world_to_bytes(&w),bytes);
        // Aborto em memória e reabertura: não há nova fila persistida.
        assert_eq!(stage.commit(&mut w,key),Err(Pending(vec![se])));
        assert_eq!(world_to_bytes(&w),bytes);let mut w=world_from_bytes(&bytes).unwrap();
        let mut stage=Stage::start(&w,key,&second).unwrap();
        let veto=Snapshot::qa_certified(identity,2,ready.clone(),HashSet::from([se]));
        assert!(stage.observe(&w,key,&veto));assert!(stage.terminal);assert!(stage.staged.is_empty());
        ready.insert(se,Arc::new(floor(se)));
        let final_snapshot=Snapshot::qa_certified(identity,3,ready.clone(),HashSet::new());
        assert!(!stage.observe(&w,key,&final_snapshot));assert_eq!(stage.commit(&mut w,key),Err(Veto));
        assert_eq!(world_to_bytes(&w),bytes);
        // Uma edição em e chega antes do certificado de retorno: deve dominar.
        let mut stage=Stage::start(&w,key,&second).unwrap();
        let last=Snapshot::qa_certified(identity,2,ready,HashSet::new());
        assert!(stage.observe(&w,key,&last));assert_eq!(stage.staged.len(),3);
        let mut edited=floor(e);edited.set(4,90,4,DIRT);
        w.insert_chunk(edited.clone());
        let mut reference=world_from_bytes(&bytes).unwrap();reference.insert_chunk(edited);
        reference.insert_chunk(floor(s));reference.insert_chunk(floor(se));
        assert_eq!(stage.commit(&mut w,key),Ok(vec![s,se]));
        assert_eq!(w.chunk_count(),4);assert_eq!(w.get_block(IVec3::new(20,90,4)),DIRT);
        for p in [cp,e,s,se]{let a=w.chunk(p).unwrap();let b=reference.chunk(p).unwrap();
            assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());}
        assert_eq!(world_to_bytes(&w),world_to_bytes(&reference));
        // Mesmo com tudo Ready, o preview de uma posição obstruída
        // aborta sem inserir nenhuma região previamente ausente.
        let mut blocked=world_from_bytes(&bytes).unwrap();
        let mut bad=last.ready.clone();bad.insert(se,Arc::new({let mut c=floor(se);c.set(0,81,0,STONE);c}));
        let bad=Snapshot::qa_certified(identity,0,bad,HashSet::new());
        let stage=Stage::start(&blocked,key,&bad).unwrap();
        assert_eq!(stage.commit(&mut blocked,key),Err(Veto));assert_eq!(world_to_bytes(&blocked),bytes);
        println!("SPRING_END_RETURN_STAGE_OK bound=4 staged_max=3 rejects=7 abort=1 veto_terminal=1 edited_wins=1 inserted=2 blocked=1 bytes=1");
    }
}
