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
//! - água atualiza a cada 0,25 s, lava a cada 1,5 s, com teto de
//!   posições processadas por tick — lago grande não trava o frame.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::block::{
    fluid_block, fluid_info, fluid_max_level, is_fluid, BlockId, FluidKind, COBBLESTONE, OBSIDIAN,
    STONE,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::item::{ItemId, ITEM_BUCKET, ITEM_LAVA_BUCKET, ITEM_WATER_BUCKET};
use crate::math::IVec3;
use crate::world::World;

/// Teto de posições de fluido processadas por tick de jogo (0,05 s).
pub const FLUID_BUDGET_PER_TICK: usize = 256;

#[derive(Default)]
struct TickChanges {
    edits: Vec<IVec3>,
    light_positions: Vec<IVec3>,
}

const WATER_DELAY_TICKS: u64 = 5; // 0,25 s
const LAVA_DELAY_TICKS: u64 = 30; // 1,5 s
const BLOCKED_EDGE_BUDGET: usize = 16;
const BLOCKED_EDGE_LIMIT: usize = 1024;

#[derive(Default)]
pub struct FluidSystem {
    queue: VecDeque<IVec3>,
    queued: HashMap<IVec3, u64>,
    blocked_edges: VecDeque<(IVec3, ChunkPos)>,
    blocked_index: HashSet<(IVec3, ChunkPos)>,
    tick_count: u64,
    accumulator: f32,
}

impl FluidSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Avisa que a posição (e os vizinhos) podem precisar atualizar:
    /// bloco colocado/quebrado, balde, pistão etc.
    pub fn notify(&mut self, pos: IVec3) {
        self.enqueue(pos, 0);
        for d in DIRS6 {
            self.enqueue(pos + d, 0);
        }
    }

    fn enqueue(&mut self, pos: IVec3, delay: u64) {
        if let std::collections::hash_map::Entry::Vacant(e) = self.queued.entry(pos) {
            e.insert(self.tick_count + delay);
            self.queue.push_back(pos);
        }
    }

    fn in_loaded_chunk(world: &World, pos: IVec3) -> bool {
        (0..WORLD_HEIGHT).contains(&pos.y)
            && world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_some()
    }

    fn remember_border(&mut self, from: IVec3, to: ChunkPos) {
        let key = (from, to);
        if self.blocked_edges.len() < BLOCKED_EDGE_LIMIT && self.blocked_index.insert(key) {
            self.blocked_edges.push_back(key);
        }
    }

    fn retry_loaded_borders(&mut self, world: &World) {
        for _ in 0..self.blocked_edges.len().min(BLOCKED_EDGE_BUDGET) {
            let Some(edge @ (from, to)) = self.blocked_edges.pop_front() else {
                break;
            };
            if !Self::in_loaded_chunk(world, from) {
                // Ausência do chunk não é prova de que o bloco virou ar.
                self.blocked_edges.push_back(edge);
            } else if !is_fluid(world.get_block(from)) {
                self.blocked_index.remove(&edge);
            } else if world.chunk(to).is_some() {
                self.blocked_index.remove(&edge);
                self.enqueue(from, 0);
            } else {
                self.blocked_edges.push_back(edge);
            }
        }
    }

    /// Avança o relógio de fluidos. Devolve as posições que mudaram
    /// (para remesh/redstone/apoio na casca).
    pub fn tick(&mut self, world: &mut World, dt: f32) -> Vec<IVec3> {
        if crate::generation::river_lab_enabled() && world.dimension == crate::dimension::Dimension::Overworld {
            let changed = self.advance::<true>(world, dt);
            Self::relight_changes(world, &changed.light_positions);
            return changed.edits;
        }
        let changed = self.advance::<false>(world, dt);
        Self::relight_changes(world, &changed.edits);
        changed.edits
    }

    /// Instrumentação A/B: mede as mesmas duas etapas do tick normal,
    /// sem ligar temporizadores no jogo ou alterar a ordem do trabalho.
    #[doc(hidden)]
    pub fn tick_profiled(
        &mut self,
        world: &mut World,
        dt: f32,
        class_filter: bool,
    ) -> (Vec<IVec3>, std::time::Duration, std::time::Duration, bool) {
        self.tick_profiled_scoped(world, dt, class_filter, true)
    }

    #[doc(hidden)]
    pub fn tick_profiled_scoped(
        &mut self,
        world: &mut World,
        dt: f32,
        class_filter: bool,
        only_changed_light: bool,
    ) -> (Vec<IVec3>, std::time::Duration, std::time::Duration, bool) {
        let t = std::time::Instant::now();
        let changed = if class_filter { self.advance::<true>(world, dt) } else { self.advance::<false>(world, dt) };
        let simulation = t.elapsed();
        let t = std::time::Instant::now();
        let needs_light = if !class_filter { &changed.edits }
        else if only_changed_light || changed.light_positions.is_empty() { &changed.light_positions }
        else { &changed.edits };
        let relit = !needs_light.is_empty();
        if relit {
            Self::relight_changes(world, needs_light);
        }
        (changed.edits, simulation, t.elapsed(), relit)
    }

    fn advance<const FILTER: bool>(&mut self, world: &mut World, dt: f32) -> TickChanges {
        self.accumulator += dt.min(0.25);
        let mut changed = TickChanges::default();
        while self.accumulator >= 0.05 {
            self.accumulator -= 0.05;
            self.tick_count += 1;
            self.retry_loaded_borders(world);
            // Limita inspeções, inclusive posições cujo prazo não venceu.
            // Posições inseridas pelo próprio passo ficam para ticks futuros.
            let scan = self.queue.len().min(FLUID_BUDGET_PER_TICK);
            for _ in 0..scan {
                let Some(pos) = self.queue.pop_front() else {
                    break;
                };
                if self.queued[&pos] > self.tick_count {
                    self.queue.push_back(pos);
                    continue;
                }
                self.queued.remove(&pos);
                self.update_cell::<FILTER>(world, pos, &mut changed);
            }
        }
        changed
    }

    fn relight_changes(world: &mut World, changed: &[IVec3]) {
        // Religa uma vez só os chunks que mudaram (+ vizinhos), em vez
        // de religar a cada célula espalhada.
        if !changed.is_empty() {
            let mut positions = Vec::new();
            for pos in changed {
                let cp = crate::chunk::ChunkPos::from_world(pos.x, pos.z);
                for p in [
                    cp,
                    cp.offset(1, 0),
                    cp.offset(-1, 0),
                    cp.offset(0, 1),
                    cp.offset(0, -1),
                ] {
                    if !positions.contains(&p) {
                        positions.push(p);
                    }
                }
            }
            world.relight_positions(&positions);
        }
    }

    fn set<const FILTER: bool>(&mut self, world: &mut World, pos: IVec3, id: BlockId, changed: &mut TickChanges) {
        if !Self::in_loaded_chunk(world, pos) {
            return;
        }
        let previous = world.get_block(pos);
        if previous == id {
            return;
        }
        world.set_block_quiet(pos, id);
        if FILTER {
            // Mesmo critério canônico usado pelo iluminador, não regra
            // baseada num nome/ID: ex. água 1 e 2 têm a mesma classe.
            let table = crate::chunk::class_table();
            let old = crate::chunk::classify(table, previous);
            let new = crate::chunk::classify(table, id);
            if old != new {
                // Céu direto (15) não atenua, enquanto o destino fica
                // não opaco. A luz de bloco só continuaria preta se
                // nenhum vizinho conseguir vencer a menor atenuação.
                let min_attenuation = old.light_attenuation.min(new.light_attenuation).max(1);
                let stays_lit = !old.opaque
                    && !new.opaque
                    && old.emission == 0
                    && new.emission == 0
                    && world.get_light(pos) == (crate::light::MAX_LIGHT, 0)
                    && DIRS6.into_iter().all(|d| world.get_light(pos + d).1 <= min_attenuation);
                if !stays_lit { changed.light_positions.push(pos); }
            }
        }
        changed.edits.push(pos);

        let new_fluid = fluid_info(id);
        let delay = match new_fluid.or_else(|| fluid_info(previous)) {
            Some((FluidKind::Water, _, _)) => WATER_DELAY_TICKS,
            Some((FluidKind::Lava, _, _)) => LAVA_DELAY_TICKS,
            None => 1,
        };
        if new_fluid.is_some() {
            self.enqueue(pos, delay);
            // A edição pode ter enfileirado esta mesma posição antes de ela
            // conter fluido. Não deixa a onda avançar toda no mesmo tick.
            self.queued.insert(pos, self.tick_count + delay);
        }
        for d in DIRS6 {
            let neighbor = pos + d;
            if is_fluid(world.get_block(neighbor)) {
                self.enqueue(neighbor, delay);
            }
        }
    }

    fn horizontal_level(
        world: &World,
        pos: IVec3,
        kind: FluidKind,
        level: u8,
        falling: bool,
    ) -> Option<u8> {
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let support = world.is_solid(below)
            || matches!(fluid_info(world.get_block(below)), Some((k,0,_)) if k == kind);
        let next = if falling { 1 } else { level + 1 };
        (support && next <= fluid_max_level(kind)).then_some(next)
    }

    fn update_cell<const FILTER: bool>(&mut self, world: &mut World, pos: IVec3, changed: &mut TickChanges) {
        let id = world.get_block(pos);
        // notify() já acorda os vizinhos da edição. Não reenfileire os
        // mesmos vizinhos toda vez que uma posição seca é inspecionada.
        let Some((kind, level, falling)) = fluid_info(id) else {
            return;
        };

        // Água na dimensão infernal evapora (clássico): some no tick.
        if kind == FluidKind::Water && world.dimension.water_evaporates() {
            self.set::<FILTER>(world, pos, BlockId::AIR, changed);
            return;
        }
        // Interação água × lava (clássico).
        if kind == FluidKind::Lava {
            let above = world.get_block(IVec3::new(pos.x, pos.y + 1, pos.z));
            let water_above = matches!(fluid_info(above), Some((FluidKind::Water, _, _)));
            let water_side = DIRS4.iter().any(|d| {
                matches!(
                    fluid_info(world.get_block(pos + *d)),
                    Some((FluidKind::Water, _, _))
                )
            });
            if water_above || water_side {
                let result = if level == 0 {
                    OBSIDIAN
                } else if water_above {
                    STONE
                } else {
                    COBBLESTONE
                };
                self.set::<FILTER>(world, pos, result, changed);
                return;
            }
        }

        // Fluido correndo precisa de sustento: fonte vizinha, fluido
        // acima (caindo) ou vizinho correndo mais forte.
        if level > 0 {
            let (local_x, local_z) = (pos.x.rem_euclid(CHUNK_SIZE), pos.z.rem_euclid(CHUNK_SIZE));
            if local_x == 0 || local_x == CHUNK_SIZE - 1 || local_z == 0 || local_z == CHUNK_SIZE - 1 {
                let owner = ChunkPos::from_world(pos.x, pos.z);
                let mut unknown_neighbor = false;
                for d in DIRS4 {
                    let side = pos + d;
                    let target = ChunkPos::from_world(side.x, side.z);
                    if target != owner && !world.contains_chunk(target) {
                        self.remember_border(pos, target);
                        unknown_neighbor = true;
                    }
                }
                // Não secar, promover a fonte ou aumentar a corrente só
                // porque um possível aporte deixou de estar carregado.
                if unknown_neighbor {
                    return;
                }
            }
            let above = world.get_block(IVec3::new(pos.x, pos.y + 1, pos.z));
            let fed_from_above = matches!(fluid_info(above), Some((k, _, _)) if k == kind);
            let mut best_neighbor: Option<u8> = None;
            let mut source_neighbors = 0;
            for d in DIRS4 {
                if let Some((k, l, f)) = fluid_info(world.get_block(pos + d)) {
                    if k == kind {
                        if l == 0 {
                            source_neighbors += 1;
                        }
                        if let Some(offered) = Self::horizontal_level(world, pos + d, k, l, f) {
                            best_neighbor =
                                Some(best_neighbor.map_or(offered, |b: u8| b.min(offered)));
                        }
                    }
                }
            }
            // Água infinita: 2+ fontes vizinhas sobre apoio viram fonte.
            let below = IVec3::new(pos.x, pos.y - 1, pos.z);
            if kind == FluidKind::Water
                && source_neighbors >= 2
                && (world.is_solid(below)
                    || matches!(
                        fluid_info(world.get_block(below)),
                        Some((FluidKind::Water, 0, _))
                    ))
            {
                self.set::<FILTER>(world, pos, fluid_block(kind, 0, false), changed);
                return;
            }
            if !fed_from_above {
                match best_neighbor {
                    None => {
                        // Sem sustento: seca.
                        self.set::<FILTER>(world, pos, BlockId::AIR, changed);
                        return;
                    }
                    Some(best) => {
                        let desired = best;
                        if desired != level || falling {
                            self.set::<FILTER>(world, pos, fluid_block(kind, desired, false), changed);
                            return;
                        }
                    }
                }
            } else if !falling {
                // Alimentado de cima vira "caindo" forte.
                self.set::<FILTER>(world, pos, fluid_block(kind, 1, true), changed);
                return;
            }
        }

        // Espalha: primeiro para baixo (caindo), senão para os lados.
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let below_id = world.get_block(below);
        if below_id.is_air() && Self::in_loaded_chunk(world, below) {
            self.set::<FILTER>(world, below, fluid_block(kind, 1, true), changed);
            return;
        }
        // Água caindo sobre lava (e vice-versa) resolve na célula de
        // baixo pelo update dela.
        if is_fluid(below_id) && fluid_info(below_id).map(|(k, _, _)| k) != Some(kind) {
            self.enqueue(below, 0);
            return;
        }
        let Some(next_level) = Self::horizontal_level(world, pos, kind, level, falling) else {
            return;
        };
        for d in DIRS4 {
            let side = pos + d;
            let target_chunk = ChunkPos::from_world(side.x, side.z);
            if world.chunk(target_chunk).is_none() {
                self.remember_border(pos, target_chunk);
                continue;
            }
            let side_id = world.get_block(side);
            if side_id.is_air() {
                self.set::<FILTER>(world, side, fluid_block(kind, next_level, false), changed);
            } else if let Some((k, l, _)) = fluid_info(side_id) {
                if k != kind {
                    self.enqueue(side, 0); // interação resolve lá
                } else if l > next_level && l > 0 {
                    self.set::<FILTER>(world, side, fluid_block(kind, next_level, false), changed);
                }
            }
        }
    }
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

/// Esvazia o balde cheio na posição: coloca a fonte se o lugar aceita
/// (ar ou fluido correndo). Devolve o balde vazio.
pub fn empty_bucket(world: &mut World, pos: IVec3, held: ItemId) -> Option<ItemId> {
    let kind = match held {
        ITEM_WATER_BUCKET => FluidKind::Water,
        ITEM_LAVA_BUCKET => FluidKind::Lava,
        _ => return None,
    };
    // Água evapora na dimensão infernal: o balde continua cheio.
    if kind == FluidKind::Water && world.dimension.water_evaporates() {
        return None;
    }
    // Balde de água no caldeirão vazio enche o caldeirão.
    if kind == FluidKind::Water && world.get_block(pos) == crate::block::CAULDRON {
        world.set_block(pos, crate::block::CAULDRON_WATER);
        return Some(ITEM_BUCKET);
    }
    let current = world.get_block(pos);
    if !current.is_air()
        && !(is_fluid(current) && fluid_info(current).map(|(_, l, _)| l) != Some(0))
    {
        return None;
    }
    world.set_block(pos, fluid_block(kind, 0, false));
    Some(ITEM_BUCKET)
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
