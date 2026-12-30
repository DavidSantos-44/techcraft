//! Streaming de chunks ao redor do jogador.
//!
//! O mundo ativo é um quadrado de `(2*raio+1)²` chunks centrado no chunk do
//! jogador. Conforme ele anda, chunks novos entram por uma fila ordenada do
//! mais perto para o mais longe. Chunks que saem do raio + margem são
//! descarregados; a margem (histerese) evita carregar/descarregar sem parar
//! quando o jogador fica andando na borda entre dois chunks.
//!
//! Dois modos de uso, mesma fila:
//! - **Síncrono** (`update`): gera até `load_budget` chunks na hora.
//!   Usado em testes e no núcleo sem janela.
//! - **Assíncrono** (`plan` + `complete_load`): `plan` devolve os pedidos
//!   de geração para as threads de trabalho (`jobs.rs`) sem bloquear; o
//!   jogo entrega cada chunk pronto com `complete_load`. Chunk editado que
//!   já está guardado no mundo ativa na hora, sem gerar de novo. Pedido
//!   que ficou para trás (jogador voou para longe) é cancelado no plano
//!   seguinte e o resultado, se chegar, é descartado por quem chama.
//!
//! Chunk **editado** pelo jogador nunca é apagado ao descarregar: ele sai do
//! conjunto ativo (some da tela e da física), mas fica guardado no `World`
//! para voltar intacto e ir para o save. Chunk só gerado é apagado mesmo —
//! a seed o recria idêntico quando o jogador voltar.

use std::collections::{HashSet, VecDeque};
use std::time::Instant;

/// As três filas de streaming que disputam a thread principal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamQueue {
    Insert = 0,
    Upload = 1,
    Snapshot = 2,
}

pub const STREAM_QUEUES: [StreamQueue; 3] = [
    StreamQueue::Insert,
    StreamQueue::Upload,
    StreamQueue::Snapshot,
];

/// Orçamento total de streaming de um frame, com progresso explícito.
///
/// Bloqueio medido pelo dot na revisão da v15: a inserção (relight de
/// 5 chunks × 2 fases, passo indivisível de ~3,5 ms na VM) rodava
/// primeiro e furava o próprio limite, vetando upload e snapshot —
/// em 48 frames só 8 admitiriam upload e 21 snapshot. Agora:
/// - cada fila **elegível** tem a primeira unidade garantida no frame,
///   rode ela antes ou depois das outras (ninguém veta ninguém);
/// - unidade extra só entra se couber no orçamento total **sem furar
///   a reserva** das filas elegíveis ainda não atendidas;
/// - o custo estimado de cada fila é o pior passo indivisível já
///   medido nela (piso nos valores medidos na VM), reportado via
///   `worst_ms` — o relight não é subdividido, mas seu pior passo é
///   conhecido e entra na conta em vez de estourar em silêncio.
pub struct FrameBudget {
    start: Instant,
    total_ms: f32,
    eligible: [bool; 3],
    units: [usize; 3],
    est_ms: [f32; 3],
    worst_ms: [f32; 3],
}

/// Piso de custo por unidade (ms, medido na VM): inserção+relight,
/// upload GPU, snapshot de mesh.
pub const STREAM_EST_FLOOR_MS: [f32; 3] = [3.5, 0.4, 1.3];
/// Orçamento total de streaming por frame (ms). A primeira unidade de
/// cada fila elegível anda mesmo acima dele (progresso garantido); o
/// teto barra as unidades extras.
pub const STREAM_TOTAL_MS: f32 = 2.6;

impl FrameBudget {
    pub fn new(eligible: [bool; 3], est_ms: [f32; 3]) -> Self {
        Self {
            start: Instant::now(),
            total_ms: STREAM_TOTAL_MS,
            eligible,
            units: [0; 3],
            est_ms,
            worst_ms: [0.0; 3],
        }
    }

    pub fn elapsed_ms(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }

    /// Decisão pura (testável sem relógio): pode rodar mais uma unidade
    /// de `queue` com `elapsed_ms` já gastos no frame?
    pub fn allow_at(&self, queue: StreamQueue, elapsed_ms: f32) -> bool {
        let q = queue as usize;
        if !self.eligible[q] {
            return false;
        }
        if self.units[q] == 0 {
            return true; // progresso explícito da fila elegível
        }
        // Reserva das filas elegíveis ainda sem a unidade garantida:
        // unidade extra de ninguém fura essa reserva.
        let reserve: f32 = (0..3)
            .filter(|&i| i != q && self.eligible[i] && self.units[i] == 0)
            .map(|i| self.est_ms[i])
            .sum();
        elapsed_ms + self.est_ms[q] + reserve <= self.total_ms
    }

    pub fn allow(&self, queue: StreamQueue) -> bool {
        self.allow_at(queue, self.elapsed_ms())
    }

    /// Registra uma unidade executada e seu custo real medido.
    pub fn spend(&mut self, queue: StreamQueue, cost_ms: f32) {
        let q = queue as usize;
        self.units[q] += 1;
        if cost_ms > self.worst_ms[q] {
            self.worst_ms[q] = cost_ms;
        }
        if cost_ms > self.est_ms[q] {
            self.est_ms[q] = cost_ms;
        }
    }

    pub fn units(&self, queue: StreamQueue) -> usize {
        self.units[queue as usize]
    }

    /// Pior passo indivisível medido neste frame, por fila (ms).
    pub fn worst_ms(&self) -> [f32; 3] {
        self.worst_ms
    }

    pub fn est_ms(&self) -> [f32; 3] {
        self.est_ms
    }
}

/// Escalonador entre frames: a fila elegível que espera há mais frames
/// roda primeiro (prioridade à mais antiga, alternando naturalmente);
/// empate gira a cada frame para nenhuma fila ser sempre a primeira.
/// Também carrega a estimativa adaptativa de custo entre frames.
pub struct StreamScheduler {
    frame: u64,
    waiting_since: [Option<u64>; 3],
    est_ms: [f32; 3],
    worst_ms: [f32; 3],
}

impl Default for StreamScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamScheduler {
    pub fn new() -> Self {
        Self {
            frame: 0,
            waiting_since: [None; 3],
            est_ms: STREAM_EST_FLOOR_MS,
            worst_ms: [0.0; 3],
        }
    }

    /// Ordem de execução deste frame: mais antiga esperando primeiro.
    pub fn begin_frame(&mut self, eligible: [bool; 3]) -> [StreamQueue; 3] {
        self.frame += 1;
        for i in 0..3 {
            if eligible[i] && self.waiting_since[i].is_none() {
                self.waiting_since[i] = Some(self.frame);
            }
        }
        let frame = self.frame;
        let waiting = self.waiting_since;
        let mut order = STREAM_QUEUES;
        order.sort_by_key(|q| {
            let i = *q as usize;
            let age = waiting[i].map(|since| frame - since).unwrap_or(0);
            // Mais velha primeiro; empate gira com o frame.
            (std::cmp::Reverse(age), (i + frame as usize) % 3)
        });
        order
    }

    /// Fecha o frame: fila atendida zera a espera; elegível não
    /// atendida continua envelhecendo e ganha prioridade no próximo.
    pub fn end_frame(&mut self, eligible: [bool; 3], served: [bool; 3], budget: &FrameBudget) {
        for i in 0..3 {
            if served[i] || !eligible[i] {
                self.waiting_since[i] = None;
            }
            if budget.worst_ms[i] > self.worst_ms[i] {
                self.worst_ms[i] = budget.worst_ms[i];
            }
        }
        self.est_ms = budget.est_ms;
    }

    pub fn est_ms(&self) -> [f32; 3] {
        self.est_ms
    }

    /// Pior passo indivisível já medido por fila (ms), desde o início.
    pub fn worst_ms(&self) -> [f32; 3] {
        self.worst_ms
    }
}

use crate::chunk::ChunkPos;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamConfig {
    /// Raio em chunks (quadrado de 2*raio+1 de lado).
    pub radius: i32,
    /// Folga além do raio antes de descarregar (histerese).
    pub unload_margin: i32,
    /// Máximo de chunks gerados por chamada de `update` (modo síncrono).
    pub load_budget: usize,
}

impl Default for StreamConfig {
    fn default() -> Self {
        // Raio 6 = 13x13 chunks (208x208 blocos), folga de 1 chunk,
        // 2 gerações por frame no modo síncrono.
        Self { radius: 6, unload_margin: 1, load_budget: 2 }
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct StreamReport {
    /// Chunks que entraram no conjunto ativo nesta chamada (precisam mesh).
    pub loaded: Vec<ChunkPos>,
    /// Chunks que saíram do conjunto ativo (mesh pode ser liberada).
    pub unloaded: Vec<ChunkPos>,
    /// Quantos ainda faltam carregar dentro do raio.
    pub pending: usize,
}

/// Plano assíncrono de um frame: o que pedir para as threads, o que já
/// ativou na hora e o que descarregar/cancelar.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct StreamPlan {
    /// Pedidos de geração para as threads de trabalho.
    pub load_requests: Vec<ChunkPos>,
    /// Ativados na hora porque já estavam guardados no mundo (editados).
    pub loaded: Vec<ChunkPos>,
    /// Saíram do conjunto ativo (mesh pode ser liberada).
    pub unloaded: Vec<ChunkPos>,
    /// Pedidos em voo cancelados por terem ficado longe demais;
    /// se o resultado chegar, deve ser descartado.
    pub cancelled: Vec<ChunkPos>,
    /// Quantos ainda faltam dentro do raio (fila + em voo).
    pub pending: usize,
}

pub struct ChunkStreamer {
    config: StreamConfig,
    center: Option<ChunkPos>,
    /// Ponto à frente do jogador (posição + velocidade): a fila prioriza
    /// o que ele vai ver, não só o que está embaixo dele.
    focus: Option<ChunkPos>,
    active: HashSet<ChunkPos>,
    loading: HashSet<ChunkPos>,
    pending: VecDeque<ChunkPos>,
    #[cfg(feature="qa-pearl-stream-tickets")] collision_tickets:Vec<ChunkPos>,
    #[cfg(feature="qa-pearl-stream-tickets")] ticket_loading:HashSet<ChunkPos>,
    #[cfg(feature="qa-pearl-stream-tickets")] ticket_resident:HashSet<ChunkPos>,
}

impl ChunkStreamer {
    pub fn new(config: StreamConfig) -> Self {
        Self {
            config,
            center: None,
            focus: None,
            active: HashSet::new(),
            loading: HashSet::new(),
            pending: VecDeque::new(),
            #[cfg(feature="qa-pearl-stream-tickets")] collision_tickets:Vec::new(),
            #[cfg(feature="qa-pearl-stream-tickets")] ticket_loading:HashSet::new(),
            #[cfg(feature="qa-pearl-stream-tickets")] ticket_resident:HashSet::new(),
        }
    }

    #[cfg(feature="qa-pearl-stream-tickets")]
    pub fn set_collision_tickets(&mut self,mut positions:Vec<ChunkPos>)->bool{
        positions.sort_unstable_by_key(|p|(p.x,p.z));positions.dedup();
        if positions.len()>32{return false;}
        self.collision_tickets=positions;true
    }
    #[cfg(feature="qa-pearl-stream-tickets")]
    fn has_ticket(&self,p:ChunkPos)->bool{self.collision_tickets.binary_search_by_key(&(p.x,p.z),|q|(q.x,q.z)).is_ok()}
    #[cfg(any(feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
    pub(crate) fn activate_map_live_residents(&mut self, world:&World, exact:&[ChunkPos])->bool{
        if !self.active.is_empty()||!self.loading.is_empty()||!self.pending.is_empty()||self.center.is_some()||self.focus.is_some()
            ||exact.len()!=9||world.chunk_count()!=exact.len(){return false;}
        let positions:HashSet<_>=exact.iter().copied().collect();
        if positions.len()!=exact.len()||positions.iter().any(|&p|world.chunk(p).is_none()){return false;}
        self.active=positions;true
    }

    #[cfg(feature="qa-cartography-table-native-app")]
    pub(crate) fn activate_mct_resident(&mut self,world:&World,_permit:&crate::launch_root::cartography_table_native::Permit)->bool{
        let cp=crate::cartography_table_native::CP;
        if !self.active.is_empty()||!self.loading.is_empty()||!self.pending.is_empty()||self.center.is_some()||self.focus.is_some()
            ||!crate::cartography_table_native::world_shape(world,false)||world.chunk(cp).is_none(){return false;}
        self.active.insert(cp);true
    }

    #[cfg(feature="qa-cartography-table-native-durable")]
    pub(crate) fn activate_mcd_cold_resident(&mut self,world:&World,cap:&crate::launch_root::cartography_table_native::Capability)->bool{
        let cp=crate::cartography_table_native::CP;
        if !cap.is_durable()||cap.durable_stage()!=1||cap.recheck().is_err()
            ||!self.active.is_empty()||!self.loading.is_empty()||!self.pending.is_empty()||self.center.is_some()||self.focus.is_some()
            ||!crate::cartography_table_native::world_shape(world,true)||world.chunk(cp).is_none(){return false;}
        self.active.insert(cp);true
    }

    #[cfg(feature="qa-cartography-table-native-zoom")]
    pub(crate) fn activate_mcz_resident(&mut self,world:&World,cap:&crate::launch_root::cartography_table_native::zoom::Capability)->bool{
        let cp=crate::cartography_table_native::CP;
        if cap.recheck().is_err()||!self.active.is_empty()||!self.loading.is_empty()||!self.pending.is_empty()
            ||self.center.is_some()||self.focus.is_some()||!crate::cartography_table_native::world_shape(world,true)||world.chunk(cp).is_none(){return false;}
        self.active.insert(cp);true
    }
    pub fn config(&self) -> StreamConfig {
        self.config
    }

    pub fn set_radius(&mut self, radius: i32) {
        self.config.radius = radius.max(1);
        self.center = None; // força reconstruir a fila na próxima chamada
    }

    pub fn is_active(&self, pos: ChunkPos) -> bool {
        self.active.contains(&pos)
    }

    pub fn is_loading(&self, pos: ChunkPos) -> bool {
        self.loading.contains(&pos)
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Conjunto ativo (para o occlusion culling não atravessar chunk
    /// que não está carregado).
    pub fn active_positions(&self) -> HashSet<ChunkPos> {
        self.active.clone()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len() + self.loading.len()
    }

    /// Carrega de uma vez uma área pequena ao redor do centro (spawn /
    /// carregar save), para o jogador não nascer caindo no vazio enquanto
    /// o resto do raio entra pelo streaming normal.
    pub fn prime(&mut self, world: &mut World, center: ChunkPos, prime_radius: i32) -> Vec<ChunkPos> {
        let mut loaded = Vec::new();
        for dz in -prime_radius..=prime_radius {
            for dx in -prime_radius..=prime_radius {
                let pos = center.offset(dx, dz);
                if self.active.insert(pos) {
                    #[cfg(feature="qa-pearl-stream-tickets")] {self.ticket_loading.remove(&pos);self.ticket_resident.remove(&pos);}
                    self.loading.remove(&pos);
                    world.ensure_chunk(pos);
                    loaded.push(pos);
                }
            }
        }
        self.center = None;
        loaded
    }

    fn rebuild_pending(&mut self, center: ChunkPos) {
        let r = self.config.radius;
        let mut wanted: Vec<ChunkPos> = Vec::new();
        for dz in -r..=r {
            for dx in -r..=r {
                let pos = center.offset(dx, dz);
                if !self.active.contains(&pos) && !self.loading.contains(&pos) {
                    wanted.push(pos);
                }
            }
        }
        // Mais perto primeiro, com viés para a frente: distância ao centro
        // mais metade da distância ao foco (para onde o jogador voa).
        // Desempate por posição para a fila ser determinística.
        let focus = self.focus.unwrap_or(center);
        wanted.sort_by_key(|p| (2 * p.dist2(center) + p.dist2(focus), p.x, p.z));
        self.pending = wanted.into();
    }

    /// Parte comum aos dois modos: descarrega o que ficou longe, cancela
    /// pedidos em voo longe demais e reconstrói a fila se o centro mudou.
    fn housekeeping(
        &mut self,
        world: &mut World,
        center: ChunkPos,
    ) -> (Vec<ChunkPos>, Vec<ChunkPos>) {
        let limit = self.config.radius + self.config.unload_margin;
        let leaving: Vec<ChunkPos> = self
            .active
            .iter()
            .copied()
            .filter(|p| p.chebyshev(center) > limit)
            .collect();
        #[cfg(feature="qa-pearl-stream-tickets")]
        {
            let release:Vec<_>=self.ticket_resident.iter().copied().filter(|p|!self.has_ticket(*p)).collect();
            for p in release{
                self.ticket_resident.remove(&p);
                if !self.active.contains(&p)&&p.chebyshev(center)>self.config.radius
                    &&world.chunk(p).is_some_and(|c|!c.edited){world.remove_chunk(p);}
            }
        }
        let mut unloaded = Vec::new();
        for pos in leaving {
            self.active.remove(&pos);
            unloaded.push(pos);
            let edited = world.chunk(pos).map(|c| c.edited).unwrap_or(false);
            #[cfg(feature="qa-pearl-stream-tickets")] let retained=self.has_ticket(pos);
            #[cfg(not(feature="qa-pearl-stream-tickets"))] let retained=false;
            #[cfg(feature="qa-pearl-stream-tickets")]
            if retained{self.ticket_resident.insert(pos);}
            if !edited&&!retained {world.remove_chunk(pos);}
            // Editado: fica guardado no World, fora do ativo.
        }
        let cancelled: Vec<ChunkPos> = self
            .loading
            .iter()
            .copied()
            .filter(|p| {
                #[cfg(feature="qa-pearl-stream-tickets")] {p.chebyshev(center)>limit&&!self.has_ticket(*p)}
                #[cfg(not(feature="qa-pearl-stream-tickets"))] {p.chebyshev(center)>limit}
            })
            .collect();
        for pos in &cancelled {
            self.loading.remove(pos);
            #[cfg(feature="qa-pearl-stream-tickets")] self.ticket_loading.remove(pos);
        }
        if self.center != Some(center) {
            self.center = Some(center);
            self.rebuild_pending(center);
        }
        (unloaded, cancelled)
    }

    /// Modo assíncrono: planeja um frame sem gerar nada na hora.
    /// `max_requests` é o teto de pedidos novos neste frame (quem chama
    /// combina com o teto de trabalhos em voo do pool de threads).
    /// Define o foco à frente do jogador; se ele mudou de chunk, a fila
    /// pendente é reordenada na hora (barato: dezenas de itens).
    pub fn set_focus(&mut self, focus: ChunkPos) {
        if self.focus != Some(focus) {
            self.focus = Some(focus);
            if let Some(center) = self.center {
                let mut pending: Vec<ChunkPos> = self.pending.drain(..).collect();
                pending.sort_by_key(|p| (2 * p.dist2(center) + p.dist2(focus), p.x, p.z));
                self.pending = pending.into();
            }
        }
    }

    pub fn plan(&mut self, world: &mut World, center: ChunkPos, max_requests: usize) -> StreamPlan {
        let (unloaded, cancelled) = self.housekeeping(world, center);
        let mut plan = StreamPlan { unloaded, cancelled, ..Default::default() };
        let mut budget = max_requests;
        #[cfg(feature="qa-pearl-stream-tickets")]
        {
            let mut ticket_budget=budget.min(2);
            for &pos in &self.collision_tickets{
                if ticket_budget==0||budget==0{break;}
                if self.active.contains(&pos)||self.loading.contains(&pos)||world.contains_chunk(pos){continue;}
                self.loading.insert(pos);
                self.ticket_loading.insert(pos);
                plan.load_requests.push(pos);ticket_budget-=1;budget-=1;
            }
        }
        while budget > 0 {
            let Some(pos) = self.pending.pop_front() else { break };
            if self.active.contains(&pos)
                || self.loading.contains(&pos)
                || pos.chebyshev(center) > self.config.radius
            {
                continue; // já ativo/em voo ou ficou para trás
            }
            if world.contains_chunk(pos) {
                // Editado guardado: ativa na hora, sem gerar de novo.
                self.active.insert(pos);
                #[cfg(feature="qa-pearl-stream-tickets")] self.ticket_resident.remove(&pos);
                plan.loaded.push(pos);
            } else {
                self.loading.insert(pos);
                plan.load_requests.push(pos);
            }
            budget -= 1;
        }
        plan.pending = self.pending.len() + self.loading.len();
        plan
    }

    /// Entrega um chunk gerado pelas threads. Retorna `true` se ele entrou
    /// no conjunto ativo; `false` se o pedido tinha sido cancelado (o
    /// chamador descarta o chunk em vez de inserir no mundo).
    pub fn complete_load(&mut self, pos: ChunkPos) -> bool {
        if self.loading.remove(&pos) {
            #[cfg(feature="qa-pearl-stream-tickets")]
            if self.ticket_loading.remove(&pos)&&self.center.is_some_and(|c|pos.chebyshev(c)>self.config.radius){
                if !self.has_ticket(pos){return false;}
                self.ticket_resident.insert(pos);return true;
            }
            self.active.insert(pos);
            #[cfg(feature="qa-pearl-stream-tickets")] self.ticket_resident.remove(&pos);
            true
        } else {
            false
        }
    }

    /// Modo síncrono: descarrega o que ficou longe e gera até
    /// `load_budget` chunks novos, do mais perto para o mais longe.
    pub fn update(&mut self, world: &mut World, center: ChunkPos) -> StreamReport {
        let (unloaded, _cancelled) = self.housekeeping(world, center);
        let mut report = StreamReport { unloaded, ..Default::default() };
        let mut budget = self.config.load_budget;
        while budget > 0 {
            let Some(pos) = self.pending.pop_front() else { break };
            if self.active.contains(&pos)
                || self.loading.contains(&pos)
                || pos.chebyshev(center) > self.config.radius
            {
                continue; // já ativo ou ficou para trás; não gasta orçamento
            }
            world.ensure_chunk(pos);
            self.active.insert(pos);
            report.loaded.push(pos);
            budget -= 1;
        }
        report.pending = self.pending.len() + self.loading.len();
        report
    }
}

#[cfg(all(test,feature="qa-pearl-stream-tickets"))]
#[test]
fn pearl_collision_tickets_async_bounded_no_render_and_release(){
    use crate::chunk::Chunk;
    let mut world=World::new(73);let mut stream=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:1,load_budget:2});
    let center=ChunkPos::new(0,0);let a=ChunkPos::new(20,0);let b=ChunkPos::new(21,0);let c=ChunkPos::new(22,0);
    assert!(stream.set_collision_tickets(vec![c,b,a,a]));
    let first=stream.plan(&mut world,center,2);assert_eq!(first.load_requests,vec![a,b]);assert_eq!(world.chunk_count(),0);
    assert!(stream.complete_load(a));world.insert_chunk(Chunk::new(a));
    assert!(!stream.is_active(a));assert!(world.contains_chunk(a));
    // A pending job is retained outside display radius while the flight owns it.
    let next=stream.plan(&mut world,center,1);assert_eq!(next.load_requests,vec![c]);assert!(!next.cancelled.contains(&b));
    assert!(stream.complete_load(b));world.insert_chunk(Chunk::new(b));assert!(!stream.is_active(b));
    // Release one loaded chunk and a pending request; no distant mesh or
    // late worker insertion allowed. Existing edited chunks remain safe.
    assert!(stream.set_collision_tickets(vec![b]));
    let release=stream.plan(&mut world,center,0);assert!(release.cancelled.contains(&c));assert!(!stream.complete_load(c));
    assert!(!world.contains_chunk(a));assert!(world.contains_chunk(b));
    let arrival=stream.plan(&mut world,b,2);assert!(arrival.loaded.contains(&b));assert!(stream.is_active(b));
    assert!(stream.set_collision_tickets(vec![]));stream.plan(&mut world,b,0);assert!(world.contains_chunk(b));
    assert!(!stream.set_collision_tickets((0..33).map(|x|ChunkPos::new(x,5)).collect()));
    println!("PEARL_COLLISION_TICKETS_OK request_budget=2 dedup=1 far_resident=2 render_excluded=2 cancelled=1 released=1 active_arrival=1 cap32=1");
}
