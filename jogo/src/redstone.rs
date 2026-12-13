//! Redstone básico contido: pó que propaga 0–15 com queda por distância,
//! fontes (tocha, alavanca, botão) e saídas (lâmpada e pistão que empurra
//! 1 bloco). Sem repetidor/comparador/observador ainda.
//!
//! Modelo simplificado e documentado, no espírito do clássico:
//! - fonte ligada emite 15 para os 6 vizinhos;
//! - fio recebe o maior entre fonte vizinha (15) e fio vizinho − 1,
//!   inclusive fio um degrau acima/abaixo na diagonal (escadinha);
//! - lâmpada/pistão ligam se algum vizinho emite > 0;
//! - sem potência forte/fraca em bloco opaco e sem a tocha desligar por
//!   bloco energizado (porta NOT) nesta fase — a tocha é fonte constante.
//!
//! Atualização localizada por fila com orçamento por tick: editar um
//! bloco enfileira ele e os vizinhos; cada posição recalcula a partir dos
//! vizinhos, então o sinal converge (só cai com a distância) e nunca
//! entra em loop infinito. O que passar do orçamento fica para o próximo
//! tick. Estado (potência, alavanca, lâmpada, pistão) mora nas variantes
//! de bloco e persiste no chunk; só o timer do botão é runtime (save v4).

use std::collections::{HashMap, HashSet, VecDeque};

use crate::block::{
    facing_offset, is_wire, piston_block, piston_info, wire_block, wire_power, BlockId, AIR,
    BEDROCK, BUTTON_OFF, BUTTON_ON, CHEST, FURNACE, LEVER_OFF, LEVER_ON, REDSTONE_LAMP_OFF,
    REDSTONE_LAMP_ON, REDSTONE_TORCH_ON, WATER,
};
use crate::math::IVec3;
use crate::world::World;

/// Atualizações processadas por tick (orçamento anti-engasgo).
pub const DEFAULT_BUDGET: usize = 1024;
/// Botão de pedra fica apertado por 1 s, como no clássico.
pub const BUTTON_SECS: f32 = 1.0;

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
    id == LEVER_ON || id == BUTTON_ON || id == REDSTONE_TORCH_ON
}

/// Sinal que uma posição recebe dos vizinhos (0–15): maior fonte/fio
/// adjacente. É o que lâmpada e pistão enxergam.
pub fn power_at(world: &World, pos: IVec3) -> u8 {
    let mut best = 0u8;
    for (dx, dy, dz) in NEIGHBORS {
        let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
        let id = world.get_block(n);
        if is_source_on(id) {
            return 15;
        }
        if let Some(p) = wire_power(id) {
            best = best.max(p);
        }
    }
    best
}

/// Potência que o fio nesta posição deveria ter, olhando os vizinhos:
/// fonte adjacente dá 15, fio adjacente (inclusive na diagonal de um
/// degrau) dá a potência dele − 1.
fn wire_target_power(world: &World, pos: IVec3) -> u8 {
    let mut best = 0u8;
    for (dx, dy, dz) in NEIGHBORS {
        let n = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
        let id = world.get_block(n);
        if is_source_on(id) {
            return 15;
        }
        if let Some(p) = wire_power(id) {
            best = best.max(p.saturating_sub(1));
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

/// Bloco que o pistão consegue empurrar: cubo cheio comum. Bedrock,
/// baú/fornalha/máquina tech (têm conteúdo/estado), cama/porta/fio e
/// o próprio pistão não são empurrados nesta fase.
fn pushable(world: &World, pos: IVec3) -> bool {
    let id = world.get_block(pos);
    if id.is_air() || id == WATER {
        return true; // nada para empurrar
    }
    if id == BEDROCK || id == CHEST || id == FURNACE || crate::block::is_machine(id) {
        return false;
    }
    if piston_info(id).is_some() || is_wire(id) || crate::block::is_bed(id) {
        return false;
    }
    if crate::block::door_info(id).is_some() {
        return false;
    }
    crate::block::is_full_cube(id) && world.registry.get(id).solid
}

#[derive(Debug)]
pub struct Redstone {
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    /// Botões apertados: posição → segundos restantes.
    button_timers: HashMap<IVec3, f32>,
    pub budget_per_tick: usize,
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
            budget_per_tick: DEFAULT_BUDGET,
        }
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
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

    /// Aperta o botão: liga e agenda desligar em `BUTTON_SECS`.
    pub fn press_button(&mut self, world: &mut World, pos: IVec3) -> bool {
        match world.get_block(pos) {
            BUTTON_OFF | BUTTON_ON => {
                world.set_block(pos, BUTTON_ON);
                self.button_timers.insert(pos, BUTTON_SECS);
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
        let mut changed = Vec::new();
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
            }
        }

        let mut budget = self.budget_per_tick;
        while budget > 0 {
            let Some(pos) = self.queue.pop_front() else { break };
            self.queued.remove(&pos);
            budget -= 1;
            if self.update_position(world, pos, &mut changed) {
                // Mudou: os vizinhos precisam recalcular.
                self.notify(pos);
            }
        }
        changed
    }

    /// Recalcula uma posição. True se algum bloco mudou.
    fn update_position(&mut self, world: &mut World, pos: IVec3, changed: &mut Vec<IVec3>) -> bool {
        let id = world.get_block(pos);
        // Fio: potência derivada dos vizinhos.
        if let Some(current) = wire_power(id) {
            let target = wire_target_power(world, pos);
            if target != current {
                world.set_block(pos, wire_block(target));
                changed.push(pos);
                return true;
            }
            return false;
        }
        // Lâmpada: acende com qualquer sinal vizinho.
        if id == REDSTONE_LAMP_OFF || id == REDSTONE_LAMP_ON {
            let on = power_at(world, pos) > 0;
            let target = if on { REDSTONE_LAMP_ON } else { REDSTONE_LAMP_OFF };
            if target != id {
                world.set_block(pos, target);
                changed.push(pos);
                return true;
            }
            return false;
        }
        // Pistão (base): estende empurrando 1 bloco, recolhe sem sinal.
        if let Some((state, facing)) = piston_info(id) {
            if state == 2 {
                // Cabeça órfã (base sumiu): some junto.
                let (dx, dz) = facing_offset(facing);
                let base = IVec3::new(pos.x - dx, pos.y, pos.z - dz);
                match piston_info(world.get_block(base)) {
                    Some((1, f)) if f == facing => return false,
                    _ => {
                        world.set_block(pos, AIR);
                        changed.push(pos);
                        return true;
                    }
                }
            }
            let powered = power_at(world, pos) > 0;
            let (dx, dz) = facing_offset(facing);
            let front = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
            if powered && state == 0 {
                let beyond = IVec3::new(front.x + dx, front.y, front.z + dz);
                let front_id = world.get_block(front);
                let can_extend = if front_id.is_air() || front_id == WATER {
                    true
                } else {
                    pushable(world, front)
                        && (world.get_block(beyond).is_air()
                            || world.get_block(beyond) == WATER)
                };
                if can_extend {
                    if !front_id.is_air() && front_id != WATER {
                        world.set_block(beyond, front_id);
                        changed.push(beyond);
                    }
                    world.set_block(front, piston_block(2, facing));
                    world.set_block(pos, piston_block(1, facing));
                    changed.push(front);
                    changed.push(pos);
                    return true;
                }
                return false;
            }
            if !powered && state == 1 {
                if piston_info(world.get_block(front)) == Some((2, facing)) {
                    world.set_block(front, AIR);
                    changed.push(front);
                }
                world.set_block(pos, piston_block(0, facing));
                changed.push(pos);
                return true;
            }
            if powered && state == 1 {
                // Cabeça quebrada com sinal presente: estende de novo.
                if world.get_block(front).is_air() {
                    world.set_block(front, piston_block(2, facing));
                    changed.push(front);
                    return true;
                }
            }
            return false;
        }
        false
    }
}
