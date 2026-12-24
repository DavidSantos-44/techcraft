//! Fluidos simples e contidos: água e lava com fonte, níveis correndo
//! e caindo, espalhamento por fila com orçamento por tick (nada de
//! simulação infinita varrendo o mundo), interação água×lava no modelo
//! clássico e balde para pegar/colocar fonte.
//!
//! Regras (versão contida do clássico):
//! - fonte espalha para baixo como "caindo" e para os lados com nível
//!   crescente (água até 7, lava até 3 no mundo normal);
//! - fluido correndo sem fonte vizinha seca; dois vizinhos fonte de
//!   água sobre apoio viram fonte nova (água infinita clássica);
//! - lava fonte + água = obsidiana; lava correndo + água de lado =
//!   pedregulho; água por cima de lava correndo = pedra;
//! - água atualiza a cada 0,25 s; lava a cada 0,5 s no Nether e
//!   1,5 s nas demais dimensões, com teto de
//!   posições processadas por tick — lago grande não trava o frame.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use crate::block::{
    fluid_block, fluid_info, fluid_max_level, is_fluid, water_breaks_plant, FluidKind, BlockId,
    COBBLESTONE, LAVA, OBSIDIAN, STONE, WATER,
};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, SECTION_HEIGHT, SECTIONS_PER_CHUNK, WORLD_HEIGHT};
use crate::dimension::Dimension;
use crate::item::{ItemId, ITEM_BUCKET, ITEM_LAVA_BUCKET, ITEM_WATER_BUCKET};
use crate::math::{IVec3, Vec3};
use crate::world::World;

/// Teto de posições de fluido processadas por tick de jogo (0,05 s).
pub const FLUID_BUDGET_PER_TICK: usize = 256;
/// Orçamento de CPU do relight do fluido por frame (ms). O relight
/// saiu do tick: religar todos os chunks alterados (+ vizinhos) de
/// uma vez custava P95 de 24,33 ms no frame (veto do dot em
/// c4de43d, 24,22 ms só de luz). Agora é fila em duas fases drenada
/// neste orçamento — no mínimo um chunk-fase por chamada, para o
/// backlog sempre andar — e a luz visível só muda na fase 2, sem
/// escurecer a tela enquanto drena.
pub const LIGHT_BUDGET_MS: f32 = 0.5;
const WATER_DELAY_TICKS: u64 = 5; // 0,25 s
const LAVA_DELAY_TICKS: u64 = 30; // 1,5 s
const NETHER_LAVA_DELAY_TICKS: u64 = 10; // 0,5 s

/// Atraso entre passos do fluido, em ticks de jogo (vanilla:
/// água 5, lava 10 no Nether e 30 nas demais dimensões).
fn delay_ticks(kind: FluidKind, dimension: Dimension) -> u64 {
    match kind {
        FluidKind::Water => WATER_DELAY_TICKS,
        FluidKind::Lava if dimension == Dimension::Infernal => NETHER_LAVA_DELAY_TICKS,
        FluidKind::Lava => LAVA_DELAY_TICKS,
    }
}

/// Grupo de chunks aguardando relight, em duas fases (ver
/// `World::relight_chunk_phase1/phase2`): fase 1 calcula rascunho
/// sem semear do próprio grupo (mata luz fantasma) sem tocar a luz
/// visível; fase 2 grava o final semeando dos rascunhos.
struct LightJob {
    positions: Vec<ChunkPos>,
    group: HashSet<ChunkPos>,
    revisions: Vec<(ChunkPos, Option<u64>)>,
    phase1: HashMap<ChunkPos, (Vec<u8>, Vec<u8>)>,
    phase: u8,
    next: usize,
    /// Só suprime quando nenhuma unidade publicou luz diferente e
    /// não houve edições/carga/saída desde o grupo anterior.
    can_skip_mesh: bool,
    phase2_draft: (Vec<u8>, Vec<u8>),
}

#[cfg(feature="qa-light-boundary-closure")]
pub(crate) fn boundary_closure_enabled()->bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| crate::launch_root::permits_light_qa_in_process() && std::env::var("TECHCRAFT_QA_LIGHT_CLOSURE").as_deref()==Ok("1"))
}

#[cfg(feature="qa-light-boundary-closure")]
#[derive(Default)]
struct BoundaryNotifications {
    order:Vec<ChunkPos>,
    seen:HashSet<ChunkPos>,
}
#[cfg(feature="qa-light-boundary-closure")]
#[derive(Default)]
struct BoundaryRepair {
    queue:VecDeque<ChunkPos>,
    queued:HashSet<ChunkPos>,
    drafts:HashMap<ChunkPos,(Vec<u8>,Vec<u8>)>,
    scratch:(Vec<u8>,Vec<u8>),
    publish:VecDeque<ChunkPos>,
    published:Vec<ChunkPos>,
    // Contrato histórico da API não seletiva: grupo inteiro, mesmo
    // quando o rascunho é idêntico. Só o caminho !FOR_MESH instancia
    // a caixa/coleções; o App seletivo mantém apenas um ponteiro nulo.
    notifications:Option<Box<BoundaryNotifications>>,
    units:u64,
    neighbor_wakes:u64,
    legacy_units:u64,
}
#[cfg(feature="qa-light-boundary-closure")]
impl BoundaryRepair {
    fn enqueue<const FOR_MESH:bool>(&mut self,pos:ChunkPos,world:&World) {
        if world.contains_chunk(pos)&&self.queued.insert(pos){
            self.queue.push_back(pos);
            if !FOR_MESH {
                let group=self.notifications.get_or_insert_with(||Box::new(BoundaryNotifications::default()));
                if group.seen.insert(pos){group.order.push(pos);}
            }
        }
    }
    fn finish<const FOR_MESH:bool>(&mut self,world:&World)->Vec<ChunkPos>{
        if FOR_MESH {
            return std::mem::take(&mut self.published);
        }
        self.published.clear();
        let Some(group)=self.notifications.take() else{return Vec::new()};
        let mut done=group.order;
        done.retain(|&pos|world.contains_chunk(pos));
        done
    }
    fn take_units<const FOR_MESH:bool>(&mut self,world:&mut World,pending:&mut VecDeque<ChunkPos>,max:usize)->Vec<ChunkPos> {
        if max==0{return Vec::new()}
        let (external,touched)=world.take_light_repair_pending();
        // Mudanças externas são notificadas pela geometria e pelas
        // faces síncronas realmente alteradas. Não invalide rascunhos
        // independentes: reavalie somente a dependência alterada.
        if !pending.is_empty()||!external.is_empty()||!touched.is_empty(){
            self.publish.clear();
            self.drafts.retain(|p,_|world.contains_chunk(*p));
        }
        for p in external.into_iter().chain(pending.drain(..)){self.enqueue::<FOR_MESH>(p,world);}
        for pos in touched {
            for p in [pos,pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)] {
                // Um rascunho pode ter lido uma versão síncrona antiga.
                // Sem rascunho, a face real já foi conferida no World.
                if self.drafts.contains_key(&p){self.enqueue::<FOR_MESH>(p,world);}
            }
        }
        for _ in 0..max {
            if let Some(pos)=self.queue.pop_front(){
                self.queued.remove(&pos);
                self.units+=1;
                let Some((changed,faces))=world.boundary_repair_step(pos,&self.drafts,&mut self.scratch) else{self.drafts.remove(&pos);continue;};
                if !changed {continue;}
                let next=std::mem::take(&mut self.scratch);
                self.scratch=self.drafts.insert(pos,next).unwrap_or_default();
                for (side,(dx,dz)) in [(1,0),(-1,0),(0,1),(0,-1)].into_iter().enumerate(){
                    if faces&(1<<side)!=0 {
                        let prior=self.queue.len();
                        self.enqueue::<FOR_MESH>(pos.offset(dx,dz),world);
                        self.neighbor_wakes+=u64::from(self.queue.len()!=prior);
                    }
                }
            } else {
                if self.publish.is_empty() {
                    let mut keys:Vec<_>=self.drafts.keys().copied().collect();
                    keys.sort_unstable();
                    self.publish.extend(keys);
                }
                let Some(pos)=self.publish.pop_front() else {return self.finish::<FOR_MESH>(world)};
                if let Some(draft)=self.drafts.remove(&pos){
                    if world.boundary_repair_publish(pos,draft)&&!self.published.contains(&pos){self.published.push(pos);}
                }
                if self.publish.is_empty() {return self.finish::<FOR_MESH>(world)}
            }
        }
        // Sem publicação quando os canais eram iguais: se a última
        // unidade consumiu a fila exatamente no orçamento, entregue
        // aqui; backlog==0 não pode deixar a notificação para o futuro.
        // No caminho seletivo isto é removido em monomorfização.
        if !FOR_MESH && self.queue.is_empty() && self.drafts.is_empty(){
            return self.finish::<FOR_MESH>(world);
        }
        Vec::new()
    }
    fn backlog(&self)->usize { self.queue.len()+self.drafts.len() }
}
// Scheduler canônico experimental só nos testes: o final de um chunk
// depende de rascunhos INTRÍNSECOS dos vizinhos, não da luz publicada
// nem de quais chunks compartilharam um lote. Uma unidade calcula um
// cache miss ou publica um chunk final; memória limitada.
// QA-only last-unit admission, not a fixed unit cap. Use conservative
// rolling observed max for each unit kind + reserve for mesh callbacks.
#[cfg(test)]
#[derive(Default)]
struct PredictiveLightQa{
    observed:[VecDeque<u64>;2],
    pub(crate) units:usize,pub(crate) stops:usize,pub(crate) forced_first:usize,
    pub(crate) underestimates:usize,pub(crate) unit_max_ns:u64,
}
#[cfg(test)]
impl PredictiveLightQa{
    const WINDOW:usize=16;
    const CALLBACK_RESERVE_NS:u64=20_000;
    fn estimate(&self,kind:usize)->u64{
        // S26 actual final P95 ~0.266ms; S32 intrinsic ~0.120ms avg
        // Windows. Warm-up is conservative, then observed rolling max.
        let initial=if kind==0{150_000}else{300_000};
        let max=self.observed[kind].iter().copied().max().unwrap_or(initial);
        max+10_000
    }
    fn record(&mut self,kind:usize,estimate:u64,actual:u64){
        self.units+=1;self.underestimates+=usize::from(actual>estimate);self.unit_max_ns=self.unit_max_ns.max(actual);
        let q=&mut self.observed[kind];if q.len()==Self::WINDOW{q.pop_front();}q.push_back(actual);
    }
}
#[cfg(test)]
#[derive(Default)]
struct CanonicalLightQa{
    drafts:HashMap<ChunkPos,(Vec<u8>,Vec<u8>)>,
    revisions:HashMap<ChunkPos,u64>,
    lru:VecDeque<ChunkPos>,
    final_draft:(Vec<u8>,Vec<u8>),
    // peak bytes, misses, hits at final, finals, changed, pending peak
    stats:[usize;6],
    intrinsic_no_border:bool,
    predictive:Option<PredictiveLightQa>,
}
#[cfg(test)]
impl CanonicalLightQa{
    const CAP:usize=64;
    fn touch(&mut self,p:ChunkPos){
        if let Some(at)=self.lru.iter().position(|q|*q==p){self.lru.remove(at);}
        self.lru.push_back(p);
    }
    fn put(&mut self,p:ChunkPos,rev:u64,draft:(Vec<u8>,Vec<u8>)){
        if !self.drafts.contains_key(&p)&&self.drafts.len()==Self::CAP{
            let oldest=self.lru.pop_front().unwrap();self.drafts.remove(&oldest);self.revisions.remove(&oldest);
        }
        self.drafts.insert(p,draft);self.revisions.insert(p,rev);self.touch(p);self.stats[1]+=1;
    }
    fn peak(&mut self){
        let bytes=self.drafts.len()*((CHUNK_SIZE*CHUNK_SIZE*WORLD_HEIGHT)as usize)*2+
            self.final_draft.0.capacity()+self.final_draft.1.capacity();
        self.stats[0]=self.stats[0].max(bytes);
    }
}
#[derive(Default)]
pub struct FluidSystem {
    queue: VecDeque<(IVec3, u64)>,
    queued: HashSet<IVec3>,
    /// Alterações explícitas da casca (não movimentos do solver)
    /// nas faces. Se o outro lado está frio, reavalia aquele voxel
    /// quando esse vizinho entra; não acorda o lençol inteiro.
    explicit_edge_edits: HashSet<IVec3>,
    awaiting_edge_edits: HashMap<ChunkPos, std::collections::BTreeSet<(i32,i32,i32)>>,
    tick_count: u64,
    accumulator: f32,
    /// Plantas quebradas pela água desde o último `take`: a casca
    /// transforma em drop com o loot existente (survival).
    broken_plants: Vec<(IVec3, BlockId)>,
    /// Chunks cuja luz o fluido invalidou e ainda não entraram num
    /// grupo de relight (deduplicados por `light_queued`).
    light_pending: VecDeque<ChunkPos>,
    light_queued: HashSet<ChunkPos>,
    light_active: Option<LightJob>,
    #[cfg(feature="qa-light-boundary-closure")]
    boundary_repair: BoundaryRepair,
    last_mesh_epoch: Option<u64>,
    /// Somente chunks do save já ativados pelo streamer. Um tick que
    /// pode atualizar fluido também recupera até 784 voxels de um
    /// interior e adiciona no máximo 64 candidatos à fila normal.
    reopened_interior: VecDeque<ChunkPos>,
    #[cfg(test)] qa_canonical:Option<CanonicalLightQa>,
    #[cfg(test)] qa_legacy_light_units:usize,
}

impl FluidSystem {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub(crate) fn qa_enable_canonical_light(&mut self){
        #[cfg(feature="qa-light-boundary-closure")]
        assert!(!boundary_closure_enabled(),"não misturar dois candidatos de luz");
        assert_eq!(self.light_backlog(),0);self.qa_canonical=Some(CanonicalLightQa::default());
    }
    #[cfg(all(test,feature="experimental-natural-springs"))]
    pub(crate) fn qa_enable_canonical_light_no_border(&mut self){
        self.qa_enable_canonical_light();self.qa_canonical.as_mut().unwrap().intrinsic_no_border=true;
    }
    #[cfg(all(test,feature="experimental-natural-springs"))]
    pub(crate) fn qa_enable_canonical_light_predictive_no_border(&mut self){
        self.qa_enable_canonical_light_no_border();self.qa_canonical.as_mut().unwrap().predictive=Some(PredictiveLightQa::default());
    }
    #[cfg(all(test,feature="experimental-natural-springs"))]
    pub(crate) fn qa_predictive_metrics(&self)->(usize,usize,usize,usize,u64){
        let p=self.qa_canonical.as_ref().unwrap().predictive.as_ref().unwrap();
        (p.units,p.stops,p.forced_first,p.underestimates,p.unit_max_ns)
    }
    #[cfg(test)]
    fn qa_next_canonical_kind(&self,world:&World)->Option<usize>{
        let state=self.qa_canonical.as_ref()?;
        let pos=*self.light_pending.iter().find(|p|world.contains_chunk(**p))?;
        for n in [pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)]{
            if let Some(rev)=world.external_light_revision(n){
                if state.revisions.get(&n).copied()!=Some(rev)||!state.drafts.contains_key(&n){return Some(0);}
            }
        }
        Some(1)
    }
    #[cfg(test)]
    fn qa_process_light_predictive(&mut self,world:&mut World)->Vec<ChunkPos>{
        let start=Instant::now();let deadline=(LIGHT_BUDGET_MS as f64*1e6)as u64;let mut done=Vec::new();let mut ran=0;
        loop{
            let Some(kind)=self.qa_next_canonical_kind(world)else{
                // Drain absent FIFO entries using the original unit path.
                done.extend(self.qa_process_canonical(world,1));break;
            };
            let elapsed=start.elapsed().as_nanos().min(u64::MAX as u128)as u64;
            let estimate=self.qa_canonical.as_ref().unwrap().predictive.as_ref().unwrap().estimate(kind);
            let fits=elapsed.saturating_add(estimate).saturating_add(PredictiveLightQa::CALLBACK_RESERVE_NS)<=deadline;
            if !fits&&ran>0{self.qa_canonical.as_mut().unwrap().predictive.as_mut().unwrap().stops+=1;break;}
            if !fits{self.qa_canonical.as_mut().unwrap().predictive.as_mut().unwrap().forced_first+=1;}
            let before=self.qa_canonical.as_ref().unwrap().stats;let t=Instant::now();
            done.extend(self.qa_process_canonical(world,1));
            let actual=t.elapsed().as_nanos().min(u64::MAX as u128)as u64;
            let state=self.qa_canonical.as_mut().unwrap();
            assert_eq!(state.stats[1]-before[1],usize::from(kind==0));
            assert_eq!(state.stats[3]-before[3],usize::from(kind==1));
            state.predictive.as_mut().unwrap().record(kind,estimate,actual);ran+=1;
            if self.light_pending.is_empty(){break;}
        }done
    }
    #[cfg(test)]
    pub(crate) fn qa_relight_units(&self)->usize{
        self.qa_canonical.as_ref().map_or(self.qa_legacy_light_units,|s|s.stats[1]+s.stats[3])
    }
    #[cfg(test)]
    pub(crate) fn qa_canonical_metrics(&self)->[usize;6]{
        self.qa_canonical.as_ref().map_or([0;6],|s|s.stats)
    }
    #[cfg(test)]
    pub(crate) fn qa_arrival_light(&mut self,world:&World,pos:ChunkPos){
        if self.qa_canonical.is_some(){
            let (x,z)=pos.origin();self.queue_light(world,IVec3::new(x,0,z));
        }
    }
    #[cfg(test)]
    fn qa_process_canonical(&mut self,world:&mut World,max_units:usize)->Vec<ChunkPos>{
        let state=self.qa_canonical.as_mut().unwrap();let mut units=0;let mut done=Vec::new();
        state.stats[5]=state.stats[5].max(self.light_pending.len());
        while units<max_units{
            let Some(&pos)=self.light_pending.front()else{break;};
            if !world.contains_chunk(pos){
                self.light_pending.pop_front();self.light_queued.remove(&pos);continue;
            }
            let neighbors=[pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)];
            let mut miss=None;let mut hits=0;
            for neighbor in neighbors{
                if let Some(rev)=world.external_light_revision(neighbor){
                    if state.revisions.get(&neighbor).copied()==Some(rev)&&state.drafts.contains_key(&neighbor){
                        state.touch(neighbor);hits+=1;
                    }else{miss=Some((neighbor,rev));break;}
                }
            }
            if let Some((neighbor,rev))=miss{
                #[cfg(feature="experimental-natural-springs")]
                let draft=(if state.intrinsic_no_border{world.qa_intrinsic_light_no_border(neighbor)}else{world.qa_intrinsic_light(neighbor)}).expect("vizinho residente");
                #[cfg(not(feature="experimental-natural-springs"))]
                let draft=world.qa_intrinsic_light(neighbor).expect("vizinho residente");
                state.put(neighbor,rev,draft);units+=1;state.peak();continue;
            }
            units+=1;state.stats[2]+=hits;state.stats[3]+=1;
            if world.relight_chunk_phase2_compare(pos,&state.drafts,&mut state.final_draft){state.stats[4]+=1;}
            state.peak();
            self.light_pending.pop_front();self.light_queued.remove(&pos);
            // Entrega sempre o aviso conservador; política de meshing
            // otimizada fica fora desta prova.
            done.push(pos);
        }done
    }
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Só para provas de fluidos num mapa fechado: uma fila de
    /// atualizações vazia não encerra a varredura do interior do save.
    #[cfg(feature = "qa-spring-probe")]
    #[doc(hidden)]
    pub fn spring_probe_quiescent(&self) -> bool {
        self.queue.is_empty() && self.reopened_interior.is_empty()
    }

    /// Diagnóstico da bancada: conserva ordem e atraso restantes; não
    /// consulta no frame, não modifica fila, não força quiescência.
    #[cfg(all(test, feature = "qa-spring-probe"))]
    pub(crate) fn spring_probe_pending_snapshot(&self, world:&World)->(Vec<(IVec3,u64,BlockId)>,Vec<ChunkPos>) {
        let cells=self.queue.iter().take(8).map(|&(p,due)|
            (p,due.saturating_sub(self.tick_count),world.get_block(p))).collect();
        (cells,self.reopened_interior.iter().take(8).copied().collect())
    }
    /// Uma janela adicional de observação não está autorizada por
    /// contagens iguais. Exige as mesmas posições, ordem, atrasos e
    /// cursores de retomada, além da mesma fila de luz vazia.
    #[cfg(all(test, feature = "qa-spring-probe"))]
    pub(crate) fn spring_probe_same_pending(&self,other:&Self,world:&World,other_world:&World)->bool {
        self.qa_same_fluid_pending(other,world,other_world)
            && self.light_backlog()==0 && other.light_backlog()==0
    }

    // Fila de fluidos exata durante relight ainda ativo; a prova anterior
    // mantém o requisito adicional de luz zerada.
    #[cfg(all(test, feature = "qa-spring-probe"))]
    pub(crate) fn qa_same_fluid_pending(&self,other:&Self,world:&World,other_world:&World)->bool {
        self.tick_count==other.tick_count && self.accumulator.to_bits()==other.accumulator.to_bits()
            && self.queue.len()==other.queue.len()
            && self.queue.iter().zip(&other.queue).all(|(&(p,a),&(q,b))|
                p==q && a.saturating_sub(self.tick_count)==b.saturating_sub(other.tick_count)
                    && world.get_block(p)==other_world.get_block(q))
            && self.queued==other.queued && self.reopened_interior==other.reopened_interior
            && self.reopened_interior.iter().all(|&p| {
                let cursor=|w:&World| w.chunk(p).map(|c|(c.reopened_flow_mask,c.reopened_flow_cursor));
                cursor(world)==cursor(other_world)
            })
            && self.explicit_edge_edits==other.explicit_edge_edits
            && self.awaiting_edge_edits==other.awaiting_edge_edits
    }

    /// Backlog do relight em unidades chunk-fase (2 por chunk:
    /// rascunho + final), incluindo o grupo em andamento. É o
    /// número que diz se a luz está atrasando: com o orçamento por frame ele
    /// tem que voltar a zero entre um espalhamento e outro.
    pub fn light_backlog(&self) -> usize {
        #[cfg(feature="qa-light-boundary-closure")]
        if boundary_closure_enabled(){return self.light_pending.len()+self.boundary_repair.backlog();}
        let active = self.light_active.as_ref().map_or(0, |job| {
            let done = (job.phase as usize - 1) * job.positions.len() + job.next;
            job.positions.len() * 2 - done
        });
        self.light_pending.len() * 2 + active
    }

    /// Drena o relight dentro do orçamento de tempo do frame.
    /// `center` ordena o grupo do chunk mais perto do jogador para
    /// o mais longe. Devolve os chunks de grupos completos que
    /// precisam notificar a casca (luz mudou ou outro evento pode
    /// ter invalidado a malha).
    pub fn process_light(&mut self, world: &mut World, center: Option<ChunkPos>) -> Vec<ChunkPos> {
        self.process_light_budgeted::<true>(world, center)
    }

    /// Comparação opt-in: mesma cadência, publica também os avisos redundantes.
    pub fn process_light_legacy_mesh(&mut self, world: &mut World, center: Option<ChunkPos>) -> Vec<ChunkPos> {
        self.process_light_budgeted::<false>(world, center)
    }

    fn process_light_budgeted<const SELECTIVE: bool>(
        &mut self, world: &mut World, center: Option<ChunkPos>,
    ) -> Vec<ChunkPos> {
        #[cfg(test)]
        if self.qa_canonical.as_ref().is_some_and(|s|s.predictive.is_some()){return self.qa_process_light_predictive(world);}
        let start = Instant::now();
        let mut done = Vec::new();
        loop {
            done.extend(self.process_light_units_inner::<SELECTIVE>(world, center, 1));
            if self.light_backlog() == 0
                || start.elapsed().as_secs_f32() * 1000.0 >= LIGHT_BUDGET_MS
            {
                break;
            }
        }
        done
    }

    /// Versão determinística que notifica todo grupo publicado,
    /// inclusive se a luz já era igual. Mantém o contrato dos
    /// testes/consumidores antigos (não é a fila de malhas).
    pub fn process_light_units(
        &mut self,
        world: &mut World,
        center: Option<ChunkPos>,
        max_units: usize,
    ) -> Vec<ChunkPos> {
        self.process_light_units_inner::<false>(world, center, max_units)
    }

    /// Resultado seletivo para meshing; a simulação mantém exatamente
    /// as mesmas unidades de trabalho e fronteiras processadas.
    pub fn process_light_units_for_mesh(
        &mut self, world: &mut World, center: Option<ChunkPos>, max_units: usize,
    ) -> Vec<ChunkPos> {
        self.process_light_units_inner::<true>(world, center, max_units)
    }

    fn process_light_units_inner<const FOR_MESH: bool>(
        &mut self, world: &mut World, center: Option<ChunkPos>, max_units: usize,
    ) -> Vec<ChunkPos> {
        #[cfg(test)]
        if self.qa_canonical.is_some(){return self.qa_process_canonical(world,max_units);}
        #[cfg(feature="qa-light-boundary-closure")]
        if boundary_closure_enabled(){
            let result=self.boundary_repair.take_units::<FOR_MESH>(world,&mut self.light_pending,max_units);
            if max_units>0 {self.light_queued.clear();}
            return result;
        }
        let mut done = Vec::new();
        let mut units = 0;
        // Mudança externa (edição, luz síncrona, carregamento) invalida
        // o lote e seu halo. Mudanças do próprio fluido já entram no
        // próximo lote; não reiniciam um trabalho a cada onda de água.
        if max_units > 0 && self.light_active.as_ref().is_some_and(|job| {
            job.revisions.iter().any(|&(pos, rev)| world.external_light_revision(pos) != rev)
        }) {
            if let Some(job) = self.light_active.take() {
                self.last_mesh_epoch = None;
                for pos in job.positions {
                    if world.contains_chunk(pos) && self.light_queued.insert(pos) {
                        self.light_pending.push_back(pos);
                    }
                }
            }
        }
        while units < max_units {
            if self.light_active.is_none() {
                if self.light_pending.is_empty() {
                    break;
                }
                let mut positions: Vec<ChunkPos> = self.light_pending.drain(..)
                    .filter(|&pos| world.contains_chunk(pos)).collect();
                if positions.is_empty() {
                    self.light_queued.clear();
                    break;
                }
                self.light_queued.clear();
                if let Some(c) = center {
                    positions.sort_by_key(|p| p.dist2(c));
                }
                let group: HashSet<ChunkPos> = positions.iter().copied().collect();
                let deps: HashSet<ChunkPos> = positions.iter().flat_map(|&p| {
                    [p, p.offset(1, 0), p.offset(-1, 0), p.offset(0, 1), p.offset(0, -1)]
                }).collect();
                let revisions = deps.into_iter().map(|p| (p, world.external_light_revision(p))).collect();
                self.light_active = Some(LightJob {
                    positions,
                    group,
                    revisions,
                    phase1: HashMap::new(),
                    phase: 1,
                    next: 0,
                    can_skip_mesh: FOR_MESH && self.last_mesh_epoch == Some(world.external_light_epoch()),
                    phase2_draft: (Vec::new(), Vec::new()),
                });
            }
            let job = self.light_active.as_mut().expect("grupo ativo");
            let pos = job.positions[job.next];
            if FOR_MESH && self.last_mesh_epoch != Some(world.external_light_epoch()) {
                job.can_skip_mesh = false;
            }
            job.next += 1;
            units += 1;
            #[cfg(feature="qa-light-boundary-closure")]
            { self.boundary_repair.legacy_units+=1; }
            if job.phase == 1 {
                if let Some(result) = world.relight_chunk_phase1(pos, &job.group) {
                    job.phase1.insert(pos, result);
                }
            } else if FOR_MESH && job.can_skip_mesh {
                if world.relight_chunk_phase2_compare(pos, &job.phase1, &mut job.phase2_draft) {
                    job.can_skip_mesh = false;
                }
            } else {
                world.relight_chunk_phase2(pos, &job.phase1);
            }
            if job.next == job.positions.len() {
                if job.phase == 1 {
                    job.phase = 2;
                    job.next = 0;
                } else {
                    // Entrega a invalidação da malha no frame em que
                    // publica a última unidade, inclusive se esgotar o teto.
                    let epoch = world.external_light_epoch();
                    if !FOR_MESH || !job.can_skip_mesh || self.last_mesh_epoch != Some(epoch) {
                        done.extend(job.positions.iter().copied());
                    }
                    self.last_mesh_epoch = Some(epoch);
                    self.light_active = None;
                }
            }
        }
        #[cfg(test)] {self.qa_legacy_light_units+=units;}
        done
    }

    #[cfg(feature="qa-light-boundary-closure")]
    pub fn boundary_repair_metrics(&self)->(u64,u64){(self.boundary_repair.units+self.boundary_repair.legacy_units,self.boundary_repair.neighbor_wakes)}

    /// Marca chunk (+ vizinhos residentes) para relight orçado.
    /// Vizinho ausente não entra: ao carregar, a inserção religa a
    /// área de qualquer jeito.
    fn queue_light(&mut self, world: &World, pos: IVec3) {
        let cp = ChunkPos::from_world(pos.x, pos.z);
        for p in [cp, cp.offset(1, 0), cp.offset(-1, 0), cp.offset(0, 1), cp.offset(0, -1)] {
            if world.contains_chunk(p) && self.light_queued.insert(p) {
                self.light_pending.push_back(p);
            }
        }
    }

    /// Lote externo de voxels já com a luz pendente. Revoga um
    /// rascunho ativo que depende da geometria anterior e usa o mesmo
    /// orçamento do relight de fluido; não muda a dinâmica da água.
    pub fn notify_external_voxel_light(&mut self,world:&mut World,changed:&[IVec3]) {
        if changed.is_empty() {return;}
        let mut touched=std::collections::BTreeSet::new();
        let mut affected=std::collections::BTreeSet::new();
        for &p in changed {
            touched.insert(ChunkPos::from_world(p.x,p.z));
            affected.extend(crate::meshing::affected_chunks(p));
        }
        for cp in touched {world.bump_external_light_revision(cp);}
        for cp in affected {
            let (x,z)=cp.origin();
            self.queue_light(world,IVec3::new(x,0,z));
        }
    }

    /// Plantas que a água quebrou ao se espalhar (posição + bloco
    /// que estava lá), para a casca gerar o drop. Lava destrói sem
    /// registrar: item na lava queima, como no vanilla.
    pub fn take_broken_plants(&mut self) -> Vec<(IVec3, BlockId)> {
        std::mem::take(&mut self.broken_plants)
    }

    /// Avisa que a posição pode precisar atualizar: bloco
    /// colocado/quebrado, balde, pistão etc. Só a própria célula
    /// entra na fila: se não for fluido, ela acorda os vizinhos de
    /// fluido no atraso deles; enfileirar os vizinhos com atraso
    /// zero fazia a célula recém-molhada espalhar no mesmo tick,
    /// furando os 5 ticks do escoamento.
    pub fn notify(&mut self, pos: IVec3) {
        let x = pos.x.rem_euclid(CHUNK_SIZE);
        let z = pos.z.rem_euclid(CHUNK_SIZE);
        if (0..WORLD_HEIGHT).contains(&pos.y)
            && (x == 0 || x == CHUNK_SIZE-1 || z == 0 || z == CHUNK_SIZE-1)
        {
            self.explicit_edge_edits.insert(pos);
        }
        self.enqueue(pos, 0);
    }

    fn remember_cold_edge_edit(&mut self, world: &World, pos: IVec3) {
        for side in DIRS4 {
            let q = pos + side;
            let here = ChunkPos::from_world(pos.x,pos.z);
            let there = ChunkPos::from_world(q.x,q.z);
            if there != here && !world.contains_chunk(there) {
                self.awaiting_edge_edits.entry(there).or_default().insert((pos.x,pos.y,pos.z));
            }
        }
    }

    fn replay_edge_edits(&mut self, world: &World, ready: ChunkPos) {
        if !world.contains_chunk(ready) { return; }
        if let Some(edits) = self.awaiting_edge_edits.remove(&ready) {
            for (x,y,z) in edits {
                // enqueue e não notify: a outra face do canto tem seu
                // próprio registro; não realimenta este conjunto.
                self.enqueue(IVec3::new(x,y,z),0);
            }
        }
    }

    /// Reabre somente derivados interiores dos chunks editados que
    /// acabaram de se tornar ativos. As bordas mantêm a recuperação
    /// própria, que sabe quando os vizinhos ficaram residentes.
    pub fn notify_reopened_chunk_interior(&mut self, world: &World, pos: ChunkPos) -> bool {
        #[cfg(test)] self.qa_arrival_light(world,pos);
        if !world.chunk(pos).is_some_and(|chunk| chunk.edited && chunk.reopened_flow_mask != 0)
            || self.reopened_interior.contains(&pos)
        {
            return false;
        }
        self.reopened_interior.push_back(pos);
        true
    }

    /// Chunk ainda pode estar no World para salvar/renderizar halo,
    /// mas pausamos esta leitura até que ele volte ao conjunto ativo.
    pub fn cancel_reopened_chunk_interior(&mut self, pos: ChunkPos) {
        self.reopened_interior.retain(|&queued| queued != pos);
    }

    pub fn clear_reopened_chunk_interiors(&mut self) {
        self.reopened_interior.clear();
    }

    fn scan_reopened_interior(&mut self, world: &mut World) {
        const WIDTH: u16 = (CHUNK_SIZE - 2) as u16;
        const ROW: u16 = WIDTH * WIDTH;
        const SECTION: u16 = ROW * SECTION_HEIGHT as u16;
        const MAX_SCAN: u16 = ROW * 4;
        const MAX_WAKE: usize = FLUID_BUDGET_PER_TICK / 4;
        let Some(pos) = self.reopened_interior.pop_front() else { return; };
        let Some(chunk) = world.chunk(pos) else { return; };
        let mask = chunk.reopened_flow_mask;
        if mask == 0 { return; }
        let cursor = chunk.reopened_flow_cursor;
        let y0 = mask.trailing_zeros() as i32 * SECTION_HEIGHT;
        let (ox, oz) = pos.origin();
        // Para células interiores, até os vizinhos ortogonais ainda
        // pertencem ao chunk: leitura sem lookup de coord. mundial.
        let get = |p: IVec3| {
            (0..WORLD_HEIGHT).contains(&p.y)
                .then(|| chunk.get(p.x - ox, p.y, p.z - oz))
        };
        let mut woke = 0;
        let mut next = cursor;
        for i in cursor..(cursor + MAX_SCAN).min(SECTION) {
            next = i + 1;
            let x = i32::from(i % WIDTH) + 1;
            let y = y0 + i32::from(i / ROW);
            let z = i32::from(i / WIDTH % WIDTH) + 1;
            let id = chunk.get(x, y, z);
            if fluid_info(id).is_some_and(|(_, level, _)| level > 0)
                && chunk.river_surface_current(x, y, z) == 0
            {
                let cell = IVec3::new(ox + x, y, oz + z);
                if !self.queued.contains(&cell) && fronteira_ativa(world, &get, cell, id) {
                    self.enqueue(cell, 0);
                    woke += 1;
                    if woke >= MAX_WAKE { break; }
                }
            }
        }
        if world.advance_reopened_flow(pos, (next < SECTION).then_some(next)) {
            self.reopened_interior.push_back(pos);
        }
    }

    /// O prime síncrono da abertura também torna vizinhos residentes.
    /// Acorde só bordas com fluxo derivado, sem varrer o mar de fontes.
    pub fn notify_primed_chunk_border(&mut self, world: &World, pos: ChunkPos) {
        #[cfg(test)] self.qa_arrival_light(world,pos);
        let has_flow = |p| world.chunk(p).is_some_and(|chunk| {
            chunk.edited && (0..SECTIONS_PER_CHUNK).any(|section| {
                chunk.section_summary(section).any_id(|id| {
                    fluid_info(id).is_some_and(|(_,level,_)| level > 0)
                })
            })
        });
        if has_flow(pos) || [(1,0),(-1,0),(0,1),(0,-1)].into_iter()
            .any(|(dx,dz)| has_flow(pos.offset(dx,dz))) {
            self.notify_chunk_border_inner(world, pos, true);
        }
        self.replay_edge_edits(world, pos);
    }

    /// Chunk acabou de carregar: fluido congelado na fronteira
    /// reavalia e atravessa — nos dois sentidos. Para cada vizinho
    /// residente, examina os pares de células encostadas na borda
    /// (a de dentro do chunk novo e a de fora, no vizinho) e
    /// enfileira só a célula de fluido cuja reavaliação mudaria
    /// algo (`fronteira_ativa`): fonte que pode espalhar para o
    /// outro lado, fluxo suspenso sem sustento ou com nível errado,
    /// interação água×lava etc. Mar estável encostado em mar
    /// estável não enfileira nada — acordar a coluna inteira de
    /// cada borda custava milhares de entradas por chunk de oceano
    /// (medido: 3.949 entradas / 94.776 B de fila num recorte de
    /// oceano) para o tick não mudar célula nenhuma. Vizinho
    /// ausente continua congelando o seu lado: sem par residente,
    /// nada é enfileirado.
    pub fn notify_chunk_border(&mut self, world: &World, pos: ChunkPos) {
        #[cfg(test)] self.qa_arrival_light(world,pos);
        self.notify_chunk_border_inner(world,pos,false);
        self.replay_edge_edits(world, pos);
    }

    fn notify_chunk_border_inner(&mut self, world: &World, pos: ChunkPos, derived_only: bool) {
        let eligible = |id| {
            if derived_only {
                fluid_info(id).is_some_and(|(_,level,_)| level > 0)
            } else { is_fluid(id) }
        };
        let Some(center) = world.chunk(pos) else { return };
        let (ox, oz) = pos.origin();
        // Vizinhança 3×3 resolvida uma vez: a leitura de vizinhos da
        // célula de borda (inclusive cantos, que enxergam o chunk
        // diagonal) sai direto do chunk, sem hash por célula.
        let mut near: [Option<&Chunk>; 9] = [None; 9];
        for dz in -1..=1 {
            for dx in -1..=1 {
                near[((dz + 1) * 3 + (dx + 1)) as usize] = world.chunk(pos.offset(dx, dz));
            }
        }
        // `None` = chunk ausente (ou fora da altura): ausência não é ar.
        // Célula de borda e seus vizinhos moram sempre na vizinhança
        // 3×3 (x em ox-2..=ox+17), então o chunk sai por comparação,
        // sem div/rem por leitura.
        let get = |p: IVec3| -> Option<BlockId> {
            if !(0..WORLD_HEIGHT).contains(&p.y) {
                return None;
            }
            let dx = if p.x < ox {
                -1
            } else if p.x >= ox + CHUNK_SIZE {
                1
            } else {
                0
            };
            let dz = if p.z < oz {
                -1
            } else if p.z >= oz + CHUNK_SIZE {
                1
            } else {
                0
            };
            near[((dz + 1) * 3 + (dx + 1)) as usize].map(|c| {
                c.get(
                    p.x - (ox + dx * CHUNK_SIZE),
                    p.y,
                    p.z - (oz + dz * CHUNK_SIZE),
                )
            })
        };
        let center_fluid: [bool; SECTIONS_PER_CHUNK] =
            std::array::from_fn(|s| center.section_summary(s).any_id(eligible));
        let center_blocks = center.blocks();
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let Some(neighbor) = world.chunk(pos.offset(dx, dz)) else {
                continue; // lado ausente: fronteira segue congelada
            };
            let neighbor_blocks = neighbor.blocks();
            let natural_pair = !derived_only;
            let (nx,nz) = neighbor.pos.origin();
            // Geometria da borda no layout do chunk
            // (`x + z*16 + y*256`): bases por coluna e deslocamentos
            // para dentro do chunk e ao longo da borda, para ler
            // direto da fatia sem reconstruir coordenada por célula.
            let (in_base, out_base, in_inward, out_inward, along): (
                [usize; 16],
                [usize; 16],
                isize,
                isize,
                isize,
            ) = match (dx, dz) {
                (1, 0) => (
                    std::array::from_fn(|i| 15 + i * 16),
                    std::array::from_fn(|i| i * 16),
                    -1,
                    1,
                    16,
                ),
                (-1, 0) => (
                    std::array::from_fn(|i| i * 16),
                    std::array::from_fn(|i| 15 + i * 16),
                    1,
                    -1,
                    16,
                ),
                (0, 1) => (
                    std::array::from_fn(|i| i + 15 * 16),
                    std::array::from_fn(|i| i),
                    -16,
                    16,
                    1,
                ),
                _ => (
                    std::array::from_fn(|i| i),
                    std::array::from_fn(|i| i + 15 * 16),
                    16,
                    -16,
                    1,
                ),
            };
            for section in 0..SECTIONS_PER_CHUNK {
                // Seção sem fluido dos dois lados não tem o que acordar
                // (máscara de IDs é superconjunto: pular é seguro).
                if !center_fluid[section]
                    && !neighbor.section_summary(section).any_id(eligible)
                {
                    continue;
                }
                #[cfg(test)]
                BORDER_SCAN_COUNT.with(|count|count.set(count.get()+1));
                for y in section as i32 * SECTION_HEIGHT..(section as i32 + 1) * SECTION_HEIGHT {
                    let row = (y * CHUNK_SIZE * CHUNK_SIZE) as usize;
                    for i in 0..CHUNK_SIZE {
                        // Par encostado na borda: dentro × fora.
                        let (inside, outside) = match (dx, dz) {
                            (1, 0) => (IVec3::new(ox + 15, y, oz + i), IVec3::new(ox + 16, y, oz + i)),
                            (-1, 0) => (IVec3::new(ox, y, oz + i), IVec3::new(ox - 1, y, oz + i)),
                            (0, 1) => (IVec3::new(ox + i, y, oz + 15), IVec3::new(ox + i, y, oz + 16)),
                            _ => (IVec3::new(ox + i, y, oz), IVec3::new(ox + i, y, oz - 1)),
                        };
                        let in_idx = in_base[i as usize] + row;
                        let out_idx = out_base[i as usize] + row;
                        let inside_id = center_blocks[in_idx];
                        let outside_id = neighbor_blocks[out_idx];
                        // Streaming puro não cria uma fonte ativa no
                        // aquífero gerado. Pause só este aviso inicial:
                        // balde, escavação, fluxo derivado e edição
                        // próxima continuam passando pelo solver.
                        let skip_inside = natural_pair && inside_id == WATER
                            && center.generated_aquifer_border(inside.x-ox,y,inside.z-oz);
                        let skip_outside = natural_pair && outside_id == WATER
                            && neighbor.generated_aquifer_border(outside.x-nx,y,outside.z-nz);
                        // Caminho rápido do mar: fonte encostada em
                        // fonte igual do outro lado decide só com
                        // abaixo/dentro/ao-longo, lidos da fatia —
                        // sem isso, decidir a estabilidade de cada
                        // célula do oceano custava mais que a
                        // notificação antiga inteira.
                        if !derived_only && inside_id == outside_id
                            && (inside_id == WATER || inside_id == LAVA)
                            && (1..15).contains(&i)
                            && y > 0
                            && !(inside_id == WATER && world.dimension.water_evaporates())
                        {
                            if !skip_inside && !fonte_estavel(world, center_blocks, in_idx, y, in_inward, along, inside_id) {
                                self.enqueue(inside, 0);
                            }
                            if !skip_outside && !fonte_estavel(world, neighbor_blocks, out_idx, y, out_inward, along, outside_id) {
                                self.enqueue(outside, 0);
                            }
                            continue;
                        }
                        for (p, id, skip) in [(inside,inside_id,skip_inside),(outside,outside_id,skip_outside)] {
                            if !skip && eligible(id) && fronteira_ativa(world, &get, p, id) {
                                self.enqueue(p, 0);
                            }
                        }
                    }
                }
            }
        }
    }

    fn enqueue(&mut self, pos: IVec3, delay: u64) {
        if self.queued.insert(pos) {
            self.queue.push_back((pos, self.tick_count + delay));
        }
    }

    /// Avança o relógio de fluidos. Devolve as posições que mudaram
    /// (para remesh/redstone/apoio na casca).
    pub fn tick(&mut self, world: &mut World, dt: f32) -> Vec<IVec3> {
        self.accumulator += dt.min(0.25);
        if self.accumulator >= 0.05 {
            self.scan_reopened_interior(world);
        }
        let mut changed = Vec::new();
        while self.accumulator >= 0.05 {
            self.accumulator -= 0.05;
            self.tick_count += 1;
            let mut budget = FLUID_BUDGET_PER_TICK;
            // Só processa o que venceu; o resto volta para a fila.
            let mut deferred = VecDeque::new();
            while budget > 0 {
                let Some((pos, due)) = self.queue.pop_front() else { break };
                if due > self.tick_count {
                    deferred.push_back((pos, due));
                    continue;
                }
                self.queued.remove(&pos);
                if !self.explicit_edge_edits.is_empty() && self.explicit_edge_edits.remove(&pos) {
                    self.remember_cold_edge_edit(world, pos);
                }
                budget -= 1;
                self.update_cell(world, pos, &mut changed);
            }
            // Devolvidos mantêm a ordem na frente da fila.
            for item in deferred.into_iter().rev() {
                self.queue.push_front(item);
            }
        }
        // Sem relight aqui: `set` enfileirou os chunks invalidados
        // e a casca drena com orçamento por frame (`process_light`).
        changed
    }

    fn set(&mut self, world: &mut World, pos: IVec3, id: BlockId, changed: &mut Vec<IVec3>) {
        if !world.is_resident(pos) {
            return;
        }
        let old = world.get_block(pos);
        if old == id {
            return;
        }
        // Água entrando em planta quebra a planta (drop vai para a
        // casca); lava destrói sem drop.
        if water_breaks_plant(old)
            && matches!(fluid_info(id), Some((FluidKind::Water, _, _)))
        {
            self.broken_plants.push((pos, old));
        }
        // Só invalida luz quem muda a classe luminosa (opaco,
        // emissão, atenuação): nível de água 1→2 é a mesma classe e
        // religar por isso era a maior parte do custo síncrono.
        let (old_def, new_def) = (world.registry.get(old), world.registry.get(id));
        if (old_def.opaque, old_def.emission, old_def.light_attenuation)
            != (new_def.opaque, new_def.emission, new_def.light_attenuation)
        {
            #[cfg(test)] if self.qa_canonical.is_some(){world.bump_external_light_revision(ChunkPos::from_world(pos.x,pos.z));}
            self.queue_light(world, pos);
        }
        world.set_block_quiet(pos, id);
        changed.push(pos);
        // Reavaliação dos vizinhos espera o atraso do fluido
        // (água 5 ticks, lava 10/30 conforme a dimensão): notificar com atraso zero aqui
        // anulava o `delay` do espalhamento e a água avançava uma
        // célula por tick de jogo (20/s em vez dos 4/s do vanilla).
        // Só célula de fluido entra na fila — célula comum só
        // acordaria vizinho de fluido, atalho que também furava o
        // atraso. Interação água×lava e evaporação seguem rápidas.
        let delay = match (fluid_info(old), fluid_info(id)) {
            (_, Some((kind, _, _))) => delay_ticks(kind, world.dimension),
            (Some((kind, _, _)), None) if id.is_air() => delay_ticks(kind, world.dimension),
            _ => 0,
        };
        if is_fluid(id) {
            self.enqueue(pos, delay);
        }
        for d in DIRS6 {
            let neighbor = pos + d;
            if is_fluid(world.get_block(neighbor)) {
                self.enqueue(neighbor, delay);
            }
        }
    }

    fn update_cell(&mut self, world: &mut World, pos: IVec3, changed: &mut Vec<IVec3>) {
        // Chunk ausente não é ar: fluido congela na fronteira de
        // carregamento (nem escreve criando chunk vazio, nem seca
        // por vizinho que ainda não existe). Ao carregar, o render
        // chama `notify_chunk_border` e o fluxo retoma.
        if !world.is_resident(pos) {
            return;
        }
        let id = world.get_block(pos);
        let Some((kind, level, falling)) = fluid_info(id) else {
            // Não é fluido: se algum vizinho é, ele precisa reavaliar
            // (ex.: bloco que segurava a água foi quebrado) — no
            // atraso do fluido, senão o atalho célula comum →
            // fluido fura os 5 ticks do espalhamento.
            for d in DIRS6 {
                if let Some((neighbor_kind, _, _)) =
                    fluid_info(world.get_block(pos + d))
                {
                    self.enqueue(pos + d, delay_ticks(neighbor_kind, world.dimension));
                }
            }
            return;
        };

        // Água na dimensão infernal evapora (clássico): some no tick.
        if kind == FluidKind::Water && world.dimension.water_evaporates() {
            self.set(world, pos, BlockId::AIR, changed);
            return;
        }
        // Interação água × lava (clássico).
        if kind == FluidKind::Lava {
            let above = world.get_block(IVec3::new(pos.x, pos.y + 1, pos.z));
            let water_above = matches!(fluid_info(above), Some((FluidKind::Water, _, _)));
            let water_side = DIRS4.iter().any(|d| {
                matches!(fluid_info(world.get_block(pos + *d)), Some((FluidKind::Water, _, _)))
            });
            if water_above || water_side {
                let result = if level == 0 {
                    OBSIDIAN
                } else if water_above {
                    STONE
                } else {
                    COBBLESTONE
                };
                self.set(world, pos, result, changed);
                return;
            }
        }

        // Fluido correndo precisa de sustento: fonte vizinha, fluido
        // acima (caindo) ou vizinho correndo mais forte.
        if level > 0 {
            let above = world.get_block(IVec3::new(pos.x, pos.y + 1, pos.z));
            // Só fonte ou coluna caindo alimenta de cima: fluxo
            // comum acima não sustenta a queda para sempre depois
            // que a fonte some (a coluna drena de cima para baixo).
            let fed_from_above = matches!(
                fluid_info(above),
                Some((k, l, f)) if k == kind && (falling || l == 0 || f)
            );
            let below = IVec3::new(pos.x, pos.y - 1, pos.z);
            let mut best_neighbor: Option<u8> = None;
            let mut source_neighbors = 0;
            let mut absent_neighbor = false;
            for d in DIRS4 {
                if !world.is_resident(pos + d) {
                    absent_neighbor = true;
                    continue;
                }
                if let Some((k, l, falling_n)) = fluid_info(world.get_block(pos + d)) {
                    if k == kind {
                        if l == 0 {
                            source_neighbors += 1;
                        }
                        // Vizinho caindo só sustenta se ele próprio
                        // pode espalhar de lado (assentado sobre
                        // sólido ou fonte) — o mesmo predicado do
                        // espalhamento, avaliado no DOADOR. Antes o
                        // sustento olhava o apoio do alvo: na encosta
                        // o alvo tinha queda/fluxo embaixo, ignorava
                        // o doador caindo assentado e enfraquecia
                        // 1→2, e o doador reescrevia 2→1 no mesmo
                        // tick — oscilação 1↔2 eterna (11.406
                        // escritas em 91 coordenadas na seed do
                        // David), fila e remesh sem convergir. E o
                        // inverso (doador caindo no ar sustentando
                        // alvo assentado) criava nível 1 fantasma ao
                        // lado da coluna, que o espalhamento nunca
                        // escreveria.
                        if falling_n && !donor_can_spread_side(world, pos + d, kind) {
                            continue;
                        }
                        // Vizinho caindo sustenta como fonte: ao lado
                        // do pé da queda o nível é 1 estável (restart),
                        // sem oscilar 1↔2 a cada tick.
                        let effective = if falling_n { l.saturating_sub(1) } else { l };
                        best_neighbor =
                            Some(best_neighbor.map_or(effective, |b: u8| b.min(effective)));
                    }
                }
            }
            // Água infinita: 2+ fontes vizinhas sobre apoio viram fonte.
            if kind == FluidKind::Water
                && source_neighbors >= 2
                && (world.is_solid(below)
                    || matches!(fluid_info(world.get_block(below)), Some((FluidKind::Water, 0, _))))
            {
                self.set(world, pos, fluid_block(kind, 0, false), changed);
                return;
            }
            if !fed_from_above {
                match best_neighbor {
                    None => {
                        // Sem sustento: seca — exceto se o sustento
                        // pode estar no chunk ainda ausente: congela.
                        if !absent_neighbor {
                            self.set(world, pos, BlockId::AIR, changed);
                        }
                        return;
                    }
                    Some(best) => {
                        let desired = best + 1;
                        if desired > fluid_max_level(kind) {
                            self.set(world, pos, BlockId::AIR, changed);
                            return;
                        }
                        if desired != level || falling {
                            // Nível vai direto ao desejado, nos dois
                            // sentidos (vanilla recalcula a
                            // quantidade pelo melhor vizinho).
                            // Enfraquecer um nível por atualização
                            // fazia a onda de secagem andar muito
                            // mais devagar que a frente (cada célula
                            // levava ~7 atualizações para secar) e a
                            // água em trânsito na encosta — cada
                            // queda reinicia o nível 1 — mantinha
                            // milhares de voxels e a fila vivos por
                            // minutos depois de recolher a fonte. O
                            // zigue-zague 2,3,2,3 que o degrau
                            // tentava evitar não se sustenta com o
                            // salto: cada salto enfraquece o melhor
                            // vizinho do vizinho, e o espalhamento
                            // só reescreve alvo mais fraco que o
                            // nível que o doador escreveria — que é
                            // exatamente o desejado por esse doador,
                            // com o predicado do doador acima.
                            self.set(world, pos, fluid_block(kind, desired, false), changed);
                            return;
                        }
                    }
                }
            } else if !falling && level > 1 {
                // Alimentado de cima vira "caindo" forte.
                self.set(world, pos, fluid_block(kind, 1, true), changed);
                return;
            }
        }

        // Espalha: primeiro para baixo (caindo), senão para os lados.
        let delay = delay_ticks(kind, world.dimension);
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let below_id = world.get_block(below);
        if below_id.is_air() || water_breaks_plant(below_id) {
            self.set(world, below, fluid_block(kind, 1, true), changed);
            self.enqueue(below, delay);
            return;
        }
        // Água caindo sobre lava (e vice-versa) resolve na célula de
        // baixo pelo update dela.
        if is_fluid(below_id) && fluid_info(below_id).map(|(k, _, _)| k) != Some(kind) {
            self.enqueue(below, 0);
            return;
        }
        // Caindo só espalha de lado quando assentado (sólido ou fonte
        // embaixo): no ar a coluna cai reta, sem lençol lateral a cada
        // altura — o restart de 7 níveis nasce no pé da queda.
        let can_spread_side = donor_can_spread_side(world, pos, kind);
        if !can_spread_side || level >= fluid_max_level(kind) {
            return;
        }
        let next_level = if falling { 1 } else { level + 1 };
        let routes = fluid_downhill_routes(world, pos, kind);
        for (i, d) in DIRS4.into_iter().enumerate() {
            if routes & (1 << i) == 0 { continue; }
            let side = pos + d;
            if !world.is_resident(side) {
                continue; // fronteira de carregamento: congela, não invade
            }
            let side_id = world.get_block(side);
            if side_id.is_air() || water_breaks_plant(side_id) {
                self.set(world, side, fluid_block(kind, next_level, false), changed);
                self.enqueue(side, delay);
            } else if let Some((k, l, _)) = fluid_info(side_id) {
                if k != kind {
                    self.enqueue(side, 0); // interação resolve lá
                } else if l > next_level && l > 0 {
                    self.set(world, side, fluid_block(kind, next_level, false), changed);
                    self.enqueue(side, delay);
                }
            }
        }
    }
}

/// Preferência de descida para os tipos de bloco já simulados.
/// Água mantém a busca original de quatro passos. A lava consulta
/// quatro no Nether e dois nas demais dimensões, conforme Java 1.21.1.
/// A interação com o fluido oposto e o modelo de altura permanecem
/// separados; não se simula aqui a substituição de novos blockstates.
fn fluid_downhill_routes(world: &World, center: IVec3, kind: FluidKind) -> u8 {
    let limit = match (kind, world.dimension) {
        (FluidKind::Lava, d) if d != Dimension::Infernal => 2,
        _ => 4,
    };
    const RADIUS: i32 = 5;
    const SIZE: usize = 11;
    const EMPTY: u8 = 255;
    const NO_DROP: u8 = 254;
    let passable = |p| {
        if !world.is_resident(p) { return false; }
        let b = world.get_block(p);
        b.is_air() || water_breaks_plant(b)
            || matches!(fluid_info(b), Some((k, 1..=7, _)) if k == kind)
    };
    let mut initial = 0u8;
    for (i, d) in DIRS4.into_iter().enumerate() {
        let p = center + d;
        if passable(p) || (kind == FluidKind::Water && matches!(fluid_info(world.get_block(p)), Some((FluidKind::Lava, _, _)))) {
            initial |= 1 << i;
        }
    }
    if initial.count_ones() <= 1 { return initial; }
    let mut tiles = [EMPTY; SIZE * SIZE];
    // Cache de três estados na pilha: parede, transitável, queda.
    let mut tile = |p: IVec3| {
        let i = ((p.z - center.z + RADIUS) as usize) * SIZE + (p.x - center.x + RADIUS) as usize;
        if tiles[i] != EMPTY { return tiles[i]; }
        let value = if passable(p) {
            let below = IVec3::new(p.x, p.y - 1, p.z);
            if world.is_resident(below) {
                let b = world.get_block(below);
                if b.is_air() || water_breaks_plant(b) || matches!(fluid_info(b), Some((k, _, _)) if k == kind) {
                    2
                } else { 1 }
            } else { 1 }
        } else { 0 };
        tiles[i] = value;
        value
    };
    let mut direct = 0u8;
    for (i, d) in DIRS4.into_iter().enumerate() {
        if initial & (1 << i) != 0 && tile(center + d) == 2 { direct |= 1 << i; }
    }
    if direct != 0 { return direct; }

    fn distance(p: IVec3, prev: IVec3, depth: u8, limit: u8, tile: &mut impl FnMut(IVec3) -> u8) -> u8 {
        let mut best = NO_DROP;
        for d in DIRS4 {
            let next = p + d;
            if next == prev { continue; }
            match tile(next) {
                2 => return depth,
                1 if depth < limit => best = best.min(distance(next, p, depth + 1, limit, tile)),
                _ => {}
            }
        }
        best
    }
    let mut closest = NO_DROP;
    let mut routes = 0;
    for (i,d) in DIRS4.into_iter().enumerate() {
        if initial & (1 << i) == 0 { continue; }
        let cost = distance(center + d, center, 1, closest.min(limit), &mut tile);
        if cost < closest { closest = cost; routes = 0; }
        if cost == closest { routes |= 1 << i; }
    }
    routes
}

/// O doador nesta posição pode espalhar de lado? Assentado sobre
/// sólido ou fonte do mesmo fluido. É o predicado único de
/// espalhamento lateral e de sustento por vizinho caindo: os dois
/// lados da regra precisam concordar sobre quem alimenta quem,
/// senão sustento e espalhamento se reescrevem em oscilação.
fn donor_can_spread_side(world: &World, pos: IVec3, kind: FluidKind) -> bool {
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    world.is_solid(below)
        || matches!(fluid_info(world.get_block(below)), Some((k, 0, _)) if k == kind)
}

/// Fonte cuja célula do outro lado da borda é fonte igual: está
/// estável (reavaliação não mudaria nada)? Lê abaixo, para dentro
/// do chunk e ao longo da borda direto da fatia de blocos — o lado
/// que atravessa a borda já se sabe fonte igual. Só vale fora dos
/// cantos da borda (`i` em 1..15, onde ao-longo não sai do chunk)
/// e com `y > 0`; o chamador garante. Espelha o ramo de fonte de
/// `update_cell`: abaixo ar/outro fluido acorda; abaixo fluido
/// igual não-fonte assenta sem espalhar; assentada sobre sólido ou
/// fonte, só acorda se algum lado é alvo (ar, outro fluido ou
/// fluxo igual mais fraco que o nível 1 que ela escreveria).
/// Lava ainda acorda com água por cima (interação).
fn fonte_estavel(
    world: &World,
    blocks: &[BlockId],
    idx: usize,
    y: i32,
    inward: isize,
    along: isize,
    source: BlockId,
) -> bool {
    let kind = if source == WATER {
        FluidKind::Water
    } else {
        FluidKind::Lava
    };
    if kind == FluidKind::Lava
        && y + 1 < WORLD_HEIGHT
        && matches!(
            fluid_info(blocks[idx + (CHUNK_SIZE * CHUNK_SIZE) as usize]),
            Some((FluidKind::Water, _, _))
        )
    {
        return false;
    }
    let below = blocks[idx - (CHUNK_SIZE * CHUNK_SIZE) as usize];
    if below.is_air() || water_breaks_plant(below) {
        return false;
    }
    match fluid_info(below) {
        Some((k, 0, _)) if k == kind => {}
        Some((k, _, _)) if k == kind => return true,
        Some(_) => return false,
        None => {
            if !world.registry.get(below).solid {
                return true; // não assentada: não espalha de lado
            }
        }
    }
    for off in [inward, along, -along] {
        let side = blocks[(idx as isize + off) as usize];
        if side.is_air() || water_breaks_plant(side) {
            return false;
        }
        if let Some((k, l, _)) = fluid_info(side) {
            if k != kind || l > 1 {
                return false;
            }
        }
    }
    true
}

/// A reavaliação desta célula de fluido de borda mudaria algo?
/// Espelha as decisões de `update_cell` sem escrever nada: só
/// acorda quem espalharia, secaria, corrigiria o nível, viraria
/// fonte (água infinita) ou resolveria interação água×lava.
/// Fluido estável (mar/lago assentado, fluxo com sustento e nível
/// certos e sem para onde espalhar) não entra na fila — é o que
/// limita custo e memória da notificação de borda às fronteiras
/// suspensas/ativas, em vez da coluna inteira de fluido.
/// `get` devolve `None` para chunk ausente: ausência não é ar,
/// então fluxo sem sustento mas com vizinho ausente segue
/// congelado e alvo de espalhamento ausente não acorda ninguém.
fn fronteira_ativa(
    world: &World,
    get: &impl Fn(IVec3) -> Option<BlockId>,
    pos: IVec3,
    id: BlockId,
) -> bool {
    let Some((kind, level, falling)) = fluid_info(id) else {
        return false;
    };
    if kind == FluidKind::Water && world.dimension.water_evaporates() {
        return true;
    }
    if kind == FluidKind::Lava {
        let water = |p: IVec3| {
            matches!(get(p).and_then(fluid_info), Some((FluidKind::Water, _, _)))
        };
        if water(IVec3::new(pos.x, pos.y + 1, pos.z))
            || DIRS4.iter().any(|d| water(pos + *d))
        {
            return true;
        }
    }
    if level > 0 {
        let above = get(IVec3::new(pos.x, pos.y + 1, pos.z));
        let fed_from_above = matches!(
            above.and_then(fluid_info),
            Some((k, l, f)) if k == kind && (falling || l == 0 || f)
        );
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let below_id = get(below).unwrap_or(BlockId::AIR);
        let mut best_neighbor: Option<u8> = None;
        let mut source_neighbors = 0;
        let mut absent_neighbor = false;
        for d in DIRS4 {
            match get(pos + d) {
                None => absent_neighbor = true,
                Some(nid) => {
                    if let Some((k, l, falling_n)) = fluid_info(nid) {
                        // Mesmo predicado do doador de `update_cell`:
                        // caindo só sustenta se assentado sobre
                        // sólido ou fonte embaixo DELE.
                        let donor_below = get(IVec3::new(pos.x + d.x, pos.y - 1, pos.z + d.z))
                            .unwrap_or(BlockId::AIR);
                        let donor_assentado = world.registry.get(donor_below).solid
                            || matches!(fluid_info(donor_below), Some((k2, 0, _)) if k2 == kind);
                        if k == kind && !(falling_n && !donor_assentado) {
                            if l == 0 {
                                source_neighbors += 1;
                            }
                            let effective = if falling_n { l.saturating_sub(1) } else { l };
                            best_neighbor =
                                Some(best_neighbor.map_or(effective, |b: u8| b.min(effective)));
                        }
                    }
                }
            }
        }
        if kind == FluidKind::Water
            && source_neighbors >= 2
            && (world.registry.get(below_id).solid
                || matches!(fluid_info(below_id), Some((FluidKind::Water, 0, _))))
        {
            return true; // água infinita: vira fonte
        }
        if !fed_from_above {
            match best_neighbor {
                // Sem sustento: seca, salvo se o sustento pode estar
                // no chunk ausente (congela, não acorda).
                None => return !absent_neighbor,
                Some(best) => {
                    let desired = best + 1;
                    if desired > fluid_max_level(kind) || desired != level || falling {
                        return true;
                    }
                }
            }
        } else if !falling && level > 1 {
            return true; // alimentado de cima vira "caindo"
        }
    }
    // Espalhamento: para baixo, ou para os lados quando assentado.
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    let below_id = get(below).unwrap_or(BlockId::AIR);
    if below_id.is_air() || water_breaks_plant(below_id) {
        return true;
    }
    if is_fluid(below_id) && fluid_info(below_id).map(|(k, _, _)| k) != Some(kind) {
        return true;
    }
    let can_spread_side = world.registry.get(below_id).solid
        || matches!(fluid_info(below_id), Some((k, 0, _)) if k == kind);
    if !can_spread_side || level >= fluid_max_level(kind) {
        return false;
    }
    let next_level = if falling { 1 } else { level + 1 };
    DIRS4.iter().any(|d| match get(pos + *d) {
        None => false, // alvo ausente: fronteira congelada
        Some(side_id) => {
            side_id.is_air()
                || water_breaks_plant(side_id)
                || matches!(fluid_info(side_id), Some((k, l, _))
                    if k != kind || (l > next_level && l > 0))
        }
    })
}

const DIRS4: [IVec3; 4] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];
const DIRS6: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];

/// Que fluido está nesta posição, se houver.
pub fn fluid_at(world: &World, pos: IVec3) -> Option<FluidKind> {
    fluid_info(world.get_block(pos)).map(|(k, _, _)| k)
}

#[inline]
fn water_level(id: BlockId) -> Option<(i32, bool)> {
    match fluid_info(id) {
        Some((FluidKind::Water, level, falling)) => Some((if falling { 8 } else { 8 - i32::from(level) }, falling)),
        _ => None,
    }
}

#[inline]
fn water_height(world: &World, cell: IVec3, amount: i32) -> f32 {
    if water_level(world.get_block(cell + IVec3::new(0, 1, 0))).is_some() {
        1.0
    } else {
        amount as f32 / 9.0
    }
}

#[inline]
fn water_wall(world: &World, id: BlockId) -> bool {
    id != crate::block::ICE && world.registry.get(id).solid && crate::block::is_full_cube(id)
}

/// Vetor unitário da célula, separado do acoplamento de movimento do jogo.
/// Comparado com o Java 1.21.1 em cenários controlados de nível e queda.
pub fn water_flow_direction(world: &World, cell: IVec3) -> Vec3 {
    let Some((amount, falling)) = water_level(world.get_block(cell)) else {
        return Vec3::ZERO;
    };
    water_flow_direction_known(world, cell, amount, falling)
}

fn water_flow_direction_known(world: &World, cell: IVec3, amount: i32, falling: bool) -> Vec3 {
    let mut x = 0_i32;
    let mut z = 0_i32;
    let mut wet_sides = 0_u8;
    let mut counts_as_wall = false;
    for (i, d) in DIRS4.into_iter().enumerate() {
        let q = cell + d;
        if !world.is_resident(q) { continue; }
        let id = world.get_block(q);
        let diff = if let Some((other, _)) = water_level(id) {
            wet_sides |= 1 << i;
            amount - other
        } else if !is_fluid(id) && !world.registry.get(id).solid {
            // Ar por si só não puxa. Na borda, a água no nível
            // inferior conta como saída, ainda que a célula ao lado
            // neste mesmo nível continue seca.
            water_level(world.get_block(q + IVec3::new(0, -1, 0)))
                .map_or(0, |(below, _)| amount + 8 - below)
        } else { 0 };
        x += d.x * diff;
        z += d.z * diff;
        if falling && !counts_as_wall {
            counts_as_wall = water_wall(world, id)
                || water_wall(world, world.get_block(q + IVec3::new(0, 1, 0)));
        }
    }
    let v = Vec3::new(x as f32, 0.0, z as f32).normalized();
    if falling && counts_as_wall {
        return (v + Vec3::new(0.0, -6.0, 0.0)).normalized();
    }
    if v != Vec3::ZERO || falling || wet_sides == 0 {
        return v;
    }
    // Exceção de geografia do TechCraft: patamar de rio natural
    // marcado, não lago nem fonte colocada. A direção não sobrevive
    // a trocar o voxel e só vale se houver água do outro lado.
    let cp = ChunkPos::from_world(cell.x, cell.z);
    let code = world.chunk(cp).map_or(0, |c| {
        c.river_surface_current(cell.x.rem_euclid(CHUNK_SIZE), cell.y, cell.z.rem_euclid(CHUNK_SIZE))
    });
    let (dx,dz,mask) = match code {
        1 => (1, 0, 1), 2 => (1, 1, 5), 3 => (0, 1, 4), 4 => (-1, 1, 6),
        5 => (-1, 0, 2), 6 => (-1, -1, 10), 7 => (0, -1, 8), 8 => (1, -1, 9),
        _ => (0, 0, 0),
    };
    if mask == 0 {
        return Vec3::ZERO;
    }
    let forward = Vec3::new(dx as f32, 0.0, dz as f32);
    if wet_sides & mask == mask {
        return forward.normalized();
    }
    // A direção cartográfica é mais grossa que os degraus e margens
    // dos voxels. Se o rumo direto está seco, só contorne por uma face
    // molhada que de fato dê acesso a outra célula a jusante.
    // Não altera a água sem marca nem sobrepõe o gradiente real.
    let mut bend = Vec3::ZERO;
    for (i, side) in DIRS4.into_iter().enumerate() {
        if wet_sides & (1 << i) == 0 || side.x * dx + side.z * dz < 0 {
            continue;
        }
        let turn = IVec3::new(if side.x == 0 { dx } else { 0 }, 0, if side.z == 0 { dz } else { 0 });
        if turn == IVec3::new(0, 0, 0) {
            continue;
        }
        let q = cell + side + turn;
        if world.is_resident(q) && water_level(world.get_block(q)).is_some() {
            bend = bend + Vec3::new(side.x as f32, 0.0, side.z as f32);
        }
    }
    bend.normalized()
}

#[cfg(test)]
mod dot_canal_contorno_real {
    use super::*;
    use crate::{block::{AIR, STONE}, physics::Player};

    fn scene() -> (World, IVec3) {
        let mut world = World::new(0);
        let mut chunk = Chunk::new(ChunkPos::new(0, 0));
        for z in 8..=9 {
            for x in 7..=8 { chunk.set(x, 41, z, STONE); }
        }
        for (x,z) in [(8,8),(8,9),(7,9)] { chunk.set(x,42,z,WATER); }
        chunk.mark_river_surface(8,42,8,5);
        world.insert_chunk(chunk);
        (world, IVec3::new(8,42,8))
    }
    fn actor(world: &World) -> Vec3 {
        let start = Vec3::new(8.5, 42., 8.5);
        let mut p = Player::new(start);
        p.update(world, Vec3::ZERO, false, false, 0.05);
        assert!(p.in_water);
        p.pos-start
    }

    #[test]
    fn rio_marcado_contorna_por_face_molhada_sem_puxar_para_seco() {
        let (mut world, c) = scene();
        assert_eq!(water_flow_direction(&world, c), Vec3::new(0.,0.,1.));
        let delta = actor(&world);
        assert!(delta.x==0. && (delta.z-0.09).abs()<1.0e-5, "delta={delta:?}");
        // Uma beirada molhada sem ligação a jusante não vira saída.
        world.set_block_quiet(IVec3::new(7,42,9), AIR);
        assert_eq!(water_flow_direction(&world, c), Vec3::ZERO);
        assert_eq!(actor(&world), Vec3::ZERO);
    }

    #[test]
    fn fonte_colocada_na_mesma_curva_permanece_parada() {
        let (mut world, c) = scene();
        world.set_block_quiet(c, AIR);
        world.set_block_quiet(c, WATER);
        assert_eq!(water_flow_direction(&world, c), Vec3::ZERO);
        assert_eq!(actor(&world), Vec3::ZERO);
    }
}

const WATER_PUSH_SPEED: f32 = 1.8;

/// Acoplamento unidade/segundo usado pelo motor do TechCraft.
/// Contato usa a caixa do corpo e a altura real de água, não um
/// ponto fixo a 0,4 acima dos pés (que perde as lâminas rasas).
pub fn water_contact(world: &World, bb: crate::math::Aabb, apply_push: bool) -> (bool, Vec3) {
    let eps = Vec3::new(0.001, 0.001, 0.001);
    let bottom = bb.min + eps;
    let top = bb.max - eps;
    let lo = bottom.block_pos();
    let hi = top.block_pos();
    let mut n = 0_u32;
    let mut flow = Vec3::ZERO;
    let lo_chunk = ChunkPos::from_world(lo.x, lo.z);
    let hi_chunk = ChunkPos::from_world(hi.x, hi.z);
    let min_y=lo.y.max(0);
    let max_y=hi.y.min(WORLD_HEIGHT-1);
    if min_y > max_y { return (false, Vec3::ZERO); }
    const SOURCE_ID: usize = WATER.0 as usize;
    const FIRST_FLOW: usize = crate::block::WATER_FLOWING.0 as usize;
    const LAST_FLOW: usize = crate::block::WATER_FALLING.0 as usize;
    const FLOW_MASK: u64 = ((1u64 << (LAST_FLOW - FIRST_FLOW + 1)) - 1) << (FIRST_FLOW % 64);
    const _: () = assert!(FIRST_FLOW / 64 == LAST_FLOW / 64);
    // Um lookup de chunk por caixa no caso comum. A máscara é um
    // superconjunto dos IDs: bit velho só deixa de pular, nunca
    // esconde a água nova. Em seções secas não percorre os voxels.
    for cz in lo_chunk.z..=hi_chunk.z {
        for cx in lo_chunk.x..=hi_chunk.x {
            let cp = ChunkPos::new(cx,cz);
            let Some(chunk) = world.chunk(cp) else { continue };
            let (ox,oz) = cp.origin();
            for sy in min_y / SECTION_HEIGHT..=max_y / SECTION_HEIGHT {
                let mask = &chunk.section_summaries()[sy as usize].id_mask;
                if mask[SOURCE_ID / 64] & (1 << (SOURCE_ID % 64)) == 0
                    && mask[FIRST_FLOW / 64] & FLOW_MASK == 0 {
                    continue;
                }
                let y0 = sy * SECTION_HEIGHT;
                for y in min_y.max(y0)..=max_y.min(y0+SECTION_HEIGHT-1) {
                    for z in (lo.z-oz).max(0)..=(hi.z-oz).min(CHUNK_SIZE-1) {
                        for x in (lo.x-ox).max(0)..=(hi.x-ox).min(CHUNK_SIZE-1) {
                            let Some((amount, falling)) = water_level(chunk.get(x,y,z)) else { continue };
                            let cell = IVec3::new(ox+x,y,oz+z);
                            let depth = y as f32 + water_height(world,cell,amount) - bottom.y;
                            if depth <= 0.0 { continue; }
                            if !apply_push { return (true, Vec3::ZERO); }
                            n += 1;
                            // Combina só células realmente tocadas. O motor
                            // usa a velocidade resultante no passo de movimento.
                            flow = flow + water_flow_direction_known(world,cell,amount,falling);
                        }
                    }
                }
            }
        }
    }
    if n == 0 { (false, Vec3::ZERO) }
    else { (true, flow * (WATER_PUSH_SPEED / n as f32)) }
}

pub fn water_contact_body(world: &World, feet: Vec3, radius: f32, height: f32) -> Vec3 {
    water_contact(world, crate::math::Aabb {
        min: feet - Vec3::new(radius,0.0,radius),
        max: feet + Vec3::new(radius,height,radius),
    }, true).1
}

/// Contact of the eye with the actual water surface; unlike flow_push,
/// still water counts and an empty upper portion of a flowing cell does not.
pub fn water_contains_point(world:&World,pos:Vec3)->bool{
    let cell=pos.block_pos();
    water_level(world.get_block(cell)).is_some_and(|(amount,_)|pos.y<cell.y as f32+water_height(world,cell,amount))
}

/// Sonda pontual usada pelo casco e pelas bancadas.
pub fn flow_push(world: &World, pos: Vec3) -> Vec3 {
    let cell = pos.block_pos();
    let Some((amount, falling)) = water_level(world.get_block(cell)) else { return Vec3::ZERO };
    if pos.y >= cell.y as f32 + water_height(world, cell, amount) { return Vec3::ZERO; }
    water_flow_direction_known(world, cell, amount, falling) * WATER_PUSH_SPEED
}

/// Enche o balde mirando uma fonte: consome a fonte e devolve o item
/// do balde cheio. Fluido correndo não enche (clássico).
pub fn fill_bucket(world: &mut World, pos: IVec3) -> Option<ItemId> {
    // Caldeirão com água (chuva encheu ou balde despejou): balde tira.
    if world.get_block(pos) == crate::block::CAULDRON_WATER {
        world.set_block(pos, crate::block::CAULDRON);
        return Some(ITEM_WATER_BUCKET);
    }
    let (kind, level, _) = fluid_info(world.get_block(pos))?;
    if level != 0 {
        return None;
    }
    world.set_block(pos, BlockId::AIR);
    Some(match kind {
        FluidKind::Water => ITEM_WATER_BUCKET,
        FluidKind::Lava => ITEM_LAVA_BUCKET,
    })
}

/// Resultado ao despejar um balde cheio: evaporação gasta uma
/// dose, mas não escreve água transitória no terreno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PourOutcome {
    Placed,
    Evaporated,
}

pub fn pour_bucket(world: &mut World, pos: IVec3, held: ItemId) -> Option<PourOutcome> {
    let kind = match held {
        ITEM_WATER_BUCKET => FluidKind::Water,
        ITEM_LAVA_BUCKET => FluidKind::Lava,
        _ => return None,
    };
    if !world.is_resident(pos) {
        return None;
    }
    let current = world.get_block(pos);
    // Água contida no caldeirão é uma exceção à evaporação no chão.
    if kind == FluidKind::Water
        && crate::block::cauldron_level(current).is_some_and(|n| n < 3)
    {
        world.set_block(pos, crate::block::CAULDRON_WATER);
        return Some(PourOutcome::Placed);
    }
    if !current.is_air() && !fluid_info(current).is_some_and(|(_, level, _)| level != 0) {
        return None;
    }
    if kind == FluidKind::Water && world.dimension.water_evaporates() {
        return Some(PourOutcome::Evaporated);
    }
    world.set_block(pos, fluid_block(kind, 0, false));
    Some(PourOutcome::Placed)
}

/// Compatibilidade de chamadores que observam apenas colocação no
/// mundo. A casca do jogador deve usar `pour_bucket` para distinguir
/// uma dose realmente evaporada de um destino inválido.
pub fn empty_bucket(world: &mut World, pos: IVec3, held: ItemId) -> Option<ItemId> {
    (pour_bucket(world, pos, held) == Some(PourOutcome::Placed)).then_some(ITEM_BUCKET)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::block::WATER;

    fn mundo_com_chao() -> World {
        let mut world = World::new(1);
        for x in -16..=16 {
            for z in -16..=16 {
                world.set_block_quiet(IVec3::new(x, 100, z), STONE);
            }
        }
        world
    }

    /// Base delay, not complete Java lava simulation: a placed source
    /// already notified by the engine spreads on the next tick, then
    /// each new cell waits the dimension-specific base delay.
    #[test]
    fn lava_base_delay_horizontal_vertical_and_neighbor_edit() {
        for dimension in Dimension::ALL {
            let delay = if dimension == Dimension::Infernal { 10 } else { 30 };
            assert_eq!(delay_ticks(FluidKind::Lava, dimension), delay);
            assert_eq!(delay_ticks(FluidKind::Water, dimension), 5);
            for vertical in [false, true] {
                let mut world = World::new_dimension(7, dimension);
                let source = IVec3::new(7, 100, 7);
                for x in 1..14 {
                    for z in 1..14 {
                        world.set_block_quiet(IVec3::new(x, 95, z), STONE);
                        if !vertical {
                            world.set_block_quiet(IVec3::new(x, 99, z), STONE);
                        }
                    }
                }
                let step = if vertical { IVec3::new(0, -1, 0) } else { IVec3::new(1, 0, 0) };
                let first = source + step;
                let second = first + step;
                world.set_block_quiet(source, LAVA);
                let mut fluids = FluidSystem::new();
                fluids.notify(source);
                fluids.tick(&mut world, 0.05);
                assert!(matches!(fluid_info(world.get_block(first)), Some((FluidKind::Lava, 1, _))));
                assert!(world.get_block(second).is_air());
                for _ in 1..delay {
                    fluids.tick(&mut world, 0.05);
                    assert!(world.get_block(second).is_air(), "{dimension:?} {vertical}: premature second cell");
                }
                fluids.tick(&mut world, 0.05);
                assert!(matches!(fluid_info(world.get_block(second)), Some((FluidKind::Lava, _, _))));
            }
            // Explicit edit of a solid neighbor schedules the source with
            // the same base delay; no bypass via a non-fluid notification.
            let mut world = World::new_dimension(7, dimension);
            let source = IVec3::new(7, 100, 7);
            let opening = source + IVec3::new(1, 0, 0);
            for d in DIRS6 { world.set_block_quiet(source + d, STONE); }
            world.set_block_quiet(source, LAVA);
            world.set_block_quiet(opening, BlockId::AIR);
            let mut fluids = FluidSystem::new();
            fluids.notify(opening);
            fluids.tick(&mut world, 0.05);
            assert!(world.get_block(opening).is_air());
            for _ in 1..delay {
                fluids.tick(&mut world, 0.05);
                assert!(world.get_block(opening).is_air());
            }
            fluids.tick(&mut world, 0.05);
            assert!(matches!(fluid_info(world.get_block(opening)), Some((FluidKind::Lava, 1, _))));
        }
        println!("LAVA_BASE_DELAY_OK dimensions=3 horizontal=3 vertical=3 neighbor_edit=3 nether=10 overworld=30 end=30 water=5");
    }

    #[test]
    fn lava_route_limit_prefers_nearest_drop_without_touching_water() {
        let source = IVec3::new(7, 100, 7);
        for dimension in Dimension::ALL {
            let mut w = World::new_dimension(7, dimension);
            // Flat support, with a single descent four horizontal
            // cells east: three steps after the first neighbor.
            for x in 1..14 { for z in 1..14 {
                w.set_block_quiet(IVec3::new(x, 99, z), STONE);
            }}
            let drop = source + IVec3::new(4, -1, 0);
            w.set_block_quiet(drop, BlockId::AIR);
            w.set_block_quiet(source, LAVA);
            let expected = if dimension == Dimension::Infernal { 1 } else { 15 };
            assert_eq!(fluid_downhill_routes(&w, source, FluidKind::Lava), expected);
            let mut f = FluidSystem::new();
            f.notify(source);
            f.tick(&mut w, 0.05);
            for (i, d) in DIRS4.into_iter().enumerate() {
                assert_eq!(crate::block::is_lava(w.get_block(source + d)), expected & (1 << i) != 0);
            }
            // Fresh layout. Immediate descent is preferred over the
            // distant one and equally near descents keep both sides.
            let mut w = World::new_dimension(7, dimension);
            for x in 1..14 { for z in 1..14 {
                w.set_block_quiet(IVec3::new(x, 99, z), STONE);
            }}
            w.set_block_quiet(source, LAVA);
            w.set_block_quiet(source + IVec3::new(1,-1,0), BlockId::AIR);
            assert_eq!(fluid_downhill_routes(&w, source, FluidKind::Lava), 1);
            w.set_block_quiet(source + IVec3::new(-1,-1,0), BlockId::AIR);
            assert_eq!(fluid_downhill_routes(&w, source, FluidKind::Lava), 3);
            // Water is still 4 in all dimensions; no water simulation
            // in Nether, but route selection itself has not changed.
            w.set_block_quiet(source, WATER);
            assert_eq!(fluid_downhill_routes(&w, source, FluidKind::Water), 3);
        }
        println!("LAVA_ROUTE_LIMIT_OK dimensions=3 direct=3 ties=3 distant=3 actual_spread=3 water_routes=3");
    }

    fn aguas(world: &World) -> Vec<IVec3> {
        let mut out = Vec::new();
        for x in -8..=8 {
            for y in 90..=120 {
                for z in -8..=8 {
                    if is_fluid(world.get_block(IVec3::new(x, y, z))) {
                        out.push(IVec3::new(x, y, z));
                    }
                }
            }
        }
        out
    }

    /// Regressão (rio/água flutuante do David): fonte avisada escorre
    /// para baixo até o chão e se espalha no nível do chão — nunca
    /// sobe acima da fonte nem cria degrau ascendente. (Fonte
    /// GERADA sem aviso nunca recebe tick: quem impede o cubo
    /// flutuante é a contenção na geração, testada em generation.)
    #[test]
    fn agua_nunca_sobe_e_escorre_ate_o_chao() {
        let mut world = mundo_com_chao();
        let fonte = IVec3::new(0, 110, 0);
        world.set_block_quiet(fonte, WATER);
        let mut fluids = FluidSystem::new();
        fluids.notify(fonte);
        for _ in 0..200 {
            fluids.tick(&mut world, 0.05);
        }
        let cells = aguas(&world);
        assert!(!cells.is_empty());
        assert!(
            cells.iter().all(|p| p.y <= fonte.y),
            "água subiu acima da fonte: {cells:?}"
        );
        // Chegou ao chão e espalhou nele (nível 101, sobre a pedra).
        assert!(cells.iter().any(|p| p.y == 101 && p.x.abs() >= 3));
        // Nenhuma célula correndo flutua: abaixo dela há sólido ou
        // fluido (a fonte em si é o único bloco sem apoio, clássico).
        for p in &cells {
            let (_, level, _) = fluid_info(world.get_block(*p)).unwrap();
            if level > 0 {
                let below = IVec3::new(p.x, p.y - 1, p.z);
                assert!(
                    world.is_solid(below) || is_fluid(world.get_block(below)),
                    "água correndo flutuando em {p:?}"
                );
            }
        }
    }

    /// Fluido correndo sem sustento (o degrau escalonado gerado sem
    /// fonte vizinha) seca ao ser avisado, em vez de ficar congelado.
    #[test]
    fn agua_correndo_sem_sustento_seca() {
        let mut world = mundo_com_chao();
        let pos = IVec3::new(0, 105, 0);
        world.set_block_quiet(pos, fluid_block(FluidKind::Water, 3, false));
        let mut fluids = FluidSystem::new();
        fluids.notify(pos);
        for _ in 0..100 {
            fluids.tick(&mut world, 0.05);
        }
        assert!(aguas(&world).is_empty(), "restou água sem sustento");
    }
}

#[cfg(test)]
mod dot_aquifero_edicao {
    use super::*;
    use crate::block::STONE;
    use crate::chunk::ChunkPos;

    fn seam(edited: bool) -> (World,FluidSystem,IVec3) {
        let mut w=World::new(7);
        let p=IVec3::new(15,24,7);
        let q=IVec3::new(16,24,7);
        let mut a=Chunk::new(ChunkPos::new(0,0));
        let mut b=Chunk::new(ChunkPos::new(1,0));
        for x in 12..16 {for z in 5..10 { a.set(x,23,z,STONE); }}
        for x in 0..4 {for z in 5..10 { b.set(x,23,z,STONE); }}
        for z in 6..=8 {for x in 13..16 {
            if x != p.x || z != p.z { a.set(x,24,z,STONE); }
        }}
        a.set(15,24,7,WATER);
        a.mark_generated_aquifer(15,24,7);
        b.set(0,24,7,STONE);
        let mut fluids=FluidSystem::new();
        w.insert_chunk(b);
        if edited {
            // O jogador quebra a parede antes de o aquífero vizinho
            // estar residente. O aviso normal não pode alcançar a fonte.
            assert_eq!(w.set_block_quiet(q,BlockId::AIR),STONE);
            fluids.notify(q);
            for _ in 0..10 { assert!(fluids.tick(&mut w,0.05).is_empty()); }
            assert_eq!(fluids.awaiting_edge_edits.len(),1);
        } else {
            // Não é uma edição real: simula bloco de ar inicial neste lado.
            let mut natural=w.chunk(ChunkPos::new(1,0)).unwrap().clone();
            natural.set(0,24,7,BlockId::AIR);
            w.insert_chunk(natural);
        }
        w.insert_chunk(a);
        fluids.notify_chunk_border(&w,ChunkPos::new(0,0));
        assert!(fluids.awaiting_edge_edits.is_empty());
        (w,fluids,q)
    }

    #[test]
    fn fonte_natural_nao_abre_caverna_ao_reabrir_save() {
        let (mut original,mut caixa,seam_pos)=seam(false);
        // O jogador editou os chunks, mas não abriu o dique. Eles
        // entram no save sem atribuir uma intervenção à água distante.
        original.set_block_quiet(IVec3::new(3,76,3),STONE);
        original.set_block_quiet(IVec3::new(21,76,3),STONE);
        for _ in 0..30 { assert!(caixa.tick(&mut original,0.05).is_empty()); }
        assert_eq!(original.get_block(seam_pos),BlockId::AIR);
        let cp = ChunkPos::new(0,0);
        assert!(original.chunk(cp).unwrap().generated_aquifer_border(15,24,7));

        let bytes = crate::save::world_to_bytes(&original);
        let mut restored = crate::save::world_from_bytes(&bytes).unwrap();
        assert_eq!(restored.get_block(seam_pos),BlockId::AIR);
        assert_eq!(restored.get_block(IVec3::new(15,24,7)),WATER);
        let after = restored.chunk(cp).unwrap().generated_aquifer_border(15,24,7);
        let mut new_stream = FluidSystem::new();
        new_stream.notify_chunk_border(&restored,cp);
        let woke = new_stream.pending();
        for _ in 0..30 { new_stream.tick(&mut restored,0.05); }
        let wet = crate::block::is_water(restored.get_block(seam_pos));
        println!("AQUIFERO_REOPEN provenance_before=true provenance_after={after} wake={woke} wet={wet}");
        assert!(after, "a proveniência deve sobreviver ao save");
        assert_eq!(woke, 0);
        assert!(!wet,"o mesmo trecho seco mudou só com load + streaming");
        // A edição real continua liberando água após o retorno.
        new_stream.notify(seam_pos);
        for _ in 0..30 { new_stream.tick(&mut restored,0.05); }
        assert!(crate::block::is_water(restored.get_block(seam_pos)));
    }

    #[test]
    fn fonte_natural_estavel_reage_a_edicao_explicita_adiada() {
        let (mut dry,mut passiva,q)=seam(false);
        let (mut wet,mut ativa,_)=seam(true);
        for _ in 0..5 {
            assert!(passiva.tick(&mut dry,0.05).is_empty());
            assert!(!ativa.tick(&mut wet,0.05).contains(&q),"água furou cinco ticks");
        }
        assert_eq!(dry.get_block(q),BlockId::AIR);
        assert_eq!(wet.get_block(q),BlockId::AIR);
        assert!(ativa.tick(&mut wet,0.05).contains(&q));
        assert!(crate::block::is_water(wet.get_block(q)));
    }
}


#[cfg(test)]
thread_local! {
    static BORDER_SCAN_COUNT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}

#[cfg(test)]
mod high_id_border_bench {
    use super::*;
    use crate::{chunk::with_legacy_id_mask,block::{MAGENTA_GLASS,DRAGON_HEAD,fluid_block,FluidKind},
        generation::generate_chunk,world::World};
    use std::{hint::black_box,time::Instant};

    fn scene(seed:u64,high:bool)->World{
        let mut world=World::new(seed);
        for z in -1..=1 {for x in -1..=1 {
            let pos=ChunkPos::new(x,z);
            world.insert_chunk(generate_chunk(seed,pos));
        }}
        for z in -1..=1 {for x in -1..=1 {
            // Same ordinary terrain, with real high-ID placed materials
            // scattered across dry high sections, not synthetic IDs.
            for y in [176,192,208,224,240]{
                if high {
                    world.set_block_quiet(IVec3::new(x*16+8,y,z*16+8),MAGENTA_GLASS);
                    world.set_block_quiet(IVec3::new(x*16+6,y,z*16+6),DRAGON_HEAD);
                }
            }
        }}
        // Known flowing water on a resident seam, to guard real work.
        world.set_block_quiet(IVec3::new(15,180,8),fluid_block(FluidKind::Water,2,false));
        world
    }

    fn run(world:&World,legacy:bool,primed:bool)->(VecDeque<(IVec3,u64)>,usize,f64){
        BORDER_SCAN_COUNT.with(|n|n.set(0));
        let t=Instant::now();
        let f=with_legacy_id_mask(legacy,||{
            let mut f=FluidSystem::new();
            for z in -1..=1 {for x in -1..=1 {
                let p=ChunkPos::new(x,z);
                if primed {f.notify_primed_chunk_border(black_box(world),p);}
                else {f.notify_chunk_border(black_box(world),p);}
            }}
            f
        });
        let ms=t.elapsed().as_secs_f64()*1000.;
        let scans=BORDER_SCAN_COUNT.with(std::cell::Cell::get);
        (f.queue,scans,ms)
    }

    #[test]
    fn border_scanning_same_queue_with_high_ids(){
        let mut total_old=0;let mut total_new=0;
        let mut old_times=Vec::new();let mut new_times=Vec::new();
        for seed in [7,23] {for high in [false,true] {
            let world=scene(seed,high);
            for primed in [false,true] {
                for round in 0..5{
                    let (a,b)=if round%2==0{(run(&world,true,primed),run(&world,false,primed))}
                        else {let b=run(&world,false,primed);let a=run(&world,true,primed);(a,b)};
                    assert_eq!(a.0,b.0,"seed={seed}, high={high}, primed={primed}");
                    assert!(b.1<=a.1);
                    if high{total_old+=a.1;total_new+=b.1;old_times.push(a.2);new_times.push(b.2);}
                    else{assert_eq!(a.1,b.1);}
                }
            }
        }}
        assert!(total_new<total_old);
        old_times.sort_by(f64::total_cmp);new_times.sort_by(f64::total_cmp);
        println!("SECTION_FLUID_BORDER_AB_OK worlds=4 cases=40 exact_queue=1 scans_old={total_old} scans_new={total_new} p50_old_ms={:.4} p50_new_ms={:.4}",
            old_times[old_times.len()/2],new_times[new_times.len()/2]);
    }
}

#[cfg(all(test,feature="qa-spring-probe"))]
#[test]
fn spring_probe_extensao_exige_agenda_exata() {
    let p=IVec3::new(3,70,3);let q=IVec3::new(3,70,4);
    let world=||{let mut w=World::new(0);w.set_block_quiet(p,WATER);w.set_block_quiet(q,WATER);w};
    let a_world=world();let mut b_world=world();
    let mut a=FluidSystem::new();a.enqueue(p,1);a.enqueue(q,1);
    let queue=|reverse:bool,delay:u64| {
        let mut f=FluidSystem::new();
        if reverse{f.enqueue(q,1);f.enqueue(p,delay);}else{f.enqueue(p,delay);f.enqueue(q,1);}
        f
    };
    let b=queue(false,1);
    assert!(a.spring_probe_same_pending(&b,&a_world,&b_world));
    let initial=a.spring_probe_pending_snapshot(&a_world);
    assert!(!a.spring_probe_same_pending(&queue(true,1),&a_world,&b_world),"mesma contagem não autoriza ordem diferente");
    assert!(!a.spring_probe_same_pending(&queue(false,2),&a_world,&b_world),"atraso diferente não autoriza nova janela");
    b_world.set_block_quiet(q,fluid_block(FluidKind::Water,1,false));
    assert!(!a.spring_probe_same_pending(&b,&a_world,&b_world),"IDs diferentes não autorizam extensão");
    b_world.set_block_quiet(q,WATER);
    let mut light=queue(false,1);light.light_pending.push_back(ChunkPos::new(0,0));
    assert!(!a.spring_probe_same_pending(&light,&a_world,&b_world),"luz pendente veta extensão");
    assert_eq!(a.spring_probe_pending_snapshot(&a_world),initial);
    assert!(a.spring_probe_same_pending(&b,&a_world,&b_world));
    println!("SPRING_EXTENSION_GUARD_OK equal=1 order=1 delay=1 block=1 light=1 unchanged=1");
}
