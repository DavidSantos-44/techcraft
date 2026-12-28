//! Armazenamento digital unificado: uma rede só (modelo AE2/Refined
//! Storage unificado, sem copiar código/assets de mod nenhum).
//!
//! Decisões desta fundação, documentadas para o David:
//! - **Transporte de dados é o conduíte único** que já existe (canal de
//!   dados junto de item/fluido/energia), sem cabo ME novo. Cabo de
//!   energia puro **não** carrega dados; dispositivos encostados um no
//!   outro também se ligam.
//! - **Controlador** é uma máquina da rede de energia existente: ele
//!   guarda energia no buffer e drena por tick conforme os dispositivos
//!   ativos (base + por dispositivo + surcharge de autocrafting). Sem
//!   energia (ou fusível queimado, ou dois controladores na mesma rede)
//!   a rede **pausa sem perder item**: terminal só mostra, interface e
//!   CPU param, depositar/retirar recusa.
//! - **Limite simples no lugar de canais**: até [`MAX_DEVICES`]
//!   dispositivos ativos por controlador (drive/terminal/interface/CPU
//!   contam 1 cada; conduíte e controlador não contam). Acima disso, os
//!   mais longe ficam offline — o terminal/F3 mostra `dispositivos X/32`.
//! - **Células** por tier com capacidade de itens **e** de tipos
//!   (1k: 1024 itens/16 tipos; 4k: 4096/32; 16k: 16384/63). Drive guarda
//!   até [`DRIVE_CELL_SLOTS`] células. Célula como item é sempre vazia:
//!   o conteúdo mora no drive, então célula com conteúdo não sai do
//!   drive (esvazie pelo terminal antes); quebrar o drive dropa o
//!   conteúdo e as células vazias, sem perder nada.
//! - Só pilha **simples** entra na rede (sem durabilidade, encantamento
//!   ou nome de bigorna): o conteúdo é guardado por item+quantidade e
//!   metadado se perderia. Ferramenta/armadura encantada fica fora
//!   nesta etapa, e a recusa é explícita, nunca silenciosa.
//! - **Autocrafting recursivo contido**: padrão gravado de uma grade
//!   3x3 que casa com uma receita existente. Ao pedir, a CPU monta um
//!   plano achatado de etapas (ingrediente com padrão vira etapa
//!   anterior, estoque abate a demanda, sobra de lote volta para a
//!   rede), com profundidade máxima, detecção de ciclo e orçamento de
//!   expansão — ciclo/profundidade estourada recusam o pedido com
//!   mensagem, sem consumir nada. A execução é sequencial numa CPU só:
//!   cada lote só reserva quando **todos** os ingredientes da etapa
//!   estão na rede (nunca consome pela metade), produz em
//!   [`CRAFT_TICKS_PER_BATCH`] ticks e entrega na rede (se encher no
//!   meio, a saída espera no buffer da etapa). Cancelar/quebrar devolve
//!   reservado e saída pronta. Faltantes são os itens crus que faltam
//!   para o plano inteiro, recalculados enquanto o trabalho espera.
//!
//! Lógica pura, sem janela/GPU: a casca chama o tick via `TechState`.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::block::{
    conduit_tier, is_digital_device, BlockId, CRAFTING_CPU, STORAGE_CONTROLLER,
    STORAGE_DRIVE, STORAGE_INTERFACE, STORAGE_TERMINAL,
};
use crate::crafting::{find_recipe, Recipe};
use crate::furnace::FurnaceState;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_STORAGE_CELL_16K, ITEM_STORAGE_CELL_1K,
    ITEM_STORAGE_CELL_4K,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::tech::{extract_from_endpoint, insert_into_endpoint, peek_endpoint, MachineState, FACE_OFFSETS};
use crate::world::World;

/// Dispositivos ativos por controlador (limite simples, sem canais).
pub const MAX_DEVICES: usize = 32;
/// Células por drive.
pub const DRIVE_CELL_SLOTS: usize = 8;
/// Padrões por CPU de crafting.
pub const MAX_PATTERNS: usize = 9;
/// Itens por operação de uma interface.
pub const INTERFACE_BUDGET: u8 = 8;
/// Ticks entre operações de uma interface (5 = 4 operações/s).
pub const INTERFACE_INTERVAL_TICKS: u32 = 5;
/// Teto global de itens movidos por interfaces num tick.
pub const INTERFACE_GLOBAL_BUDGET: u32 = 64;
/// Ticks para craftar um lote (20 = 1 s).
pub const CRAFT_TICKS_PER_BATCH: u32 = 20;
/// Profundidade máxima da recursão de autocrafting (níveis de padrão
/// abaixo do pedido). Além disso o pedido é recusado, sem consumir.
pub const MAX_CRAFT_DEPTH: usize = 8;
/// Orçamento de expansões do planejador (nós de demanda visitados).
pub const MAX_CRAFT_EXPANSIONS: usize = 1024;
/// Teto de lotes somados de todas as etapas de um trabalho.
pub const MAX_CRAFT_BATCHES: u32 = 100_000;
/// Dreno base do controlador por tick (unidades V·A·tick do buffer).
pub const CONTROLLER_BASE_DRAIN: u64 = 4;
/// Dreno extra por dispositivo ativo, por tick.
pub const CONTROLLER_DEVICE_DRAIN: u64 = 2;
/// Dreno extra por CPU com trabalho ativo, por tick.
pub const CONTROLLER_CRAFT_DRAIN: u64 = 8;

/// (capacidade em itens, tipos máximos) da célula por tier 0/1/2.
pub fn cell_def(tier: u8) -> (u32, usize) {
    match tier {
        1 => (4096, 32),
        2 => (16384, 63),
        _ => (1024, 16),
    }
}

pub fn cell_item(tier: u8) -> ItemId {
    match tier {
        1 => ITEM_STORAGE_CELL_4K,
        2 => ITEM_STORAGE_CELL_16K,
        _ => ITEM_STORAGE_CELL_1K,
    }
}

pub fn cell_tier_for_item(item: ItemId) -> Option<u8> {
    match item {
        ITEM_STORAGE_CELL_1K => Some(0),
        ITEM_STORAGE_CELL_4K => Some(1),
        ITEM_STORAGE_CELL_16K => Some(2),
        _ => None,
    }
}

/// Pilha simples pode entrar na rede? (Sem metadado para perder.)

// Private B3A test-only aggregate boundary, no production/default state.
// TechState::tick moves DigitalState out temporarily; the actual World
// address, seed and dimension are the stable tested owner, not &self.
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum B3aRoute{Terminal,Deposit,Import,Buffer,Encode,Request,Job}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct B3aStats{
    pub terminal:u32,pub deposit:u32,pub import:u32,pub buffer:u32,pub encode:u32,pub request:u32,pub job:u32,pub rollback:u32,
}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
#[derive(Clone,Copy)]
struct B3aOwner{address:usize,seed:u64,dimension:crate::dimension::Dimension,stats:B3aStats}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
thread_local!{static B3A_GUARD:std::cell::RefCell<Option<B3aOwner>>=const{std::cell::RefCell::new(None)};}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
pub(crate) struct B3aGuard(std::marker::PhantomData<std::rc::Rc<()>>);
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
impl Drop for B3aGuard{fn drop(&mut self){B3A_GUARD.with(|v|*v.borrow_mut()=None);}}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
impl B3aGuard{
    pub(crate) fn stats(&self)->B3aStats{B3A_GUARD.with(|v|v.borrow().as_ref().expect("private guard").stats)}
}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
pub(crate) fn b3a_begin(world:&World)->Option<B3aGuard>{
    // Callers must first establish the actual B3 acquisition ticket.
    // This internal guard is not built into game executables.
    if crate::launch_root::ordinary_end_root().is_none()||world.dimension!=crate::dimension::Dimension::Overworld{return None}
    B3A_GUARD.with(|v|{
        let mut v=v.borrow_mut();if v.is_some(){return None}
        *v=Some(B3aOwner{address:world as *const World as usize,seed:world.seed,dimension:world.dimension,stats:B3aStats::default()});
        Some(B3aGuard(std::marker::PhantomData))
    })
}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
pub(crate) fn b3a_refuse(world:&World,item:ItemId,route:B3aRoute)->bool{
    if item!=crate::spawn_egg::COW{return false}
    B3A_GUARD.with(|v|{
        let mut v=v.borrow_mut();let Some(s)=v.as_mut()else{return false};
        if s.address!=world as *const World as usize||s.seed!=world.seed||s.dimension!=world.dimension{return false}
        let n=match route{B3aRoute::Terminal=>&mut s.stats.terminal,B3aRoute::Deposit=>&mut s.stats.deposit,
            B3aRoute::Import=>&mut s.stats.import,B3aRoute::Buffer=>&mut s.stats.buffer,
            B3aRoute::Encode=>&mut s.stats.encode,B3aRoute::Request=>&mut s.stats.request,B3aRoute::Job=>&mut s.stats.job};
        *n=n.saturating_add(1);true
    })
}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
fn b3a_observe_rollback(world:&World,item:ItemId,back:u32,leftover:u32){
    if item==crate::spawn_egg::COW&&back>0&&leftover==0{
        B3A_GUARD.with(|v|if let Some(s)=v.borrow_mut().as_mut(){
            if s.address==world as *const World as usize&&s.seed==world.seed&&s.dimension==world.dimension{
                s.stats.rollback=s.stats.rollback.saturating_add(1);
            }
        });
    }
}
#[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
fn b3a_job_has_cow(j:&CraftJob)->bool{
    let cow=crate::spawn_egg::COW;
    j.output==cow||j.inputs.iter().chain(&j.missing).chain(&j.reserved).any(|(i,_)|*i==cow)
        ||j.output_buffer.is_some_and(|(i,_)|i==cow)
        ||j.steps.iter().any(|s|s.output==cow||s.inputs.iter().chain(&s.reserved).any(|(i,_)|*i==cow)||s.output_buffer.is_some_and(|(i,_)|i==cow))
}

pub fn is_storable(stack: &ItemStack) -> bool {
    #[cfg(feature="qa-item-components-live")]
    if !stack.components.is_empty(){return false;}
    stack.item != crate::item::ITEM_SHULKER_BOX && stack.shulker_box.is_none() && stack.hive_payload.is_none()&&stack.fish_bucket_health.is_none()
        && stack.durability.is_none() && stack.enchants.is_empty() && stack.name.is_none()
}

/// Uma célula dentro de um drive: tier + conteúdo por item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StorageCell {
    pub tier: u8,
    pub contents: BTreeMap<ItemId, u32>,
}

impl StorageCell {
    pub fn new(tier: u8) -> Self {
        Self { tier: tier.min(2), contents: BTreeMap::new() }
    }
    pub fn capacity(&self) -> u32 {
        cell_def(self.tier).0
    }
    pub fn max_types(&self) -> usize {
        cell_def(self.tier).1
    }
    pub fn used(&self) -> u32 {
        self.contents.values().sum()
    }
    pub fn types_used(&self) -> usize {
        self.contents.len()
    }
    pub fn is_empty(&self) -> bool {
        self.contents.is_empty()
    }
    pub fn count(&self, item: ItemId) -> u32 {
        self.contents.get(&item).copied().unwrap_or(0)
    }
    /// Quanto deste item ainda cabe nesta célula (capacidade e tipos).
    pub fn room_for(&self, item: ItemId) -> u32 {
        if item == crate::item::ITEM_SHULKER_BOX { return 0; }
        if !self.contents.contains_key(&item) && self.types_used() >= self.max_types() {
            return 0;
        }
        self.capacity().saturating_sub(self.used())
    }
    /// Insere até `count`; devolve quanto sobrou (não coube).
    pub fn insert(&mut self, item: ItemId, count: u32) -> u32 {
        let moved = self.room_for(item).min(count);
        if moved > 0 {
            *self.contents.entry(item).or_insert(0) += moved;
        }
        count - moved
    }
    /// Retira até `count`; devolve quanto saiu de verdade.
    pub fn extract(&mut self, item: ItemId, count: u32) -> u32 {
        let have = self.count(item);
        let taken = have.min(count);
        if taken > 0 {
            if taken == have {
                self.contents.remove(&item);
            } else {
                self.contents.insert(item, have - taken);
            }
        }
        taken
    }
}

/// Drive: até [`DRIVE_CELL_SLOTS`] células.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriveState {
    pub cells: Vec<StorageCell>,
}

impl DriveState {
    pub fn new() -> Self {
        Self::default()
    }
    /// Encaixa uma célula vazia pelo item dela. False se cheio/não é célula.
    pub fn insert_cell_item(&mut self, item: ItemId) -> bool {
        let Some(tier) = cell_tier_for_item(item) else { return false };
        if self.cells.len() >= DRIVE_CELL_SLOTS {
            return false;
        }
        self.cells.push(StorageCell::new(tier));
        true
    }
    /// Tira uma célula **vazia** (a última vazia). Célula com conteúdo
    /// não sai: o item não carrega conteúdo, sair perderia os itens.
    pub fn take_empty_cell(&mut self) -> Option<ItemId> {
        let index = self.cells.iter().rposition(|c| c.is_empty())?;
        let cell = self.cells.remove(index);
        Some(cell_item(cell.tier))
    }
    pub fn stored_items(&self) -> u32 {
        self.cells.iter().map(|c| c.used()).sum()
    }
    pub fn capacity(&self) -> u32 {
        self.cells.iter().map(|c| c.capacity()).sum()
    }
    /// Conteúdo + células vazias para dropar ao quebrar (conservação).
    pub fn take_contents(&mut self, registry: &ItemRegistry) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for cell in self.cells.drain(..) {
            for (item, mut count) in cell.contents {
                while count > 0 {
                    let n = count.min(registry.max_stack(item) as u32) as u8;
                    out.push(ItemStack::new(registry, item, n));
                    count -= n as u32;
                }
            }
            out.push(ItemStack::new(registry, cell_item(cell.tier), 1));
        }
        out
    }
}

/// Modo da interface de armazenamento.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterfaceMode {
    #[default]
    Import = 0,
    Export = 1,
    Off = 2,
}

impl InterfaceMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => InterfaceMode::Export,
            2 => InterfaceMode::Off,
            _ => InterfaceMode::Import,
        }
    }
    pub fn next(self) -> Self {
        match self {
            InterfaceMode::Import => InterfaceMode::Export,
            InterfaceMode::Export => InterfaceMode::Off,
            InterfaceMode::Off => InterfaceMode::Import,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            InterfaceMode::Import => "importar",
            InterfaceMode::Export => "exportar",
            InterfaceMode::Off => "desligado",
        }
    }
}

/// Interface importar/exportar: encostada num baú/fornalha/máquina e
/// ligada à rede pelo conduíte. Filtro None importa qualquer item;
/// exportar **exige** filtro (senão despejaria a rede inteira).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InterfaceState {
    pub mode: InterfaceMode,
    pub filter: Option<ItemId>,
    pub cooldown: u32,
    /// Pilha em trânsito que não coube de volta (nunca some).
    pub buffer: Option<ItemStack>,
}

/// Padrão de autocrafting gravado de uma grade: saída + ingredientes
/// diretos agregados. A recursão mora no planejador, não no padrão.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub output: ItemId,
    pub output_count: u8,
    pub inputs: Vec<(ItemId, u32)>,
}

impl Pattern {
    /// Grava o padrão de uma grade 3x3 (células com pilha). Só grava se
    /// a grade casa com uma receita existente e nenhum ingrediente é
    /// ferramenta/armadura (não entra na rede). Não consome a grade:
    /// gravar é só registrar, como no modelo clássico.
    pub fn from_grid(
        cells: &[Option<ItemStack>],
        recipes: &[Recipe],
        registry: &ItemRegistry,
    ) -> Option<Self> {
        let grid: Vec<Option<ItemId>> = cells.iter().map(|c| c.map(|s| s.item)).collect();
        let recipe = find_recipe(recipes, &grid, 3, 3)?;
        let mut inputs: Vec<(ItemId, u32)> = Vec::new();
        for item in grid.iter().flatten() {
            let def = registry.get(*item)?;
            if def.tool.is_some() || def.armor.is_some() || *item==crate::item::ITEM_HONEY_BOTTLE {
                // A CPU agrega quantidades e ainda não tem retorno de frascos.
                // Não oferece converter uma garrafa cheia em perda de recipiente.
                return None;
            }
            match inputs.iter_mut().find(|(i, _)| i == item) {
                Some((_, n)) => *n += 1,
                None => inputs.push((*item, 1)),
            }
        }
        inputs.sort();
        Some(Self { output: recipe.output, output_count: recipe.output_count, inputs })
    }

    /// O que falta para `batches` lotes dado o estoque (ingredientes
    /// diretos; sem recursão para padrões dos ingredientes).
    pub fn missing(&self, batches: u32, stored: impl Fn(ItemId) -> u32) -> Vec<(ItemId, u32)> {
        self.inputs
            .iter()
            .filter_map(|(item, per_batch)| {
                let need = per_batch.saturating_mul(batches);
                let have = stored(*item);
                (have < need).then_some((*item, need - have))
            })
            .collect()
    }
}

/// Uma etapa do plano de autocrafting: craftar `batches_left` lotes
/// deste padrão. Etapas executam em ordem; só a primeira pode ter
/// ingrediente reservado ou saída pronta esperando espaço.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftStep {
    pub output: ItemId,
    pub output_count: u8,
    pub inputs: Vec<(ItemId, u32)>,
    /// Lotes restantes desta etapa, incluindo o atual.
    pub batches_left: u32,
    pub progress_ticks: u32,
    /// Ingredientes já reservados (retirados da rede) do lote atual.
    pub reserved: Vec<(ItemId, u32)>,
    /// Saída pronta esperando espaço na rede (nunca some).
    pub output_buffer: Option<(ItemId, u32)>,
}

impl CraftStep {
    pub fn new(pattern: &Pattern, batches: u32) -> Self {
        Self {
            output: pattern.output,
            output_count: pattern.output_count,
            inputs: pattern.inputs.clone(),
            batches_left: batches,
            progress_ticks: 0,
            reserved: Vec::new(),
            output_buffer: None,
        }
    }
}

/// Trabalho de autocrafting em andamento numa CPU: o pedido final e o
/// plano de etapas que resolve os ingredientes recursivamente.
/// `inputs`/`reserved`/`output_buffer`/`progress_ticks` espelham a
/// etapa atual e `batches_left` soma as etapas, para a tela e o save
/// antigo continuarem lendo os mesmos campos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftJob {
    pub output: ItemId,
    pub output_count: u8,
    pub inputs: Vec<(ItemId, u32)>,
    /// Lotes restantes somando todas as etapas, incluindo o atual.
    pub batches_left: u32,
    pub progress_ticks: u32,
    /// Ingredientes já reservados (retirados da rede) do lote atual.
    pub reserved: Vec<(ItemId, u32)>,
    /// Saída pronta esperando espaço na rede (nunca some).
    pub output_buffer: Option<(ItemId, u32)>,
    /// Itens crus que faltam para o plano inteiro (recalculado).
    pub missing: Vec<(ItemId, u32)>,
    /// Plano achatado em ordem de execução; a última etapa é o pedido.
    pub steps: Vec<CraftStep>,
}

impl CraftJob {
    pub fn is_active(&self) -> bool {
        !self.reserved.is_empty() || self.output_buffer.is_some()
    }

    /// Atualiza os campos-espelho a partir da etapa atual.
    pub fn sync_mirror(&mut self) {
        self.batches_left = self.steps.iter().map(|s| s.batches_left).sum();
        match self.steps.first() {
            Some(step) => {
                self.progress_ticks = step.progress_ticks;
                self.reserved = step.reserved.clone();
                self.output_buffer = step.output_buffer;
            }
            None => {
                self.progress_ticks = 0;
                self.reserved.clear();
                self.output_buffer = None;
            }
        }
    }

    /// Tudo que está fora da rede por conta deste trabalho (reservado
    /// + saída pronta de todas as etapas) — cancelar/quebrar devolve.
    pub fn held_amounts(&self) -> Vec<(ItemId, u32)> {
        let mut out: Vec<(ItemId, u32)> = Vec::new();
        let mut push = |item: ItemId, count: u32| {
            if count == 0 {
                return;
            }
            match out.iter_mut().find(|(i, _)| *i == item) {
                Some((_, n)) => *n += count,
                None => out.push((item, count)),
            }
        };
        if self.steps.is_empty() {
            // Trabalho de save antigo sem etapas: vale o espelho.
            for (item, count) in &self.reserved {
                push(*item, *count);
            }
            if let Some((item, count)) = self.output_buffer {
                push(item, count);
            }
        }
        for step in &self.steps {
            for (item, count) in &step.reserved {
                push(*item, *count);
            }
            if let Some((item, count)) = step.output_buffer {
                push(item, count);
            }
        }
        out
    }

    /// Faltantes crus do plano restante dado o estoque atual.
    /// Simula as etapas em ordem: lote com ingrediente já reservado
    /// não demanda de novo, saída pronta entra no estoque simulado e
    /// a produção de cada etapa alimenta as seguintes.
    pub fn compute_missing(&self, stored: impl Fn(ItemId) -> u32) -> Vec<(ItemId, u32)> {
        let mut pool: BTreeMap<ItemId, u32> = BTreeMap::new();
        let mut missing: BTreeMap<ItemId, u32> = BTreeMap::new();
        let pool_of = |pool: &mut BTreeMap<ItemId, u32>, item: ItemId| -> u32 {
            *pool.entry(item).or_insert_with(|| stored(item))
        };
        for step in &self.steps {
            if let Some((item, count)) = step.output_buffer {
                let have = pool_of(&mut pool, item);
                pool.insert(item, have.saturating_add(count));
            }
            let unpaid_batches = if step.reserved.is_empty() {
                step.batches_left
            } else {
                step.batches_left.saturating_sub(1)
            };
            for (item, per_batch) in &step.inputs {
                let need = per_batch.saturating_mul(unpaid_batches);
                if need == 0 {
                    continue;
                }
                let have = pool_of(&mut pool, *item);
                let used = have.min(need);
                pool.insert(*item, have - used);
                if need > used {
                    *missing.entry(*item).or_insert(0) += need - used;
                }
            }
            let produced = (step.output_count as u32).saturating_mul(step.batches_left);
            if produced > 0 {
                let have = pool_of(&mut pool, step.output);
                pool.insert(step.output, have.saturating_add(produced));
            }
        }
        missing.into_iter().collect()
    }
}

/// Por que o planejador recusou o pedido (sem consumir nada).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftPlanError {
    NoPattern,
    Cycle(ItemId),
    TooDeep,
    TooComplex,
}

/// Plano pronto: etapas em ordem de execução + faltantes crus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftPlan {
    pub steps: Vec<CraftStep>,
    pub missing: Vec<(ItemId, u32)>,
}

/// Monta o plano recursivo de `batches` lotes de `output`.
/// O pedido final é forçado (estoque da saída não abate o pedido);
/// ingredientes abatem do estoque, sobra de lote intermediário volta
/// para a demanda das outras ramificações e item sem padrão vira
/// faltante cru. Ciclo só é erro se o estoque não cobrir o ramo.
pub fn plan_craft(
    output: ItemId,
    batches: u32,
    patterns: &[Pattern],
    stored: impl Fn(ItemId) -> u32,
) -> Result<CraftPlan, CraftPlanError> {
    let by_output: BTreeMap<ItemId, &Pattern> =
        patterns.iter().map(|p| (p.output, p)).collect();
    let pattern = by_output.get(&output).ok_or(CraftPlanError::NoPattern)?;
    let mut planner = Planner {
        by_output: &by_output,
        stored: &stored,
        pool: BTreeMap::new(),
        missing: BTreeMap::new(),
        steps: Vec::new(),
        expansions: 0,
        total_batches: 0,
    };
    planner.expand_pattern(pattern, batches.max(1), 0, &mut Vec::new())?;
    Ok(CraftPlan {
        steps: planner.steps,
        missing: planner.missing.into_iter().collect(),
    })
}

struct Planner<'a> {
    by_output: &'a BTreeMap<ItemId, &'a Pattern>,
    stored: &'a dyn Fn(ItemId) -> u32,
    /// Estoque ainda livre (snapshot menos o já alocado no plano,
    /// mais sobras de lotes intermediários).
    pool: BTreeMap<ItemId, u32>,
    missing: BTreeMap<ItemId, u32>,
    steps: Vec<CraftStep>,
    expansions: usize,
    total_batches: u32,
}

impl Planner<'_> {
    fn pool_of(&mut self, item: ItemId) -> u32 {
        let stored = self.stored;
        *self.pool.entry(item).or_insert_with(|| stored(item))
    }

    /// Demanda `qty` de um ingrediente: abate do estoque, crafta o
    /// resto se houver padrão, senão registra faltante cru.
    fn demand(
        &mut self,
        item: ItemId,
        qty: u32,
        depth: usize,
        path: &mut Vec<ItemId>,
    ) -> Result<(), CraftPlanError> {
        if qty == 0 {
            return Ok(());
        }
        self.expansions += 1;
        if self.expansions > MAX_CRAFT_EXPANSIONS {
            return Err(CraftPlanError::TooComplex);
        }
        let have = self.pool_of(item);
        let used = have.min(qty);
        self.pool.insert(item, have - used);
        let remaining = qty - used;
        if remaining == 0 {
            return Ok(());
        }
        let Some(pattern) = self.by_output.get(&item).copied() else {
            *self.missing.entry(item).or_insert(0) += remaining;
            return Ok(());
        };
        if path.contains(&item) {
            return Err(CraftPlanError::Cycle(item));
        }
        if depth > MAX_CRAFT_DEPTH {
            return Err(CraftPlanError::TooDeep);
        }
        let per_batch = (pattern.output_count as u32).max(1);
        let batches = remaining.div_ceil(per_batch);
        let surplus = batches * per_batch - remaining;
        if surplus > 0 {
            let have = self.pool_of(item);
            self.pool.insert(item, have + surplus);
        }
        self.expand_pattern(pattern, batches, depth, path)
    }

    /// Expande um padrão: primeiro os ingredientes (etapas anteriores),
    /// depois registra/funde a etapa dele no fim da ordem.
    fn expand_pattern(
        &mut self,
        pattern: &Pattern,
        batches: u32,
        depth: usize,
        path: &mut Vec<ItemId>,
    ) -> Result<(), CraftPlanError> {
        if pattern.inputs.iter().any(|(item,_)|*item==crate::item::ITEM_HONEY_BOTTLE){
            return Err(CraftPlanError::NoPattern);
        }
        self.total_batches = self.total_batches.saturating_add(batches);
        if self.total_batches > MAX_CRAFT_BATCHES {
            return Err(CraftPlanError::TooComplex);
        }
        path.push(pattern.output);
        for (item, per_batch) in &pattern.inputs {
            let qty = per_batch.saturating_mul(batches);
            self.demand(*item, qty, depth + 1, path)?;
        }
        path.pop();
        match self.steps.iter_mut().find(|s| s.output == pattern.output) {
            Some(step) => step.batches_left += batches,
            None => self.steps.push(CraftStep::new(pattern, batches)),
        }
        Ok(())
    }
}

/// CPU de crafting: padrões gravados + no máximo um trabalho por vez.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CpuState {
    pub patterns: Vec<Pattern>,
    pub job: Option<CraftJob>,
}

impl CpuState {
    pub fn new() -> Self {
        Self::default()
    }
    /// Grava/substitui o padrão desta saída. False se cheio de padrões
    /// diferentes (apague um antes).
    pub fn add_pattern(&mut self, pattern: Pattern) -> bool {
        if pattern.inputs.iter().any(|(item,_)|*item==crate::item::ITEM_HONEY_BOTTLE){return false;}
        if let Some(existing) = self.patterns.iter_mut().find(|p| p.output == pattern.output) {
            *existing = pattern;
            return true;
        }
        if self.patterns.len() >= MAX_PATTERNS {
            return false;
        }
        self.patterns.push(pattern);
        true
    }
    pub fn pattern_for(&self, output: ItemId) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.output == output)
    }
}

/// Estado de uma rede, para terminal/F3/clique mostrarem a verdade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkStatus {
    pub controller: IVec3,
    pub powered: bool,
    /// Dois controladores na mesma rede: tudo pausa até separar.
    pub conflict: bool,
    pub active_devices: Vec<IVec3>,
    pub offline_devices: Vec<IVec3>,
    pub energy_cost_per_tick: u64,
    pub stored_items: u32,
    pub capacity: u32,
    pub types: usize,
}

impl NetworkStatus {
    pub fn summary(&self) -> String {
        if self.conflict {
            return "REDE EM CONFLITO: DOIS CONTROLADORES".to_string();
        }
        format!(
            "REDE {} DISPOSITIVOS {}/{} ITENS {}/{} TIPOS {} CUSTO {}/TICK",
            if self.powered { "LIGADA" } else { "SEM ENERGIA" },
            self.active_devices.len(),
            MAX_DEVICES,
            self.stored_items,
            self.capacity,
            self.types,
            self.energy_cost_per_tick
        )
    }
}

/// Uma linha do terminal: item, quantidade na rede e se tem padrão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageEntry {
    pub item: ItemId,
    pub count: u32,
    pub craftable: bool,
}

/// Por que um pedido de autocrafting não entrou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftRequestError {
    NoController,
    Unpowered,
    NoCpu,
    NoPattern,
    Busy,
    Cycle,
    TooDeep,
    TooComplex,
    #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))] OwnedEggAggregate,
}

impl CraftRequestError {
    pub fn message(self) -> &'static str {
        match self {
            CraftRequestError::NoController => "sem controlador na rede",
            CraftRequestError::Unpowered => "rede sem energia",
            CraftRequestError::NoCpu => "nenhuma CPU de crafting ativa na rede",
            CraftRequestError::NoPattern => "nenhum padrao gravado para este item",
            CraftRequestError::Busy => "CPU ocupada com outro trabalho",
            CraftRequestError::Cycle => "padroes em ciclo: ingrediente depende dele mesmo",
            CraftRequestError::TooDeep => "cadeia de padroes profunda demais",
            CraftRequestError::TooComplex => "pedido complexo demais para uma CPU",
            #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
            CraftRequestError::OwnedEggAggregate => "ovo temporário não entra em contagem digital",
        }
    }
}

/// Relatório de um tick digital (para o relatório da tech/testes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DigitalReport {
    pub networks_powered: usize,
    pub items_moved: u32,
    pub crafted_batches: u32,
}

/// Rede descoberta num componente de conduítes/dispositivos.
struct Network {
    controller: Option<IVec3>,
    conflict: bool,
    /// Dispositivos ativos (dentro do limite), ordenados por distância.
    active: Vec<IVec3>,
    offline: Vec<IVec3>,
}

/// Estado digital de uma dimensão.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DigitalState {
    pub drives: HashMap<IVec3, DriveState>,
    pub interfaces: HashMap<IVec3, InterfaceState>,
    pub cpus: HashMap<IVec3, CpuState>,
    pub terminals: HashSet<IVec3>,
    /// Último estado calculado por controlador (UI/F3 leem daqui).
    pub statuses: HashMap<IVec3, NetworkStatus>,
}

impl DigitalState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure_drive(&mut self, pos: IVec3) -> &mut DriveState {
        self.drives.entry(pos).or_default()
    }
    pub fn ensure_interface(&mut self, pos: IVec3) -> &mut InterfaceState {
        self.interfaces.entry(pos).or_default()
    }
    pub fn ensure_cpu(&mut self, pos: IVec3) -> &mut CpuState {
        self.cpus.entry(pos).or_default()
    }
    pub fn ensure_terminal(&mut self, pos: IVec3) {
        self.terminals.insert(pos);
    }
    /// Garante o estado do dispositivo neste bloco, se for digital.
    pub fn ensure_device(&mut self, pos: IVec3, block: BlockId) {
        match block {
            STORAGE_DRIVE => {
                self.ensure_drive(pos);
            }
            STORAGE_INTERFACE => {
                self.ensure_interface(pos);
            }
            CRAFTING_CPU => {
                self.ensure_cpu(pos);
            }
            STORAGE_TERMINAL => self.ensure_terminal(pos),
            _ => {}
        }
    }

    /// Remove o estado de um bloco quebrado devolvendo o conteúdo para
    /// dropar: drive dropa conteúdo + células; CPU dropa o reservado e
    /// a saída pronta do trabalho (padrões somem com a CPU).
    pub fn remove_block(&mut self, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
        let mut out = Vec::new();
        if let Some(mut drive) = self.drives.remove(&pos) {
            out.extend(drive.take_contents(registry));
        }
        if let Some(mut cpu) = self.cpus.remove(&pos) {
            if let Some(job) = cpu.job.take() {
                out.extend(stacks_of(&job.held_amounts(), registry));
            }
        }
        if let Some(interface) = self.interfaces.remove(&pos) {
            if let Some(buffer) = interface.buffer {
                out.push(buffer);
            }
        }
        self.terminals.remove(&pos);
        out
    }

    /// Limpa estado órfão (bloco sumiu por pistão etc.). Conteúdo de
    /// drive órfão se perde aqui — quebrar pela mão já dropou antes.
    pub fn retain_valid(&mut self, world: &World) {
        self.drives.retain(|pos, _| world.get_block(*pos) == STORAGE_DRIVE);
        self.interfaces.retain(|pos, _| world.get_block(*pos) == STORAGE_INTERFACE);
        self.cpus.retain(|pos, _| world.get_block(*pos) == CRAFTING_CPU);
        self.terminals.retain(|pos| world.get_block(*pos) == STORAGE_TERMINAL);
    }

    /// Descobre os componentes de rede: BFS por conduítes e
    /// dispositivos digitais a partir de cada dispositivo/controlador
    /// conhecido. Componente com 2+ controladores = conflito.
    fn discover(&self, world: &World, machines: &HashMap<IVec3, MachineState>) -> Vec<Network> {
        let mut seeds: Vec<IVec3> = Vec::new();
        for (pos, machine) in machines {
            if machine.kind == crate::tech::MachineKind::StorageController
                && world.get_block(*pos) == STORAGE_CONTROLLER
            {
                seeds.push(*pos);
            }
        }
        seeds.extend(self.drives.keys().copied());
        seeds.extend(self.interfaces.keys().copied());
        seeds.extend(self.cpus.keys().copied());
        seeds.extend(self.terminals.iter().copied());
        seeds.sort_by_key(|p| (p.x, p.y, p.z));
        seeds.dedup();

        let mut claimed: HashSet<IVec3> = HashSet::new();
        let mut networks = Vec::new();
        for seed in seeds {
            if claimed.contains(&seed) {
                continue;
            }
            // BFS do componente inteiro (conduíte + dispositivo).
            let mut component: Vec<(IVec3, u32)> = Vec::new();
            let mut queue: VecDeque<(IVec3, u32)> = VecDeque::new();
            let mut seen: HashSet<IVec3> = HashSet::new();
            queue.push_back((seed, 0));
            seen.insert(seed);
            while let Some((pos, dist)) = queue.pop_front() {
                claimed.insert(pos);
                component.push((pos, dist));
                for offset in FACE_OFFSETS {
                    let next = pos + offset;
                    if seen.contains(&next) {
                        continue;
                    }
                    let block = world.get_block(next);
                    if conduit_tier(block).is_some() || is_digital_device(block) {
                        seen.insert(next);
                        queue.push_back((next, dist + 1));
                    }
                }
            }
            let controllers: Vec<IVec3> = component
                .iter()
                .map(|(pos, _)| *pos)
                .filter(|pos| world.get_block(*pos) == STORAGE_CONTROLLER)
                .collect();
            // Distância a partir do controlador (para o limite de
            // dispositivos cortar os mais longe, não os primeiros da BFS).
            let mut devices: Vec<(IVec3, u32)> = component
                .iter()
                .copied()
                .filter(|(pos, _)| {
                    let block = world.get_block(*pos);
                    is_digital_device(block) && block != STORAGE_CONTROLLER
                })
                .collect();
            if controllers.len() == 1 {
                let controller = controllers[0];
                devices.sort_by_key(|(pos, _)| {
                    let d = (pos.x - controller.x).abs()
                        + (pos.y - controller.y).abs()
                        + (pos.z - controller.z).abs();
                    (d, pos.x, pos.y, pos.z)
                });
            } else {
                devices.sort_by_key(|(pos, dist)| (*dist, pos.x, pos.y, pos.z));
            }
            let (active, offline) = if devices.len() > MAX_DEVICES {
                let (a, o) = devices.split_at(MAX_DEVICES);
                (
                    a.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
                    o.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
                )
            } else {
                (devices.iter().map(|(p, _)| *p).collect(), Vec::new())
            };
            networks.push(Network {
                controller: (controllers.len() == 1).then_some(controllers[0]),
                conflict: controllers.len() > 1,
                active,
                offline,
            });
        }
        networks
    }

    fn network_for(
        &self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        device: IVec3,
    ) -> Option<Network> {
        self.discover(world, machines)
            .into_iter()
            .find(|n| {
                n.controller == Some(device)
                    || n.active.contains(&device)
                    || n.offline.contains(&device)
            })
    }

    /// A rede deste dispositivo está ligada (último tick)? Dispositivo
    /// offline por limite ou rede em conflito conta como desligado.
    pub fn is_powered(&self, world: &World, machines: &HashMap<IVec3, MachineState>, device: IVec3) -> bool {
        let Some(network) = self.network_for(world, machines, device) else {
            return false;
        };
        if network.conflict || network.offline.contains(&device) {
            return false;
        }
        network
            .controller
            .and_then(|c| self.statuses.get(&c))
            .map(|s| s.powered)
            .unwrap_or(false)
    }

    /// Status para mostrar ao clicar num dispositivo/controlador.
    pub fn status_for(
        &self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        device: IVec3,
    ) -> Option<NetworkStatus> {
        let network = self.network_for(world, machines, device)?;
        let controller = network.controller?;
        let mut status = self.statuses.get(&controller).cloned().unwrap_or_default();
        status.controller = controller;
        status.conflict = network.conflict;
        status.active_devices = network.active.clone();
        status.offline_devices = network.offline.clone();
        let (stored, capacity, types) = self.totals(&network);
        status.stored_items = stored;
        status.capacity = capacity;
        status.types = types;
        Some(status)
    }

    fn active_drives<'a>(&'a self, network: &Network) -> Vec<&'a DriveState> {
        network
            .active
            .iter()
            .filter_map(|pos| self.drives.get(pos))
            .collect()
    }

    fn totals(&self, network: &Network) -> (u32, u32, usize) {
        let mut stored = 0;
        let mut capacity = 0;
        let mut types = HashSet::new();
        for drive in self.active_drives(network) {
            stored += drive.stored_items();
            capacity += drive.capacity();
            for cell in &drive.cells {
                types.extend(cell.contents.keys().copied());
            }
        }
        (stored, capacity, types.len())
    }

    /// Quantidade deste item na rede do dispositivo (0 sem rede).
    pub fn count_in_network(
        &self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        device: IVec3,
        item: ItemId,
    ) -> u32 {
        let Some(network) = self.network_for(world, machines, device) else {
            return 0;
        };
        self.count_in(&network, item)
    }

    fn count_in(&self, network: &Network, item: ItemId) -> u32 {
        self.active_drives(network)
            .iter()
            .flat_map(|d| d.cells.iter())
            .map(|c| c.count(item))
            .sum()
    }

    fn room_in(&self, network: &Network, item: ItemId) -> u32 {
        self.active_drives(network)
            .iter()
            .flat_map(|d| d.cells.iter())
            .map(|c| c.room_for(item))
            .sum()
    }

    /// Insere na rede (célula que já tem o item primeiro, para não
    /// gastar tipo à toa). Devolve quanto sobrou. Não checa energia:
    /// quem chama (terminal/interface/CPU) já validou a rede ligada.
    fn insert_into(&mut self, network: &Network, item: ItemId, mut count: u32) -> u32 {
        let drive_positions: Vec<IVec3> = network
            .active
            .iter()
            .copied()
            .filter(|pos| self.drives.contains_key(pos))
            .collect();
        // Duas passadas: primeiro células que já têm o item.
        for pass in 0..2 {
            for pos in &drive_positions {
                if count == 0 {
                    return 0;
                }
                if let Some(drive) = self.drives.get_mut(pos) {
                    for cell in drive.cells.iter_mut() {
                        let has = cell.count(item) > 0;
                        if (pass == 0) == has {
                            count = cell.insert(item, count);
                            if count == 0 {
                                return 0;
                            }
                        }
                    }
                }
            }
        }
        count
    }

    /// Retira da rede; devolve quanto saiu.
    fn extract_from(&mut self, network: &Network, item: ItemId, mut count: u32) -> u32 {
        let wanted = count;
        for pos in &network.active {
            if count == 0 {
                break;
            }
            if let Some(drive) = self.drives.get_mut(pos) {
                for cell in drive.cells.iter_mut() {
                    count -= cell.extract(item, count);
                    if count == 0 {
                        break;
                    }
                }
            }
        }
        wanted - count
    }

    /// Deposita uma pilha pelo terminal. Devolve o que sobrou (None =
    /// entrou tudo). Recusa pilha com metadado e rede desligada,
    /// devolvendo a pilha inteira.
    pub fn deposit(
        &mut self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        terminal: IVec3,
        stack: ItemStack,
    ) -> Option<ItemStack> {
        #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
        if b3a_refuse(world,stack.item,B3aRoute::Deposit){return Some(stack)}
        if !is_storable(&stack) || !self.is_powered(world, machines, terminal) {
            return Some(stack);
        }
        let network = self.network_for(world, machines, terminal)?;
        let leftover = self.insert_into(&network, stack.item, stack.count as u32);
        (leftover > 0).then_some(ItemStack { count: leftover as u8, ..stack })
    }

    /// Retira até `max` (teto de uma pilha) pelo terminal.
    pub fn withdraw(
        &mut self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        terminal: IVec3,
        item: ItemId,
        max: u8,
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        if !self.is_powered(world, machines, terminal) {
            return None;
        }
        let network = self.network_for(world, machines, terminal)?;
        let want = (max as u32).min(registry.max_stack(item) as u32);
        let taken = self.extract_from(&network, item, want);
        (taken > 0).then(|| ItemStack::new(registry, item, taken as u8))
    }

    /// Lista do terminal com busca por texto simples (substring do
    /// nome, sem diferenciar maiúscula). Inclui saída de padrão com
    /// estoque zero, marcada craftable, para pedir autocrafting.
    pub fn entries(
        &self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        terminal: IVec3,
        query: &str,
        registry: &ItemRegistry,
    ) -> Vec<StorageEntry> {
        let Some(network) = self.network_for(world, machines, terminal) else {
            return Vec::new();
        };
        let mut counts: BTreeMap<ItemId, u32> = BTreeMap::new();
        for drive in self.active_drives(&network) {
            for cell in &drive.cells {
                for (item, count) in &cell.contents {
                    *counts.entry(*item).or_insert(0) += count;
                }
            }
        }
        let mut craftable: HashSet<ItemId> = HashSet::new();
        for pos in &network.active {
            if let Some(cpu) = self.cpus.get(pos) {
                craftable.extend(cpu.patterns.iter().map(|p| p.output));
            }
        }
        for item in &craftable {
            counts.entry(*item).or_insert(0);
        }
        let query = query.trim().to_ascii_lowercase();
        let mut entries: Vec<StorageEntry> = counts
            .into_iter()
            .filter(|(item, _)| {
                query.is_empty()
                    || registry
                        .get(*item)
                        .map(|d| d.name.to_ascii_lowercase().contains(&query))
                        .unwrap_or(false)
            })
            .map(|(item, count)| StorageEntry {
                item,
                count,
                craftable: craftable.contains(&item),
            })
            .collect();
        entries.sort_by(|a, b| {
            b.count.cmp(&a.count).then_with(|| {
                let name = |e: &StorageEntry| registry.get(e.item).map(|d| d.name).unwrap_or("");
                name(a).cmp(name(b))
            })
        });
        entries
    }

    /// Pede autocrafting de `batches` lotes deste item. Os padrões
    /// valem para a rede inteira (qualquer CPU ativa); quem executa é
    /// a primeira CPU ativa livre — um trabalho por CPU. Devolve os
    /// faltantes crus do plano recursivo (pode ser vazio); ciclo ou
    /// profundidade estourada recusam sem consumir nada.
    pub fn request_craft(
        &mut self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        device: IVec3,
        output: ItemId,
        batches: u32,
    ) -> Result<Vec<(ItemId, u32)>, CraftRequestError> {
        let network = self
            .network_for(world, machines, device)
            .ok_or(CraftRequestError::NoController)?;
        if network.controller.is_none() {
            return Err(CraftRequestError::NoController);
        }
        if !self.is_powered(world, machines, device) {
            return Err(CraftRequestError::Unpowered);
        }
        #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
        if b3a_refuse(world,output,B3aRoute::Request){return Err(CraftRequestError::OwnedEggAggregate)}
        let cpu_positions: Vec<IVec3> = network
            .active
            .iter()
            .copied()
            .filter(|pos| self.cpus.contains_key(pos))
            .collect();
        if cpu_positions.is_empty() {
            return Err(CraftRequestError::NoCpu);
        }
        // Padrões da rede inteira, primeiro de cada saída.
        let mut patterns: Vec<Pattern> = Vec::new();
        for pos in &cpu_positions {
            if let Some(cpu) = self.cpus.get(pos) {
                for pattern in &cpu.patterns {
                    if !patterns.iter().any(|p| p.output == pattern.output) {
                        patterns.push(pattern.clone());
                    }
                }
            }
        }
        let Some(final_pattern) = patterns.iter().find(|p| p.output == output).cloned() else {
            return Err(CraftRequestError::NoPattern);
        };
        let Some(free_cpu) = cpu_positions
            .iter()
            .copied()
            .find(|pos| self.cpus.get(pos).map(|c| c.job.is_none()).unwrap_or(false))
        else {
            return Err(CraftRequestError::Busy);
        };
        let plan = plan_craft(output, batches, &patterns, |item| {
            self.count_in(&network, item)
        })
        .map_err(|e| match e {
            CraftPlanError::NoPattern => CraftRequestError::NoPattern,
            CraftPlanError::Cycle(_) => CraftRequestError::Cycle,
            CraftPlanError::TooDeep => CraftRequestError::TooDeep,
            CraftPlanError::TooComplex => CraftRequestError::TooComplex,
        })?;
        #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
        {
            let cow=crate::spawn_egg::COW;
            if (final_pattern.inputs.iter().any(|(i,_)|*i==cow)
                ||plan.missing.iter().any(|(i,_)|*i==cow)
                ||plan.steps.iter().any(|s|s.output==cow||s.inputs.iter().any(|(i,_)|*i==cow)))
                &&b3a_refuse(world,cow,B3aRoute::Request){return Err(CraftRequestError::OwnedEggAggregate)}
        }
        let missing = plan.missing.clone();
        let mut job = CraftJob {
            output: final_pattern.output,
            output_count: final_pattern.output_count,
            inputs: final_pattern.inputs,
            batches_left: 0,
            progress_ticks: 0,
            reserved: Vec::new(),
            output_buffer: None,
            missing: missing.clone(),
            steps: plan.steps,
        };
        job.sync_mirror();
        if let Some(cpu) = self.cpus.get_mut(&free_cpu) {
            cpu.job = Some(job);
        }
        Ok(missing)
    }

    /// Cancela o trabalho da CPU devolvendo reservado/saída para a rede;
    /// o que não couber volta como pilhas para o chamador dropar.
    pub fn cancel_job(
        &mut self,
        world: &World,
        machines: &HashMap<IVec3, MachineState>,
        cpu_pos: IVec3,
        registry: &ItemRegistry,
    ) -> Vec<ItemStack> {
        let Some(mut cpu) = self.cpus.remove(&cpu_pos) else {
            return Vec::new();
        };
        let mut leftovers = Vec::new();
        if let Some(job) = cpu.job.take() {
            let returns = job.held_amounts();
            match self.network_for(world, machines, cpu_pos) {
                Some(network) => {
                    for (item, count) in returns {
                        let leftover = self.insert_into(&network, item, count);
                        if leftover > 0 {
                            leftovers.extend(stacks_of(&[(item, leftover)], registry));
                        }
                    }
                }
                None => leftovers.extend(stacks_of(&returns, registry)),
            }
        }
        self.cpus.insert(cpu_pos, cpu);
        leftovers
    }

    /// Um tick digital: descobre redes, drena o controlador, e nas
    /// redes ligadas roda interfaces e CPUs com orçamento. Chamado
    /// pelo `TechState` depois da rede de energia.
    pub fn tick(
        &mut self,
        world: &World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        machines: &mut HashMap<IVec3, MachineState>,
        registry: &ItemRegistry,
    ) -> DigitalReport {
        let mut report = DigitalReport::default();
        self.retain_valid(world);
        let networks = self.discover(world, machines);
        self.statuses.clear();
        let mut interface_budget = INTERFACE_GLOBAL_BUDGET;

        for network in &networks {
            let Some(controller) = network.controller else {
                continue;
            };
            let active_jobs = network
                .active
                .iter()
                .filter_map(|pos| self.cpus.get(pos))
                .filter(|cpu| cpu.job.as_ref().map(|j| j.is_active()).unwrap_or(false))
                .count() as u64;
            let cost = CONTROLLER_BASE_DRAIN
                + CONTROLLER_DEVICE_DRAIN * network.active.len() as u64
                + CONTROLLER_CRAFT_DRAIN * active_jobs;
            let powered = if network.conflict {
                false
            } else {
                match machines.get_mut(&controller) {
                    Some(machine) if !machine.fuse_burned && machine.energy >= cost => {
                        machine.energy -= cost;
                        machine.active = true;
                        true
                    }
                    _ => false,
                }
            };
            let (stored, capacity, types) = self.totals(network);
            self.statuses.insert(
                controller,
                NetworkStatus {
                    controller,
                    powered,
                    conflict: network.conflict,
                    active_devices: network.active.clone(),
                    offline_devices: network.offline.clone(),
                    energy_cost_per_tick: cost,
                    stored_items: stored,
                    capacity,
                    types,
                },
            );
            if !powered {
                continue;
            }
            report.networks_powered += 1;
            self.tick_interfaces(
                world,
                network,
                chests,
                furnaces,
                machines,
                registry,
                &mut interface_budget,
                &mut report,
            );
            #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
            self.tick_cpus(network, &mut report,world);
            #[cfg(not(all(test,feature="qa-normal-egg-digital-ingress")))]
            self.tick_cpus(network, &mut report);
        }
        report
    }

    fn tick_interfaces(
        &mut self,
        world: &World,
        network: &Network,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        machines: &mut HashMap<IVec3, MachineState>,
        registry: &ItemRegistry,
        global_budget: &mut u32,
        report: &mut DigitalReport,
    ) {
        let positions: Vec<IVec3> = network
            .active
            .iter()
            .copied()
            .filter(|pos| self.interfaces.contains_key(pos))
            .collect();
        for pos in positions {
            if *global_budget == 0 {
                break;
            }
            let Some(mut interface) = self.interfaces.remove(&pos) else {
                continue;
            };
            #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
            if interface.buffer.is_some_and(|s|b3a_refuse(world,s.item,B3aRoute::Buffer)){
                // Opaque old physical buffer: keep it in its original
                // owner, do not turn into counts or retry new ingress.
                self.interfaces.insert(pos,interface);continue;
            }
            if interface.cooldown > 0 {
                interface.cooldown -= 1;
                self.interfaces.insert(pos, interface);
                continue;
            }
            let mut budget = (INTERFACE_BUDGET as u32).min(*global_budget);
            let moved_before = budget;

            // Buffer em trânsito primeiro: tenta entregar e liberar.
            if let Some(buffer) = interface.buffer {
                #[cfg(feature="qa-item-components-live")]
                if !buffer.components.is_empty(){self.interfaces.insert(pos,interface);continue;}
                if buffer.hive_payload.is_some(){
                    // Colônia não vira contagem digital: se o retorno
                    // anterior ficou bloqueado, conserva a identidade no buffer.
                    for offset in FACE_OFFSETS {
                        let target=pos+offset;
                        if insert_into_endpoint(world,target,buffer,1,chests,furnaces,machines,registry)==1{
                            interface.buffer=None;break;
                        }
                    }
                }else{
                    let leftover = self.insert_into(network, buffer.item, buffer.count as u32);
                    interface.buffer = (leftover > 0)
                        .then_some(ItemStack { count: leftover as u8, ..buffer });
                }
            }

            if interface.buffer.is_none() && budget > 0 {
                match interface.mode {
                    InterfaceMode::Import => {
                        for offset in FACE_OFFSETS {
                            if budget == 0 {
                                break;
                            }
                            let source = pos + offset;
                            let Some((item, available)) =
                                peek_endpoint(source, interface.filter, chests, furnaces, machines)
                            else {
                                continue;
                            };
                            #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
                            if b3a_refuse(world,item,B3aRoute::Import){continue}
                            let room = self.room_in(network, item);
                            let amount = budget.min(room).min(available as u32).min(255) as u8;
                            if amount == 0 {
                                continue;
                            }
                            if let Some(stack) = extract_from_endpoint(
                                source,
                                Some(item),
                                interface.filter,
                                amount,
                                chests,
                                furnaces,
                                machines,
                            ) {
                                if !is_storable(&stack) {
                                    // Pilha com metadado (renomeada etc.):
                                    // devolve ao endpoint, nunca entra.
                                    let back = insert_into_endpoint(
                                        world, source, stack, stack.count, chests, furnaces,
                                        machines, registry,
                                    );
                                    if back < stack.count {
                                        interface.buffer = Some(ItemStack {
                                            count: stack.count - back,
                                            ..stack
                                        });
                                    }
                                    break;
                                }
                                let leftover =
                                    self.insert_into(network, stack.item, stack.count as u32);
                                if leftover > 0 {
                                    interface.buffer = Some(ItemStack {
                                        count: leftover as u8,
                                        ..stack
                                    });
                                }
                                budget -= (stack.count as u32).min(budget);
                            }
                        }
                    }
                    InterfaceMode::Export => {
                        if let Some(item) = interface.filter {
                            for offset in FACE_OFFSETS {
                                if budget == 0 {
                                    break;
                                }
                                let target = pos + offset;
                                let available = self.count_in(network, item);
                                let amount = budget.min(available).min(255) as u8;
                                if amount == 0 {
                                    break;
                                }
                                let taken = self.extract_from(network, item, amount as u32);
                                if taken == 0 {
                                    break;
                                }
                                let stack = ItemStack::new(registry, item, taken as u8);
                                let inserted = insert_into_endpoint(
                                    world, target, stack, amount, chests, furnaces, machines, registry,
                                );
                                if (inserted as u32) < taken {
                                    let back = taken - inserted as u32;
                                    let leftover = self.insert_into(network, item, back);
                                    #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
                                    b3a_observe_rollback(world,item,back,leftover);
                                    if leftover > 0 {
                                        interface.buffer = Some(ItemStack::new(
                                            registry,
                                            item,
                                            leftover as u8,
                                        ));
                                    }
                                }
                                // Orçamento só gasta o que entrou de
                                // verdade no endpoint.
                                budget -= (inserted as u32).min(budget);
                                // Endpoint cheio/recusando/ausente: tenta
                                // a próxima face (o que sobrou já voltou
                                // para a rede acima).
                            }
                        }
                    }
                    InterfaceMode::Off => {}
                }
            }

            let moved = moved_before - budget;
            if moved > 0 {
                *global_budget -= moved;
                report.items_moved += moved;
                interface.cooldown = INTERFACE_INTERVAL_TICKS;
            }
            self.interfaces.insert(pos, interface);
        }
    }

    fn tick_cpus(&mut self, network: &Network, report: &mut DigitalReport,
        #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))] world:&World) {
        let positions: Vec<IVec3> = network
            .active
            .iter()
            .copied()
            .filter(|pos| self.cpus.contains_key(pos))
            .collect();
        for pos in positions {
            let Some(mut cpu) = self.cpus.remove(&pos) else {
                continue;
            };
            #[cfg(all(test,feature="qa-normal-egg-digital-ingress"))]
            if cpu.job.as_ref().is_some_and(b3a_job_has_cow)&&b3a_refuse(world,crate::spawn_egg::COW,B3aRoute::Job){
                // Old reservations/buffer remain byte-for-byte; existing
                // explicit cancel/remove/withdraw recovery is untouched.
                self.cpus.insert(pos,cpu);continue;
            }
            if let Some(job) = cpu.job.as_mut() {
                // Trabalho de save antigo sem etapas vira etapa única.
                if job.steps.is_empty() && (job.batches_left > 0 || job.output_buffer.is_some()) {
                    job.steps.push(CraftStep {
                        output: job.output,
                        output_count: job.output_count,
                        inputs: job.inputs.clone(),
                        batches_left: job.batches_left,
                        progress_ticks: job.progress_ticks,
                        reserved: job.reserved.clone(),
                        output_buffer: job.output_buffer,
                    });
                }
                if let Some(step) = job.steps.first_mut() {
                    if let Some((item, count)) = step.output_buffer {
                        // Saída pronta esperando espaço: tenta entregar
                        // antes de começar o próximo lote.
                        let leftover = self.insert_into(network, item, count);
                        step.output_buffer = (leftover > 0).then_some((item, leftover));
                    } else if step.reserved.is_empty() {
                        // Começar lote: só reserva com tudo presente
                        // (sem consumir pela metade). Espaço da saída
                        // conta o que a reserva libera; se mesmo assim
                        // encher no meio, a saída espera no buffer.
                        let ready = step
                            .inputs
                            .iter()
                            .all(|(item, need)| self.count_in(network, *item) >= *need);
                        let input_total: u32 = step.inputs.iter().map(|(_, n)| *n).sum();
                        let room = self.room_in(network, step.output);
                        let fits = room >= step.output_count as u32
                            || room + input_total >= step.output_count as u32;
                        if ready && fits && step.batches_left > 0 {
                            let mut reserved = Vec::new();
                            for (item, need) in &step.inputs.clone() {
                                let taken = self.extract_from(network, *item, *need);
                                debug_assert_eq!(taken, *need);
                                reserved.push((*item, taken));
                            }
                            step.reserved = reserved;
                            step.progress_ticks = 0;
                        }
                    } else {
                        step.progress_ticks += 1;
                        if step.progress_ticks >= CRAFT_TICKS_PER_BATCH {
                            step.progress_ticks = 0;
                            step.reserved.clear();
                            step.batches_left = step.batches_left.saturating_sub(1);
                            report.crafted_batches += 1;
                            let leftover = self.insert_into(
                                network,
                                step.output,
                                step.output_count as u32,
                            );
                            if leftover > 0 {
                                step.output_buffer = Some((step.output, leftover));
                            }
                        }
                    }
                }
                // Etapa terminada (sem lote e sem saída pendente) sai;
                // a próxima começa no tick seguinte.
                if job
                    .steps
                    .first()
                    .map(|s| s.batches_left == 0 && s.output_buffer.is_none() && s.reserved.is_empty())
                    .unwrap_or(false)
                {
                    job.steps.remove(0);
                }
                if job.steps.is_empty() {
                    cpu.job = None;
                } else {
                    job.missing = job.compute_missing(|item| self.count_in(network, item));
                    job.sync_mirror();
                }
            }
            self.cpus.insert(pos, cpu);
        }
    }
}

/// Pilhas (≤ limite do item) a partir de quantidades agregadas.
pub fn stacks_of(amounts: &[(ItemId, u32)], registry: &ItemRegistry) -> Vec<ItemStack> {
    let mut out = Vec::new();
    for (item, mut count) in amounts.iter().copied() {
        while count > 0 {
            let n = count.min(registry.max_stack(item) as u32) as u8;
            out.push(ItemStack::new(registry, item, n));
            count -= n as u32;
        }
    }
    out
}
