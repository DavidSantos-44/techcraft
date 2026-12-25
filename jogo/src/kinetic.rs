//! Fundação cinética própria (diferencial estilo Create, sistema nosso).
//!
//! Um sistema só, separado da energia elétrica porque rotação não é
//! eletricidade: **eixo** transmite rotação ao longo do eixo dele,
//! **engrenagem** pequena/grande engrena com a vizinha no plano dela
//! invertendo o sentido e mudando a velocidade pela razão dos dentes
//! (pequena→grande cai pela metade, grande→pequena dobra), **caixa de
//! transmissão** vira a esquina ligando eixos perpendiculares com
//! inversão. Fontes: roda d'água (fluxo de água vizinho), manivela
//! (botão direito, gira por alguns segundos) e motor elétrico (drena
//! energia da bateria/gerador encostado — ponte documentada com a tech
//! unificada, sem cabo nesta etapa). Máquinas base orientadas a dados:
//! moedor, prensa, misturador e serraria; a velocidade da rede acelera
//! ou atrasa a receita. Correia reta carrega itens e funil simples
//! puxa de cima e empurra para baixo.
//!
//! Regras de stress (documentadas, seguras): cada fonte tem capacidade
//! de stress, cada máquina/correia/caixa consome stress enquanto está
//! na rede. Consumo acima da capacidade = rede **sobrecarregada**: tudo
//! para, nada quebra, e volta sozinho quando tirar carga ou somar
//! fonte. Duas fontes impondo velocidades incompatíveis (ou um loop de
//! engrenagens impossível) = rede **travada**, também parada sem dano.
//!
//! Leveza: só posições cinéticas registradas são visitadas (colocar o
//! bloco registra; vizinho cinético sem registro é descoberto a partir
//! de um nó conhecido). Nada varre o mundo. Orçamento de nós por tick
//! com rodízio determinístico: rede maior que o orçamento pausa o resto
//! até o próximo tick em vez de travar o frame. Lógica pura, sem GPU:
//! a casca chama `KineticState::tick` dentro do tick da tech.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::block::{
    belt_facing, fluid_info, is_kinetic_block, kinetic_axis, BlockId, FluidKind, BELT, GEAR,
    GEARBOX, HAND_CRANK, HOPPER, LARGE_GEAR, SHAFT, WATERWHEEL,
};
use crate::furnace::{is_fuel, smelt_recipe, FurnaceState};
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_COBBLESTONE, ITEM_COPPER_DUST, ITEM_COPPER_INGOT,
    ITEM_COPPER_PLATE, ITEM_GOLD_DUST, ITEM_GOLD_INGOT, ITEM_GOLD_PLATE, ITEM_GRAVEL,
    ITEM_IRON_DUST, ITEM_IRON_INGOT, ITEM_IRON_PLATE, ITEM_LOG, ITEM_PLANKS, ITEM_RAW_COPPER,
    ITEM_RAW_GOLD, ITEM_RAW_IRON, ITEM_SAND, ITEM_SUGAR, ITEM_SUGAR_CANE, ITEM_WHEAT,
    ITEM_WOOD_SLAB,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::tech::{insert_into_slot, MachineState, FACE_OFFSETS};
use crate::world::World;

/// Orçamento padrão de nós cinéticos avaliados por tick.
pub const DEFAULT_KINETIC_BUDGET: usize = 2048;
/// Velocidade de referência: receita anda 1x a 32 RPM.
pub const REFERENCE_RPM: f32 = 32.0;
/// Energia que o motor elétrico drena por tick da bateria/gerador
/// vizinho (32 = 1 A na baixa voltagem da tech unificada).
pub const MOTOR_ENERGY_PER_TICK: u64 = 32;
/// Ticks que a manivela gira por clique (5 s a 20 TPS).
pub const CRANK_TICKS: u32 = 100;
/// Itens por correia no máximo (espaçamento de 0,25 bloco entre eles).
pub const BELT_CAPACITY: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KineticKind {
    Shaft,
    Gear,
    LargeGear,
    Gearbox,
    Waterwheel,
    HandCrank,
    ElectricMotor,
    Millstone,
    Press,
    Mixer,
    Saw,
    Belt,
    Hopper,
}

impl KineticKind {
    pub fn from_block(id: BlockId) -> Option<Self> {
        if crate::block::is_hopper_block(id){return Some(KineticKind::Hopper);}
        Some(match id.0 {
            155..=157 => KineticKind::Shaft,
            158..=160 => KineticKind::Gear,
            161..=163 => KineticKind::LargeGear,
            164..=166 => KineticKind::Gearbox,
            167..=168 => KineticKind::Waterwheel,
            169 => KineticKind::HandCrank,
            170 => KineticKind::ElectricMotor,
            171 => KineticKind::Millstone,
            172 => KineticKind::Press,
            173 => KineticKind::Mixer,
            174 => KineticKind::Saw,
            175..=178 => KineticKind::Belt,
            179 => KineticKind::Hopper,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            KineticKind::Shaft => "eixo",
            KineticKind::Gear => "engrenagem",
            KineticKind::LargeGear => "engrenagem grande",
            KineticKind::Gearbox => "caixa de transmissao",
            KineticKind::Waterwheel => "roda dagua",
            KineticKind::HandCrank => "manivela",
            KineticKind::ElectricMotor => "motor eletrico",
            KineticKind::Millstone => "moedor cinetico",
            KineticKind::Press => "prensa mecanica",
            KineticKind::Mixer => "misturador cinetico",
            KineticKind::Saw => "serraria cinetica",
            KineticKind::Belt => "correia transportadora",
            KineticKind::Hopper => "funil",
        }
    }
    pub fn is_source(self) -> bool {
        matches!(
            self,
            KineticKind::Waterwheel | KineticKind::HandCrank | KineticKind::ElectricMotor
        )
    }
    pub fn is_machine(self) -> bool {
        matches!(
            self,
            KineticKind::Millstone | KineticKind::Press | KineticKind::Mixer | KineticKind::Saw
        )
    }
    /// Stress consumido enquanto o nó está numa rede com fonte.
    pub fn stress_use(self) -> u32 {
        match self {
            KineticKind::Millstone => 64,
            KineticKind::Press => 96,
            KineticKind::Mixer => 64,
            KineticKind::Saw => 48,
            KineticKind::Belt => 4,
            KineticKind::Gearbox => 4,
            _ => 0,
        }
    }
    /// Dentes relativos para a razão de engrenagem.
    fn teeth(self) -> Option<f32> {
        match self {
            KineticKind::Gear => Some(1.0),
            KineticKind::LargeGear => Some(2.0),
            _ => None,
        }
    }
}

/// Receita cinética orientada a dados (duração base em ticks a 32 RPM).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KineticRecipe {
    pub output: ItemId,
    pub output_count: u8,
    pub duration_ticks: f32,
}

/// Receitas das máquinas cinéticas. O moedor é mais lento e rende
/// menos que o triturador elétrico (1 pó em 200 ticks contra 2 pós em
/// 100): é a linha barata sem eletricidade, não um substituto melhor.
/// A prensa faz placa na metade da velocidade do compressor elétrico.
pub fn kinetic_recipe(kind: KineticKind, input: ItemId) -> Option<KineticRecipe> {
    let r = |output, output_count, duration_ticks| {
        Some(KineticRecipe { output, output_count, duration_ticks })
    };
    match kind {
        KineticKind::Millstone => match input {
            ITEM_RAW_IRON => r(ITEM_IRON_DUST, 1, 200.0),
            ITEM_RAW_COPPER => r(ITEM_COPPER_DUST, 1, 200.0),
            ITEM_RAW_GOLD => r(ITEM_GOLD_DUST, 1, 200.0),
            ITEM_COBBLESTONE => r(ITEM_GRAVEL, 1, 100.0),
            ITEM_WHEAT => r(ITEM_SUGAR, 1, 100.0),
            _ => None,
        },
        KineticKind::Press => match input {
            ITEM_IRON_INGOT => r(ITEM_IRON_PLATE, 1, 200.0),
            ITEM_COPPER_INGOT => r(ITEM_COPPER_PLATE, 1, 200.0),
            ITEM_GOLD_INGOT => r(ITEM_GOLD_PLATE, 1, 200.0),
            _ => None,
        },
        KineticKind::Mixer => match input {
            ITEM_GRAVEL => r(ITEM_SAND, 1, 120.0),
            ITEM_SUGAR_CANE => r(ITEM_SUGAR, 2, 120.0),
            _ => None,
        },
        KineticKind::Saw => match input {
            ITEM_LOG => r(ITEM_PLANKS, 6, 80.0),
            ITEM_PLANKS => r(ITEM_WOOD_SLAB, 2, 40.0),
            _ => None,
        },
        _ => None,
    }
}

pub fn kinetic_accepts_input(kind: KineticKind, item: ItemId) -> bool {
    kinetic_recipe(kind, item).is_some()
}

/// Item viajando numa correia: progresso 0 (entrada) a 1 (saída).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeltItem {
    pub stack: ItemStack,
    pub progress: f32,
}

/// Estado de um nó cinético colocado. Velocidade/stress são o
/// resultado do último tick (recalculados sempre; save guarda só o
/// que não dá para recalcular: slots, progresso, itens, manivela).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KineticNodeState {
    pub crank_ticks: u32,
    pub input: Option<ItemStack>,
    pub output: Option<ItemStack>,
    pub progress_ticks: f32,
    pub progress_item: Option<ItemId>,
    pub belt_items: Vec<BeltItem>,
    pub hopper_buffer: Option<ItemStack>,
    /// Slots 2–5 somente no perfil QA; DVXL legado mantém slot 1.
    /// Alocação sob demanda: nós comuns continuam sem outro inventário.
    pub hopper_extra_qa: Option<Box<[Option<ItemStack>;4]>>,
    /// Native converted hopper. Some even with all empty: preserve
    /// ownership and never fall back to the single-slot scheduler.
    #[cfg(feature="qa-common-hopper-native")]
    pub(crate) common_hopper: Option<Box<[Option<ItemStack>;4]>>,
    pub hopper_cooldown: u32,
    /// Ângulo visual acumulado (rad), avança com a velocidade efetiva.
    pub angle: f32,
    /// Velocidade efetiva do último tick em RPM (com sinal = sentido).
    pub speed_rpm: f32,
    /// Stress da rede do último tick: (capacidade, consumo).
    pub stress_capacity: u32,
    pub stress_used: u32,
    pub overstressed: bool,
    pub jammed: bool,
}

impl KineticNodeState {
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for slot in [&mut self.input, &mut self.output, &mut self.hopper_buffer] {
            if let Some(stack) = slot.take() {
                out.push(stack);
            }
        }
        #[cfg(feature="qa-common-hopper-native")]
        if let Some(extra)=self.common_hopper.take(){out.extend((*extra).into_iter().flatten());}
        if let Some(extra) = self.hopper_extra_qa.take() {
            out.extend((*extra).into_iter().flatten());
        }
        out.extend(self.belt_items.drain(..).map(|item| item.stack));
        out
    }
    pub fn hopper_slots_qa(&self) -> [Option<ItemStack>;5] {
        let tail = self.hopper_extra_qa.as_deref().copied().unwrap_or([None;4]);
        [self.hopper_buffer,tail[0],tail[1],tail[2],tail[3]]
    }

    pub(crate) fn store_hopper_slots_qa(&mut self, [first,b,c,d,e]:[Option<ItemStack>;5]) {
        self.hopper_buffer=first;
        let tail=[b,c,d,e];
        if tail.iter().all(Option::is_none) { self.hopper_extra_qa=None; }
        else if let Some(existing)=self.hopper_extra_qa.as_deref_mut() { *existing=tail; }
        else { self.hopper_extra_qa=Some(Box::new(tail)); }
    }

    pub fn progress_fraction(&self, kind: KineticKind) -> f32 {
        match self.input.and_then(|s| kinetic_recipe(kind, s.item)) {
            Some(recipe) => (self.progress_ticks / recipe.duration_ticks).clamp(0.0, 1.0),
            None => 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KineticTickReport {
    pub nodes_visited: usize,
    pub networks: usize,
    pub overstressed_networks: usize,
    pub jammed_networks: usize,
    pub items_moved: u32,
    pub crafted: u32,
    pub budget_exhausted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KineticState {
    pub nodes: HashMap<IVec3, KineticNodeState>,
    cursor: usize,
    pub tick_count: u64,
}

fn offset_axis(offset: IVec3) -> Option<u8> {
    match (offset.x, offset.y, offset.z) {
        (1, 0, 0) | (-1, 0, 0) => Some(0),
        (0, 1, 0) | (0, -1, 0) => Some(1),
        (0, 0, 1) | (0, 0, -1) => Some(2),
        _ => None,
    }
}

/// Razão de velocidade de `to` em relação a `from` se os dois nós
/// vizinhos (deslocamento `offset` = to − from) estão mecanicamente
/// ligados; None = não ligam. É a regra inteira da rede:
///
/// - ao longo do eixo: eixo/engrenagem/caixa/roda ligam com quem tem o
///   mesmo eixo (razão +1) e com fonte/máquina (sem eixo fixo, +1);
/// - engrenagem com engrenagem de eixo paralelo, vizinha no plano da
///   engrenagem: inverte e multiplica por dentes_de / dentes_para;
/// - caixa de transmissão liga também o vizinho perpendicular que é
///   eixo/engrenagem/fonte/máquina, invertendo (−1): vira a esquina;
/// - fonte/máquina sem eixo liga em qualquer vizinho cinético que
///   aceite o lado dele (eixo só aceita pelo eixo; engrenagem aceita
///   pelo eixo e pelo plano; correia/funil nunca transmitem rotação).
pub fn connection_ratio(
    from: BlockId,
    to: BlockId,
    offset: IVec3,
) -> Option<f32> {
    let from_kind = KineticKind::from_block(from)?;
    let to_kind = KineticKind::from_block(to)?;
    if matches!(from_kind, KineticKind::Belt | KineticKind::Hopper)
        || matches!(to_kind, KineticKind::Belt | KineticKind::Hopper)
    {
        return None;
    }
    let dir_axis = offset_axis(offset)?;
    let from_axis = kinetic_axis(from);
    let to_axis = kinetic_axis(to);

    // Engrenagem x engrenagem no plano (eixos paralelos, vizinho
    // perpendicular ao eixo): inverte com razão de dentes.
    if let (Some(ft), Some(tt)) = (from_kind.teeth(), to_kind.teeth()) {
        if from_axis.is_some() && from_axis == to_axis && Some(dir_axis) != from_axis {
            return Some(-ft / tt);
        }
    }
    // Caixa vira a esquina: vizinho perpendicular inverte.
    if from_kind == KineticKind::Gearbox && Some(dir_axis) != from_axis {
        return Some(-1.0);
    }
    if to_kind == KineticKind::Gearbox && Some(dir_axis) != to_axis {
        return Some(-1.0);
    }
    // Ligação axial: cada lado precisa aceitar a direção do vizinho.
    // Quem tem eixo só aceita ao longo dele; quem não tem (fonte/
    // máquina/manivela/motor) aceita qualquer lado.
    let from_accepts = from_axis.map(|a| a == dir_axis).unwrap_or(true);
    let to_accepts = to_axis.map(|a| a == dir_axis).unwrap_or(true);
    if from_accepts && to_accepts {
        return Some(1.0);
    }
    None
}

/// Fluxo de água vizinho da roda: 0 seco, 1 fonte parada, 2 correndo,
/// 3 caindo. É o melhor vizinho que manda (documentado).
pub fn waterwheel_flow(world: &World, pos: IVec3) -> u8 {
    let mut best = 0u8;
    for offset in FACE_OFFSETS {
        if let Some((FluidKind::Water, level, falling)) =
            fluid_info(world.get_block(pos + offset))
        {
            let score = if falling {
                3
            } else if level > 0 {
                2
            } else {
                1
            };
            best = best.max(score);
        }
    }
    best
}

/// (velocidade RPM, capacidade de stress) que a fonte impõe agora,
/// ou None se ela está desligada. Motor só impõe se há energia no
/// vizinho; o dreno de verdade acontece depois, se a rede rodar.
fn source_output(
    kind: KineticKind,
    state: &KineticNodeState,
    world: &World,
    pos: IVec3,
    machines: &HashMap<IVec3, MachineState>,
) -> Option<(f32, u32)> {
    match kind {
        KineticKind::Waterwheel => match waterwheel_flow(world, pos) {
            0 => None,
            1 => Some((8.0, 64)),
            2 => Some((16.0, 128)),
            _ => Some((16.0, 192)),
        },
        KineticKind::HandCrank => {
            if state.crank_ticks > 0 {
                Some((REFERENCE_RPM, 96))
            } else {
                None
            }
        }
        KineticKind::ElectricMotor => {
            let fed = FACE_OFFSETS.iter().any(|offset| {
                machines
                    .get(&(pos + *offset))
                    .map(|m| m.energy >= MOTOR_ENERGY_PER_TICK && !m.fuse_burned)
                    .unwrap_or(false)
            });
            if fed {
                Some((64.0, 512))
            } else {
                None
            }
        }
        _ => None,
    }
}

impl KineticState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure_node(&mut self, pos: IVec3) -> &mut KineticNodeState {
        self.nodes.entry(pos).or_default()
    }

    pub fn remove_block(&mut self, pos: IVec3) -> Vec<ItemStack> {
        match self.nodes.remove(&pos) {
            Some(mut node) => node.take_contents(),
            None => Vec::new(),
        }
    }

    /// Gira a manivela nesta posição (botão direito). True se é manivela.
    pub fn crank(&mut self, world: &World, pos: IVec3) -> bool {
        if world.get_block(pos) != HAND_CRANK {
            return false;
        }
        self.ensure_node(pos).crank_ticks = CRANK_TICKS;
        true
    }

    /// Insere item na entrada da máquina cinética (conduíte/funil/
    /// correia/mão). Devolve quantos entraram, sem perder item.
    pub fn insert_input(
        &mut self,
        world: &World,
        pos: IVec3,
        stack: ItemStack,
        max: u8,
        registry: &ItemRegistry,
    ) -> u8 {
        let Some(kind) = KineticKind::from_block(world.get_block(pos)) else {
            return 0;
        };
        if !kinetic_accepts_input(kind, stack.item) {
            return 0;
        }
        let node = self.ensure_node(pos);
        insert_into_slot(
            &mut node.input,
            ItemStack { count: stack.count.min(max), ..stack },
            registry,
        )
    }

    /// Extrai da saída da máquina cinética (conduíte/funil).
    pub fn extract_output(
        &mut self,
        pos: IVec3,
        wanted: &impl Fn(ItemId) -> bool,
        max: u8,
    ) -> Option<ItemStack> {
        let node = self.nodes.get_mut(&pos)?;
        let stack = node.output?;
        if !wanted(stack.item) {
            return None;
        }
        let amount = stack.count.min(max);
        let taken = ItemStack { count: amount, ..stack };
        node.output = if stack.count > amount {
            Some(ItemStack { count: stack.count - amount, ..stack })
        } else {
            None
        };
        Some(taken)
    }

    /// Um tick cinético (1/20 s). Chamado dentro do tick da tech.
    pub fn tick(
        &mut self,
        world: &World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        machines: &mut HashMap<IVec3, MachineState>,
        registry: &ItemRegistry,
        node_budget: usize,
    ) -> KineticTickReport {
        self.tick_count += 1;
        let mut report = KineticTickReport::default();

        // Órfão (bloco quebrado por pistão etc.) perde o estado; a
        // quebra pela mão já removeu e dropou o conteúdo antes.
        self.nodes
            .retain(|pos, _| is_kinetic_block(world.get_block(*pos)));
        if self.nodes.is_empty() {
            return report;
        }

        // Descoberta localizada: vizinho cinético de nó conhecido entra
        // no registro (bloco colocado antes do registro existir, save
        // antigo). Limitada pelo orçamento; nunca varre o mundo.
        let known: Vec<IVec3> = self.nodes.keys().copied().collect();
        for pos in known {
            if report.nodes_visited >= node_budget {
                report.budget_exhausted = true;
                break;
            }
            for offset in FACE_OFFSETS {
                let next = pos + offset;
                if is_kinetic_block(world.get_block(next))
                    && !self.nodes.contains_key(&next)
                {
                    self.nodes.insert(next, KineticNodeState::default());
                }
            }
        }

        // Componentes conexas por ligação mecânica + correias ligadas
        // à rede por adjacência a um nó que gira (correia consome
        // stress e anda com a velocidade da rede, mas não transmite).
        let mut positions: Vec<IVec3> = self.nodes.keys().copied().collect();
        positions.sort_by_key(|p| (p.x, p.y, p.z));
        if !positions.is_empty() {
            let start = self.cursor % positions.len();
            positions.rotate_left(start);
            self.cursor = self.cursor.wrapping_add(1);
        }
        let mut assigned: HashSet<IVec3> = HashSet::new();
        let mut budget = node_budget;

        for seed in positions {
            if assigned.contains(&seed) {
                continue;
            }
            if budget == 0 {
                report.budget_exhausted = true;
                // Sem orçamento: pausa (velocidade 0) até o próximo tick.
                if let Some(node) = self.nodes.get_mut(&seed) {
                    node.speed_rpm = 0.0;
                }
                continue;
            }
            // BFS da componente com fator de velocidade relativo.
            let mut factor: HashMap<IVec3, f32> = HashMap::new();
            let mut queue: VecDeque<IVec3> = VecDeque::new();
            let mut jammed = false;
            factor.insert(seed, 1.0);
            queue.push_back(seed);
            assigned.insert(seed);
            while let Some(pos) = queue.pop_front() {
                if budget == 0 {
                    report.budget_exhausted = true;
                    break;
                }
                budget -= 1;
                report.nodes_visited += 1;
                let block = world.get_block(pos);
                let pos_factor = factor[&pos];
                for offset in FACE_OFFSETS {
                    let next = pos + offset;
                    let next_block = world.get_block(next);
                    if !self.nodes.contains_key(&next) {
                        continue;
                    }
                    let Some(ratio) = connection_ratio(block, next_block, offset) else {
                        continue;
                    };
                    let expected = pos_factor * ratio;
                    match factor.get(&next) {
                        Some(existing) => {
                            if (existing - expected).abs() > 0.001 {
                                jammed = true;
                            }
                        }
                        None => {
                            factor.insert(next, expected);
                            assigned.insert(next);
                            queue.push_back(next);
                        }
                    }
                }
            }
            let component: Vec<IVec3> = factor.keys().copied().collect();

            // Correias encostadas na componente entram na conta de
            // stress e andam com a velocidade dela (fator 1).
            let mut belts: Vec<IVec3> = Vec::new();
            for pos in &component {
                for offset in FACE_OFFSETS {
                    let next = *pos + offset;
                    if belt_facing(world.get_block(next)).is_some()
                        && self.nodes.contains_key(&next)
                        && !assigned.contains(&next)
                        && !belts.contains(&next)
                    {
                        belts.push(next);
                        assigned.insert(next);
                    }
                }
            }
            // Correia encostada em correia da rede também é da rede
            // (linha de correias com um eixo só na ponta).
            let mut belt_queue: VecDeque<IVec3> = belts.iter().copied().collect();
            while let Some(pos) = belt_queue.pop_front() {
                for offset in FACE_OFFSETS {
                    let next = pos + offset;
                    if belt_facing(world.get_block(next)).is_some()
                        && self.nodes.contains_key(&next)
                        && !assigned.contains(&next)
                    {
                        assigned.insert(next);
                        belts.push(next);
                        belt_queue.push_back(next);
                    }
                }
            }

            // Fontes impõem velocidade absoluta; divergência trava.
            let mut base_speed: Option<f32> = None;
            let mut capacity = 0u32;
            let mut motors: Vec<IVec3> = Vec::new();
            for pos in &component {
                let kind = KineticKind::from_block(world.get_block(*pos))
                    .unwrap_or(KineticKind::Shaft);
                if !kind.is_source() {
                    continue;
                }
                let Some(state) = self.nodes.get(pos) else { continue };
                let Some((speed, cap)) = source_output(kind, state, world, *pos, machines)
                else {
                    continue;
                };
                capacity += cap;
                if kind == KineticKind::ElectricMotor {
                    motors.push(*pos);
                }
                let implied = speed / factor[pos];
                match base_speed {
                    None => base_speed = Some(implied),
                    Some(existing) => {
                        if (existing - implied).abs() > 0.001 {
                            jammed = true;
                        }
                    }
                }
            }
            let used: u32 = component
                .iter()
                .chain(belts.iter())
                .map(|pos| {
                    KineticKind::from_block(world.get_block(*pos))
                        .map(|k| k.stress_use())
                        .unwrap_or(0)
                })
                .sum();
            let overstressed = base_speed.is_some() && used > capacity;
            let running = base_speed.is_some() && !overstressed && !jammed;
            report.networks += 1;
            if overstressed {
                report.overstressed_networks += 1;
            }
            if jammed && base_speed.is_some() {
                report.jammed_networks += 1;
            }

            // Motor drena só se a rede realmente rodou neste tick.
            if running {
                for motor in motors {
                    for offset in FACE_OFFSETS {
                        if let Some(machine) = machines.get_mut(&(motor + offset)) {
                            if machine.energy >= MOTOR_ENERGY_PER_TICK
                                && !machine.fuse_burned
                            {
                                machine.energy -= MOTOR_ENERGY_PER_TICK;
                                break;
                            }
                        }
                    }
                }
            }

            for pos in &component {
                let speed = if running {
                    base_speed.unwrap_or(0.0) * factor[pos]
                } else {
                    0.0
                };
                if let Some(node) = self.nodes.get_mut(pos) {
                    node.speed_rpm = speed;
                    node.stress_capacity = capacity;
                    node.stress_used = used;
                    node.overstressed = overstressed;
                    node.jammed = jammed && base_speed.is_some();
                    node.angle = (node.angle
                        + speed * std::f32::consts::TAU / 60.0 * 0.05)
                        .rem_euclid(std::f32::consts::TAU);
                    if node.crank_ticks > 0 {
                        node.crank_ticks -= 1;
                    }
                }
            }
            for pos in &belts {
                let speed = if running { base_speed.unwrap_or(0.0) } else { 0.0 };
                if let Some(node) = self.nodes.get_mut(pos) {
                    node.speed_rpm = speed;
                    node.stress_capacity = capacity;
                    node.stress_used = used;
                    node.overstressed = overstressed;
                    node.jammed = jammed && base_speed.is_some();
                    node.angle = (node.angle
                        + speed * std::f32::consts::TAU / 60.0 * 0.05)
                        .rem_euclid(std::f32::consts::TAU);
                }
            }
        }

        // Máquinas processam com a velocidade efetiva da rede delas.
        let machine_positions: Vec<IVec3> = self
            .nodes
            .keys()
            .copied()
            .filter(|pos| {
                KineticKind::from_block(world.get_block(*pos))
                    .map(|k| k.is_machine())
                    .unwrap_or(false)
            })
            .collect();
        for pos in machine_positions {
            let kind = KineticKind::from_block(world.get_block(pos)).unwrap();
            let Some(node) = self.nodes.get_mut(&pos) else { continue };
            if node.speed_rpm == 0.0 {
                continue;
            }
            let Some(input) = node.input else {
                node.progress_ticks = 0.0;
                node.progress_item = None;
                continue;
            };
            let Some(recipe) = kinetic_recipe(kind, input.item) else {
                node.progress_ticks = 0.0;
                node.progress_item = None;
                continue;
            };
            if node.progress_item != Some(input.item) {
                node.progress_item = Some(input.item);
                node.progress_ticks = 0.0;
            }
            let output_room = match node.output {
                None => true,
                Some(out) => {
                    out.item == recipe.output
                        && out.count + recipe.output_count <= registry.max_stack(out.item)
                }
            };
            if !output_room {
                continue;
            }
            node.progress_ticks += node.speed_rpm.abs() / REFERENCE_RPM;
            if node.progress_ticks >= recipe.duration_ticks {
                node.progress_ticks = 0.0;
                if let Some(input) = node.input.as_mut() {
                    input.count -= 1;
                    if input.count == 0 {
                        node.input = None;
                        node.progress_item = None;
                    }
                }
                match node.output.as_mut() {
                    Some(out) => out.count += recipe.output_count,
                    None => {
                        node.output = Some(ItemStack::new(
                            registry,
                            recipe.output,
                            recipe.output_count,
                        ))
                    }
                }
                report.crafted += 1;
            }
        }

        // Funis e correias movem itens (orçamento compartilhado).
        self.tick_hoppers(world, chests, furnaces, registry, &mut report);
        self.tick_belts(world, chests, furnaces, registry, &mut report);
        report
    }

    fn tick_hoppers(
        &mut self,
        world: &World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        registry: &ItemRegistry,
        report: &mut KineticTickReport,
    ) {
        let mut positions: Vec<IVec3> = self
            .nodes
            .keys()
            .copied()
            .filter(|pos| world.get_block(*pos) == HOPPER)
            .collect();
        positions.sort_by_key(|p| (p.x, p.y, p.z));
        for pos in positions {
            let Some(node) = self.nodes.get_mut(&pos) else { continue };
            #[cfg(feature="qa-common-hopper-native")]
            if node.common_hopper.is_some(){continue;}
            if node.hopper_cooldown > 0 {
                node.hopper_cooldown -= 1;
                continue;
            }
            let mut moved = false;
            // Empurra 1 item para baixo: correia, baú, máquina cinética
            // ou fornalha. Sem destino, o item fica no buffer.
            if let Some(buffer) = node.hopper_buffer {
                let below = IVec3::new(pos.x, pos.y - 1, pos.z);
                let one = ItemStack { count: 1, ..buffer };
                let sent = if belt_facing(world.get_block(below)).is_some() {
                    self.belt_insert(below, one)
                } else if let Some(chest) = chests.get_mut(&below) {
                    chest.add(one, registry).is_none()
                } else if KineticKind::from_block(world.get_block(below))
                    .map(|k| k.is_machine())
                    .unwrap_or(false)
                {
                    self.insert_input(world, below, one, 1, registry) == 1
                } else if let Some(furnace) = furnaces.get_mut(&below) {
                    let slot = if smelt_recipe(buffer.item).is_some() {
                        &mut furnace.input
                    } else if is_fuel(buffer.item) {
                        &mut furnace.fuel
                    } else {
                        &mut furnace.output // nunca aceita: só para tipar
                    };
                    if smelt_recipe(buffer.item).is_some() || is_fuel(buffer.item) {
                        insert_into_slot(slot, one, registry) == 1
                    } else {
                        false
                    }
                } else {
                    false
                };
                if sent {
                    if let Some(node) = self.nodes.get_mut(&pos) {
                        node.hopper_buffer = if buffer.count > 1 {
                            Some(ItemStack { count: buffer.count - 1, ..buffer })
                        } else {
                            None
                        };
                    }
                    moved = true;
                    report.items_moved += 1;
                }
            }
            // Puxa 1 item de cima: baú, saída de fornalha/máquina
            // cinética ou correia logo acima (item no fim dela).
            let buffer_room = self
                .nodes
                .get(&pos)
                .map(|n| match n.hopper_buffer {
                    None => true,
                    Some(b) => !crate::hive_bundle::hive_item(b.item)&&b.count < registry.max_stack(b.item),
                })
                .unwrap_or(false);
            if buffer_room {
                let above = IVec3::new(pos.x, pos.y + 1, pos.z);
                let wanted_item = self
                    .nodes
                    .get(&pos)
                    .and_then(|n| n.hopper_buffer)
                    .map(|b| b.item);
                let pulled: Option<ItemStack> = if let Some(chest) = chests.get_mut(&above) {
                    let mut found = None;
                    for slot in chest.slots.iter_mut() {
                        if let Some(stack) = slot {
                            if wanted_item.map(|w| w == stack.item).unwrap_or(true) {
                                found = Some(ItemStack { count: 1, ..*stack });
                                stack.count -= 1;
                                if stack.count == 0 {
                                    *slot = None;
                                }
                                break;
                            }
                        }
                    }
                    found
                } else if let Some(furnace) = furnaces.get_mut(&above) {
                    take_one(&mut furnace.output, wanted_item)
                } else if KineticKind::from_block(world.get_block(above))
                    .map(|k| k.is_machine())
                    .unwrap_or(false)
                {
                    self.extract_output(above, &|item| {
                        wanted_item.map(|w| w == item).unwrap_or(true)
                    }, 1)
                } else if belt_facing(world.get_block(above)).is_some() {
                    self.belt_take_end(above, wanted_item)
                } else {
                    None
                };
                if let Some(stack) = pulled {
                    if let Some(node) = self.nodes.get_mut(&pos) {
                        match node.hopper_buffer.as_mut() {
                            Some(existing) => existing.count += 1,
                            None => node.hopper_buffer = Some(stack),
                        }
                    }
                    moved = true;
                    report.items_moved += 1;
                }
            }
            if moved {
                if let Some(node) = self.nodes.get_mut(&pos) {
                    node.hopper_cooldown = 8;
                }
            }
        }
    }

    /// Rota QA de funil para estoques físicos (baú/caixa/dispensador/ejetor). Reusa o
    /// buffer e o cooldown persistidos do funil. Sem conduíte, correia,
    /// redes digitais, máquinas ou procura global de blocos.
    pub(crate) fn tick_shulker_hoppers(
        &mut self,
        world:&mut World,
        chests:&mut HashMap<IVec3,ChestState>,
        boxes:&mut crate::shulker_box::ShulkerBoxes,
        items:&ItemRegistry,
        active:&impl Fn(crate::chunk::ChunkPos)->bool,
        changed_inventory:&mut Vec<IVec3>,
    ) -> u32 {
        let mut positions:Vec<_>=self.nodes.keys().copied().filter(|p|
            active(crate::chunk::ChunkPos::from_world(p.x,p.z)) && world.get_block(*p)==HOPPER
        ).collect();
        positions.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        let mut moved=0;
        for pos in positions {
            let Some(node)=self.nodes.get_mut(&pos) else { continue; };
            #[cfg(feature="qa-common-hopper-native")]
            if node.common_hopper.is_some(){continue;}
            if node.hopper_cooldown>0 {
                node.hopper_cooldown-=1;
                continue;
            }
            if crate::redstone::power_at(world,pos)>0 { continue; }
            let before=moved;
            let mut slots=node.hopper_slots_qa();
            let below=pos+IVec3::new(0,-1,0);
            if let Some(endpoint)=shulker_hopper_endpoint_slots(world,below,chests,boxes) {
                for slot in &mut slots {
                    if let Some(stack)=slot.filter(|&s|crate::shulker_box::valid_optional_contents(s,items)) {
                        let one=ItemStack {count:1,..stack};
                        if crate::item::add_to_slots(endpoint,one,items).is_none() {
                            *slot=(stack.count>1).then(||ItemStack {count:stack.count-1,..stack});
                            changed_inventory.push(below);
                            moved+=1;
                            break;
                        }
                    }
                }
            }
            let above=pos+IVec3::new(0,1,0);
            if let Some(endpoint)=shulker_hopper_endpoint_slots(world,above,chests,boxes) {
                for src in endpoint {
                    if let Some(stack)=src.filter(|&s|crate::shulker_box::valid_optional_contents(s,items)) {
                        let one=ItemStack {count:1,..stack};
                        if crate::item::add_to_slots(&mut slots,one,items).is_none() {
                            *src=(stack.count>1).then(||ItemStack {count:stack.count-1,..stack});
                            changed_inventory.push(above);
                            moved+=1;
                            break;
                        }
                    }
                }
            }
            if moved!=before {
                changed_inventory.push(pos);
                node.store_hopper_slots_qa(slots);
                node.hopper_cooldown=8;
            }
        }
        moved
    }

    /// Coloca uma pilha no começo da correia se há espaço e
    /// espaçamento. True se entrou inteira (sem perda/duplicação).
    pub fn belt_insert(&mut self, pos: IVec3, stack: ItemStack) -> bool {
        let Some(node) = self.nodes.get_mut(&pos) else { return false };
        if node.belt_items.len() >= BELT_CAPACITY {
            return false;
        }
        if node.belt_items.iter().any(|item| item.progress < 0.25) {
            return false;
        }
        node.belt_items.push(BeltItem { stack, progress: 0.0 });
        true
    }

    /// Tira 1 item do fim da correia (progresso >= 0,75), se houver.
    fn belt_take_end(&mut self, pos: IVec3, wanted: Option<ItemId>) -> Option<ItemStack> {
        let node = self.nodes.get_mut(&pos)?;
        let index = node
            .belt_items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.progress >= 0.75
                    && wanted.map(|w| w == item.stack.item).unwrap_or(true)
            })
            .max_by(|a, b| a.1.progress.total_cmp(&b.1.progress))
            .map(|(i, _)| i)?;
        let item = &mut node.belt_items[index];
        let taken = ItemStack { count: 1, ..item.stack };
        item.stack.count -= 1;
        if item.stack.count == 0 {
            node.belt_items.remove(index);
        }
        Some(taken)
    }

    fn tick_belts(
        &mut self,
        world: &World,
        chests: &mut HashMap<IVec3, ChestState>,
        furnaces: &mut HashMap<IVec3, FurnaceState>,
        registry: &ItemRegistry,
        report: &mut KineticTickReport,
    ) {
        let mut positions: Vec<IVec3> = self
            .nodes
            .keys()
            .copied()
            .filter(|pos| belt_facing(world.get_block(*pos)).is_some())
            .collect();
        // Da frente para trás ao longo de cada direção evita o item
        // atravessar duas correias no mesmo tick: ordena pela
        // coordenada no sentido contrário ao da viagem.
        positions.sort_by_key(|p| {
            let facing = belt_facing(world.get_block(*p)).unwrap_or(0);
            let (dx, dz) = crate::block::facing_offset(facing);
            (-(p.x * dx + p.z * dz), p.x, p.y, p.z)
        });
        for pos in positions {
            let facing = belt_facing(world.get_block(pos)).unwrap_or(0);
            let (dx, dz) = crate::block::facing_offset(facing);
            let speed = self.nodes.get(&pos).map(|n| n.speed_rpm).unwrap_or(0.0);
            if speed == 0.0 {
                continue;
            }
            // Blocos por segundo = |RPM|/32 (32 RPM = 1 bloco/s).
            let step = speed.abs() / REFERENCE_RPM * 0.05;
            let Some(mut items) = self
                .nodes
                .get_mut(&pos)
                .map(|n| std::mem::take(&mut n.belt_items))
            else {
                continue;
            };
            items.sort_by(|a, b| b.progress.total_cmp(&a.progress));
            let mut remaining: Vec<BeltItem> = Vec::new();
            for mut item in items {
                let ahead_cap = remaining
                    .last()
                    .map(|ahead: &BeltItem| ahead.progress - 0.25)
                    .unwrap_or(1.0);
                item.progress = (item.progress + step).min(ahead_cap.max(item.progress));
                if item.progress >= 1.0 {
                    let next = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
                    let next_block = world.get_block(next);
                    if belt_facing(next_block) == Some(facing) {
                        // Correia reta seguinte: entra com o excedente.
                        let moved_item = BeltItem {
                            stack: item.stack,
                            progress: item.progress - 1.0,
                        };
                        let can_enter = self
                            .nodes
                            .get(&next)
                            .map(|n| {
                                n.belt_items.len() < BELT_CAPACITY
                                    && !n.belt_items
                                        .iter()
                                        .any(|i| i.progress < moved_item.progress + 0.25)
                            })
                            .unwrap_or(false);
                        if can_enter {
                            if let Some(node) = self.nodes.get_mut(&next) {
                                node.belt_items.push(moved_item);
                            }
                            report.items_moved += item.stack.count as u32;
                            continue;
                        }
                        item.progress = 0.99;
                    } else if let Some(chest) = chests.get_mut(&next) {
                        let leftover = chest.add(item.stack, registry);
                        match leftover {
                            None => {
                                report.items_moved += item.stack.count as u32;
                                continue;
                            }
                            Some(left) => {
                                report.items_moved +=
                                    (item.stack.count - left.count) as u32;
                                item.stack = left;
                                item.progress = 0.99;
                            }
                        }
                    } else if KineticKind::from_block(next_block)
                        .map(|k| k.is_machine())
                        .unwrap_or(false)
                    {
                        let sent = self.insert_input(
                            world,
                            next,
                            item.stack,
                            item.stack.count,
                            registry,
                        );
                        if sent == item.stack.count {
                            report.items_moved += sent as u32;
                            continue;
                        }
                        if sent > 0 {
                            item.stack.count -= sent;
                            report.items_moved += sent as u32;
                        }
                        item.progress = 0.99;
                    } else if let Some(furnace) = furnaces.get_mut(&next) {
                        let slot = if smelt_recipe(item.stack.item).is_some() {
                            Some(&mut furnace.input)
                        } else if is_fuel(item.stack.item) {
                            Some(&mut furnace.fuel)
                        } else {
                            None
                        };
                        match slot {
                            Some(slot) => {
                                let sent =
                                    insert_into_slot(slot, item.stack, registry);
                                if sent == item.stack.count {
                                    report.items_moved += sent as u32;
                                    continue;
                                }
                                if sent > 0 {
                                    item.stack.count -= sent;
                                    report.items_moved += sent as u32;
                                }
                                item.progress = 0.99;
                            }
                            None => item.progress = 0.99,
                        }
                    } else {
                        // Fim da linha (ar, parede, correia perpendicular):
                        // o item espera no fim, sem cair nem sumir.
                        // Curva/subida ficam para depois, documentado.
                        item.progress = 0.99;
                    }
                }
                remaining.push(item);
            }
            if let Some(node) = self.nodes.get_mut(&pos) {
                node.belt_items = remaining;
            }
        }
    }
}

fn shulker_hopper_endpoint_slots<'a>(
    world:&'a mut World,pos:IVec3,chests:&'a mut HashMap<IVec3,ChestState>,
    boxes:&'a mut crate::shulker_box::ShulkerBoxes,
) -> Option<&'a mut [Option<ItemStack>]> {
    if !world.is_resident(pos) { return None; }
    let block=world.get_block(pos);
    if crate::dispenser::state(block).is_some(){
        // Only live registered machines have a real nine-slot inventory.
        // Never synthesize a container when the block or record is absent.
        world.dispensers.inventories.get_mut(&pos).map(|inv|&mut inv.slots[..])
    }else if block==crate::block::SHULKER_BOX_QA {
        boxes.placed_chest_mut(crate::shulker_box::BoxAnchor {dimension:world.dimension,pos})
            .map(|chest|&mut chest.slots[..])
    }else if crate::block::is_chest(block)||crate::barrel::is_barrel(block) {
        Some(&mut chests.entry(pos).or_default().slots[..])
    }else{None}
}

fn take_one(slot: &mut Option<ItemStack>, wanted: Option<ItemId>) -> Option<ItemStack> {
    let stack = (*slot)?;
    if wanted.map(|w| w != stack.item).unwrap_or(false) {
        return None;
    }
    let taken = ItemStack { count: 1, ..stack };
    *slot = if stack.count > 1 {
        Some(ItemStack { count: stack.count - 1, ..stack })
    } else {
        None
    };
    Some(taken)
}

/// Caixa visual dinâmica de um nó cinético: centro local, meia-extensão,
/// eixo e ângulo de rotação, tile. A casca desenha sem remesh do chunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KineticVisualBox {
    pub center: [f32; 3],
    pub half: [f32; 3],
    pub axis: u8,
    pub angle: f32,
    pub tile: u16,
}

/// Peças girando do nó (eixo, dentes da engrenagem, pás da roda, braço
/// da manivela, parte móvel da máquina, faixa rolando da correia).
/// Procedural e leve: no máximo 9 caixas por nó.
pub fn visual_boxes(
    block: BlockId,
    node: &KineticNodeState,
    time: f32,
) -> Vec<KineticVisualBox> {
    use crate::texture as tex;
    let Some(kind) = KineticKind::from_block(block) else {
        return Vec::new();
    };
    let axis = kinetic_axis(block).unwrap_or(1);
    let angle = node.angle;
    let mut out = Vec::new();
    let mut push = |center: [f32; 3], half: [f32; 3], angle: f32, tile: u16| {
        out.push(KineticVisualBox { center, half, axis, angle, tile });
    };
    match kind {
        KineticKind::Shaft => {
            // Barra ao longo do eixo + marcador para ver o giro.
            let mut half = [0.14, 0.14, 0.14];
            half[axis as usize] = 0.5;
            push([0.5, 0.5, 0.5], half, angle, tex::TILE_SHAFT);
            let mut marker = [0.5, 0.5, 0.5];
            let side = if axis == 1 { 0 } else { 1 };
            marker[side] = 0.68;
            push(marker, [0.09, 0.09, 0.09], angle, tex::TILE_GEAR);
        }
        KineticKind::Gear | KineticKind::LargeGear => {
            let radius = if kind == KineticKind::LargeGear { 0.48 } else { 0.40 };
            let mut half = [radius, radius, radius];
            half[axis as usize] = 0.14;
            push([0.5, 0.5, 0.5], half, angle, tex::TILE_GEAR);
            for i in 0..4 {
                let a = angle + i as f32 * std::f32::consts::FRAC_PI_2;
                let mut center = [0.5, 0.5, 0.5];
                let (u, v) = match axis {
                    0 => (1, 2),
                    1 => (0, 2),
                    _ => (0, 1),
                };
                center[u] += a.cos() * radius;
                center[v] += a.sin() * radius;
                push(center, [0.09, 0.09, 0.09], angle, tex::TILE_GEAR);
            }
        }
        KineticKind::Gearbox => {
            let mut half = [0.16, 0.16, 0.16];
            half[axis as usize] = 0.5;
            push([0.5, 0.5, 0.5], half, angle, tex::TILE_SHAFT);
        }
        KineticKind::Waterwheel => {
            let mut half = [0.48, 0.48, 0.48];
            half[axis as usize] = 0.16;
            push([0.5, 0.5, 0.5], half, angle, tex::TILE_WATERWHEEL);
            for i in 0..4 {
                let a = angle + i as f32 * std::f32::consts::FRAC_PI_2;
                let mut center = [0.5, 0.5, 0.5];
                let (u, v) = if axis == 0 { (1, 2) } else { (0, 1) };
                center[u] += a.cos() * 0.44;
                center[v] += a.sin() * 0.44;
                push(center, [0.10, 0.10, 0.10], angle, tex::TILE_WATERWHEEL);
            }
        }
        KineticKind::HandCrank => {
            let a = angle;
            push(
                [0.5 + a.cos() * 0.28, 0.72, 0.5 + a.sin() * 0.28],
                [0.08, 0.16, 0.08],
                0.0,
                tex::TILE_HAND_CRANK,
            );
        }
        KineticKind::ElectricMotor => {
            push([0.5, 0.5, 0.5], [0.18, 0.18, 0.5], angle, tex::TILE_SHAFT);
        }
        KineticKind::Millstone => {
            push([0.5, 0.78, 0.5], [0.38, 0.12, 0.38], angle, tex::TILE_MILLSTONE);
        }
        KineticKind::Press => {
            let drop = (angle.sin() * 0.5 + 0.5) * 0.35;
            push(
                [0.5, 0.82 - drop, 0.5],
                [0.30, 0.12, 0.30],
                0.0,
                tex::TILE_PRESS,
            );
        }
        KineticKind::Mixer => {
            push([0.5, 0.62, 0.5], [0.10, 0.30, 0.10], angle, tex::TILE_SHAFT);
            push(
                [0.5 + angle.cos() * 0.24, 0.38, 0.5 + angle.sin() * 0.24],
                [0.09, 0.09, 0.09],
                0.0,
                tex::TILE_MIXER,
            );
        }
        KineticKind::Saw => {
            push([0.5, 0.55, 0.5], [0.40, 0.40, 0.06], angle, tex::TILE_SAW);
        }
        KineticKind::Belt => {
            // Faixa clara rolando na direção da viagem.
            let facing = belt_facing(block).unwrap_or(0);
            let (dx, dz) = crate::block::facing_offset(facing);
            let scroll = (time * node.speed_rpm.abs() / REFERENCE_RPM).rem_euclid(1.0);
            let along = scroll - 0.5;
            push(
                [
                    0.5 + dx as f32 * along,
                    0.27,
                    0.5 + dz as f32 * along,
                ],
                [0.42, 0.03, 0.42],
                0.0,
                tex::TILE_BELT,
            );
        }
        KineticKind::Hopper => {}
    }
    out
}

/// Posição local (0..1) de um item na correia, para a casca desenhar.
pub fn belt_item_local(block: BlockId, progress: f32) -> [f32; 3] {
    let facing = belt_facing(block).unwrap_or(0);
    let (dx, dz) = crate::block::facing_offset(facing);
    [
        0.5 + dx as f32 * (progress - 0.5),
        0.38,
        0.5 + dz as f32 * (progress - 0.5),
    ]
}

// Referências para o compilador não reclamar de constantes usadas só
// na documentação dos IDs.
#[allow(dead_code)]
const _IDS: (BlockId, BlockId, BlockId, BlockId, BlockId, BlockId) =
    (SHAFT, GEAR, LARGE_GEAR, GEARBOX, WATERWHEEL, BELT);

#[cfg(test)]
mod box_hopper_tests {
    use super::*;
    use crate::{
        block::{CHEST,LEVER_OFF,LEVER_ON,STONE},
        dimension::Dimension,
        item::{ITEM_CHEST,ITEM_DIAMOND,ITEM_IRON_PICKAXE,ITEM_SHULKER_SHELL},
        shulker_box::{BoxAnchor,ShulkerBoxes},
    };

    fn p(y:i32)->IVec3 {IVec3::new(2,y,2)}
    fn anchor(y:i32)->BoxAnchor { BoxAnchor {dimension:Dimension::Overworld,pos:p(y)} }

    fn place_box(world:&mut World,boxes:&mut ShulkerBoxes,y:i32,items:&ItemRegistry) {
        let mut inputs=[Some(ItemStack::new(items,ITEM_SHULKER_SHELL,1)),
                        Some(ItemStack::new(items,ITEM_CHEST,1)),
                        Some(ItemStack::new(items,ITEM_SHULKER_SHELL,1))];
        let box_stack=boxes.craft_packed(&mut inputs,items).unwrap();
        boxes.place_from_slot(world,p(y),&mut Some(box_stack),items).unwrap();
    }

    #[test]
    fn funil_qa_passa_por_caixa_nos_dois_sentidos_e_preserva_durabilidade() {
        let items=ItemRegistry::new();
        let mut world=World::new(781);
        let mut boxes=ShulkerBoxes::default();
        for (y,id) in [(104,CHEST),(103,HOPPER),(102,STONE),(101,HOPPER),(100,CHEST)] {
            world.set_block_quiet(p(y),if y==102 {BlockId::AIR} else {id});
        }
        place_box(&mut world,&mut boxes,102,&items);
        let mut chests=HashMap::new();
        let mut top=ChestState::new();
        let pick=ItemStack {durability:Some(31),..ItemStack::new(&items,ITEM_IRON_PICKAXE,1)};
        top.slots[0]=Some(pick);
        top.slots[1]=Some(ItemStack::new(&items,ITEM_DIAMOND,3));
        chests.insert(p(104),top);
        let mut state=KineticState::default();
        for y in [103,101] {state.nodes.insert(p(y),KineticNodeState::default());}
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),1);
        assert_eq!(state.nodes[&p(103)].hopper_buffer,Some(pick));
        for _ in 0..8 {
            assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),0);
        }
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),2);
        let middle=boxes.at(anchor(102)).unwrap();
        assert_eq!(boxes.contents(middle).unwrap().slots[0],Some(pick));
        for _ in 0..80 { state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()); }
        assert!(chests[&p(104)].is_empty());
        assert!(boxes.contents(middle).unwrap().is_empty());
        assert!(state.nodes.values().all(|n|n.hopper_buffer.is_none()));
        let end=&chests[&p(100)];
        assert_eq!(end.slots[0],Some(pick));
        assert_eq!(end.slots[1],Some(ItemStack::new(&items,ITEM_DIAMOND,3)));
    }

    #[test]
    fn funil_qa_bloqueia_sinal_chunk_recuado_caixa_interna_e_metadados_incompativeis() {
        let items=ItemRegistry::new();
        let mut world=World::new(782);
        let mut boxes=ShulkerBoxes::default();
        world.set_block_quiet(p(103),CHEST);
        world.set_block_quiet(p(102),HOPPER);
        place_box(&mut world,&mut boxes,101,&items);
        let id=boxes.at(anchor(101)).unwrap();
        let full=ItemStack::new(&items,ITEM_DIAMOND,64);
        for _ in 0..27 {assert!(boxes.insert(anchor(101),full,&items).is_none());}

        let mut input=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
                       Some(ItemStack::new(&items,ITEM_CHEST,1)),
                       Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let portable=boxes.craft_packed(&mut input,&items).unwrap();
        let mut upper=ChestState::new();
        upper.slots[0]=Some(portable);
        let mut named=ItemStack::new(&items,ITEM_DIAMOND,1);
        named.name=crate::item::ItemName::new("Amuleto");
        upper.slots[1]=Some(named);
        let mut chests=HashMap::from([(p(103),upper)]);
        let mut state=KineticState::default();
        let plain=ItemStack::new(&items,ITEM_DIAMOND,1);
        // Caixa cheia, único slot potencialmente mesclável tem nome
        // diferente; outros quatro slots já estão ocupados.
        state.nodes.insert(p(102),KineticNodeState {
            hopper_buffer:Some(plain),hopper_extra_qa:Some(Box::new([Some(full);4])),
            ..KineticNodeState::default()
        });
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),0);
        assert_eq!(state.nodes[&p(102)].hopper_buffer,Some(plain));
        assert_eq!(chests[&p(103)].slots[1],Some(named));
        assert_eq!(boxes.contents(id).unwrap().slots,[Some(full);27]);

        let lever=p(102)+IVec3::new(1,0,0);
        world.set_block_quiet(lever,LEVER_ON);
        assert!(crate::redstone::power_at(&world,p(102))>0);
        assert_eq!(boxes.extract_one(anchor(101),0).unwrap().count,1);
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),0);
        world.set_block_quiet(lever,LEVER_OFF);
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|false,&mut Vec::new()),0);
        assert_eq!(state.nodes[&p(102)].hopper_buffer,Some(plain));
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|true,&mut Vec::new()),2);
        assert_eq!(boxes.contents(id).unwrap().slots[0],Some(full));
        assert_eq!(state.nodes[&p(102)].hopper_buffer,Some(named));
        assert_eq!(chests[&p(103)].slots[0],Some(portable));
        assert_eq!(chests[&p(103)].slots[1],None);
    }

    #[test]
    fn funil_qa_reabre_com_item_na_travessia_e_entrega_uma_vez() {
        use crate::save::{self,SaveExtras,shulker_box_profile as profile};
        let items=ItemRegistry::new();
        let mut world=World::new(783);
        let mut tech=crate::tech::TechState::new();
        let mut boxes=ShulkerBoxes::default();
        world.set_block_quiet(p(103),CHEST);
        world.set_block_quiet(p(102),HOPPER);
        place_box(&mut world,&mut boxes,101,&items);
        let id=boxes.at(anchor(101)).unwrap();
        let mut top=ChestState::new();
        let pick=ItemStack {durability:Some(22),name:crate::item::ItemName::new("Ponta"),
            ..ItemStack::new(&items,ITEM_IRON_PICKAXE,1)};
        top.slots[0]=Some(pick);
        let mut chests=HashMap::from([(p(103),top)]);
        tech.ensure_kinetic(p(102));
        assert_eq!(tech.tick_shulker_qa(&mut world,&mut chests,&mut boxes,0.05,&items,|_|true).items_moved,1);
        assert!(chests[&p(103)].is_empty());
        assert_eq!(tech.kinetic.nodes[&p(102)].hopper_buffer,Some(pick));
        let extras=SaveExtras {furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(&tech),
            village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let inner=save::game_to_bytes_dimensions(world.seed,&world,None,&extras,&[]);
        let sealed=profile::seal(&inner,&boxes,&[],&items).unwrap();
        let (mut loaded,mut boxes)=profile::open(&sealed,&items).unwrap();
        assert_eq!(loaded.tech.kinetic.nodes[&p(102)].hopper_buffer,Some(pick));
        for _ in 0..40 {
            loaded.tech.tick_shulker_qa(&mut loaded.world,&mut loaded.chests,&mut boxes,0.05,&items,|_|true);
        }
        assert_eq!(boxes.contents(id).unwrap().slots.iter().flatten().copied().collect::<Vec<_>>(),[pick]);
        assert!(loaded.tech.kinetic.nodes[&p(102)].hopper_buffer.is_none());
    }


    #[test]
    fn funil_qa_cinco_slots_preserva_pilhas_distintas_na_reabertura() {
        use crate::save::{self,SaveExtras,shulker_box_profile as profile};
        let items=ItemRegistry::new();
        let mut world=World::new(784);
        let mut tech=crate::tech::TechState::new();
        let mut boxes=ShulkerBoxes::default();
        let hopper=p(103);
        let source=p(104);
        world.set_block_quiet(source,CHEST);
        world.set_block_quiet(hopper,HOPPER);
        place_box(&mut world,&mut boxes,100,&items);
        let mut chest=ChestState::new();
        let expected:[ItemStack;6]=std::array::from_fn(|i|ItemStack {
            name:crate::item::ItemName::new(&format!("Pedra {}",i+1)),
            ..ItemStack::new(&items,ITEM_DIAMOND,1)
        });
        for (dst,stack) in chest.slots.iter_mut().zip(expected) { *dst=Some(stack); }
        let mut chests=HashMap::from([(source,chest)]);
        tech.ensure_kinetic(hopper);
        for _ in 0..70 {tech.tick_shulker_qa(&mut world,&mut chests,&mut boxes,0.05,&items,|_|true);}
        assert_eq!(tech.kinetic.nodes[&hopper].hopper_slots_qa(),
            [Some(expected[0]),Some(expected[1]),Some(expected[2]),Some(expected[3]),Some(expected[4])]);
        assert_eq!(chests[&source].slots[5],Some(expected[5]));
        let extras=SaveExtras {furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(&tech),village:None,endgame:None,
            structures:None,brewing:None,wither:None,beacons:None};
        let inner=save::game_to_bytes_dimensions(world.seed,&world,None,&extras,&[]);
        let old=profile::seal(&inner,&boxes,&[],&items).unwrap();
        assert_eq!(save::save_version_of(&old),Some(36));
        assert_eq!(profile::seal_with_hoppers(&inner,&boxes,&[],&[],&items).unwrap(),old);
        let (migrated,_)=profile::open(&old,&items).unwrap();
        assert_eq!(migrated.tech.kinetic.nodes[&hopper].hopper_slots_qa(),[Some(expected[0]),None,None,None,None]);
        let rows=profile::collect_hopper_extensions([(&world,&tech)]).unwrap();
        assert_eq!(rows.len(),1);
        let bytes=profile::seal_with_hoppers(&inner,&boxes,&[],&rows,&items).unwrap();
        assert_eq!(save::save_version_of(&bytes),Some(37));
        assert!(save::game_from_bytes(&bytes).is_err());
        assert!(profile::seal_with_hoppers(&inner,&boxes,&[],&[rows[0],rows[0]],&items).is_err());
        let mut misplaced=rows[0];misplaced.pos=source;
        assert!(profile::seal_with_hoppers(&inner,&boxes,&[],&[misplaced],&items).is_err());
        let (mut model,mut boxes)=profile::open(&bytes,&items).unwrap();
        assert_eq!(model.tech.kinetic.nodes[&hopper].hopper_slots_qa(),tech.kinetic.nodes[&hopper].hopper_slots_qa());

        let dest=p(102);
        model.world.set_block_quiet(dest,CHEST);
        for _ in 0..90 {model.tech.tick_shulker_qa(&mut model.world,&mut model.chests,&mut boxes,0.05,&items,|_|true);}
        assert!(model.chests[&source].is_empty());
        assert_eq!(model.chests[&dest].slots.iter().flatten().count(),6);
        for stack in expected { assert!(model.chests[&dest].slots.contains(&Some(stack))); }
        assert_eq!(model.tech.kinetic.nodes[&hopper].hopper_slots_qa(),[None;5]);
        assert!(profile::collect_hopper_extensions([(&model.world,&model.tech)]).unwrap().is_empty());
    }

}

#[cfg(test)]
mod machine_hopper_endpoint_tests{
    use super::*;
    use crate::{block::{LEVER_ON,LEVER_OFF},dispenser::{self,Kind},item::{ITEM_IRON_PICKAXE,ITEM_DIAMOND,ITEM_STONE,ITEM_PAPER,ITEM_SHULKER_BOX},enchant::Enchantment};
    #[test]
    fn five_slots_machine_endpoints_push_pull_lock_cooldown_full_and_invalid(){
        let items=ItemRegistry::new();let mut world=World::new(783);
        let hp=IVec3::new(5,151,5);let below=hp+IVec3::new(0,-1,0);let above=hp+IVec3::new(0,1,0);let lock=hp+IVec3::new(1,0,0);
        world.set_block_quiet(hp,HOPPER);
        for (p,kind) in [(below,Kind::Dispenser),(above,Kind::Dropper)]{
            world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));
        }
        let mut pick=ItemStack::new(&items,ITEM_IRON_PICKAXE,1);pick.durability=Some(31);
        pick.name=crate::item::ItemName::new("Picareta QA");pick.enchants.set(Enchantment::Unbreaking,2);
        let paper=ItemStack{name:crate::item::ItemName::new("Papel QA"),..ItemStack::new(&items,ITEM_PAPER,1)};
        world.dispensers.inventories.get_mut(&above).unwrap().slots[0]=Some(paper);
        let mut state=KineticState::default();
        state.ensure_node(hp);state.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None,None,None,None,Some(pick)]);
        let mut chests=HashMap::new();let mut boxes=crate::shulker_box::ShulkerBoxes::default();
        let mut dirty=Vec::new();
        let tick=|state:&mut KineticState,world:&mut World,chests:&mut HashMap<IVec3,ChestState>,boxes:&mut crate::shulker_box::ShulkerBoxes,dirty:&mut Vec<IVec3>|{
            state.tick_shulker_hoppers(world,chests,boxes,&items,&|_|true,dirty)
        };
        assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),2);
        assert_eq!(dirty,vec![below,above,hp]);assert_eq!(state.nodes[&hp].hopper_slots_qa(),[Some(paper),None,None,None,None]);
        assert_eq!(world.dispensers.inventories[&below].slots[0],Some(pick));assert!(world.dispensers.inventories[&above].slots[0].is_none());
        for _ in 0..8{dirty.clear();assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),0);assert!(dirty.is_empty());}
        dirty.clear();assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),1);
        assert_eq!(dirty,vec![below,hp]);assert_eq!(world.dispensers.inventories[&below].slots[1],Some(paper));
        assert_eq!(state.nodes[&hp].hopper_slots_qa(),[None;5]);
        world.set_block_quiet(lock,LEVER_ON);world.dispensers.inventories.get_mut(&above).unwrap().slots[0]=Some(pick);
        for _ in 0..10{dirty.clear();assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),0);assert!(dirty.is_empty());}
        assert_eq!(world.dispensers.inventories[&above].slots[0],Some(pick));assert_eq!(state.nodes[&hp].hopper_cooldown,0);
        world.set_block_quiet(lock,LEVER_OFF);
        let full=Some(ItemStack::new(&items,ITEM_STONE,64));world.dispensers.inventories.get_mut(&below).unwrap().slots.fill(full);
        let filled=Some(ItemStack::new(&items,ITEM_DIAMOND,64));state.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([filled;5]);
        dirty.clear();assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),0);assert!(dirty.is_empty());
        assert_eq!(world.dispensers.inventories[&below].slots,[full;9]);assert_eq!(world.dispensers.inventories[&above].slots[0],Some(pick));
        assert_eq!(state.nodes[&hp].hopper_slots_qa(),[filled;5]);
        // A packed/unsupported shulker item cannot enter this endpoint;
        // missing machine record or inactive/out-of-range cell is not a chest.
        let invalid=ItemStack::new(&items,ITEM_SHULKER_BOX,1);
        world.dispensers.inventories.get_mut(&above).unwrap().slots[0]=Some(invalid);
        world.dispensers.inventories.remove(&below);
        state.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None,None,None,None,Some(pick)]);
        dirty.clear();assert_eq!(tick(&mut state,&mut world,&mut chests,&mut boxes,&mut dirty),0);assert!(dirty.is_empty());
        assert_eq!(world.dispensers.inventories[&above].slots[0],Some(invalid));assert_eq!(state.nodes[&hp].hopper_slots_qa()[4],Some(pick));
        assert!(shulker_hopper_endpoint_slots(&mut world,IVec3::new(5,-1,5),&mut chests,&mut boxes).is_none());
        assert_eq!(state.tick_shulker_hoppers(&mut world,&mut chests,&mut boxes,&items,&|_|false,&mut dirty),0);assert!(dirty.is_empty());
        assert!(chests.is_empty());
        println!("HOPPER_MACHINE_ENDPOINT_CORE_OK push=2 pull=1 slot5=1 cooldown=8 lock=1 full=2 invalid=1 missing=1 inactive=1 exact=1 dirty_only_move=1");
    }
}
