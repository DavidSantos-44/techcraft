//! Fundação da tech unificada: uma energia, um conduíte, máquinas base.
//!
//! Modelo clássico tech (GTCEu/Mekanism/AE2 etc.) unificado num sistema
//! só, como o David pediu: em vez de FE + EU + stress + pressão, uma
//! energia com **voltagem e amperagem**; em vez de cinco tubos, **um
//! conduíte empilhável** que carrega item, fluido e energia por canais
//! configuráveis por face; máquinas orientadas a dados (triturador,
//! fornalha elétrica, compressor) alimentadas por gerador a carvão e
//! bateria, ligadas por cabo com perda e capacidade por tier.
//!
//! Regras de energia (documentadas, seguras nesta etapa):
//! - Tiers de voltagem: baixa 32 V, média 128 V, alta 512 V.
//! - Fonte emite ampères na voltagem do tier dela; cada bloco de cabo/
//!   conduíte no caminho derruba alguns volts (perda) e tem teto de
//!   ampères. Energia entregue por tick = (voltagem − perda) × ampères;
//!   a fonte gasta voltagem × ampères (a perda vira calor, some).
//! - Máquina de tier baixo ligada em voltagem alta **não explode**: o
//!   fusível queima, ela recusa energia e para até trocar o fusível
//!   (botão direito com fio de cobre na mão). Voltagem abaixo do tier
//!   da máquina simplesmente não a alimenta (sem dano).
//! - Cabo/conduíte de tier baixo em voltagem alta não conduz (o caminho
//!   é bloqueado, sem dano nesta etapa).
//!
//! Leveza: a rede é calculada de forma localizada — BFS a partir de
//! cada fonte só pelos cabos/conduítes conectados, com orçamento de
//! nós por tick e cursor rotativo para rede grande não travar o frame
//! nem deixar o fim da fila sem energia para sempre. Nada aqui varre
//! o mundo todo: só posições com máquina/conduíte/cabo conectados.
//! Lógica pura (sem janela/GPU): a casca chama `TechState::tick` com
//! o mundo, baús e fornalhas da dimensão ativa.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::block::{
    cable_tier, conduit_tier, fluid_block, fluid_info, is_machine, BlockId, FluidKind, AIR,
    BATTERY, COMPRESSOR, CRUSHER, ELECTRIC_FURNACE, GENERATOR, STORAGE_CONTROLLER,
};
use crate::digital::DigitalState;
use crate::kinetic::{KineticState, KineticTickReport, DEFAULT_KINETIC_BUDGET};
use crate::furnace::{fuel_burn_secs, is_fuel, smelt_recipe, FurnaceState};
use crate::item::{
    add_to_slots, ItemId, ItemRegistry, ItemStack, ITEM_BASIC_CIRCUIT, ITEM_BATTERY,
    ITEM_BATTERY_MV, ITEM_CABLE_HV, ITEM_CABLE_LV, ITEM_CABLE_MV, ITEM_COMPRESSOR,
    ITEM_COMPRESSOR_MV, ITEM_CONDUIT_ADVANCED, ITEM_CONDUIT_BASIC, ITEM_CONDUIT_ELITE,
    ITEM_COPPER_DUST, ITEM_COPPER_INGOT, ITEM_COPPER_PLATE, ITEM_COPPER_WIRE, ITEM_CRUSHER,
    ITEM_CRUSHER_MV, ITEM_ELECTRIC_FURNACE, ITEM_ELECTRIC_FURNACE_MV, ITEM_GENERATOR,
    ITEM_GENERATOR_MV, ITEM_GOLD_DUST, ITEM_STORAGE_CONTROLLER, ITEM_STORAGE_CONTROLLER_MV, ITEM_GOLD_INGOT, ITEM_GOLD_PLATE, ITEM_IRON_DUST,
    ITEM_IRON_INGOT, ITEM_IRON_PLATE, ITEM_RAW_COPPER, ITEM_RAW_GOLD, ITEM_RAW_IRON,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::world::World;

/// Duração de um tick de tech (20 por segundo, modelo clássico).
pub const TECH_TICK_SECS: f32 = 0.05;
/// Orçamento padrão de nós (cabo/conduíte/máquina) visitados por tick.
pub const DEFAULT_NODE_BUDGET: usize = 1024;

/// Tier de voltagem da energia única.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoltageTier {
    #[default]
    Low = 0,
    Medium = 1,
    High = 2,
}

impl VoltageTier {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => VoltageTier::Medium,
            2 => VoltageTier::High,
            _ => VoltageTier::Low,
        }
    }
    pub fn volts(self) -> u64 {
        match self {
            VoltageTier::Low => 32,
            VoltageTier::Medium => 128,
            VoltageTier::High => 512,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            VoltageTier::Low => "baixa voltagem",
            VoltageTier::Medium => "media voltagem",
            VoltageTier::High => "alta voltagem",
        }
    }
}

/// Definição de um condutor (cabo ou conduíte) por tier: teto de
/// ampères e perda de voltagem por bloco atravessado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConductorDef {
    pub tier: VoltageTier,
    pub max_amps: u64,
    pub loss_volts_per_block: u64,
}

/// Cabo de energia por tier (0 baixa, 1 média, 2 alta).
pub fn cable_def(tier: u8) -> ConductorDef {
    match tier {
        1 => ConductorDef { tier: VoltageTier::Medium, max_amps: 8, loss_volts_per_block: 2 },
        2 => ConductorDef { tier: VoltageTier::High, max_amps: 16, loss_volts_per_block: 4 },
        _ => ConductorDef { tier: VoltageTier::Low, max_amps: 4, loss_volts_per_block: 1 },
    }
}

/// Conduíte único por tier: mesma voltagem do cabo do tier, um pouco
/// mais de perda (ele carrega item+fluido junto no mesmo bloco).
pub fn conduit_def(tier: u8) -> ConductorDef {
    let mut def = cable_def(tier);
    def.loss_volts_per_block += 1;
    def
}

/// Velocidades do conduíte por tier: itens por operação, intervalo
/// entre operações de item (ticks) e fluido por tick (mB).
pub fn conduit_rates(tier: u8) -> (u8, u32, u32) {
    match tier {
        1 => (16, 5, 400),
        2 => (64, 2, 1000),
        _ => (4, 10, 100),
    }
}

/// Capacidade de fluido de um conduíte (mB; 1000 = um balde/fonte).
pub const CONDUIT_FLUID_CAPACITY: u32 = 4000;

// ---- máquinas ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MachineKind {
    Generator,
    Battery,
    Crusher,
    ElectricFurnace,
    Compressor,
    /// Controlador do armazenamento digital: não processa item, guarda
    /// energia e alimenta a rede digital (ver `digital.rs`).
    StorageController,
}

impl MachineKind {
    pub fn from_block(id: BlockId) -> Option<Self> {
        match id {
            GENERATOR => Some(MachineKind::Generator),
            BATTERY => Some(MachineKind::Battery),
            CRUSHER => Some(MachineKind::Crusher),
            ELECTRIC_FURNACE => Some(MachineKind::ElectricFurnace),
            COMPRESSOR => Some(MachineKind::Compressor),
            STORAGE_CONTROLLER => Some(MachineKind::StorageController),
            _ => None,
        }
    }
    pub fn block(self) -> BlockId {
        match self {
            MachineKind::Generator => GENERATOR,
            MachineKind::Battery => BATTERY,
            MachineKind::Crusher => CRUSHER,
            MachineKind::ElectricFurnace => ELECTRIC_FURNACE,
            MachineKind::Compressor => COMPRESSOR,
            MachineKind::StorageController => STORAGE_CONTROLLER,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            MachineKind::Generator => "gerador a carvao",
            MachineKind::Battery => "bateria",
            MachineKind::Crusher => "triturador eletrico",
            MachineKind::ElectricFurnace => "fornalha eletrica",
            MachineKind::Compressor => "compressor",
            MachineKind::StorageController => "controlador de armazenamento",
        }
    }
    /// Item que dropa ao quebrar, conforme o tier do estado.
    pub fn item(self, tier: VoltageTier) -> ItemId {
        match (self, tier) {
            (MachineKind::Generator, VoltageTier::Low) => ITEM_GENERATOR,
            (MachineKind::Generator, _) => ITEM_GENERATOR_MV,
            (MachineKind::Battery, VoltageTier::Low) => ITEM_BATTERY,
            (MachineKind::Battery, _) => ITEM_BATTERY_MV,
            (MachineKind::Crusher, VoltageTier::Low) => ITEM_CRUSHER,
            (MachineKind::Crusher, _) => ITEM_CRUSHER_MV,
            (MachineKind::ElectricFurnace, VoltageTier::Low) => ITEM_ELECTRIC_FURNACE,
            (MachineKind::ElectricFurnace, _) => ITEM_ELECTRIC_FURNACE_MV,
            (MachineKind::Compressor, VoltageTier::Low) => ITEM_COMPRESSOR,
            (MachineKind::Compressor, _) => ITEM_COMPRESSOR_MV,
            (MachineKind::StorageController, VoltageTier::Low) => ITEM_STORAGE_CONTROLLER,
            (MachineKind::StorageController, _) => ITEM_STORAGE_CONTROLLER_MV,
        }
    }
    pub fn is_processor(self) -> bool {
        matches!(
            self,
            MachineKind::Crusher | MachineKind::ElectricFurnace | MachineKind::Compressor
        )
    }
}

/// Tier com que uma máquina nasce ao ser colocada com este item
/// (item comum = baixa; variante MV = média).
pub fn placed_tier_for_item(item: ItemId) -> VoltageTier {
    match item {
        ITEM_GENERATOR_MV | ITEM_BATTERY_MV | ITEM_CRUSHER_MV | ITEM_ELECTRIC_FURNACE_MV
        | ITEM_COMPRESSOR_MV | ITEM_STORAGE_CONTROLLER_MV => VoltageTier::Medium,
        _ => VoltageTier::Low,
    }
}

/// Item do cabo/conduíte por tier (para drop/receita).
pub fn cable_item(tier: u8) -> ItemId {
    match tier {
        1 => ITEM_CABLE_MV,
        2 => ITEM_CABLE_HV,
        _ => ITEM_CABLE_LV,
    }
}
pub fn conduit_item(tier: u8) -> ItemId {
    match tier {
        1 => ITEM_CONDUIT_ADVANCED,
        2 => ITEM_CONDUIT_ELITE,
        _ => ITEM_CONDUIT_BASIC,
    }
}

/// Receita de máquina orientada a dados.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MachineRecipe {
    pub output: ItemId,
    pub output_count: u8,
    /// Duração base em ticks no tier baixo (média faz em metade).
    pub duration_ticks: u32,
}

/// Receita da máquina para esta entrada, se houver.
///
/// Triturador: minério bruto vira 2 pós (dobrar o minério é o coração
/// da progressão tech clássica); pó funde na fornalha elétrica.
/// Compressor: barra vira placa. Fornalha elétrica: pó vira barra e
/// reaproveita as receitas da fornalha comum, mais rápida.
pub fn machine_recipe(kind: MachineKind, input: ItemId) -> Option<MachineRecipe> {
    let recipe = |output, output_count, duration_ticks| {
        Some(MachineRecipe { output, output_count, duration_ticks })
    };
    match kind {
        MachineKind::Crusher => match input {
            ITEM_RAW_IRON => recipe(ITEM_IRON_DUST, 2, 100),
            ITEM_RAW_COPPER => recipe(ITEM_COPPER_DUST, 2, 100),
            ITEM_RAW_GOLD => recipe(ITEM_GOLD_DUST, 2, 100),
            _ => None,
        },
        MachineKind::Compressor => match input {
            ITEM_IRON_INGOT => recipe(ITEM_IRON_PLATE, 1, 100),
            ITEM_COPPER_INGOT => recipe(ITEM_COPPER_PLATE, 1, 100),
            ITEM_GOLD_INGOT => recipe(ITEM_GOLD_PLATE, 1, 100),
            _ => None,
        },
        MachineKind::ElectricFurnace => match input {
            ITEM_IRON_DUST => recipe(ITEM_IRON_INGOT, 1, 100),
            ITEM_COPPER_DUST => recipe(ITEM_COPPER_INGOT, 1, 100),
            ITEM_GOLD_DUST => recipe(ITEM_GOLD_INGOT, 1, 100),
            _ => smelt_recipe(input).map(|r| MachineRecipe {
                output: r.output,
                output_count: 1,
                duration_ticks: 100, // metade dos 10 s da fornalha comum
            }),
        },
        MachineKind::Generator | MachineKind::Battery | MachineKind::StorageController => None,
    }
}

/// A máquina aceita este item no slot de entrada?
pub fn machine_accepts_input(kind: MachineKind, item: ItemId) -> bool {
    machine_recipe(kind, item).is_some()
}

/// Estado de uma máquina colocada no mundo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MachineState {
    pub kind: MachineKind,
    pub tier: VoltageTier,
    pub input: Option<ItemStack>,
    /// Combustível (só o gerador usa; nas outras fica vazio).
    pub fuel: Option<ItemStack>,
    pub output: Option<ItemStack>,
    /// Energia guardada no buffer interno (unidades = V·A·tick).
    pub energy: u64,
    /// Progresso da receita atual, em ticks.
    pub progress_ticks: u32,
    /// Ticks de queima restantes do combustível atual (gerador).
    pub burn_remaining_ticks: u32,
    pub burn_total_ticks: u32,
    /// Fusível queimado por sobrevoltagem: recusa energia até trocar
    /// (botão direito com fio de cobre). Não explode, nesta etapa.
    pub fuse_burned: bool,
    /// Trabalhando neste tick (para UI/luz futura).
    pub active: bool,
}

impl MachineState {
    pub fn new(kind: MachineKind, tier: VoltageTier) -> Self {
        Self {
            kind,
            tier,
            input: None,
            fuel: None,
            output: None,
            energy: 0,
            progress_ticks: 0,
            burn_remaining_ticks: 0,
            burn_total_ticks: 0,
            fuse_burned: false,
            active: false,
        }
    }

    /// Capacidade do buffer interno: bateria guarda muito; máquina de
    /// processo guarda ~2 receitas; gerador guarda um fôlego curto.
    pub fn energy_capacity(&self) -> u64 {
        let volts = self.tier.volts();
        match self.kind {
            MachineKind::Battery => volts * 20 * 400, // 400 s a 1 A do tier
            MachineKind::Generator => volts * 20 * 10,
            // Controlador guarda 30 s a 1 A: o dreno digital é de
            // poucos por tick, então ele não oscila a cada nuvem.
            MachineKind::StorageController => volts * 20 * 30,
            _ => volts * 200, // 2 receitas de 100 ticks a 1 A
        }
    }

    /// Consumo por tick trabalhando: 1 A na voltagem do tier.
    pub fn consumption_per_tick(&self) -> u64 {
        if self.kind.is_processor() {
            self.tier.volts()
        } else {
            0
        }
    }

    /// Duração da receita neste tier (média/alta fazem mais rápido,
    /// gastando proporcionalmente mais energia por tick).
    pub fn recipe_duration(&self, recipe: &MachineRecipe) -> u32 {
        match self.tier {
            VoltageTier::Low => recipe.duration_ticks,
            VoltageTier::Medium => (recipe.duration_ticks / 2).max(1),
            VoltageTier::High => (recipe.duration_ticks / 4).max(1),
        }
    }

    pub fn energy_fraction(&self) -> f32 {
        let cap = self.energy_capacity();
        if cap == 0 {
            0.0
        } else {
            (self.energy as f32 / cap as f32).clamp(0.0, 1.0)
        }
    }

    pub fn progress_fraction(&self) -> f32 {
        match self.input.and_then(|s| machine_recipe(self.kind, s.item)) {
            Some(recipe) => {
                (self.progress_ticks as f32 / self.recipe_duration(&recipe) as f32)
                    .clamp(0.0, 1.0)
            }
            None => 0.0,
        }
    }

    pub fn burn_fraction(&self) -> f32 {
        if self.burn_total_ticks == 0 {
            0.0
        } else {
            (self.burn_remaining_ticks as f32 / self.burn_total_ticks as f32).clamp(0.0, 1.0)
        }
    }

    fn can_process(&self, registry: &ItemRegistry) -> Option<MachineRecipe> {
        if !self.kind.is_processor() || self.fuse_burned {
            return None;
        }
        let input = self.input?;
        let recipe = machine_recipe(self.kind, input.item)?;
        match self.output {
            None => Some(recipe),
            Some(out) => {
                if out.item == recipe.output
                    && out.count + recipe.output_count <= registry.max_stack(out.item)
                {
                    Some(recipe)
                } else {
                    None
                }
            }
        }
    }

    /// Um tick da máquina em si (gerar/processar com o buffer interno).
    /// A energia que entra/sai pela rede é `TechState::tick`.
    pub fn tick_internal(&mut self, registry: &ItemRegistry) {
        self.active = false;
        match self.kind {
            MachineKind::Generator => {
                if self.fuse_burned {
                    return;
                }
                // Só queima se há espaço no buffer: combustível não é
                // desperdiçado com a rede cheia/desconectada.
                if self.energy >= self.energy_capacity() {
                    return;
                }
                if self.burn_remaining_ticks == 0 {
                    match self.fuel {
                        Some(fuel) if is_fuel(fuel.item) => {
                            let ticks = (fuel_burn_secs(fuel.item) / TECH_TICK_SECS) as u32;
                            self.burn_total_ticks = ticks.max(1);
                            self.burn_remaining_ticks = self.burn_total_ticks;
                            self.fuel = if fuel.count > 1 {
                                Some(ItemStack { count: fuel.count - 1, ..fuel })
                            } else {
                                None
                            };
                        }
                        _ => return,
                    }
                }
                self.burn_remaining_ticks -= 1;
                // Gera 1 A na voltagem do tier, por tick.
                self.energy = (self.energy + self.tier.volts())
                    .min(self.energy_capacity());
                self.active = true;
            }
            MachineKind::Battery | MachineKind::StorageController => {}
            _ => {
                let Some(recipe) = self.can_process(registry) else {
                    // Sem receita/saída cheia: progresso regride devagar.
                    self.progress_ticks = self.progress_ticks.saturating_sub(1);
                    return;
                };
                let cost = self.consumption_per_tick();
                if self.energy < cost {
                    return; // sem energia: espera, sem perder progresso
                }
                self.energy -= cost;
                self.progress_ticks += 1;
                self.active = true;
                if self.progress_ticks >= self.recipe_duration(&recipe) {
                    self.progress_ticks = 0;
                    if let Some(input) = self.input.as_mut() {
                        input.count -= 1;
                        if input.count == 0 {
                            self.input = None;
                        }
                    }
                    match self.output.as_mut() {
                        Some(out) => out.count += recipe.output_count,
                        None => {
                            self.output = Some(ItemStack::new(
                                registry,
                                recipe.output,
                                recipe.output_count,
                            ))
                        }
                    }
                }
            }
        }
    }

    /// Tudo que está dentro (quebrar dropa o conteúdo).
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for slot in [&mut self.input, &mut self.fuel, &mut self.output] {
            if let Some(stack) = slot.take() {
                out.push(stack);
            }
        }
        out
    }

    /// Troca o fusível queimado. True se havia fusível para trocar.
    pub fn repair_fuse(&mut self) -> bool {
        if self.fuse_burned {
            self.fuse_burned = false;
            true
        } else {
            false
        }
    }
}

// ---- conduíte único ----

/// Direções das 6 faces (índice estável para save/config).
pub const FACE_OFFSETS: [IVec3; 6] = [
    IVec3 { x: 1, y: 0, z: 0 },
    IVec3 { x: -1, y: 0, z: 0 },
    IVec3 { x: 0, y: 1, z: 0 },
    IVec3 { x: 0, y: -1, z: 0 },
    IVec3 { x: 0, y: 0, z: 1 },
    IVec3 { x: 0, y: 0, z: -1 },
];

/// Índice da face na direção `offset` (vizinho − conduíte).
pub fn face_index(offset: IVec3) -> Option<usize> {
    FACE_OFFSETS.iter().position(|&o| o == offset)
}

/// Modo de uma face do conduíte para item/fluido, do ponto de vista
/// do conduíte: `Extract` puxa do vizinho (e aceita o empurrão do
/// conduíte vizinho por esta face), `Insert` empurra para o vizinho,
/// `Auto` faz os dois (extrai de saída/baú, insere em entrada/baú) e
/// `Off` fecha a face. O canal de energia atravessa o conduíte
/// independente do modo das faces (quem manda é tier/capacidade).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FaceMode {
    #[default]
    Auto = 0,
    Extract = 1,
    Insert = 2,
    Off = 3,
}

impl FaceMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => FaceMode::Extract,
            2 => FaceMode::Insert,
            3 => FaceMode::Off,
            _ => FaceMode::Auto,
        }
    }
    pub fn next(self) -> Self {
        match self {
            FaceMode::Auto => FaceMode::Extract,
            FaceMode::Extract => FaceMode::Insert,
            FaceMode::Insert => FaceMode::Off,
            FaceMode::Off => FaceMode::Auto,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            FaceMode::Auto => "automatico",
            FaceMode::Extract => "extrair",
            FaceMode::Insert => "inserir",
            FaceMode::Off => "desligado",
        }
    }
    pub fn can_extract(self) -> bool {
        matches!(self, FaceMode::Auto | FaceMode::Extract)
    }
    pub fn can_insert(self) -> bool {
        matches!(self, FaceMode::Auto | FaceMode::Insert)
    }
}

/// Configuração de uma face: modo + filtro básico de item (None =
/// qualquer item). O filtro vale para extrair e inserir nesta face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaceConfig {
    pub mode: FaceMode,
    pub filter: Option<ItemId>,
}

impl FaceConfig {
    pub fn accepts(&self, item: ItemId) -> bool {
        self.filter.map(|f| f == item).unwrap_or(true)
    }
}

/// Estado de um conduíte: buffers internos dos três canais e a
/// configuração das 6 faces. O tier mora no bloco (variante).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConduitState {
    pub faces: [FaceConfig; 6],
    /// Buffer do canal de item (uma pilha).
    pub item_buffer: Option<ItemStack>,
    /// Buffer do canal de fluido: (tipo, mB).
    pub fluid_buffer: Option<(FluidKind, u32)>,
    /// Cooldown até a próxima operação de item, em ticks.
    pub item_cooldown: u32,
}

impl ConduitState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        self.item_buffer.take().into_iter().collect()
    }
}

// ---- sistema ----

/// Relatório de um tick de tech (para HUD/debug e testes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TechTickReport {
    /// Nós de rede visitados (cabo/conduíte/máquina) neste tick.
    pub nodes_visited: usize,
    /// Energia entregue às máquinas/baterias (já descontada a perda).
    pub energy_delivered: u64,
    /// Energia perdida em calor nos cabos/conduítes.
    pub energy_lost: u64,
    pub items_moved: u32,
    pub fluid_moved_mb: u32,
    /// Redes digitais ligadas neste tick e lotes autocraftados.
    pub digital_networks_powered: usize,
    pub crafted_batches: u32,
    /// Fusíveis queimados neste tick por sobrevoltagem.
    pub fuses_burned: u32,
    /// Cinética: nós/redes/sobrecarga/travamento do tick.
    pub kinetic: KineticTickReport,
    /// Orçamento de nós estourou: resto da rede espera o próximo tick.
    pub budget_exhausted: bool,
    /// Posições de bloco alteradas (fluido colocado/removido): remesh.
    pub changed_blocks: Vec<IVec3>,
    pub changed_inventories: Vec<IVec3>,
}

/// Estado tech de uma dimensão: máquinas e conduítes por posição.
/// Cabo não tem estado (tier mora na variante do bloco).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TechState {
    pub machines: HashMap<IVec3, MachineState>,
    pub conduits: HashMap<IVec3, ConduitState>,
    /// Armazenamento digital da dimensão (drives/interfaces/CPUs).
    pub digital: DigitalState,
    /// Cinética própria da dimensão (eixos/fontes/máquinas/correias).
    pub kinetic: KineticState,
    /// Acumulador para tickar a 20 TPS independente do FPS.
    accumulator: f32,
    /// Cursor rotativo de orçamento (não deixar o fim da fila faminto).
    cursor: usize,
    pub tick_count: u64,
}

impl TechState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Garante o estado da máquina neste bloco (cria no tier dado se
    /// ainda não existe; se já existe, mantém o que está lá).
    pub fn ensure_machine(
        &mut self,
        pos: IVec3,
        kind: MachineKind,
        tier: VoltageTier,
    ) -> &mut MachineState {
        self.machines
            .entry(pos)
            .or_insert_with(|| MachineState::new(kind, tier))
    }

    pub fn ensure_conduit(&mut self, pos: IVec3) -> &mut ConduitState {
        self.conduits.entry(pos).or_default()
    }

    /// Garante o estado de um nó cinético colocado.
    pub fn ensure_kinetic(&mut self, pos: IVec3) {
        self.kinetic.ensure_node(pos);
    }

    /// Garante o estado de um dispositivo digital colocado.
    pub fn ensure_digital_device(&mut self, pos: IVec3, block: BlockId) {
        self.digital.ensure_device(pos, block);
    }

    /// Remove o estado de um bloco quebrado, devolvendo o conteúdo
    /// para dropar (máquina: slots; conduíte: buffer de item).
    pub fn remove_block(&mut self, pos: IVec3) -> Vec<ItemStack> {
        self.remove_block_with_registry(pos, &ItemRegistry::new())
    }

    /// Igual a `remove_block`, incluindo o conteúdo digital (drive
    /// dropa itens + células; CPU dropa o reservado do trabalho).
    pub fn remove_block_with_registry(
        &mut self,
        pos: IVec3,
        registry: &ItemRegistry,
    ) -> Vec<ItemStack> {
        let mut out = Vec::new();
        if let Some(mut machine) = self.machines.remove(&pos) {
            out.extend(machine.take_contents());
        }
        if let Some(mut conduit) = self.conduits.remove(&pos) {
            out.extend(conduit.take_contents());
        }
        out.extend(self.digital.remove_block(pos, registry));
        out.extend(self.kinetic.remove_block(pos));
        out
    }

    /// Avança a tech por `dt` segundos em ticks de 1/20 s (no máximo
    /// 4 ticks por chamada: voltar de longe não simula uma eternidade
    /// num frame só — o resto do tempo é descartado, documentado).
    pub fn tick(
        &mut self,
        world: &mut World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        dt: f32,
        registry: &ItemRegistry,
    ) -> TechTickReport {
        self.tick_with_budget(world, chests, furnaces, dt, registry, DEFAULT_NODE_BUDGET)
    }

    /// No mundo QA só o funil físico está ligado. As outras rotas
    /// não podem transportar componentes de caixa até serem auditadas.
    pub(crate) fn tick_shulker_qa(
        &mut self,world:&mut World,chests:&mut HashMap<IVec3,ChestState>,
        boxes:&mut crate::shulker_box::ShulkerBoxes,dt:f32,items:&ItemRegistry,
        active:impl Fn(crate::chunk::ChunkPos)->bool,
    ) -> TechTickReport {
        let mut report=TechTickReport::default();
        if !dt.is_finite() || dt<=0. {return report;}
        self.accumulator+=dt.min(0.25);
        let mut ticks=0;
        while self.accumulator>=TECH_TICK_SECS && ticks<4 {
            self.accumulator-=TECH_TICK_SECS;
            ticks+=1;
            let moved=self.kinetic.tick_shulker_hoppers(world,chests,boxes,items,&active,&mut report.changed_inventories);
            report.items_moved+=moved;
            report.kinetic.items_moved+=moved;
        }
        if ticks==4 {self.accumulator=0.;}
        report
    }

    pub fn tick_with_budget(
        &mut self,
        world: &mut World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        dt: f32,
        registry: &ItemRegistry,
        node_budget: usize,
    ) -> TechTickReport {
        let mut report = TechTickReport::default();
        if dt <= 0.0 {
            return report;
        }
        self.accumulator += dt.min(0.25);
        let mut ticks = 0;
        while self.accumulator >= TECH_TICK_SECS && ticks < 4 {
            self.accumulator -= TECH_TICK_SECS;
            ticks += 1;
            self.tick_once(world, chests, furnaces, registry, node_budget, &mut report);
        }
        if ticks == 4 {
            self.accumulator = 0.0;
        }
        report
    }

    fn tick_once(
        &mut self,
        world: &mut World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        registry: &ItemRegistry,
        node_budget: usize,
        report: &mut TechTickReport,
    ) {
        self.tick_count += 1;
        // Limpa estado órfão barato: máquina/conduíte cujo bloco sumiu
        // (pistão, explosão futura) perde o estado sem dropar aqui —
        // quebrar pela mão já removeu e dropou antes.
        self.machines.retain(|pos, state| {
            MachineKind::from_block(world.get_block(*pos)) == Some(state.kind)
        });
        self.conduits
            .retain(|pos, _| conduit_tier(world.get_block(*pos)).is_some());

        // 1) Máquinas geram/processam com o buffer interno.
        for machine in self.machines.values_mut() {
            machine.tick_internal(registry);
        }
        // 2) Rede de energia: fontes empurram para máquinas/baterias
        //    (e para o controlador digital).
        self.energy_network(world, node_budget, report);
        // 3) Rede digital: controlador drena, interfaces e CPUs rodam
        //    com orçamento; sem energia pausa sem perder item.
        let mut digital = std::mem::take(&mut self.digital);
        let digital_report =
            digital.tick(world, chests, furnaces, &mut self.machines, registry);
        self.digital = digital;
        report.digital_networks_powered += digital_report.networks_powered;
        report.crafted_batches += digital_report.crafted_batches;
        report.items_moved += digital_report.items_moved;
        // 4) Conduítes movem item e fluido (energia já foi na rede).
        self.conduit_items(world, chests, furnaces, registry, node_budget, report);
        self.conduit_fluids(world, node_budget, report);
        // 5) Cinética: rede localizada própria; motor drena a
        //    bateria/gerador vizinho já carregado pela rede elétrica.
        let mut kinetic = std::mem::take(&mut self.kinetic);
        let kinetic_report = kinetic.tick(
            world,
            chests,
            furnaces,
            &mut self.machines,
            registry,
            DEFAULT_KINETIC_BUDGET,
        );
        self.kinetic = kinetic;
        report.items_moved += kinetic_report.items_moved;
        report.kinetic.nodes_visited += kinetic_report.nodes_visited;
        report.kinetic.networks += kinetic_report.networks;
        report.kinetic.overstressed_networks += kinetic_report.overstressed_networks;
        report.kinetic.jammed_networks += kinetic_report.jammed_networks;
        report.kinetic.items_moved += kinetic_report.items_moved;
        report.kinetic.crafted += kinetic_report.crafted;
        report.kinetic.budget_exhausted |= kinetic_report.budget_exhausted;
    }

    /// Rede de energia localizada: para cada fonte (gerador/bateria
    /// com carga), BFS pelos condutores conectados até as máquinas
    /// vizinhas, respeitando voltagem, capacidade e perda por bloco.
    fn energy_network(
        &mut self,
        world: &World,
        node_budget: usize,
        report: &mut TechTickReport,
    ) {
        // Fontes em ordem determinística, começando do cursor rotativo.
        let mut sources: Vec<IVec3> = self
            .machines
            .iter()
            .filter(|(_, m)| {
                matches!(m.kind, MachineKind::Generator | MachineKind::Battery)
                    && m.energy > 0
                    && !m.fuse_burned
            })
            .map(|(pos, _)| *pos)
            .collect();
        sources.sort_by_key(|p| (p.x, p.y, p.z));
        if sources.is_empty() {
            return;
        }
        let start = self.cursor % sources.len();
        sources.rotate_left(start);
        self.cursor = self.cursor.wrapping_add(1);

        // Ampères já usando cada condutor neste tick (capacidade).
        let mut conductor_load: HashMap<IVec3, u64> = HashMap::new();
        let mut budget = node_budget;

        for source_pos in sources {
            if budget == 0 {
                report.budget_exhausted = true;
                break;
            }
            let Some(source) = self.machines.get(&source_pos).copied() else {
                continue;
            };
            if source.energy == 0 {
                continue;
            }
            let volts = source.tier.volts();
            // Ampères que a fonte consegue empurrar neste tick.
            let source_max_amps = match source.kind {
                MachineKind::Generator => 1,
                MachineKind::Battery => 4,
                _ => 0,
            };
            let mut amps_left = source_max_amps.min(source.energy / volts);
            if amps_left == 0 {
                continue;
            }

            // BFS pelos condutores a partir dos vizinhos da fonte.
            // Cada nó guarda (perda acumulada em volts, caminho).
            struct Node {
                loss: u64,
                path: Vec<IVec3>,
            }
            let mut visited: HashMap<IVec3, Node> = HashMap::new();
            let mut queue: VecDeque<IVec3> = VecDeque::new();
            // Máquinas alcançadas: posição -> (perda, caminho de condutores).
            let mut sinks: Vec<(IVec3, u64, Vec<IVec3>)> = Vec::new();
            let mut seen_sink: HashSet<IVec3> = HashSet::new();

            let conductor_at = |pos: IVec3| -> Option<ConductorDef> {
                let id = world.get_block(pos);
                if let Some(tier) = cable_tier(id) {
                    Some(cable_def(tier))
                } else if let Some(tier) = conduit_tier(id) {
                    Some(conduit_def(tier))
                } else {
                    None
                }
            };

            // Vizinhos diretos: máquina encostada na fonte (perda 0) ou
            // primeiro condutor do caminho.
            for offset in FACE_OFFSETS {
                let pos = source_pos + offset;
                if let Some(def) = conductor_at(pos) {
                    if def.tier >= source.tier && !visited.contains_key(&pos) {
                        visited.insert(
                            pos,
                            Node { loss: def.loss_volts_per_block, path: vec![pos] },
                        );
                        queue.push_back(pos);
                    }
                } else if is_machine(world.get_block(pos))
                    && pos != source_pos
                    && seen_sink.insert(pos)
                {
                    sinks.push((pos, 0, Vec::new()));
                }
            }
            while let Some(pos) = queue.pop_front() {
                if budget == 0 {
                    report.budget_exhausted = true;
                    break;
                }
                budget -= 1;
                report.nodes_visited += 1;
                let (loss, path) = {
                    let node = &visited[&pos];
                    (node.loss, node.path.clone())
                };
                for offset in FACE_OFFSETS {
                    let next = pos + offset;
                    if next == source_pos {
                        continue;
                    }
                    if let Some(def) = conductor_at(next) {
                        if def.tier < source.tier || visited.contains_key(&next) {
                            continue; // condutor fraco não conduz voltagem alta
                        }
                        let mut next_path = path.clone();
                        next_path.push(next);
                        visited.insert(
                            next,
                            Node {
                                loss: loss + def.loss_volts_per_block,
                                path: next_path,
                            },
                        );
                        queue.push_back(next);
                    } else if is_machine(world.get_block(next)) && seen_sink.insert(next) {
                        sinks.push((next, loss, path.clone()));
                    }
                }
            }

            // Entrega: máquinas de processo primeiro, bateria depois;
            // mais perto (menor perda) primeiro. Determinístico.
            sinks.sort_by_key(|(pos, loss, _)| {
                let is_battery = self
                    .machines
                    .get(pos)
                    .map(|m| m.kind == MachineKind::Battery)
                    .unwrap_or(false);
                (is_battery, *loss, pos.x, pos.y, pos.z)
            });
            for (sink_pos, loss, path) in sinks {
                if amps_left == 0 {
                    break;
                }
                let Some(sink) = self.machines.get(&sink_pos).copied() else {
                    continue;
                };
                // Bateria não carrega bateria (evita loop infinito de
                // energia indo e voltando com perda).
                if source.kind == MachineKind::Battery
                    && sink.kind == MachineKind::Battery
                {
                    continue;
                }
                if sink.fuse_burned {
                    continue;
                }
                // Sobrevoltagem: fusível queima, sem explosão.
                if source.tier > sink.tier {
                    if let Some(machine) = self.machines.get_mut(&sink_pos) {
                        machine.fuse_burned = true;
                        machine.active = false;
                    }
                    report.fuses_burned += 1;
                    continue;
                }
                // Voltagem abaixo do tier não alimenta a máquina.
                if source.tier < sink.tier {
                    continue;
                }
                let delivered_volts = volts.saturating_sub(loss);
                if delivered_volts == 0 {
                    continue; // perda comeu tudo: cabo longo demais
                }
                let room = sink.energy_capacity().saturating_sub(sink.energy);
                if room == 0 {
                    continue;
                }
                // Ampères desejados: máquina de processo puxa 1 A;
                // bateria puxa até 4 A. Limitado pela fonte, pelo
                // espaço no buffer e pela capacidade de cada condutor
                // do caminho (já descontando o uso deste tick).
                let want_amps = match sink.kind {
                    MachineKind::Battery => 4,
                    // Controlador puxa até 2 A para encher o buffer.
                    MachineKind::StorageController => 2,
                    MachineKind::Generator => 0,
                    _ => 1,
                };
                let mut amps = want_amps.min(amps_left);
                amps = amps.min(room.div_ceil(delivered_volts));
                for conductor in &path {
                    let def = conductor_at(*conductor).expect("condutor do caminho");
                    let used = conductor_load.get(conductor).copied().unwrap_or(0);
                    amps = amps.min(def.max_amps.saturating_sub(used));
                }
                if amps == 0 {
                    continue;
                }
                let delivered = delivered_volts * amps;
                let spent = volts * amps;
                if let Some(src) = self.machines.get_mut(&source_pos) {
                    src.energy = src.energy.saturating_sub(spent);
                }
                if let Some(dst) = self.machines.get_mut(&sink_pos) {
                    dst.energy = (dst.energy + delivered).min(dst.energy_capacity());
                }
                for conductor in &path {
                    *conductor_load.entry(*conductor).or_insert(0) += amps;
                }
                amps_left -= amps;
                report.energy_delivered += delivered;
                report.energy_lost += spent - delivered;
                report.nodes_visited += 1;
            }
        }
    }

    /// Canal de item do conduíte: puxa de vizinho configurado para
    /// extrair (baú, saída de fornalha/máquina) e empurra para vizinho
    /// configurado para inserir (baú, entrada/combustível) ou para o
    /// conduíte vizinho. Sem duplicar nem perder: toda transferência
    /// só move o que coube do outro lado.
    fn conduit_items(
        &mut self,
        world: &World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        registry: &ItemRegistry,
        node_budget: usize,
        report: &mut TechTickReport,
    ) {
        let mut positions: Vec<IVec3> = self.conduits.keys().copied().collect();
        positions.sort_by_key(|p| (p.x, p.y, p.z));
        let mut budget = node_budget;
        for pos in positions {
            if budget == 0 {
                report.budget_exhausted = true;
                break;
            }
            budget -= 1;
            report.nodes_visited += 1;
            let tier = conduit_tier(world.get_block(pos)).unwrap_or(0);
            let (per_op, interval, _) = conduit_rates(tier);
            let Some(mut conduit) = self.conduits.get(&pos).copied() else {
                continue;
            };
            if conduit.item_cooldown > 0 {
                conduit.item_cooldown -= 1;
                self.conduits.insert(pos, conduit);
                continue;
            }
            let mut moved = 0u32;

            // Empurra o buffer para fora primeiro (libera para puxar).
            if let Some(buffer) = conduit.item_buffer {
                for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                    let config = conduit.faces[face];
                    if !config.mode.can_insert() || !config.accepts(buffer.item) {
                        continue;
                    }
                    let target = pos + *offset;
                    // Conduíte vizinho com buffer livre/compatível.
                    if conduit_tier(world.get_block(target)).is_some() {
                        if let Some(other) = self.conduits.get_mut(&target) {
                            let back_face = face_index(-*offset).unwrap_or(0);
                            let back = other.faces[back_face];
                            if back.mode.can_extract() && back.accepts(buffer.item) {
                                let room = match other.item_buffer {
                                    None => per_op,
                                    Some(existing) if existing.item == buffer.item&&existing.hive_payload.is_none()&&buffer.hive_payload.is_none() => {
                                        (registry.max_stack(buffer.item)
                                            .saturating_sub(existing.count))
                                        .min(per_op)
                                    }
                                    Some(_) => 0,
                                };
                                let amount = room.min(buffer.count);
                                if amount > 0 {
                                    match other.item_buffer.as_mut() {
                                        Some(existing) => existing.count += amount,
                                        None => {
                                            other.item_buffer = Some(ItemStack {
                                                count: amount,
                                                ..buffer
                                            })
                                        }
                                    }
                                    conduit.item_buffer = if buffer.count > amount {
                                        Some(ItemStack {
                                            count: buffer.count - amount,
                                            ..buffer
                                        })
                                    } else {
                                        None
                                    };
                                    moved += amount as u32;
                                    break;
                                }
                            }
                        }
                        continue;
                    }
                    // Máquina cinética vizinha aceita na entrada dela.
                    let kinetic_amount = self.kinetic.insert_input(
                        world,
                        target,
                        buffer,
                        per_op,
                        registry,
                    );
                    if kinetic_amount > 0 {
                        conduit.item_buffer = if buffer.count > kinetic_amount {
                            Some(ItemStack {
                                count: buffer.count - kinetic_amount,
                                ..buffer
                            })
                        } else {
                            None
                        };
                        moved += kinetic_amount as u32;
                        break;
                    }
                    // Endpoint de inventário (baú/fornalha/máquina).
                    let amount = insert_into_endpoint(
                        world,
                        target,
                        buffer,
                        per_op,
                        chests,
                        furnaces,
                        &mut self.machines,
                        registry,
                    );
                    if amount > 0 {
                        conduit.item_buffer = if buffer.count > amount {
                            Some(ItemStack { count: buffer.count - amount, ..buffer })
                        } else {
                            None
                        };
                        moved += amount as u32;
                        break;
                    }
                }
            }

            // Puxa de um vizinho se o buffer tem espaço.
            let buffer_room = match conduit.item_buffer {
                None => per_op,
                Some(existing) if crate::hive_bundle::hive_item(existing.item)=>0,
                Some(existing) => registry
                    .max_stack(existing.item)
                    .saturating_sub(existing.count)
                    .min(per_op),
            };
            if buffer_room > 0 {
                for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                    let config = conduit.faces[face];
                    if !config.mode.can_extract() {
                        continue;
                    }
                    let source = pos + *offset;
                    if conduit_tier(world.get_block(source)).is_some() {
                        continue; // conduíte vizinho empurra por conta própria
                    }
                    let pulled = self
                        .kinetic
                        .extract_output(source, &|item| {
                            conduit.item_buffer.map(|b| b.item == item).unwrap_or(true)
                                && config.filter.map(|f| f == item).unwrap_or(true)
                        }, buffer_room)
                        .or_else(|| extract_from_endpoint(
                        source,
                        conduit.item_buffer.map(|s| s.item),
                        config.filter,
                        buffer_room,
                        chests,
                        furnaces,
                        &mut self.machines,
                    ));
                    if let Some(stack) = pulled {
                        match conduit.item_buffer.as_mut() {
                            Some(existing) => existing.count += stack.count,
                            None => conduit.item_buffer = Some(stack),
                        }
                        moved += stack.count as u32;
                        break;
                    }
                }
            }

            if moved > 0 {
                conduit.item_cooldown = interval;
                report.items_moved += moved;
            }
            self.conduits.insert(pos, conduit);
        }
    }

    /// Canal de fluido do conduíte: extrai fonte de água/lava do
    /// vizinho (1000 mB, a fonte some), move entre conduítes e coloca
    /// a fonte de volta numa célula de ar configurada para inserir.
    /// Sem perda: fluido só sai do buffer quando a fonte é colocada
    /// ou o vizinho aceita os mB.
    fn conduit_fluids(
        &mut self,
        world: &mut World,
        node_budget: usize,
        report: &mut TechTickReport,
    ) {
        let mut positions: Vec<IVec3> = self.conduits.keys().copied().collect();
        positions.sort_by_key(|p| (p.x, p.y, p.z));
        let mut budget = node_budget;
        for pos in positions {
            if budget == 0 {
                report.budget_exhausted = true;
                break;
            }
            budget -= 1;
            let tier = conduit_tier(world.get_block(pos)).unwrap_or(0);
            let (_, _, fluid_per_tick) = conduit_rates(tier);
            let Some(mut conduit) = self.conduits.get(&pos).copied() else {
                continue;
            };

            // Empurra para conduíte vizinho ou coloca fonte no ar.
            if let Some((kind, amount)) = conduit.fluid_buffer {
                for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                    if !conduit.faces[face].mode.can_insert() {
                        continue;
                    }
                    let target = pos + *offset;
                    if conduit_tier(world.get_block(target)).is_some() {
                        if let Some(other) = self.conduits.get_mut(&target) {
                            let back = other.faces[face_index(-*offset).unwrap_or(0)];
                            if !back.mode.can_extract() {
                                continue;
                            }
                            let room = match other.fluid_buffer {
                                None => CONDUIT_FLUID_CAPACITY,
                                Some((k, held)) if k == kind => {
                                    CONDUIT_FLUID_CAPACITY.saturating_sub(held)
                                }
                                Some(_) => 0,
                            };
                            let moved = room.min(amount).min(fluid_per_tick);
                            if moved > 0 {
                                match other.fluid_buffer.as_mut() {
                                    Some((_, held)) => *held += moved,
                                    None => other.fluid_buffer = Some((kind, moved)),
                                }
                                conduit.fluid_buffer = if amount > moved {
                                    Some((kind, amount - moved))
                                } else {
                                    None
                                };
                                report.fluid_moved_mb += moved;
                                break;
                            }
                        }
                        continue;
                    }
                    // Coloca a fonte numa célula de ar (1000 mB).
                    if amount >= 1000 && world.get_block(target).is_air() {
                        // Água evapora na dimensão infernal: não coloca
                        // (e não perde o fluido do buffer).
                        if kind == FluidKind::Water && world.dimension.water_evaporates() {
                            continue;
                        }
                        world.set_block(target, fluid_block(kind, 0, false));
                        report.changed_blocks.push(target);
                        conduit.fluid_buffer = if amount > 1000 {
                            Some((kind, amount - 1000))
                        } else {
                            None
                        };
                        report.fluid_moved_mb += 1000;
                        break;
                    }
                }
            }

            // Extrai fonte do vizinho se há espaço para 1000 mB.
            let room = match conduit.fluid_buffer {
                None => CONDUIT_FLUID_CAPACITY,
                Some((_, held)) => CONDUIT_FLUID_CAPACITY.saturating_sub(held),
            };
            if room >= 1000 {
                for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                    if !conduit.faces[face].mode.can_extract() {
                        continue;
                    }
                    let source = pos + *offset;
                    let Some((kind, level, _)) = fluid_info(world.get_block(source))
                    else {
                        continue;
                    };
                    if level != 0 {
                        continue; // só fonte, como o balde
                    }
                    if let Some((held_kind, _)) = conduit.fluid_buffer {
                        if held_kind != kind {
                            continue;
                        }
                    }
                    world.set_block(source, AIR);
                    report.changed_blocks.push(source);
                    match conduit.fluid_buffer.as_mut() {
                        Some((_, held)) => *held += 1000,
                        None => conduit.fluid_buffer = Some((kind, 1000)),
                    }
                    report.fluid_moved_mb += 1000;
                    break;
                }
            }
            self.conduits.insert(pos, conduit);
        }
    }
}

impl std::ops::Neg for IVec3 {
    type Output = IVec3;
    fn neg(self) -> IVec3 {
        IVec3::new(-self.x, -self.y, -self.z)
    }
}

/// Insere até `max` itens do buffer num endpoint vizinho (baú,
/// fornalha ou máquina), respeitando a semântica dos slots: baú aceita
/// tudo; fornalha aceita fundível na entrada e combustível no slot de
/// combustível; máquina aceita receita na entrada e combustível no
/// gerador. Devolve quantos entraram (0 = nada, sem perder item).
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_into_endpoint(
    world: &World,
    target: IVec3,
    stack: ItemStack,
    max: u8,
    chests: &mut HashMap<IVec3, ChestState>,
    furnaces: &mut HashMap<IVec3, FurnaceState>,
    machines: &mut HashMap<IVec3, MachineState>,
    registry: &ItemRegistry,
) -> u8 {
    let offer = ItemStack { count: stack.count.min(max), ..stack };
    if let Some(chest) = chests.get_mut(&target) {
        let leftover = chest.add(offer, registry);
        return offer.count - leftover.map(|l| l.count).unwrap_or(0);
    }
    if let Some(furnace) = furnaces.get_mut(&target) {
        let kind = crate::furnace::FurnaceKind::from_block(world.get_block(target)).unwrap_or_default();
        let slot = if kind.recipe(stack.item).is_some() {
            &mut furnace.input
        } else if is_fuel(stack.item) {
            &mut furnace.fuel
        } else {
            return 0;
        };
        return insert_into_slot(slot, offer, registry);
    }
    if let Some(machine) = machines.get_mut(&target) {
        let slot = if machine_accepts_input(machine.kind, stack.item) {
            &mut machine.input
        } else if machine.kind == MachineKind::Generator && is_fuel(stack.item) {
            &mut machine.fuel
        } else {
            return 0;
        };
        return insert_into_slot(slot, offer, registry);
    }
    0
}

pub fn insert_into_slot(
    slot: &mut Option<ItemStack>,
    offer: ItemStack,
    registry: &ItemRegistry,
) -> u8 {
    match slot {
        None => {
            *slot = Some(offer);
            offer.count
        }
        Some(existing) if existing.item == offer.item && existing.durability.is_none()&&existing.hive_payload.is_none()&&offer.hive_payload.is_none() => {
            let moved = registry
                .max_stack(offer.item)
                .saturating_sub(existing.count)
                .min(offer.count);
            existing.count += moved;
            moved
        }
        Some(_) => 0,
    }
}

/// Extrai até `max` itens de um endpoint vizinho: baú (primeira pilha
/// que casa com filtro/buffer), saída da fornalha ou saída da
/// máquina. Devolve a pilha extraída, já removida da origem.
#[allow(clippy::too_many_arguments)]
pub(crate) fn extract_from_endpoint(
    source: IVec3,
    buffer_item: Option<ItemId>,
    filter: Option<ItemId>,
    max: u8,
    chests: &mut HashMap<IVec3, ChestState>,
    furnaces: &mut HashMap<IVec3, FurnaceState>,
    machines: &mut HashMap<IVec3, MachineState>,
) -> Option<ItemStack> {
    let wanted = |item: ItemId| {
        buffer_item.map(|b| b == item).unwrap_or(true)
            && filter.map(|f| f == item).unwrap_or(true)
    };
    if let Some(chest) = chests.get_mut(&source) {
        for slot in chest.slots.iter_mut() {
            if let Some(stack) = slot {
                if wanted(stack.item) {
                    let amount = stack.count.min(max);
                    let taken = ItemStack { count: amount, ..*stack };
                    stack.count -= amount;
                    if stack.count == 0 {
                        *slot = None;
                    }
                    return Some(taken);
                }
            }
        }
        return None;
    }
    if let Some(furnace) = furnaces.get_mut(&source) {
        return take_from_slot(&mut furnace.output, &wanted, max);
    }
    if let Some(machine) = machines.get_mut(&source) {
        return take_from_slot(&mut machine.output, &wanted, max);
    }
    None
}

/// Espia o próximo item extraível de um endpoint (sem remover):
/// primeira pilha simples do baú que casa com o filtro, ou a saída da
/// fornalha/máquina. Usado pela interface digital para só extrair o
/// que cabe na rede.
pub(crate) fn peek_endpoint(
    source: IVec3,
    filter: Option<ItemId>,
    chests: &HashMap<IVec3, ChestState>,
    furnaces: &HashMap<IVec3, FurnaceState>,
    machines: &HashMap<IVec3, MachineState>,
) -> Option<(ItemId, u8)> {
    let wanted = |stack: &ItemStack| {
        crate::digital::is_storable(stack)
            && filter.map(|f| f == stack.item).unwrap_or(true)
    };
    if let Some(chest) = chests.get(&source) {
        return chest
            .slots
            .iter()
            .flatten()
            .find(|stack| wanted(stack))
            .map(|stack| (stack.item, stack.count));
    }
    if let Some(furnace) = furnaces.get(&source) {
        return furnace.output.filter(|s| wanted(s)).map(|s| (s.item, s.count));
    }
    if let Some(machine) = machines.get(&source) {
        return machine.output.filter(|s| wanted(s)).map(|s| (s.item, s.count));
    }
    None
}

fn take_from_slot(
    slot: &mut Option<ItemStack>,
    wanted: &impl Fn(ItemId) -> bool,
    max: u8,
) -> Option<ItemStack> {
    let stack = (*slot)?;
    if !wanted(stack.item) {
        return None;
    }
    let amount = stack.count.min(max);
    let taken = ItemStack { count: amount, ..stack };
    if stack.count > amount {
        *slot = Some(ItemStack { count: stack.count - amount, ..stack });
    } else {
        *slot = None;
    }
    Some(taken)
}

/// Adiciona a pilha a um baú avulso (ajudante para testes/UI futura).
pub fn add_to_chest(
    chest: &mut ChestState,
    stack: ItemStack,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    add_to_slots(&mut chest.slots, stack, registry)
}

/// O item é fio de cobre (troca de fusível / receita de cabo)?
pub fn is_fuse_item(item: ItemId) -> bool {
    item == ITEM_COPPER_WIRE
}

/// Circuito básico existe como item de progressão (receita em
/// crafting.rs); reexportado aqui para a UI não caçar o ID.
pub const CIRCUIT_ITEM: ItemId = ITEM_BASIC_CIRCUIT;
