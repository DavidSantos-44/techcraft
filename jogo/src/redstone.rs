//! Redstone básico contido: pó que propaga 0–15 com queda por distância,
//! fontes (tocha, alavanca, botão) e saídas (lâmpada e pistão que empurra
//! até 12 blocos em linha) e repetidores direcionais. Sem comparador/observador ainda.
//!
//! Modelo simplificado e documentado, no espírito do clássico:
//! - fonte ligada emite 15 para os 6 vizinhos;
//! - fio recebe o maior entre fonte vizinha (15) e fio vizinho − 1,
//!   inclusive fio um degrau acima/abaixo na diagonal (escadinha);
//! - lâmpada/pistão ligam se algum vizinho emite > 0;
//! - condução por um cubo opaco: repetidor é forte, pó é fraco;
//! - tocha de chão inverte o apoio em dois ticks de jogo, sem emitir nele;
//!   tocha de parede e burnout ainda não simulados.
//!
//! Atualização localizada por fila com orçamento por tick: editar um
//! bloco enfileira ele e os vizinhos; cada posição recalcula a partir dos
//! vizinhos, então o sinal converge (só cai com a distância) e nunca
//! entra em loop infinito. O que passar do orçamento fica para o próximo
//! tick. Estado (potência, alavanca, lâmpada, pistão) mora nas variantes
//! de bloco e persiste no chunk; só o timer do botão é runtime (save v4).

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use crate::block::{
    activator_rail_state, detector_rail_state, door_info, door_powered, door_block_with_power, facing_offset, is_wire, piston_block, piston_info,
    powered_rail_state, rail_connection, rail_shape_at, wire_block, wire_power, BlockId, AIR,
    BUTTON_OFF, BUTTON_ON, LEVER_OFF, LEVER_ON, POWERED_RAIL_OFF,
    POWERED_RAIL_ON, repeater_block, repeater_state, RepeaterState, REPEATER_FIRST, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, REDSTONE_TORCH_OFF, REDSTONE_TORCH_ON, WATER,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE, SECTIONS_PER_CHUNK, SECTION_HEIGHT};
use crate::math::IVec3;
use crate::furnace::FurnaceState;
use crate::item::ItemRegistry;
use crate::block::{comparator_block,comparator_state,ComparatorState,COMPARATOR_FIRST,COMPARATOR_LAST};
use crate::minecart::DetectorContact;
use crate::world::World;

/// Atualizações processadas por tick (orçamento anti-engasgo).
pub const DEFAULT_BUDGET: usize = 1024;
/// Botão de pedra fica apertado por 1 s, como no clássico.
pub const BUTTON_SECS: f32 = 1.0;
pub const POWERED_RAIL_REACH: usize = 8;
pub const DETECTOR_RELEASE_TICKS: u32 = 20;
const DETECTOR_RELEASE_SECONDS: f64 = DETECTOR_RELEASE_TICKS as f64 / 20.0;
type Deadline = (u64, i32, i32, i32);

const NEIGHBORS: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

/// Este bloco é fonte ligada? Emite 15.
pub fn is_source_on(id: BlockId) -> bool {
    (id==crate::block::REDSTONE_BLOCK&&crate::block::qa_redstone_block_enabled())
        || id == LEVER_ON
        || id == BUTTON_ON
        || id == crate::jardim_palido::BUTTON_ON
        || id == crate::block::STONE_PLATE_ON
        || id == crate::jardim_palido::PLATE_ON
        || id == REDSTONE_TORCH_ON
        || id == crate::block::DETECTOR_RAIL_ON
        || id == crate::cobre::PARA_RAIOS_ON
}

// A face da tocha de chão que toca o apoio não emite. Mantém
// a regra atual das outras fontes, sem adicionar orientação a elas.
fn source_output_to(world:&World,id: BlockId, source: IVec3, target: IVec3) -> bool {
    #[cfg(feature="experimental-jukebox")]
    if id==crate::jukebox::JUKEBOX_BLOCK{return world.jukebox_redstone(source)>0;}
    let _=world;
    is_source_on(id) && (id != REDSTONE_TORCH_ON || target.y >= source.y)
}

fn torch_lit(id: BlockId) -> Option<bool> {
    match id {REDSTONE_TORCH_ON => Some(true), REDSTONE_TORCH_OFF => Some(false), _ => None}
}

// `None`: não substituir ausência de chunk por falta de energia.
// Apoio removido pertence ao caminho de queda/loot, não ao timer.
fn torch_target(world: &World, pos: IVec3) -> Option<bool> {
    let below = pos + IVec3::new(0,-1,0);
    let support = world.get_block(below);
    if !world.is_solid(below) { return None; }
    if !conductor(world, support) { return Some(true); }
    if solid_power(world, below, true) > 0 { return Some(false); }
    let known_sides = NEIGHBORS.iter().filter(|(_,y,_)| *y == 0)
        .all(|&(x,y,z)| world.is_resident(below + IVec3::new(x,y,z)));
    known_sides.then_some(true)
}

use crate::storage::ChestState;

#[derive(Clone,Copy)]
pub(crate) struct BoxComparator<'a> {
    pub boxes: &'a crate::shulker_box::ShulkerBoxes,
    pub kinetic: Option<&'a crate::kinetic::KineticState>,
    pub active: &'a dyn Fn(ChunkPos)->bool,
}

#[derive(Clone, Copy)]
struct ComparatorInventories<'a> {
    furnaces: &'a HashMap<IVec3, FurnaceState>,
    chests: Option<&'a HashMap<IVec3, ChestState>>,
    items: &'a ItemRegistry,
    shulker: Option<BoxComparator<'a>>,
    #[cfg(feature="qa-common-hopper-runtime")]
    common_hoppers:Option<(&'a crate::kinetic::KineticState,&'a dyn Fn(ChunkPos)->bool)>,
    #[cfg(feature="qa-common-hopper-brewing")]
    brewing:Option<&'a HashMap<IVec3,crate::alchemy::BrewingStandState>>,
}
type ComparatorContext<'a> = Option<ComparatorInventories<'a>>;
#[inline]
fn common_hopper_signal(ctx:ComparatorContext<'_>,w:&World,rear:IVec3,pos:IVec3)->Option<u8>{
    #[cfg(feature="qa-common-hopper-runtime")]
    {
        let ctx=ctx?;let (kinetic,active)=ctx.common_hoppers?;
        if !active(ChunkPos::from_world(rear.x,rear.z))||!active(ChunkPos::from_world(pos.x,pos.z))||!w.is_resident(rear){return None;}
        let slots=kinetic.nodes.get(&rear)?.common_hopper_slots()?;
        let weight=slots.iter().flatten().map(|&s|crate::item::analog_stack_weight(s,ctx.items)).sum();
        Some(crate::item::inventory_analog_signal(weight,5))
    }
    #[cfg(not(feature="qa-common-hopper-runtime"))]
    {let _=(ctx,w,rear,pos);None}
}


// Diodos só emitem na frente. O analógico nunca é elevado para 15
// pela abstração comum; reforçar potência é próprio do repetidor.
fn diode_output_to(id: BlockId, source: IVec3, target: IVec3) -> u8 {
    if crate::observer::state(id).is_some(){return crate::observer::output_to(id,source,target);}
    if source.y != target.y || !(COMPARATOR_FIRST.0..=COMPARATOR_LAST.0).contains(&id.0)
        && !(REPEATER_FIRST.0..=crate::block::REPEATER_LAST.0).contains(&id.0)
    { return 0; }
    let (facing,signal)=if let Some(state)=repeater_state(id) {
        (state.facing,if state.powered {15}else{0})
    } else if let Some(state)=comparator_state(id) {
        (state.facing,state.output)
    } else {return 0;};
    let (dx,dz)=facing_offset(facing);
    if source.x+dx==target.x && source.z+dz==target.z {signal}else{0}
}

pub fn comparator_evaluate(rear:u8,left:u8,right:u8,subtract:bool)->u8 {
    let side=left.max(right);
    if subtract {rear.saturating_sub(side)} else if rear>=side {rear}else{0}
}

fn comparator_target(world:&World,pos:IVec3,state:ComparatorState,ctx:ComparatorContext<'_>)->u8 {
    let (dx,dz)=facing_offset(state.facing);
    let rear=IVec3::new(pos.x-dx,pos.y,pos.z-dz);
    let id=world.get_block(rear);
    // A vanilla cake's seven bite states expose only rear analog input.
    // No redstone source flag, periodic scan or inventory is needed.
    let common_hopper=if crate::block::is_hopper_block(id){common_hopper_signal(ctx,world,rear,pos)}else{None};
    let rear_power=if crate::cobre::lampada_acesa(id)==Some(true){
        15
    }else if let Some(bites)=crate::block::cake_bites(id){
        2*(crate::cake::SLICES-bites)
    }else if crate::block::is_final_frame(id){
        // Empty or eyed frame overrides rear analog input, not weak/strong power.
        if id==crate::block::FINAL_FRAME_EYE{15}else{0}
    }else if cfg!(feature="experimental-jukebox") && id==crate::jukebox::JUKEBOX_BLOCK {
        #[cfg(feature="experimental-jukebox")]
        {world.jukebox_comparator(rear)}
        #[cfg(not(feature="experimental-jukebox"))]
        {0}
    } else if crate::dispenser::state(id).is_some(){ctx.and_then(|c|world.dispensers.inventories.get(&rear).map(|v|v.analog(c.items))).unwrap_or(0)}else if crate::bee::HivePose::from_id(id).is_some(){world.bees.hives.get(&rear).map_or(0,|h|h.honey)}else if id==crate::block::SHULKER_BOX_QA {
        ctx.and_then(|c| {
            let shulker = c.shulker?;
            let from=ChunkPos::from_world(rear.x,rear.z);
            let to=ChunkPos::from_world(pos.x,pos.z);
            if !(shulker.active)(from) || !(shulker.active)(to) || !world.is_resident(rear) {
                return None;
            }
            let anchor=crate::shulker_box::BoxAnchor {dimension:world.dimension,pos:rear};
            let box_id=shulker.boxes.at(anchor)?;
            let contents=shulker.boxes.contents(box_id)?;
            let weight=contents.slots.iter().flatten().map(|&s|crate::item::analog_stack_weight(s,c.items)).sum();
            Some(crate::item::inventory_analog_signal(weight,crate::storage::CHEST_SLOTS as u32))
        }).unwrap_or(0)
    } else if crate::block::is_hopper_block(id) && common_hopper.is_some(){
        common_hopper.unwrap()
    } else if id==crate::block::HOPPER && ctx.is_some_and(|c|c.shulker.is_some()) {
        ctx.and_then(|c| {
            let qa=c.shulker?;
            let from=ChunkPos::from_world(rear.x,rear.z);
            let to=ChunkPos::from_world(pos.x,pos.z);
            if !(qa.active)(from) || !(qa.active)(to) || !world.is_resident(rear) {
                return None;
            }
            let slots=qa.kinetic?.nodes.get(&rear)?.hopper_slots_qa();
            let weight=slots.iter().flatten().map(|&s|crate::item::analog_stack_weight(s,c.items)).sum();
            Some(crate::item::inventory_analog_signal(weight,5))
        }).unwrap_or(0)
    } else if cfg!(feature="qa-common-hopper-brewing")&&id==crate::block::BREWING_STAND {
        #[cfg(feature="qa-common-hopper-brewing")]
        {ctx.and_then(|c|c.brewing?.get(&rear).map(|b|{
            let weight=b.bottles.iter().copied().flatten().chain(b.ingredient).chain(b.fuel)
                .map(|s|crate::item::analog_stack_weight(s,c.items)).sum();
            crate::item::inventory_analog_signal(weight,5)
        })).unwrap_or(0)}
        #[cfg(not(feature="qa-common-hopper-brewing"))]
        {0}
    } else if crate::furnace::FurnaceKind::from_block(id).is_some() {
        ctx.and_then(|c| c.furnaces.get(&rear).map(|f| f.analog_signal(c.items))).unwrap_or(0)
    } else if crate::block::is_chest(id)||crate::barrel::is_barrel(id) {
        ctx.and_then(|c| Some(crate::storage::chest_analog_signal(world, rear, c.chests?, c.items)))
            .unwrap_or(0)
    } else if source_output_to(world,id,rear,pos) {15} else if conductor(world,id) {solid_power(world,rear,true)}
    else {wire_power(id).unwrap_or_else(||diode_output_to(id,rear,pos))};
    #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))]
    let rear_power=world.qa_shelf.as_ref().and_then(|s|s.analog_at(world,rear)).unwrap_or(rear_power);
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    let rear_power=world.qa_shelves_multi.as_ref().and_then(|m|m.signal(world,rear)).map(|s|s.unwrap_or(0)).unwrap_or(rear_power);
    #[cfg(feature="qa-composter-common-shape")]
    let rear_power=world.common_composter_state(rear).map(|s|s.comparator_signal()).unwrap_or(rear_power);
    #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))]
    let rear_power=world.qa_composter.as_ref().and_then(|s|s.analog(world,rear)).unwrap_or(rear_power);
    let rear_power=if rear_power<15 && conductor(world,id) {
        let behind=IVec3::new(rear.x-dx,rear.y,rear.z-dz);
        if world.get_block(behind).is_air() {
            rear_power.max(world.frame_analog_facing(behind,state.facing^1).unwrap_or(0))
        }else{rear_power}
    }else{rear_power};
    let lateral=|side| {
        let p=IVec3::new(pos.x+side*dz,pos.y,pos.z-side*dx);
        let id=world.get_block(p);
        if id==crate::block::REDSTONE_BLOCK&&crate::block::qa_redstone_block_enabled(){15}
        else{wire_power(id).unwrap_or_else(||diode_output_to(id,p,pos))}
    };
    comparator_evaluate(rear_power,lateral(-1),lateral(1),state.subtract)
}

fn repeater_input(world: &World, pos: IVec3, state: RepeaterState) -> bool {
    let (dx, dz) = facing_offset(state.facing);
    let source = IVec3::new(pos.x - dx, pos.y, pos.z - dz);
    let id = world.get_block(source);
    source_output_to(world,id,source,pos) || wire_power(id).unwrap_or(0) > 0 || diode_output_to(id, source, pos) > 0
        || conductor(world, id) && solid_power(world, source, true) > 0
}

/// Mesmo teste de lock para mundo vivo e captura de malha.
pub fn repeater_locked_at(get: impl Fn(IVec3) -> BlockId, pos: IVec3) -> bool {
    let Some(state) = repeater_state(get(pos)) else { return false; };
    let (dx, dz) = facing_offset(state.facing);
    [-1, 1].into_iter().any(|side| {
        let source = IVec3::new(pos.x + side * dz, pos.y, pos.z - side * dx);
        // Pó/alavanca na lateral não são sinais de bloqueio.
        let id=get(source);
        crate::observer::state(id).is_none()&&diode_output_to(id, source, pos) > 0
    })
}

pub fn repeater_locked(world: &World, pos: IVec3) -> bool {
    repeater_locked_at(|p| world.get_block(p), pos)
}

fn conductor(world: &World, id: BlockId) -> bool {
    let def = world.registry.get(id);
    def.solid && def.opaque && crate::block::is_full_cube(id) && (!can_read_redstone(id)||crate::dispenser::state(id).is_some()||crate::note_block::is_note(id))&&crate::observer::state(id).is_none()
}

fn connected_wire_side(world: &World, pos: IVec3, facing: u8) -> bool {
    let (dx, dz) = facing_offset(facing);
    let id = world.get_block(IVec3::new(pos.x + dx, pos.y, pos.z + dz));
    if let Some(rep) = repeater_state(id) {
        return rep.facing / 2 == facing / 2;
    }
    if let Some(comp)=comparator_state(id) {
        return comp.facing / 2 == facing / 2;
    }
    if let Some(s)=crate::observer::state(id){return s.facing==facing;}
    (id==crate::block::REDSTONE_BLOCK&&crate::block::qa_redstone_block_enabled())
        || is_wire(id) || matches!(id, LEVER_OFF | LEVER_ON | BUTTON_OFF | BUTTON_ON |
        REDSTONE_TORCH_ON | crate::block::REDSTONE_TORCH_OFF)
        || matches!(id, crate::jardim_palido::BUTTON_OFF | crate::jardim_palido::BUTTON_ON)
        || detector_rail_state(id).is_some()
        || crate::block::is_stone_plate(id)
        || matches!(id, crate::jardim_palido::PLATE_OFF | crate::jardim_palido::PLATE_ON)
}

fn wire_feeds_conductor(world: &World, source: IVec3, solid: IVec3) -> bool {
    if source.y != solid.y {
        return source.y == solid.y + 1;
    }
    let side = match (solid.x - source.x, solid.z - source.z) {
        (0,-1) => 0, (0,1) => 1, (1,0) => 2, (-1,0) => 3, _ => return false,
    };
    // O pó isolado usa a cruz padrão. A linha reta completa sua ponta
    // oposta; se há ligação perpendicular, exige braço explícito aqui.
    connected_wire_side(world, source, side)
        || !(connected_wire_side(world, source, side ^ 2)
            || connected_wire_side(world, source, side ^ 3))
}

fn solid_power(world: &World, pos: IVec3, allow_weak: bool) -> u8 {
    // A saída forte da tocha de chão alcança apenas o cubo acima.
    let below=pos+IVec3::new(0,-1,0);let below_id=world.get_block(below);
    if below_id == REDSTONE_TORCH_ON || crate::observer::output_to(below_id,below,pos)==15 { return 15; }
    // Placa fornece sinal forte somente ao suporte de baixo.
    let above=pos+IVec3::new(0,1,0);let above_id=world.get_block(above);
    if above_id == crate::block::STONE_PLATE_ON || above_id == crate::jardim_palido::PLATE_ON || crate::observer::output_to(above_id,above,pos)==15 { return 15; }
    let mut best = 0;
    for (dx, dy, dz) in NEIGHBORS {
        if dy != 0 && (!allow_weak || dy < 0) { continue; }
        let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
        let id = if dy>0{above_id}else{world.get_block(n)};
        #[cfg(feature="qa-cidade-ancestral")]
        if id == crate::cidade_ancestral::SENSOR { best=best.max(world.cidade.sinal(n)); }
        best=best.max(diode_output_to(id,n,pos));
        if best==15 {return 15;}
        if allow_weak {
            if let Some(power) = wire_power(id).filter(|&power| power > best) {
                if wire_feeds_conductor(world, n, pos) {
                    best = power;
                }
            }
        }
    }
    best
}

fn can_read_redstone(id: BlockId) -> bool {
    #[cfg(feature="qa-camaras")]
    if crate::camara_desafio::condutor(id) { return true; }
    is_wire(id) || repeater_state(id).is_some() || comparator_state(id).is_some() || powered_rail_state(id).is_some()
        || activator_rail_state(id).is_some() || piston_info(id).is_some()
        || crate::note_block::is_note(id) || crate::dispenser::state(id).is_some() || door_info(id).is_some() || torch_lit(id).is_some() || matches!(id, REDSTONE_LAMP_OFF | REDSTONE_LAMP_ON)
        || crate::cobre::is_lampada(id) || crate::cobre::is_alcapao(id)
}

/// Sinal que uma posição recebe dos vizinhos (0–15): maior fonte/fio
/// adjacente. É o que lâmpada e pistão enxergam.
pub fn power_at(world: &World, pos: IVec3) -> u8 {
    let mut best = 0u8;
    for (dx, dy, dz) in NEIGHBORS {
        let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
        let id = world.get_block(n);
        if source_output_to(world,id,n,pos) {return 15;}
        #[cfg(feature="qa-cidade-ancestral")]
        if id == crate::cidade_ancestral::SENSOR { best=best.max(world.cidade.sinal(n)); }
        best=best.max(diode_output_to(id,n,pos));
        if best==15 {return 15;}
        if let Some(p) = wire_power(id) {
            best = best.max(p);
        } else if conductor(world, id) {
            best = best.max(solid_power(world, n, true));
            if best == 15 { break; }
        }
    }
    best
}

/// Chunk frio não equivale a falta de sinal. Para apagar uma porta
/// energizada é preciso conhecer seus vizinhos e as entradas possíveis
/// dos condutores adjacentes, pela mesma pegada de `power_at`.
fn door_inputs_resident(world: &World, pos: IVec3) -> bool {
    let known = |p: IVec3| !(0..crate::chunk::WORLD_HEIGHT).contains(&p.y) || world.is_resident(p);
    NEIGHBORS.iter().all(|&(dx, dy, dz)| {
        let p = pos + IVec3::new(dx, dy, dz);
        known(p) && (!conductor(world, world.get_block(p)) ||
            NEIGHBORS.iter().filter(|(_, dy, _)| *dy >= 0)
                .all(|&(x,y,z)| known(p + IVec3::new(x,y,z))))
    })
}

/// Sinal direto ou até oito ligações reais entre trilhos energizáveis.
fn powered_rail_target(world: &World, position: IVec3) -> bool {
    if power_at(world, position) > 0 {
        return true;
    }
    let get = |[x, y, z]: [i32; 3]| world.get_block(IVec3::new(x, y, z));
    let start = [position.x, position.y, position.z];
    let shape = rail_shape_at(get, start);
    for first in shape.sides() {
        let (mut pos, mut lane, mut side) = (start, shape, first);
        for _ in 0..POWERED_RAIL_REACH {
            let Some((next, target)) = rail_connection(get, pos, lane, side) else {
                break;
            };
            let [x, y, z] = next;
            if powered_rail_state(get(next)).is_none() {
                break;
            }
            if power_at(world, IVec3::new(x, y, z)) > 0 {
                return true;
            }
            let back = side ^ 1;
            let [a, b] = target.sides();
            side = if a == back { b } else { a };
            pos = next;
            lane = target;
        }
    }
    false
}

/// Potência que o fio nesta posição deveria ter, olhando os vizinhos:
/// fonte adjacente dá 15, fio adjacente (inclusive na diagonal de um
/// degrau) dá a potência dele − 1.
fn wire_target_power(world: &World, pos: IVec3) -> u8 {
    let mut best = 0u8;
    for (dx, dy, dz) in NEIGHBORS {
        let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
        let id = world.get_block(n);
        if source_output_to(world,id,n,pos) {return 15;}
        #[cfg(feature="qa-cidade-ancestral")]
        if id == crate::cidade_ancestral::SENSOR { best=best.max(world.cidade.sinal(n)); }
        best=best.max(diode_output_to(id,n,pos));
        if best==15 {return 15;}
        if let Some(p) = wire_power(id) {
            best = best.max(p.saturating_sub(1));
        } else if conductor(world,id) {
            best=best.max(solid_power(world,n,false));
            if best==15 {return 15;}
        }
    }
    // Degrau: fio um bloco acima/abaixo e um para o lado propaga igual,
    // se o caminho não estiver tampado por bloco opaco.
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for dy in [1, -1] {
            let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
            if let Some(p) = wire_power(world.get_block(n)) {
                let cap = if dy > 0 {
                    IVec3::new(pos.x, pos.y + 1, pos.z)
                } else {
                    IVec3::new(pos.x + dx, pos.y, pos.z + dz)
                };
                if !world.registry.get(world.get_block(cap)).opaque {
                    best = best.max(p.saturating_sub(1));
                }
            }
        }
    }
    best
}

pub const PISTON_PUSH_LIMIT: usize = 12;

/// Somente estado íntegro no BlockId. Ausência da lista bloqueia,
/// incluindo qualquer inventário/tile entity, bloco composto ou tech.
fn piston_movable(id: BlockId) -> bool {
    if crate::bee::HivePose::from_id(id).is_some(){return false;}
    use crate::block as b;
    crate::note_block::is_note(id)||crate::observer::state(id).is_some()||b::is_log(id) || b::is_leaves(id)
        || (b::COAL_ORE.0..=b::DIAMOND_ORE.0).contains(&id.0)
        || (b::EMERALD_ORE.0..=b::DEEPSLATE_EMERALD_ORE.0).contains(&id.0)
        || matches!(id, b::GRASS | b::DIRT | b::STONE | b::SAND | b::GRAVEL
            | b::PLANKS | b::GLASS | b::COBBLESTONE | b::DEEPSLATE | b::SMOOTH_STONE
            | b::WOOL | b::WOOD_SLAB_DOUBLE | b::STONE_SLAB_DOUBLE
            | b::NETHERRACK | b::QUARTZ_ORE | b::GLOWSTONE | b::SOUL_SAND | b::MAGMA
            | b::CRIMSON_STEM | b::CRIMSON_LEAVES | b::QUARTZ_BLOCK
            | b::STONE_BRICKS | b::VOID_STONE | b::INFERNAL_BRICKS | b::SNOW_BLOCK
            | b::ICE | b::SANDSTONE | b::MOSSY_COBBLESTONE | b::SPRUCE_PLANKS
            | b::GOLD_BLOCK | b::DIAMOND_BLOCK | b::EMERALD_BLOCK | b::PUMPKIN
            | b::MELON_BLOCK | b::CRAFTING_TABLE)
}

fn piston_cell(base: IVec3, facing: u8, distance: usize) -> IVec3 {
    let (dx,dz) = facing_offset(facing);
    IVec3::new(base.x + dx * distance as i32, base.y, base.z + dz * distance as i32)
}

// Erro carrega o comprimento já examinado, incluindo o obstáculo.
fn piston_plan(world: &World, base: IVec3, facing: u8)
    -> Result<([BlockId; PISTON_PUSH_LIMIT], usize, Option<(IVec3,BlockId)>), usize>
{
    let mut blocks = [AIR; PISTON_PUSH_LIMIT];
    for distance in 1..=PISTON_PUSH_LIMIT+1 {
        let pos = piston_cell(base, facing, distance);
        if !world.is_resident(pos) { return Err(distance); }
        let id = world.get_block(pos);
        // Mesma água-fonte substituível do pistão anterior. Não movemos
        // armazenamento, lava, nem células de corrente como se fossem cubos.
        if id == AIR || id == WATER { return Ok((blocks, distance-1, None)); }
        if id==crate::block::DRAGON_EGG||crate::cocoa::State::from_id(id).is_some()||crate::sweet_berry::age(id).is_some()||crate::cave_vine::State::from_id(id).is_some(){
            return Ok((blocks,distance-1,Some((pos,id))));
        }
        if distance > PISTON_PUSH_LIMIT || !piston_movable(id) { return Err(distance); }
        blocks[distance-1] = id;
    }
    unreachable!()
}

/// Resolve a rede aderente de uma vez. Fora de QA, o pistão de linha
/// fica intocado. Neste candidato não move inventários, líquidos,
/// blocos desconhecidos, nem tenta puxar com pistão comum.
fn line_has_honey(world:&World,base:IVec3,facing:u8)->bool{
    for n in 1..=PISTON_PUSH_LIMIT{
        let id=world.get_block(piston_cell(base,facing,n));
        if id==crate::block::HONEY_BLOCK{return true;}
        if !piston_movable(id){return false;}
    }false
}
fn honey_adhesion_plan(world:&World,base:IVec3,facing:u8)
    ->Result<Vec<(IVec3,BlockId,IVec3)>,Vec<IVec3>>{
    let(dx,dz)=facing_offset(facing);let step=IVec3::new(dx,0,dz);
    let mut queued=VecDeque::from([base+step]);let mut seen=HashSet::new();let mut watch=Vec::new();let mut moves=Vec::new();
    while let Some(p)=queued.pop_front(){
        if !seen.insert(p){continue;}watch.push(p);
        if p==base||!world.is_resident(p){return Err(watch);}
        let id=world.get_block(p);if id==AIR{continue;}
        if moves.len()>=PISTON_PUSH_LIMIT||!(piston_movable(id)||id==crate::block::HONEY_BLOCK){return Err(watch);}
        let dest=p+step;moves.push((p,id,dest));queued.push_back(dest);
        if id==crate::block::HONEY_BLOCK{
            for offset in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,1,0),IVec3::new(0,-1,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)]{
                let q=p+offset;if q!=base{queued.push_back(q);}
            }
        }
    }
    Ok(moves)
}

#[derive(Debug)]
pub struct Redstone {
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    /// Botões apertados: posição → segundos restantes.
    button_timers: HashMap<IVec3, f32>,
    /// Portas pálidas seguradas abertas pela redstone (metade de
    /// baixo): a espécie não tem faixa energizada própria, então o
    /// estado "quem abriu" mora aqui. Não persiste no save: ao
    /// carregar, energia presente reabre; ausência deixa como está.
    pale_doors_held: HashSet<IVec3>,
    /// Cobre: portas/alçapões segurados pela redstone, lâmpadas
    /// com sinal presente (borda de subida alterna) — mesmo
    /// espírito das portas pálidas, sem persistir no save.
    cobre_portas_held: HashSet<IVec3>,
    cobre_alcapoes_held: HashSet<IVec3>,
    cobre_lampadas_held: HashSet<IVec3>,
    pub budget_per_tick: usize,
    detector_by_cart: HashMap<u32, IVec3>,
    detector_occupied: HashMap<IVec3, usize>,
    detector_timers: HashMap<IVec3, u64>,
    detector_deadlines: BTreeSet<Deadline>,
    detector_clock: f64,
    repeater_clock: f64,
    repeater_deadlines: BTreeSet<Deadline>,
    repeater_timers: HashMap<IVec3, (u64, BlockId)>,
    piston_blocked: HashMap<IVec3, (u8, usize)>,
    piston_waiting_on: HashMap<IVec3, Vec<IVec3>>,
    piston_edits: Vec<IVec3>,
    piston_eggs: Vec<IVec3>,
    honey_watches:HashMap<IVec3,Vec<IVec3>>,
    honey_moves:Vec<(IVec3,IVec3)>,
    dispense_events:Vec<(IVec3,crate::dispenser::Kind)>,
    note_events:Vec<crate::note_block::Play>,
    piston_plants: Vec<(IVec3,BlockId)>,
}

impl Default for Redstone {
    fn default() -> Self {
        Self::new()
    }
}

impl Redstone {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            queued: HashSet::new(),
            button_timers: HashMap::new(),
            pale_doors_held: HashSet::new(),
            cobre_portas_held: HashSet::new(),
            cobre_alcapoes_held: HashSet::new(),
            cobre_lampadas_held: HashSet::new(),
            budget_per_tick: DEFAULT_BUDGET,
            detector_by_cart: HashMap::new(),
            detector_occupied: HashMap::new(),
            detector_timers: HashMap::new(),
            detector_deadlines: BTreeSet::new(),
            detector_clock: 0.0,
            repeater_clock: 0.0,
            repeater_deadlines: BTreeSet::new(),
            repeater_timers: HashMap::new(),
            piston_blocked: HashMap::new(),
            piston_waiting_on: HashMap::new(),
            piston_edits: Vec::new(),
            piston_eggs: Vec::new(),
            honey_watches:HashMap::new(),honey_moves:Vec::new(),
            dispense_events:Vec::new(),note_events:Vec::new(),
            piston_plants: Vec::new(),
        }
    }

    pub fn pending(&self) -> usize {
        self.queue.len() + self.repeater_deadlines.len()
    }

    pub fn button_timers(&self) -> &HashMap<IVec3, f32> {
        &self.button_timers
    }

    pub fn restore_button_timers(&mut self, timers: HashMap<IVec3, f32>) {
        self.button_timers = timers;
    }

    fn enqueue(&mut self, pos: IVec3) {
        if self.queued.insert(pos) {
            self.queue.push_back(pos);
        }
    }

    /// Avisa que algo mudou aqui: enfileira a posição, os vizinhos e as
    /// diagonais de degrau (fio em escadinha enxerga o outro lado).
    pub fn notify(&mut self, pos: IVec3) {
        if let Some(waiting) = self.piston_waiting_on.get(&pos).cloned() {
            for piston in waiting { self.enqueue(piston); }
        }
        self.enqueue(pos);
        for (dx, dy, dz) in NEIGHBORS {
            self.enqueue(IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz));
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [1, -1] {
                self.enqueue(IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz));
            }
        }
    }

    pub fn notify_stone_plate(&mut self, pos: IVec3) {
        self.notify(pos);
        self.notify(pos + IVec3::new(0,-1,0));
    }

    fn notify_solid_receivers(&mut self, world: &World, conductor_pos: IVec3, weak_only: bool) {
        for (dx, dy, dz) in NEIGHBORS {
            let receiver = IVec3::new(conductor_pos.x+dx, conductor_pos.y+dy, conductor_pos.z+dz);
            let id = world.get_block(receiver);
            if can_read_redstone(id) && (!weak_only || !is_wire(id)) {
                self.enqueue(receiver);
            }
        }
    }

    fn notify_weak_wire_receivers(&mut self, world: &World, wire: IVec3) {
        // Reavalia saída física mesmo se outra edição só mudou a direção
        // do pó, mantendo a intensidade numérica intacta.
        for (dx,dy,dz) in NEIGHBORS {
            if dy > 0 { continue; }
            let pos = IVec3::new(wire.x+dx, wire.y+dy, wire.z+dz);
            if conductor(world, world.get_block(pos)) {
                self.notify_solid_receivers(world, pos, true);
            }
        }
    }

    /// Revalida uma borda quando a residência de um chunk muda.
    pub fn revalidate_powered_rails(&mut self, world: &World, center: ChunkPos) {
        if world.chunk(center).is_none() && !self.piston_blocked.is_empty() {
            let unloaded: Vec<_> = self.piston_blocked.keys().copied()
                .filter(|p| ChunkPos::from_world(p.x,p.z)==center).collect();
            for p in unloaded { self.clear_piston_watch(p); }
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                self.revalidate_powered_rail_chunk(world, center.offset(dx, dz), dx, dz);
            }
        }
    }

    /// Na abertura, cada seção residente é examinada só uma vez.
    pub fn revalidate_loaded_powered_rails(&mut self, world: &World) {
        for chunk in world.chunks() {
            self.revalidate_powered_rail_chunk(world, chunk.pos, 0, 0);
        }
    }

    fn revalidate_powered_rail_chunk(&mut self, world: &World, pos: ChunkPos, dx: i32, dz: i32) {
        let Some(chunk) = world.chunk(pos) else {
            return;
        };
        let mask = (1u64 << (POWERED_RAIL_OFF.0 % 64))
            | (1u64 << (POWERED_RAIL_ON.0 % 64))
            | (1u64 << (crate::block::ACTIVATOR_RAIL_OFF.0 % 64))
            | (1u64 << (crate::block::ACTIVATOR_RAIL_ON.0 % 64));
        let window = |d,span| match d {
            -1 => (CHUNK_SIZE - span)..CHUNK_SIZE,
            1 => 0..span,
            _ => 0..CHUNK_SIZE,
        };
        for section in 0..SECTIONS_PER_CHUNK {
            let summary = chunk.section_summary(section);
            let repeaters = 0xffff_ffffu64 << (REPEATER_FIRST.0 % 64);
            let comparator_present=summary.id_mask[5] & (!0u64 << (COMPARATOR_FIRST.0%64))!=0
                || summary.id_mask[6]!=0
                || summary.id_mask[7] & ((1u64<<((COMPARATOR_LAST.0%64)+1))-1)!=0;
            let wires_and_devices = ((1u64 << 18) - 1) << (crate::block::REDSTONE_WIRE.0 % 64)
                | ((1u64 << 14) - 1) << (REDSTONE_LAMP_OFF.0 % 64);
            let has_doors = summary.id_mask[0] & (0xffffu64 << 42) != 0
                || summary.id_mask[7] & (0xffffu64 << (crate::block::POWERED_DOOR_FIRST.0 % 64)) != 0;
            if summary.id_mask[POWERED_RAIL_OFF.0 as usize / 64] & mask == 0
                && summary.id_mask[REPEATER_FIRST.0 as usize / 64] & repeaters == 0
                && summary.id_mask[crate::block::REDSTONE_WIRE.0 as usize / 64] & wires_and_devices == 0
                && !comparator_present && !has_doors
                && !(world.seed==crate::note_block::QA_SEED&&summary.any_id(crate::note_block::is_note))
            {
                continue;
            }
            let devices = summary.id_mask[crate::block::PISTON.0 as usize / 64]
                & (((1u64 << 12) - 1) << (crate::block::PISTON.0 % 64));
            let normal_span = POWERED_RAIL_REACH as i32 + 1;
            let span = if devices != 0 { (PISTON_PUSH_LIMIT+1) as i32 } else { normal_span };
            let narrow_x = window(dx,normal_span);
            let narrow_z = window(dz,normal_span);
            let y0 = section as i32 * SECTION_HEIGHT;
            for y in y0..y0 + SECTION_HEIGHT {
                for z in window(dz,span) {
                    for x in window(dx,span) {
                        let id = chunk.get(x, y, z);
                        if can_read_redstone(id) && (piston_info(id).is_some()
                            || narrow_x.contains(&x) && narrow_z.contains(&z)) {
                            self.enqueue(IVec3::new(
                                pos.x * CHUNK_SIZE + x,
                                y,
                                pos.z * CHUNK_SIZE + z,
                            ));
                        }
                    }
                }
            }
        }
    }

    fn cancel_detector_release(&mut self, pos: IVec3) {
        if let Some(at) = self.detector_timers.remove(&pos) {
            self.detector_deadlines.remove(&(at, pos.x, pos.y, pos.z));
        }
    }

    fn arm_detector_release(&mut self, pos: IVec3) {
        self.cancel_detector_release(pos);
        let at = ((self.detector_clock + DETECTOR_RELEASE_SECONDS) * 1_000_000.0).round() as u64;
        self.detector_timers.insert(pos, at);
        self.detector_deadlines.insert((at, pos.x, pos.y, pos.z));
    }

    pub fn apply_detector_contacts(
        &mut self,
        world: &mut World,
        events: impl IntoIterator<Item = DetectorContact>,
    ) -> Vec<IVec3> {
        let mut changed = Vec::new();
        for event in events {
            let desired = event.cell.filter(|&p| {
                world.is_resident(p) && detector_rail_state(world.get_block(p)).is_some()
            });
            let old = self.detector_by_cart.get(&event.cart_id).copied();
            if old == desired {
                continue;
            }
            if let Some(old) = old {
                self.detector_by_cart.remove(&event.cart_id);
                if let Some(count) = self.detector_occupied.get_mut(&old) {
                    *count -= 1;
                    if *count == 0 {
                        self.detector_occupied.remove(&old);
                        if world.get_block(old) == crate::block::DETECTOR_RAIL_ON {
                            self.arm_detector_release(old);
                        }
                    }
                }
            }
            if let Some(pos) = desired {
                self.detector_by_cart.insert(event.cart_id, pos);
                *self.detector_occupied.entry(pos).or_insert(0) += 1;
                self.cancel_detector_release(pos);
                if world.get_block(pos) == crate::block::DETECTOR_RAIL_OFF {
                    world.set_block_quiet(pos, crate::block::DETECTOR_RAIL_ON);
                    changed.push(pos);
                    self.notify(pos);
                }
            }
        }
        changed
    }

    /// Chame depois de reconciliar contatos quando a coluna chegou:
    /// ON persistido sem nenhum carrinho é cache, não fonte válida.
    pub fn revalidate_detector_chunk(&mut self, world: &World, pos: ChunkPos) {
        let Some(chunk) = world.chunk(pos) else {
            return;
        };
        let id = crate::block::DETECTOR_RAIL_ON.0 as usize;
        for section in 0..SECTIONS_PER_CHUNK {
            if chunk.section_summary(section).id_mask[id / 64] & (1u64 << (id % 64)) == 0 {
                continue;
            }
            let y0 = section as i32 * SECTION_HEIGHT;
            for y in y0..y0 + SECTION_HEIGHT {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        if chunk.get(x, y, z) == crate::block::DETECTOR_RAIL_ON {
                            let pos = IVec3::new(pos.x * CHUNK_SIZE + x, y, pos.z * CHUNK_SIZE + z);
                            if !self.detector_occupied.contains_key(&pos) {
                                self.cancel_detector_release(pos);
                                self.enqueue(pos);
                            }
                        }
                    }
                }
            }
        }
    }

    fn tick_detector_timers(&mut self, world: &mut World, dt: f32, changed: &mut Vec<IVec3>) {
        if self.detector_deadlines.is_empty() {
            self.detector_clock = 0.0;
            return;
        }
        if dt.is_finite() && dt > 0.0 {
            self.detector_clock += f64::from(dt);
        }
        let now = (self.detector_clock * 1_000_000.0).round() as u64;
        while let Some(&(at, x, y, z)) = self.detector_deadlines.first() {
            if at > now {
                break;
            }
            let pos = IVec3::new(x, y, z);
            self.cancel_detector_release(pos);
            if world.get_block(pos) == crate::block::DETECTOR_RAIL_ON
                && !self.detector_occupied.contains_key(&pos)
            {
                world.set_block_quiet(pos, crate::block::DETECTOR_RAIL_OFF);
                changed.push(pos);
                self.notify(pos);
            }
        }
    }

    fn cancel_repeater(&mut self, pos: IVec3) {
        if let Some((at, _)) = self.repeater_timers.remove(&pos) {
            self.repeater_deadlines.remove(&(at, pos.x, pos.y, pos.z));
        }
    }

    fn queue_diode(&mut self, pos: IVec3, id: BlockId, delay: u8) {
        if self.repeater_timers.get(&pos).is_some_and(|&(_, pending)| pending == id) {
            return;
        }
        self.cancel_repeater(pos);
        let at = (self.repeater_clock * 1_000_000.0).round() as u64 + u64::from(delay) * 100_000;
        self.repeater_timers.insert(pos, (at, id));
        self.repeater_deadlines.insert((at, pos.x, pos.y, pos.z));
    }

    pub fn cycle_repeater(&mut self, world: &mut World, pos: IVec3) -> bool {
        let Some(state) = repeater_state(world.get_block(pos)) else { return false; };
        self.cancel_repeater(pos);
        world.set_block_quiet(pos, repeater_block(state.facing, state.delay % 4 + 1, state.powered));
        self.notify(pos);
        true
    }

    pub fn cycle_comparator(&mut self, world: &mut World, pos: IVec3,
        furnaces: &HashMap<IVec3, FurnaceState>, chests: &HashMap<IVec3, ChestState>,
        items: &ItemRegistry,
    ) -> bool {
        self.cycle_comparator_with_boxes(world,pos,furnaces,chests,items,None)
    }

    pub(crate) fn cycle_comparator_with_boxes(&mut self,world:&mut World,pos:IVec3,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,
        items:&ItemRegistry,shulker:Option<BoxComparator<'_>>,
    ) -> bool {
        let context=Some(ComparatorInventories{furnaces,chests:Some(chests),items,shulker,#[cfg(feature="qa-common-hopper-runtime")] common_hoppers:None,#[cfg(feature="qa-common-hopper-brewing")] brewing:None});
        self.cycle_comparator_context(world,pos,context)
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    pub(crate) fn cycle_comparator_with_common_hoppers(&mut self,world:&mut World,pos:IVec3,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,items:&ItemRegistry,
        shulker:Option<BoxComparator<'_>>,kinetic:&crate::kinetic::KineticState,active:&dyn Fn(ChunkPos)->bool)->bool{
        let context=Some(ComparatorInventories{furnaces,chests:Some(chests),items,shulker,common_hoppers:Some((kinetic,active)),#[cfg(feature="qa-common-hopper-brewing")] brewing:None});
        self.cycle_comparator_context(world,pos,context)
    }
    #[cfg(feature="qa-common-hopper-brewing")]
    pub(crate) fn cycle_comparator_with_common_brewing(&mut self,world:&mut World,pos:IVec3,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,items:&ItemRegistry,
        shulker:Option<BoxComparator<'_>>,kinetic:&crate::kinetic::KineticState,active:&dyn Fn(ChunkPos)->bool,
        brewing:&HashMap<IVec3,crate::alchemy::BrewingStandState>)->bool{
        let context=Some(ComparatorInventories{furnaces,chests:Some(chests),items,shulker,common_hoppers:Some((kinetic,active)),brewing:Some(brewing)});
        self.cycle_comparator_context(world,pos,context)
    }
    fn cycle_comparator_context(&mut self,world:&mut World,pos:IVec3,context:ComparatorContext<'_>)->bool{
        let old = world.get_block(pos);
        let Some(mut state) = comparator_state(old) else { return false; };
        state.subtract = !state.subtract;
        // O clique muda a saída própria no ato. Os vizinhos recebem um
        // evento normal; não avançamos os relógios deles dentro do clique.
        let target = comparator_target(world, pos, state, context);
        let next = comparator_block(state.facing, state.subtract, target);
        world.set_block_quiet(pos, next);
        if let Some((_, expected)) = self.repeater_timers.get_mut(&pos) {
            if *expected == old { *expected = next; }
        }
        if target != state.output { self.notify(pos); }
        true
    }

    /// Evento pós-commit do forno. Só observa os quatro vizinhos que
    /// realmente leem esta face; não enfileira os fios do entorno.
    pub fn notify_furnace_inventory(&mut self,world:&World,source:IVec3) {
        for facing in 0..4u8 {
            let (dx,dz)=facing_offset(facing);
            let p=IVec3::new(source.x+dx,source.y,source.z+dz);
            if comparator_state(world.get_block(p)).is_some_and(|state|state.facing==facing) {
                self.enqueue(p);
            }
        }
    }

    /// Inventário alterado ou dupla formada/desfeita. Quem lê a outra
    /// metade recebe o mesmo evento sem esperar abertura do recipiente.
    pub fn notify_chest_inventory(&mut self, world: &World, pos: IVec3) {
        self.notify_furnace_inventory(world, pos);
        if let Some((mate, _)) = crate::storage::break_chest_survivor(pos, |p|
            crate::storage::chest_pose(world.get_block(p)))
        {
            self.notify_furnace_inventory(world, mate);
        }
    }

    fn tick_repeaters(&mut self, world: &mut World, dt: f32, changed: &mut Vec<IVec3>,
        ctx:ComparatorContext<'_>, budget:usize) -> usize {
        if self.repeater_deadlines.is_empty() {
            self.repeater_clock = 0.0;
            return 0;
        }
        if dt.is_finite() && dt > 0.0 {
            self.repeater_clock += f64::from(dt);
        }
        let now = (self.repeater_clock * 1_000_000.0).round() as u64;
        // Cada transição vencida é paga no orçamento; o resto aguarda.
        let mut used = 0;
        while used < budget {
            let Some(&(at, x, y, z)) = self.repeater_deadlines.first() else { break; };
            if at > now { break; }
            used += 1;
            let pos = IVec3::new(x, y, z);
            let expected = self.repeater_timers[&pos].1;
            self.cancel_repeater(pos);
            let id = world.get_block(pos);
            if !world.is_resident(pos) || id != expected || repeater_locked(world, pos) {
                continue;
            }
            if let Some(lit) = torch_lit(id) {
                if let Some(next) = torch_target(world, pos).filter(|&next| next != lit) {
                    world.set_block(pos, if next { REDSTONE_TORCH_ON } else { REDSTONE_TORCH_OFF });
                    changed.push(pos);
                    self.notify(pos);
                }
                continue;
            }
            if let Some(state)=comparator_state(id) {
                let target=comparator_target(world,pos,state,ctx);
                if target!=state.output {
                    world.set_block_quiet(pos,comparator_block(state.facing,state.subtract,target));
                    changed.push(pos);
                    self.notify(pos);
                }
                continue;
            }
            let Some(state)=repeater_state(id) else {continue;};
            // Uma borda de subida que já disparou o atraso produz um pulso
            // mesmo se a entrada baixou; uma queda se cancela se a entrada
            // voltou a subir antes de vencer.
            if !state.powered || !repeater_input(world, pos, state) {
                world.set_block_quiet(pos, repeater_block(state.facing, state.delay, !state.powered));
                changed.push(pos);
                self.notify(pos);
            }
        }
        used
    }

    /// Alterna a alavanca nesta posição. Devolve o novo estado.
    pub fn toggle_lever(&mut self, world: &mut World, pos: IVec3) -> Option<bool> {
        let next = match world.get_block(pos) {
            LEVER_OFF => LEVER_ON,
            LEVER_ON => LEVER_OFF,
            _ => return None,
        };
        world.set_block(pos, next);
        self.notify(pos);
        Some(next == LEVER_ON)
    }

    /// Inicia um pulso somente se estiver solto; cliques durante o
    /// pulso não alteram o prazo ou notificam o circuito.
    pub fn press_button(&mut self, world: &mut World, pos: IVec3) -> bool {
        match world.get_block(pos) {
            BUTTON_OFF => {
                world.set_block(pos, BUTTON_ON);
                self.button_timers.insert(pos, BUTTON_SECS);
                self.notify(pos);
                true
            }
            // Botão de madeira pálida: pulso mais longo (1,5 s).
            x if x == crate::jardim_palido::BUTTON_OFF => {
                world.set_block(pos, crate::jardim_palido::BUTTON_ON);
                self.button_timers.insert(pos, 1.5);
                self.notify(pos);
                true
            }
            _ => false,
        }
    }

    /// Avança a simulação: timers de botão + até `budget_per_tick`
    /// atualizações da fila. Devolve as posições que mudaram de bloco
    /// (para a casca pedir remesh localizado).
    pub fn tick(&mut self, world: &mut World, dt: f32) -> Vec<IVec3> {
        self.tick_inner(world,dt,None)
    }
    pub fn tick_for_furnaces(&mut self,world:&mut World,dt:f32,
        furnaces:&HashMap<IVec3,FurnaceState>,items:&ItemRegistry)->Vec<IVec3>
    {
        self.tick_inner(world,dt,Some(ComparatorInventories { furnaces, chests: None, items, shulker:None, #[cfg(feature="qa-common-hopper-runtime")] common_hoppers:None,#[cfg(feature="qa-common-hopper-brewing")] brewing:None }))
    }
    pub fn tick_for_containers(&mut self, world: &mut World, dt: f32,
        furnaces: &HashMap<IVec3, FurnaceState>, chests: &HashMap<IVec3, ChestState>,
        items: &ItemRegistry) -> Vec<IVec3>
    {
        self.tick_with_shulker_boxes(world,dt,furnaces,chests,items,None)
    }

    pub(crate) fn tick_with_shulker_boxes(&mut self,world:&mut World,dt:f32,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,
        items:&ItemRegistry,shulker:Option<BoxComparator<'_>>,
    ) -> Vec<IVec3> {
        self.tick_inner(world,dt,Some(ComparatorInventories {furnaces,chests:Some(chests),items,shulker,#[cfg(feature="qa-common-hopper-runtime")] common_hoppers:None,#[cfg(feature="qa-common-hopper-brewing")] brewing:None}))
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    pub(crate) fn tick_with_common_hoppers(&mut self,world:&mut World,dt:f32,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,items:&ItemRegistry,
        shulker:Option<BoxComparator<'_>>,kinetic:&crate::kinetic::KineticState,active:&dyn Fn(ChunkPos)->bool,
    )->Vec<IVec3>{
        self.tick_inner(world,dt,Some(ComparatorInventories{furnaces,chests:Some(chests),items,shulker,common_hoppers:Some((kinetic,active)),#[cfg(feature="qa-common-hopper-brewing")] brewing:None}))
    }
    #[cfg(feature="qa-common-hopper-brewing")]
    pub(crate) fn tick_with_common_brewing(&mut self,world:&mut World,dt:f32,
        furnaces:&HashMap<IVec3,FurnaceState>,chests:&HashMap<IVec3,ChestState>,items:&ItemRegistry,
        shulker:Option<BoxComparator<'_>>,kinetic:&crate::kinetic::KineticState,active:&dyn Fn(ChunkPos)->bool,
        brewing:&HashMap<IVec3,crate::alchemy::BrewingStandState>)->Vec<IVec3>{
        self.tick_inner(world,dt,Some(ComparatorInventories{furnaces,chests:Some(chests),items,shulker,common_hoppers:Some((kinetic,active)),brewing:Some(brewing)}))
    }
    fn tick_observers(&mut self,world:&mut World,dt:f32,changed:&mut Vec<IVec3>,budget:usize)->usize{
        use crate::observer as o;
        world.observers.advance(dt);
        // A ocupação dos frascos atualiza no tick de simulação; uma
        // troca ida/volta antes dele não mudou o estado observado.
        world.flush_observer_brewing();
        let mut used=0;
        while used<budget {
            let Some(p)=world.observers.take_due()else{break;};used+=1;
            let Some(s)=o::state(world.get_block(p))else{continue;};
            // O evento aguarda dois ticks de jogo, e não muda seu prazo
            // se a entrada voltar ou mudar de novo. Durante ON, ignora.
            world.set_block_quiet(p,o::block(s.facing,!s.powered));
            if !s.powered{world.observers.schedule(p);}
            changed.push(p);self.notify(p);
        }
        // Atualiza os receptores indiretos na saída forte (em 6 faces).
        let mut dirty:Vec<_>=std::mem::take(&mut world.observers.dirty_outputs).into_iter().collect();
        dirty.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        for p in dirty{
            self.enqueue(p);
            if conductor(world,world.get_block(p)){self.notify_solid_receivers(world,p,false);}
        }
        used
    }

    fn tick_inner(&mut self,world:&mut World,dt:f32,ctx:ComparatorContext<'_>)->Vec<IVec3> {
        let mut changed = Vec::new();
        self.dispense_events.clear();self.note_events.clear();
        world.dispensers.advance(dt);
        let mut machine_work=0;
        while machine_work<self.budget_per_tick {
            let Some((p,kind))=world.dispensers.take_due()else{break;};machine_work+=1;
            if crate::dispenser::state(world.get_block(p)).is_some_and(|s|s.kind==kind) {
                self.dispense_events.push((p,kind));
            }
        }
        self.piston_edits.clear();
        self.tick_detector_timers(world, dt, &mut changed);
        let observer_work=self.tick_observers(world,dt,&mut changed,self.budget_per_tick-machine_work);
        let repeater_work = self.tick_repeaters(world, dt, &mut changed,ctx,self.budget_per_tick.saturating_sub(observer_work+machine_work));
        // Botões vencidos desligam.
        let expired: Vec<IVec3> = self
            .button_timers
            .iter_mut()
            .filter_map(|(pos, left)| {
                *left -= dt;
                if *left <= 0.0 {
                    Some(*pos)
                } else {
                    None
                }
            })
            .collect();
        for pos in expired {
            self.button_timers.remove(&pos);
            if world.get_block(pos) == BUTTON_ON {
                world.set_block(pos, BUTTON_OFF);
                changed.push(pos);
                self.notify(pos);
            } else if world.get_block(pos) == crate::jardim_palido::BUTTON_ON {
                world.set_block(pos, crate::jardim_palido::BUTTON_OFF);
                changed.push(pos);
                self.notify(pos);
            }
        }

        let mut budget = self.budget_per_tick.saturating_sub(repeater_work+observer_work+machine_work);
        while budget > 0 {
            let Some(pos) = self.queue.pop_front() else {
                break;
            };
            self.queued.remove(&pos);
            budget -= 1;
            if self.update_position(world, pos, &mut changed,ctx) {
                // Mudou: os vizinhos precisam recalcular.
                self.notify(pos);
            }
        }
        changed
    }

    pub(crate) fn take_note_events(&mut self)->Vec<crate::note_block::Play>{std::mem::take(&mut self.note_events)}
    pub(crate) fn take_dispense_events(&mut self)->Vec<(IVec3,crate::dispenser::Kind)>{std::mem::take(&mut self.dispense_events)}

    /// Apenas eventos do pistão deste tick, para reavaliar fluido e apoio
    /// sem avisar a cada estágio de intensidade de um fio.
    pub fn piston_edits(&self) -> &[IVec3] { &self.piston_edits }
    pub(crate) fn take_piston_eggs(&mut self) -> Vec<IVec3> { std::mem::take(&mut self.piston_eggs) }
    pub(crate) fn take_piston_plants(&mut self)->Vec<(IVec3,BlockId)>{std::mem::take(&mut self.piston_plants)}

    pub(crate) fn take_honey_moves(&mut self)->Vec<(IVec3,IVec3)>{std::mem::take(&mut self.honey_moves)}
    fn clear_piston_watch(&mut self, base: IVec3) {
        if let Some(positions)=self.honey_watches.remove(&base){
            for pos in positions{if let Some(watches)=self.piston_waiting_on.get_mut(&pos){
                watches.retain(|&other|other!=base);if watches.is_empty(){self.piston_waiting_on.remove(&pos);}
            }}
        }
        if let Some((facing,len)) = self.piston_blocked.remove(&base) {
            for distance in 1..=len {
                let pos = piston_cell(base,facing,distance);
                if let Some(watches) = self.piston_waiting_on.get_mut(&pos) {
                    watches.retain(|&other| other != base);
                    if watches.is_empty() { self.piston_waiting_on.remove(&pos); }
                }
            }
        }
    }

    fn watch_piston(&mut self, base: IVec3, facing: u8, len: usize) {
        if self.piston_blocked.get(&base)==Some(&(facing,len)) { return; }
        self.clear_piston_watch(base);
        self.piston_blocked.insert(base,(facing,len));
        for distance in 1..=len {
            self.piston_waiting_on.entry(piston_cell(base,facing,distance)).or_default().push(base);
        }
    }

    fn watch_honey(&mut self,base:IVec3,positions:Vec<IVec3>){
        self.clear_piston_watch(base);
        for &p in &positions{self.piston_waiting_on.entry(p).or_default().push(base);}
        self.honey_watches.insert(base,positions);
    }
    fn apply_piston_edits(&mut self, world: &mut World, edits: &[(IVec3,BlockId)], changed: &mut Vec<IVec3>) {
        let mut light_chunks = BTreeSet::new();
        let start = changed.len();
        for &(pos,id) in edits {
            let old = world.set_block_quiet(pos,id);
            if old==id { continue; }
            changed.push(pos);
            self.piston_edits.push(pos);
            let before=world.registry.get(old);
            let after=world.registry.get(id);
            if (before.opaque,before.emission,before.light_attenuation)
                != (after.opaque,after.emission,after.light_attenuation)
            {
                for cp in crate::meshing::affected_chunks(pos) {
                    light_chunks.insert(cp);
                    for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1)] {
                        light_chunks.insert(cp.offset(dx,dz));
                    }
                }
            }
        }
        if !light_chunks.is_empty() {
            world.relight_positions(&light_chunks.into_iter().collect::<Vec<_>>());
        }
        // Observador movido por pistão conta como atualização: emite
        // pulso depois de movido (máquinas voadoras). Se estava
        // ligado ao ser movido, apaga em vez de pulsar.
        for &(pos,id) in edits {
            if let Some(s)=crate::observer::state(id) {
                if world.get_block(pos)==id {
                    if s.powered {
                        world.set_block_quiet(pos,crate::observer::block(s.facing,false));
                    } else {
                        world.schedule_observer(pos);
                    }
                }
            }
        }
        for &pos in &changed[start..] { self.notify(pos); }
    }

    /// Recalcula uma posição. True se algum bloco mudou.
    fn update_position(&mut self, world: &mut World, pos: IVec3, changed: &mut Vec<IVec3>,
        ctx:ComparatorContext<'_>) -> bool {
        let id = world.get_block(pos);
        if (!self.piston_blocked.is_empty()||!self.honey_watches.is_empty()) && piston_info(id).is_none() {
            self.clear_piston_watch(pos);
        }
        if let Some(mut s)=crate::note_block::state(id){
            if !crate::note_block::qa_scope(world){return false;}
            let powered=power_at(world,pos)>0;
            if powered!=s.powered&&(powered||door_inputs_resident(world,pos)){
                s.powered=powered;world.set_block_quiet(pos,crate::note_block::block(s));
                if powered{if let Some(event)=crate::note_block::event(world,pos){self.note_events.push(event);}}
            }
            return false;
        }
        if let Some(mut s)=crate::dispenser::state(id) {
            let upper=pos+IVec3::new(0,1,0);
            let powered=power_at(world,pos)>0||power_at(world,upper)>0;
            if powered!=s.triggered && (powered||door_inputs_resident(world,pos)&&door_inputs_resident(world,upper)){
                // A generated temple machine may be powered before the
                // normal proximity activation grants its arrows. Materialize
                // only its proven pending empty inventory before changing
                // the state (which invalidates the volatile provenance).
                if !world.dispensers.inventories.contains_key(&pos) {
                    let proven=world.chunk(ChunkPos::from_world(pos.x,pos.z))
                        .is_some_and(|c|c.natural_dispensers().any(|p|p==pos));
                    if !proven{return false;}
                    world.dispensers.inventories.insert(pos,Default::default());
                }
                if powered{world.dispensers.schedule(pos,s.kind);}
                s.triggered=powered;world.set_block_quiet(pos,crate::dispenser::block(s));changed.push(pos);
            }
            return false;
        }
        if let Some((upper, open, facing)) = door_info(id) {
            let lower = if upper { pos + IVec3::new(0,-1,0) } else { pos };
            let top = lower + IVec3::new(0,1,0);
            let current = door_powered(id);
            let other_pos = if upper { lower } else { top };
            let other = world.get_block(other_pos);
            if door_info(other) != Some((!upper, open, facing)) || door_powered(other) != current {
                return false;
            }
            let powered = power_at(world, lower) != 0 || power_at(world, top) != 0;
            if crate::cobre::is_porta(id) {
                // Sem faixa energizada: só bordas mexem, e com o
                // atraso do estágio de oxidação (cobre.rs).
                let held = self.cobre_portas_held.contains(&lower);
                if powered && !held {
                    self.cobre_portas_held.insert(lower);
                    changed.extend(crate::cobre::agendar_porta(world, lower, true));
                } else if !powered && held
                    && door_inputs_resident(world, lower) && door_inputs_resident(world, top)
                {
                    self.cobre_portas_held.remove(&lower);
                    changed.extend(crate::cobre::agendar_porta(world, lower, false));
                }
            } else if crate::jardim_palido::is_door(id) {
                // Sem faixa energizada: só transições de energia
                // mexem na porta; abrir na mão não é desfeito.
                let held = self.pale_doors_held.contains(&lower);
                if powered && !held {
                    self.pale_doors_held.insert(lower);
                    if !open {
                        world.set_block_quiet(lower, crate::jardim_palido::door(false, true, facing));
                        world.set_block_quiet(top, crate::jardim_palido::door(true, true, facing));
                        changed.extend([lower, top]);
                    }
                } else if !powered && held
                    && door_inputs_resident(world, lower) && door_inputs_resident(world, top)
                {
                    self.pale_doors_held.remove(&lower);
                    if open {
                        world.set_block_quiet(lower, crate::jardim_palido::door(false, false, facing));
                        world.set_block_quiet(top, crate::jardim_palido::door(true, false, facing));
                        changed.extend([lower, top]);
                    }
                }
            } else if powered != current && (powered ||
                (door_inputs_resident(world, lower) && door_inputs_resident(world, top))) {
                let metade=|upper|if crate::endgame::fortaleza::ferro(id){
                    crate::endgame::fortaleza::porta(upper,powered)
                }else{door_block_with_power(upper,powered,facing,powered)};
                world.set_block_quiet(lower, metade(false));
                world.set_block_quiet(top, metade(true));
                changed.extend([lower, top]);
            }
            // Porta não emite sinal; reportar as duas posições já
            // invalida malha/colisão sem retroalimentar esta fila.
            return false;
        }
        if let Some(lit) = torch_lit(id) {
            if torch_target(world, pos).is_some_and(|next| next != lit) {
                // Um tick de redstone = 2 ticks de jogo (100 ms).
                self.queue_diode(pos, id, 1);
            } else {
                self.cancel_repeater(pos);
            }
            return false;
        }
        if let Some(state) = repeater_state(id) {
            if repeater_locked(world, pos) {
                self.cancel_repeater(pos);
            } else if state.powered != repeater_input(world, pos, state) {
                self.queue_diode(pos,id,state.delay);
            }
            return false;
        }
        if let Some(state)=comparator_state(id) {
            if comparator_target(world,pos,state,ctx)!=state.output {self.queue_diode(pos,id,1);}
            // Se já agendado, compare de novo no prazo original: voltar
            // temporariamente ao valor antigo não cancela este tick.
            return false;
        }
        if !self.repeater_timers.is_empty() {
            self.cancel_repeater(pos);
        }
        // Fio: potência derivada dos vizinhos.
        if let Some(current) = wire_power(id) {
            let target = wire_target_power(world, pos);
            if current > 0 || target > 0 {
                self.notify_weak_wire_receivers(world, pos);
            }
            if target != current {
                let next = wire_block(target);
                let old_def = world.registry.get(id);
                let new_def = world.registry.get(next);
                if (old_def.opaque, old_def.emission, old_def.light_attenuation)
                    == (new_def.opaque, new_def.emission, new_def.light_attenuation)
                {
                    world.set_block_quiet(pos, next);
                } else {
                    world.set_block(pos, next);
                }
                changed.push(pos);
                return true;
            }
            return false;
        }
        if let Some(current) = powered_rail_state(id) {
            let target = powered_rail_target(world, pos);
            if current != target {
                let id = if target {
                    POWERED_RAIL_ON
                } else {
                    POWERED_RAIL_OFF
                };
                // Mesma opacidade/emissão: nenhuma repropagação de luz.
                world.set_block_quiet(pos, id);
                changed.push(pos);
                return true;
            }
            return false;
        }
        if let Some(current) = activator_rail_state(id) {
            // Diferente do energizado: contato com fonte/fio da
            // redstone existente, sem repetição pelo trilho vizinho.
            let target = power_at(world, pos) > 0;
            if current != target {
                let id = if target {
                    crate::block::ACTIVATOR_RAIL_ON
                } else {
                    crate::block::ACTIVATOR_RAIL_OFF
                };
                world.set_block_quiet(pos, id);
                changed.push(pos);
                return true;
            }
            return false;
        }
        if let Some(current) = detector_rail_state(id) {
            let target = self.detector_occupied.contains_key(&pos)
                || self.detector_timers.contains_key(&pos);
            if current != target {
                let id = if target {
                    crate::block::DETECTOR_RAIL_ON
                } else {
                    crate::block::DETECTOR_RAIL_OFF
                };
                world.set_block_quiet(pos, id);
                changed.push(pos);
                return true;
            }
            return false;
        }
        #[cfg(feature="qa-camaras")]
        if crate::camara_desafio::condutor(id) {
            if let Some(target) = crate::camara_desafio::sinal(id, power_at(world,pos)>0) {
                world.set_block_quiet(pos,target);
                changed.push(pos);
                return true;
            }
            return false;
        }
        // Alçapão de cobre: redstone abre/fecha com o atraso do
        // estágio (o de carvalho não responde, como antes).
        if crate::cobre::is_alcapao(id) {
            let powered = power_at(world, pos) > 0;
            let held = self.cobre_alcapoes_held.contains(&pos);
            if powered && !held {
                self.cobre_alcapoes_held.insert(pos);
                changed.extend(crate::cobre::agendar_alcapao(world, pos, true));
            } else if !powered && held && door_inputs_resident(world, pos) {
                self.cobre_alcapoes_held.remove(&pos);
                changed.extend(crate::cobre::agendar_alcapao(world, pos, false));
            }
            return false;
        }
        // Lâmpada de cobre: alterna na borda de subida do sinal
        // (pulso liga, próximo pulso desliga), luz por estágio.
        if let Some(lit) = crate::cobre::lampada_acesa(id) {
            let powered = power_at(world, pos) > 0;
            let held = self.cobre_lampadas_held.contains(&pos);
            if powered && !held {
                self.cobre_lampadas_held.insert(pos);
                let stage = crate::cobre::familia_de(id).and_then(|(_, s)| s).unwrap_or(0);
                world.set_block(pos, crate::cobre::lampada(stage, !lit));
                changed.push(pos);
                return true;
            }
            if !powered && held && door_inputs_resident(world, pos) {
                self.cobre_lampadas_held.remove(&pos);
            }
            return false;
        }
        // Lâmpada: acende com qualquer sinal vizinho.
        if id == REDSTONE_LAMP_OFF || id == REDSTONE_LAMP_ON {
            let on = power_at(world, pos) > 0;
            let target = if on {
                REDSTONE_LAMP_ON
            } else {
                REDSTONE_LAMP_OFF
            };
            if target != id {
                world.set_block(pos, target);
                changed.push(pos);
                return true;
            }
            return false;
        }
        // Pistão comum: linha atômica limitada, sem puxar ao recolher.
        if let Some((state, facing)) = piston_info(id) {
            if state == 2 {
                let (dx,dz)=facing_offset(facing);
                let base=IVec3::new(pos.x-dx,pos.y,pos.z-dz);
                if world.is_resident(base) && piston_info(world.get_block(base)) != Some((1,facing)) {
                    self.apply_piston_edits(world,&[(pos,AIR)],changed);
                }
                return false;
            }
            let powered = power_at(world,pos)>0;
            let front=piston_cell(pos,facing,1);
            if powered && state==0 {
                if line_has_honey(world,pos,facing){
                    match honey_adhesion_plan(world,pos,facing){
                        Ok(moves)=>{
                            self.clear_piston_watch(pos);
                            let occupied:HashSet<_>=moves.iter().map(|&(_,_,d)|d).collect();
                            let mut edits=Vec::with_capacity(moves.len()*2+2);
                            for &(source,_,_) in &moves{if !occupied.contains(&source){edits.push((source,AIR));}}
                            for &(source,id,dest) in &moves{
                                edits.push((dest,id));if id==crate::block::HONEY_BLOCK{self.honey_moves.push((source,dest));}
                            }
                            edits.push((front,piston_block(2,facing)));edits.push((pos,piston_block(1,facing)));
                            self.apply_piston_edits(world,&edits,changed);
                        }
                        Err(watch)=>self.watch_honey(pos,watch),
                    }
                    return false;
                }
                match piston_plan(world,pos,facing) {
                    Ok((blocks,len,fragile)) => {
                        self.clear_piston_watch(pos);
                        let mut edits=[(pos,AIR);PISTON_PUSH_LIMIT+2];
                        let mut n=0;
                        for distance in (1..=len).rev() {
                            edits[n]=(piston_cell(pos,facing,distance+1),blocks[distance-1]);
                            n+=1;
                        }
                        edits[n]=(front,piston_block(2,facing));
                        edits[n+1]=(pos,piston_block(1,facing));
                        self.apply_piston_edits(world,&edits[..n+2],changed);
                        if let Some((at,id))=fragile{
                            if id==crate::block::DRAGON_EGG{self.piston_eggs.push(at);}
                            else{self.piston_plants.push((at,id));}
                        }
                    }
                    Err(len)=>self.watch_piston(pos,facing,len),
                }
            } else if !powered {
                self.clear_piston_watch(pos);
                if state==1 {
                    let edits=[(pos,piston_block(0,facing)),(front,AIR)];
                    let n=if piston_info(world.get_block(front))==Some((2,facing)) {2} else {1};
                    self.apply_piston_edits(world,&edits[..n],changed);
                }
            } else if state==1 && world.is_resident(front) && world.get_block(front)==AIR {
                self.apply_piston_edits(world,&[(front,piston_block(2,facing))],changed);
            }
            return false;
        }
        // O sólido já estava na fila por uma edição vizinha; não guardamos
        // potência nele. Reconsulte só consumidores imediatos.
        if conductor(world, id) {
            self.notify_solid_receivers(world, pos, false);
        }
        false
    }
}

#[cfg(test)]
mod box_comparator_tests {
    use super::*;
    use crate::{
        block::{comparator_block,comparator_state,CHEST,HOPPER,SHULKER_BOX_QA},
        dimension::Dimension,
        item::{ItemStack,ITEM_CHEST,ITEM_DIAMOND,ITEM_SHULKER_SHELL},
        shulker_box::{BoxAnchor,ShulkerBoxes},
        tech::TechState,
    };

    fn along(x:i32,y:i32,z:i32)->IVec3 {IVec3::new(x,y,z)}

    fn box_at(world:&mut World,boxes:&mut ShulkerBoxes,at:IVec3,items:&ItemRegistry)->BoxAnchor {
        let mut inputs=[Some(ItemStack::new(items,ITEM_SHULKER_SHELL,1)),
                        Some(ItemStack::new(items,ITEM_CHEST,1)),
                        Some(ItemStack::new(items,ITEM_SHULKER_SHELL,1))];
        let boxed=boxes.craft_packed(&mut inputs,items).unwrap();
        boxes.place_from_slot(world,at,&mut Some(boxed),items).unwrap();
        BoxAnchor {dimension:Dimension::Overworld,pos:at}
    }

    #[test]
    fn caixa_le_27_slots_alterna_subtracao_e_ignora_regiao_inativa() {
        let items=ItemRegistry::new();
        let mut world=World::new(2028);
        let mut boxes=ShulkerBoxes::default();
        let rear=along(15,115,7);
        let cmp=along(16,115,7);
        let side=along(16,115,8);
        world.set_block_quiet(rear+IVec3::new(0,-1,0),crate::block::STONE);
        let anchor=box_at(&mut world,&mut boxes,rear,&items);
        world.set_block_quiet(cmp,comparator_block(2,false,0));
        world.set_block_quiet(side,comparator_block(0,false,5));
        let full=ItemStack::new(&items,ITEM_DIAMOND,64);
        for _ in 0..14 { assert!(boxes.insert(anchor,full,&items).is_none()); }
        let mut r=Redstone::new();
        let stock=HashMap::new();
        let furnaces=HashMap::new();
        let scope=|is_active|Some(BoxComparator {boxes:&boxes,kinetic:None,active:is_active});
        assert!(r.cycle_comparator_with_boxes(&mut world,cmp,&furnaces,&stock,&items,scope(&|_|true)));
        assert_eq!(comparator_state(world.get_block(cmp)).unwrap().output,3);
        assert!(r.cycle_comparator_with_boxes(&mut world,cmp,&furnaces,&stock,&items,scope(&|_|true)));
        assert_eq!(comparator_state(world.get_block(cmp)).unwrap().output,8);
        assert!(r.cycle_comparator_with_boxes(&mut world,cmp,&furnaces,&stock,&items,scope(&|p|p.x==1)));
        assert_eq!(comparator_state(world.get_block(cmp)).unwrap().output,0);

        // Aproximação carrega a fonte existente (não gera chunk nem toca
        // a caixa). Sem sinal lateral, 27 slots cheios mostram 15.
        world.set_block_quiet(side,crate::block::AIR);
        for _ in 14..27 { assert!(boxes.insert(anchor,full,&items).is_none()); }
        let chunks=world.chunk_count();
        r.revalidate_powered_rails(&world,ChunkPos::from_world(rear.x,rear.z));
        for _ in 0..6 {
            r.tick_with_shulker_boxes(&mut world,0.1,&furnaces,&stock,&items,
                Some(BoxComparator {boxes:&boxes,kinetic:None,active:&|_|true}));
        }
        assert_eq!(comparator_state(world.get_block(cmp)).unwrap().output,15);
        assert_eq!(world.chunk_count(),chunks);
    }

    #[test]
    fn funil_avisa_so_recipientes_alterados_e_o_comparador_cai_ao_esvaziar() {
        let items=ItemRegistry::new();
        let mut world=World::new(2030);
        let mut boxes=ShulkerBoxes::default();
        let source=along(2,115,7);
        let inlet=source+IVec3::new(0,-1,0);
        let center=inlet+IVec3::new(0,-1,0);
        let outlet=center+IVec3::new(0,-1,0);
        let sink=outlet+IVec3::new(0,-1,0);
        let cmp=center+IVec3::new(1,0,0);
        world.set_block_quiet(center+IVec3::new(0,-1,0),crate::block::STONE);
        let anchor=box_at(&mut world,&mut boxes,center,&items);
        for (p,id) in [(source,CHEST),(inlet,HOPPER),(outlet,HOPPER),(sink,CHEST),
                       (cmp,comparator_block(2,false,0))] { world.set_block_quiet(p,id); }
        let active=|_|true;
        let mut r=Redstone::new();
        let mut tech=TechState::new();
        let mut chests=HashMap::new();
        let mut chest=ChestState::new();
        chest.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,1));
        chests.insert(source,chest);
        tech.ensure_kinetic(inlet);
        let mut seen=false;
        let furnaces=HashMap::new();
        for _ in 0..20 {
            let report=tech.tick_shulker_qa(&mut world,&mut chests,&mut boxes,0.05,&items,active);
            for pos in report.changed_inventories {
                assert!(pos==source || pos==center || pos==inlet);
                r.notify_chest_inventory(&world,pos);
            }
            r.tick_with_shulker_boxes(&mut world,0.05,&furnaces,&chests,&items,
                Some(BoxComparator {boxes:&boxes,kinetic:None,active:&active}));
            seen |= comparator_state(world.get_block(cmp)).unwrap().output==1;
        }
        assert!(seen && world.get_block(center)==SHULKER_BOX_QA);
        tech.ensure_kinetic(outlet);
        for _ in 0..20 {
            let report=tech.tick_shulker_qa(&mut world,&mut chests,&mut boxes,0.05,&items,active);
            for pos in report.changed_inventories {
                assert!(pos==center || pos==sink || pos==outlet);
                r.notify_chest_inventory(&world,pos);
            }
            r.tick_with_shulker_boxes(&mut world,0.05,&furnaces,&chests,&items,
                Some(BoxComparator {boxes:&boxes,kinetic:None,active:&active}));
        }
        assert_eq!(comparator_state(world.get_block(cmp)).unwrap().output,0);
        assert!(boxes.contents(boxes.at(anchor).unwrap()).unwrap().is_empty());
        assert_eq!(chests[&sink].slots[0].unwrap().count,1);
    }
}

#[cfg(test)]
mod item_frame_signal_test{
    use super::*;
    use crate::{item_frame::ItemFrame,item::{ItemRegistry,ItemStack,ITEM_STICK},block::{STONE,comparator_block,comparator_state}};
    #[test]
    fn comparador_moldura_atras_do_bloco(){
        let mut world=World::new(2);
        let items=ItemRegistry::new();
        let pos=IVec3::new(8,160,8);
        let rear=pos+IVec3::new(0,0,-1);
        world.set_block_quiet(rear,STONE);
        let frame=ItemFrame::placed(rear+IVec3::new(0,0,-1),IVec3::new(0,0,-1)).unwrap();
        assert!(world.place_item_frame(frame));
        let state=comparator_state(comparator_block(1,false,0)).unwrap();
        assert_eq!(comparator_target(&world,pos,state,None),0);
        assert!(world.insert_frame_item(frame,ItemStack::new(&items,ITEM_STICK,1),&items));
        for n in 1..=8{
            assert_eq!(comparator_target(&world,pos,state,None),n);
            assert!(world.rotate_frame_item(world.item_frames()[0]));
        }
        assert!(world.attack_item_frame(world.item_frames()[0]).is_some());
        assert_eq!(comparator_target(&world,pos,state,None),0);
        println!("GENERAL_FRAME_COMPARATOR_OK empty=0 levels=8 removed=0");
    }
}

#[cfg(test)]
#[test]
fn abelhas_qa_comparador_le_seis_niveis_sem_contar_ocupantes(){
    let mut w=World::new(561);
    let pos=IVec3::new(8,160,8);
    let rear=pos+IVec3::new(0,0,-1);
    w.set_block_quiet(rear,crate::bee::HivePose{nest:true,facing:1,full:false}.id());
    let state=comparator_state(comparator_block(1,false,0)).unwrap();
    assert_eq!(comparator_target(&w,pos,state,None),0);
    w.bees.add_inside_qa(rear);w.bees.add_inside_qa(rear);
    assert_eq!(comparator_target(&w,pos,state,None),0);
    for level in 0..=5{
        let mut c=std::mem::take(&mut w.bees);assert!(c.set_level(&mut w,rear,level));w.bees=c;
        assert_eq!(comparator_target(&w,pos,state,None),level);
    }
    println!("BEES_QA_COMPARATOR_OK levels=6 occupants_ignored=2");
}

#[cfg(test)]
#[test]
fn cake_comparator_four_facings_tick_cadence_side_and_reopen(){
    use crate::{block::{STONE,CAKE,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON},survival::SurvivalState};
    let mut w=World::new(28113);let mut r=Redstone::new();let mut player=SurvivalState::new();
    for facing in 0..4u8{
        let p=IVec3::new(7+facing as i32*7,150,8);
        let(dx,dz)=facing_offset(facing);let d=IVec3::new(dx,0,dz);
        let cmp=p+d;let lamp=cmp+d;let side=cmp+IVec3::new(dz,0,-dx);
        for at in [p,cmp,lamp,side]{w.set_block_quiet(at+IVec3::new(0,-1,0),STONE);}
        w.set_block_quiet(p,CAKE);w.set_block_quiet(cmp,comparator_block(facing,false,0));
        w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);w.set_block_quiet(side,CAKE);
        let output=|w:&World|comparator_state(w.get_block(cmp)).unwrap().output;
        r.notify(p);r.notify(cmp);r.tick(&mut w,0.);
        assert_eq!(output(&w),0);
        r.tick(&mut w,0.05);assert_eq!(output(&w),0);
        r.tick(&mut w,0.05);assert_eq!(output(&w),14);
        assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
        for bite in 1..=7u8{
            player.hunger=10.;
            let prior=16-2*bite;let next=14-2*bite;
            assert!(crate::cake::eat(&mut w,&mut player,p));r.notify(p);r.tick(&mut w,0.);
            assert_eq!(output(&w),prior);r.tick(&mut w,0.05);assert_eq!(output(&w),prior);
            r.tick(&mut w,0.05);assert_eq!(output(&w),next);
            assert_eq!(w.get_block(lamp),if next>0{REDSTONE_LAMP_ON}else{REDSTONE_LAMP_OFF});
            if bite==3{
                let bytes=crate::save::game_to_bytes(&w,None,&HashMap::new());
                let reopened=crate::save::game_from_bytes(&bytes).unwrap();
                assert_eq!(reopened.world.get_block(p),crate::block::cake_block(3).unwrap());
                assert_eq!(output(&reopened.world),8);
                assert_eq!(crate::save::game_to_bytes(&reopened.world,None,&HashMap::new()),bytes);
                w=reopened.world;r=Redstone::new();
                r.notify(p);r.notify(cmp);for _ in 0..3{r.tick(&mut w,0.05);}
                assert_eq!(output(&w),8);
            }
        }
        assert!(w.get_block(p).is_air());assert_eq!(w.get_block(side),CAKE);
    }
    // Isolated static signal cases check comparison/subtraction without
    // conflating side input power propagation with cake's analog source.
    let p=IVec3::new(40,150,8);let cmp=p+IVec3::new(1,0,0);
    w.set_block_quiet(p,crate::block::cake_block(3).unwrap());
    w.set_block_quiet(cmp+IVec3::new(0,0,1),comparator_block(0,false,5));
    for (subtract,expected) in [(false,8),(true,3)]{
        assert_eq!(comparator_target(&w,cmp,ComparatorState{facing:2,subtract,output:0},None),expected);
    }
    w.set_block_quiet(cmp+IVec3::new(0,0,1),comparator_block(0,false,9));
    for subtract in [false,true]{assert_eq!(comparator_target(&w,cmp,ComparatorState{facing:2,subtract,output:0},None),0);}
    println!("CAKE_COMPARATOR_CORE_OK faces=4 states=8 bites=28 delay_ticks=2 side_cake_zero=4 reopens=4 exact=4 modes=4");
}

#[cfg(test)]
#[test]
fn frame_comparator_four_faces_eye_states_and_reopen(){
    use crate::block::{FINAL_FRAME,FINAL_FRAME_EYE,STONE,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON};
    let mut w=World::new(28114);let mut r=Redstone::new();
    for facing in 0..4u8{
        let p=IVec3::new(7+facing as i32*7,150,8);let(dx,dz)=facing_offset(facing);let d=IVec3::new(dx,0,dz);
        let cmp=p+d;let lamp=cmp+d;let side=cmp+IVec3::new(dz,0,-dx);
        for at in [p,cmp,lamp,side]{w.set_block_quiet(at+IVec3::new(0,-1,0),STONE);}
        w.set_block_quiet(p,FINAL_FRAME);w.set_block_quiet(cmp,comparator_block(facing,false,0));
        w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);w.set_block_quiet(side,FINAL_FRAME_EYE);
        let output=|w:&World|comparator_state(w.get_block(cmp)).unwrap().output;
        r.notify(p);r.notify(cmp);for _ in 0..3{r.tick(&mut w,0.05);}
        assert_eq!(output(&w),0);assert_eq!(w.get_block(lamp),REDSTONE_LAMP_OFF);
        w.set_block(p,FINAL_FRAME_EYE);r.notify(p);r.tick(&mut w,0.);
        r.tick(&mut w,0.05);assert_eq!(output(&w),0);
        r.tick(&mut w,0.05);assert_eq!(output(&w),15);assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
        let bytes=crate::save::game_to_bytes(&w,None,&HashMap::new());
        let reopened=crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(reopened.world.get_block(p),FINAL_FRAME_EYE);assert_eq!(output(&reopened.world),15);
        assert_eq!(crate::save::game_to_bytes(&reopened.world,None,&HashMap::new()),bytes);
        w=reopened.world;r=Redstone::new();
        w.set_block(p,FINAL_FRAME);r.notify(p);r.tick(&mut w,0.);
        r.tick(&mut w,0.05);assert_eq!(output(&w),15);
        r.tick(&mut w,0.05);assert_eq!(output(&w),0);assert_eq!(w.get_block(lamp),REDSTONE_LAMP_OFF);
        assert_eq!(w.get_block(side),FINAL_FRAME_EYE);
    }
    println!("FRAME_COMPARATOR_CORE_OK faces=4 eyes=4 empty=8 side_zero=4 delay_ticks=2 reopens=4 exact=4");
}

#[cfg(all(test,feature="qa-redstone-block"))]
#[test]
fn redstone_block_qa_six_weak_faces_no_solid_leak_and_recipes(){
    use crate::{block::{REDSTONE_BLOCK,STONE,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON},
        item::{ITEM_REDSTONE_BLOCK,ITEM_REDSTONE},crafting::{recipes,find_recipe}};
    let items=ItemRegistry::new();
    assert_eq!(items.get(ITEM_REDSTONE_BLOCK).unwrap().places,Some(REDSTONE_BLOCK));
    assert_eq!(items.item_for_block(REDSTONE_BLOCK),Some(ITEM_REDSTONE_BLOCK));
    assert!(items.ids().filter(|&i|i==ITEM_REDSTONE_BLOCK).count()==1);
    let mut w=World::new(28311);
    let def=*w.registry.get(REDSTONE_BLOCK);
    assert!(def.solid&&def.opaque);assert_eq!(def.emission,0);
    assert_eq!(def.drop,Some((ITEM_REDSTONE_BLOCK,1,1)));
    assert_eq!(def.tiles,[crate::texture::TILE_REDSTONE_BLOCK;3]);
    for raw in 941..=945{assert_eq!(w.registry.get(BlockId(raw)),w.registry.get(AIR));}
    let rs=recipes();let full=[Some(ITEM_REDSTONE);9];
    let made=find_recipe(&rs,&full,3,3).unwrap();assert_eq!((made.output,made.output_count),(ITEM_REDSTONE_BLOCK,1));
    let back=find_recipe(&rs,&[Some(ITEM_REDSTONE_BLOCK)],1,1).unwrap();assert_eq!((back.output,back.output_count),(ITEM_REDSTONE,9));
    let mut incomplete=full;incomplete[8]=None;assert!(find_recipe(&rs,&incomplete,3,3).is_none());
    let p=IVec3::new(8,150,8);let mut r=Redstone::new();
    for dx in -3..=3{for dy in -3..=3{for dz in -3..=3{w.set_block_quiet(p+IVec3::new(dx,dy,dz),AIR);}}}
    w.set_block(p,REDSTONE_BLOCK);
    for &(dx,dy,dz) in &NEIGHBORS{
        let d=IVec3::new(dx,dy,dz);let adjacent=p+d;
        assert!(source_output_to(&w,REDSTONE_BLOCK,p,adjacent));assert_eq!(power_at(&w,adjacent),15);
        assert_eq!(wire_target_power(&w,adjacent),15);
        w.set_block_quiet(adjacent,STONE);assert_eq!(solid_power(&w,adjacent,true),0);assert_eq!(power_at(&w,adjacent+d),0);
        w.set_block_quiet(adjacent,AIR);
    }
    for &(dx,dy,dz) in &NEIGHBORS{w.set_block_quiet(p+IVec3::new(dx,dy,dz),REDSTONE_LAMP_OFF);}
    r.notify(p);r.tick(&mut w,0.05);
    for &(dx,dy,dz) in &NEIGHBORS{assert_eq!(w.get_block(p+IVec3::new(dx,dy,dz)),REDSTONE_LAMP_ON);}
    w.set_block(p,AIR);r.notify(p);r.tick(&mut w,0.05);
    for &(dx,dy,dz) in &NEIGHBORS{assert_eq!(w.get_block(p+IVec3::new(dx,dy,dz)),REDSTONE_LAMP_OFF);}
    let cmp=IVec3::new(20,150,8);w.set_block_quiet(cmp+IVec3::new(0,0,1),REDSTONE_BLOCK);
    w.set_block_quiet(cmp+IVec3::new(-1,0,0),comparator_block(2,false,14));
    for subtract in [false,true]{assert_eq!(comparator_target(&w,cmp,ComparatorState{facing:2,subtract,output:0},None),0);}
    w.set_block_quiet(cmp,repeater_block(2,1,false));assert!(!repeater_locked(&w,cmp));
    println!("REDSTONE_BLOCK_CORE_OK block=946 item=970 recipe=9 inverse=9 weak_faces=6 solids_unpowered=6 lamps_on_off=12 comparator_side=2 no_repeater_lock=1 reserved_holes=5");
}

#[cfg(test)]
#[test]
fn temple_early_trigger_preserves_proven_empty_machine_and_timer() {
    use crate::{chunk::Chunk,dispenser::{self,Kind},save,math::Vec3};
    use std::collections::HashMap;
    let seed=693;let cp=ChunkPos::new(1,1);
    let p=IVec3::new(19,132,17);let lever=p+IVec3::new(-1,0,0);
    let mut w=World::new(seed);w.ensure_chunk(cp);
    let before=w.get_block(p);let s=dispenser::state(before).unwrap();
    assert_eq!(s.kind,Kind::Dispenser);assert!(!s.triggered);
    assert!(w.chunk(cp).unwrap().natural_dispensers().any(|at|at==p));
    assert!(!w.dispensers.inventories.contains_key(&p));
    w.set_block_quiet(lever,crate::block::LEVER_ON);
    let mut red=Redstone::new();red.notify(p);red.tick(&mut w,0.);
    assert!(dispenser::state(w.get_block(p)).unwrap().triggered);
    assert!(!w.chunk(cp).unwrap().natural_dispensers().any(|at|at==p));
    assert!(w.dispensers.inventories[&p].slots.iter().all(Option::is_none));
    assert_eq!(w.dispensers.records().collect::<Vec<_>>(),vec![(p,200000,Kind::Dispenser)]);
    let bytes=save::game_to_bytes(&w,None,&HashMap::new());
    let mut loaded=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.dispensers.inventories.len(),4);
    assert_eq!(loaded.world.dispensers.records().collect::<Vec<_>>(),vec![(p,200000,Kind::Dispenser)]);
    let mut resumed=Redstone::new();
    resumed.tick(&mut loaded.world,0.15);assert!(resumed.take_dispense_events().is_empty());
    resumed.tick(&mut loaded.world,0.05);assert_eq!(resumed.take_dispense_events(),vec![(p,Kind::Dispenser)]);
    assert!(loaded.world.dispensers.inventories[&p].slots.iter().all(Option::is_none));
    resumed.tick(&mut loaded.world,0.2);assert!(resumed.take_dispense_events().is_empty());
    let items=crate::item::ItemRegistry::new();let near=Vec3::new(23.5,133.,17.5);
    let result=crate::estruturas_menores::activate_minor(seed,&mut loaded.world,&mut loaded.chests,&mut Vec::new(),&mut loaded.structures,&items,near,|_|{});
    assert_eq!(result.dispensers,4);assert_eq!(loaded.world.dispensers.inventories[&p].slots[0].unwrap().count,16);
    // Same geometry without generator proof cannot manufacture a record
    // or start an unsupported timer.
    let mut foreign=World::new(seed);let mut raw=Chunk::new(cp);
    raw.set(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16),before);
    foreign.insert_chunk(raw);foreign.set_block_quiet(lever,crate::block::LEVER_ON);
    let mut red=Redstone::new();red.notify(p);red.tick(&mut foreign,0.);
    assert_eq!(foreign.get_block(p),before);assert!(foreign.dispensers.inventories.is_empty());
    assert_eq!(foreign.dispensers.records().count(),0);
    assert!(save::game_from_bytes(&save::game_to_bytes(&foreign,None,&HashMap::new())).is_err());
    println!("TEMPLE_EARLY_TRIGGER_OK proof=1 pending_us=200000 resumed_once=1 before_loot_empty=1 late_loot=64 unproven_timer=0");
}
