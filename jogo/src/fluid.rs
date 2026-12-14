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

use std::collections::{HashSet, VecDeque};

use crate::block::{
    fluid_block, fluid_info, fluid_max_level, is_fluid, FluidKind, BlockId, COBBLESTONE, LAVA,
    OBSIDIAN, STONE, WATER,
};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, SECTION_HEIGHT, SECTIONS_PER_CHUNK, WORLD_HEIGHT};
use crate::item::{ItemId, ITEM_BUCKET, ITEM_LAVA_BUCKET, ITEM_WATER_BUCKET};
use crate::math::IVec3;
use crate::world::World;

/// Teto de posições de fluido processadas por tick de jogo (0,05 s).
pub const FLUID_BUDGET_PER_TICK: usize = 256;
const WATER_DELAY_TICKS: u64 = 5; // 0,25 s
const LAVA_DELAY_TICKS: u64 = 30; // 1,5 s

#[derive(Default)]
pub struct FluidSystem {
    queue: VecDeque<(IVec3, u64)>,
    queued: HashSet<IVec3>,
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
            std::array::from_fn(|s| center.section_summary(s).any_id(is_fluid));
        let center_blocks = center.blocks();
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let Some(neighbor) = world.chunk(pos.offset(dx, dz)) else {
                continue; // lado ausente: fronteira segue congelada
            };
            let neighbor_blocks = neighbor.blocks();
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
                    && !neighbor.section_summary(section).any_id(is_fluid)
                {
                    continue;
                }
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
                        // Caminho rápido do mar: fonte encostada em
                        // fonte igual do outro lado decide só com
                        // abaixo/dentro/ao-longo, lidos da fatia —
                        // sem isso, decidir a estabilidade de cada
                        // célula do oceano custava mais que a
                        // notificação antiga inteira.
                        if inside_id == outside_id
                            && (inside_id == WATER || inside_id == LAVA)
                            && (1..15).contains(&i)
                            && y > 0
                            && !(inside_id == WATER && world.dimension.water_evaporates())
                        {
                            if !fonte_estavel(world, center_blocks, in_idx, y, in_inward, along, inside_id) {
                                self.enqueue(inside, 0);
                            }
                            if !fonte_estavel(world, neighbor_blocks, out_idx, y, out_inward, along, outside_id) {
                                self.enqueue(outside, 0);
                            }
                            continue;
                        }
                        for (p, id) in [(inside, inside_id), (outside, outside_id)] {
                            if is_fluid(id) && fronteira_ativa(world, &get, p, id) {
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
                budget -= 1;
                self.update_cell(world, pos, &mut changed);
            }
            // Devolvidos mantêm a ordem na frente da fila.
            for item in deferred.into_iter().rev() {
                self.queue.push_front(item);
            }
        }
        // Religa uma vez só os chunks que mudaram (+ vizinhos), em vez
        // de religar a cada célula espalhada.
        if !changed.is_empty() {
            let mut positions = Vec::new();
            for pos in &changed {
                let cp = crate::chunk::ChunkPos::from_world(pos.x, pos.z);
                for p in [cp, cp.offset(1, 0), cp.offset(-1, 0), cp.offset(0, 1), cp.offset(0, -1)] {
                    if !positions.contains(&p) {
                        positions.push(p);
                    }
                }
            }
            world.relight_positions(&positions);
        }
        changed
    }

    fn set(&mut self, world: &mut World, pos: IVec3, id: BlockId, changed: &mut Vec<IVec3>) {
        if world.is_resident(pos) && world.get_block(pos) != id {
            world.set_block_quiet(pos, id);
            changed.push(pos);
            self.notify(pos);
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
            // (ex.: bloco que segurava a água foi quebrado).
            for d in DIRS6 {
                if is_fluid(world.get_block(pos + d)) {
                    self.enqueue(pos + d, 0);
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
            let fed_from_above =
                matches!(fluid_info(above), Some((k, _, _)) if k == kind);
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
            let below = IVec3::new(pos.x, pos.y - 1, pos.z);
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
        let delay = match kind {
            FluidKind::Water => WATER_DELAY_TICKS,
            FluidKind::Lava => LAVA_DELAY_TICKS,
        };
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let below_id = world.get_block(below);
        if below_id.is_air() {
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
        let can_spread_side = world.is_solid(below)
            || matches!(fluid_info(below_id), Some((k, 0, _)) if k == kind);
        if !can_spread_side || level >= fluid_max_level(kind) {
            return;
        }
        let next_level = if falling { 1 } else { level + 1 };
        for d in DIRS4 {
            let side = pos + d;
            if !world.is_resident(side) {
                continue; // fronteira de carregamento: congela, não invade
            }
            let side_id = world.get_block(side);
            if side_id.is_air() {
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
    if below.is_air() {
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
        if side.is_air() {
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
        let fed_from_above =
            matches!(above.and_then(fluid_info), Some((k, _, _)) if k == kind);
        let mut best_neighbor: Option<u8> = None;
        let mut source_neighbors = 0;
        let mut absent_neighbor = false;
        for d in DIRS4 {
            match get(pos + d) {
                None => absent_neighbor = true,
                Some(nid) => {
                    if let Some((k, l, falling_n)) = fluid_info(nid) {
                        if k == kind {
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
        let below = IVec3::new(pos.x, pos.y - 1, pos.z);
        let below_id = get(below).unwrap_or(BlockId::AIR);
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
    if below_id.is_air() {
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
    if !current.is_air() && !(is_fluid(current) && fluid_info(current).map(|(_, l, _)| l) != Some(0)) {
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
