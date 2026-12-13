//! Busca de rota. A hierarquia entrega um corredor candidato; a malha
//! fina comprova cada transição, inclusive dentro dos chunks.
use crate::graph::Snapshot;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Kind {
    Local,
    Hierarchical,
    Flee,
}

#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub start: usize,
    pub goal: usize,
    pub kind: Kind,
    pub max_expansions: usize,
    /// Limite superior da velocidade horizontal em qualquer aresta.
    /// <=0 ou não finito desabilita a heurística.
    pub max_speed: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub nodes: Vec<usize>,
    pub cost: f32,
    pub expansions: usize,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Complete(Route),
    Partial(Route),
    ProvenUnreachable,
    BudgetExceeded,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct RegionKey((i32, i32), u32);
pub(crate) type Corridor = Vec<RegionKey>;

pub(crate) fn region(snapshot: &Snapshot, id: usize) -> Option<RegionKey> {
    let n = snapshot.nodes.get(id)?;
    Some(RegionKey(n.chunk, n.region))
}

#[derive(Clone, Copy, Debug)]
struct HeapEntry<K> {
    key: K,
    cost: f32,
    rank: f32,
}
impl<K: Ord> Ord for HeapEntry<K> {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .rank
            .total_cmp(&self.rank)
            // Prefere o maior g em empates de f: segue em direção ao alvo.
            .then_with(|| self.cost.total_cmp(&other.cost))
            .then_with(|| other.key.cmp(&self.key))
    }
}
impl<K: Ord> PartialOrd for HeapEntry<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<K: Ord> PartialEq for HeapEntry<K> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl<K: Ord> Eq for HeapEntry<K> {}

#[derive(Clone, Copy, Debug)]
struct Visit<K> {
    cost: f32,
    prev: K,
}

#[derive(Debug)]
pub(crate) struct RegionIndex {
    arcs: HashMap<RegionKey, BTreeMap<RegionKey, f32>>,
    min_cost: f32,
}
impl Default for RegionIndex {
    fn default() -> Self {
        Self {
            arcs: HashMap::new(),
            min_cost: f32::INFINITY,
        }
    }
}
impl RegionIndex {
    pub(crate) fn build(snapshot: &Snapshot) -> Self {
        let mut index = Self::default();
        index.extend(snapshot, 0..snapshot.portals.len());
        index
    }
    pub(crate) fn extend(&mut self, snapshot: &Snapshot, range: std::ops::Range<usize>) {
        for portal in &snapshot.portals[range] {
            let Some(a) = region(snapshot, portal.from) else {
                continue;
            };
            let Some(b) = region(snapshot, portal.to) else {
                continue;
            };
            if a != b && portal.cost.is_finite() && portal.cost >= 0.0 {
                self.min_cost = self.min_cost.min(portal.cost);
                self.arcs
                    .entry(a)
                    .or_default()
                    .entry(b)
                    .and_modify(|v| *v = v.min(portal.cost))
                    .or_insert(portal.cost);
            }
        }
    }
    fn estimate(&self, node: RegionKey, goal: RegionKey) -> f32 {
        // Distância de Chebyshev: portais vizinhos cruzam no máximo um
        // chunk por eixo. Não é usada como prova de alcance.
        let (nx, nz) = node.0;
        let (gx, gz) = goal.0;
        if self.min_cost.is_finite() {
            nx.abs_diff(gx).max(nz.abs_diff(gz)) as f32 * self.min_cost
        } else {
            0.0
        }
    }
}

#[derive(Debug)]
struct Frontier<K> {
    open: BinaryHeap<HeapEntry<K>>,
    seen: HashMap<K, Visit<K>>,
    start: K,
}
impl<K: Copy + Eq + Ord + std::hash::Hash> Frontier<K> {
    fn new(start: K, rank: f32) -> Self {
        Self {
            open: BinaryHeap::from([HeapEntry {
                key: start,
                cost: 0.0,
                rank,
            }]),
            seen: HashMap::from([(
                start,
                Visit {
                    cost: 0.0,
                    prev: start,
                },
            )]),
            start,
        }
    }
    fn current(&self, node: HeapEntry<K>) -> bool {
        self.seen
            .get(&node.key)
            .is_some_and(|v| v.cost == node.cost)
    }
    fn offer(&mut self, prev: K, key: K, cost: f32, heuristic: f32) {
        if !cost.is_finite() || self.seen.get(&key).is_some_and(|v| v.cost <= cost) {
            return;
        }
        self.seen.insert(key, Visit { cost, prev });
        self.open.push(HeapEntry {
            key,
            cost,
            rank: cost + heuristic,
        });
    }
    fn path(&self, mut node: K) -> (Vec<K>, f32) {
        let mut path = vec![node];
        let cost = self.seen[&node].cost;
        while node != self.start {
            node = self.seen[&node].prev;
            path.push(node);
        }
        path.reverse();
        (path, cost)
    }
}

#[derive(Debug)]
struct RegionSearch {
    frontier: Frontier<RegionKey>,
    target: RegionKey,
}
enum RegionStep {
    Continue,
    Found(Corridor),
    Exhausted,
}
impl RegionSearch {
    fn one(&mut self, index: &RegionIndex) -> RegionStep {
        let Some(item) = self.frontier.open.pop() else {
            return RegionStep::Exhausted;
        };
        if !self.frontier.current(item) {
            return RegionStep::Continue;
        }
        if item.key == self.target {
            return RegionStep::Found(self.frontier.path(item.key).0);
        }
        if let Some(arcs) = index.arcs.get(&item.key) {
            for (&to, &cost) in arcs {
                self.frontier.offer(
                    item.key,
                    to,
                    item.cost + cost,
                    index.estimate(to, self.target),
                );
            }
        }
        RegionStep::Continue
    }
}

fn distance(snapshot: &Snapshot, a: usize, b: usize) -> f32 {
    let d = snapshot.nodes[a].pos - snapshot.nodes[b].pos;
    (d.x * d.x + d.z * d.z).sqrt()
}

fn remaining(snapshot: &Snapshot, a: usize, b: usize) -> f32 {
    let d = snapshot.nodes[a].pos - snapshot.nodes[b].pos;
    d.x * d.x + d.y * d.y + d.z * d.z
}

fn estimate(snapshot: &Snapshot, req: Request, point: usize) -> f32 {
    if req.max_speed > 0.0 && req.max_speed.is_finite() {
        distance(snapshot, point, req.goal) / req.max_speed
            * if req.kind == Kind::Flee { 1.45 } else { 1.0 }
    } else {
        0.0
    }
}

#[derive(Debug)]
struct NodeSearch {
    frontier: Frontier<usize>,
    allowed: Option<BTreeSet<RegionKey>>,
    best: usize,
    best_distance: f32,
}
enum NodeStep {
    Continue,
    Found,
    Exhausted,
}
impl NodeSearch {
    fn new(snapshot: &Snapshot, req: Request, corridor: Option<&Corridor>) -> Self {
        Self {
            frontier: Frontier::new(req.start, estimate(snapshot, req, req.start)),
            allowed: corridor.map(|r| r.iter().copied().collect()),
            best: req.start,
            best_distance: remaining(snapshot, req.start, req.goal),
        }
    }
    fn one(&mut self, snapshot: &Snapshot, req: Request) -> NodeStep {
        let Some(item) = self.frontier.open.pop() else {
            return NodeStep::Exhausted;
        };
        if !self.frontier.current(item) {
            return NodeStep::Continue;
        }
        if item.key == req.goal {
            return NodeStep::Found;
        }
        for edge in &snapshot.nodes[item.key].edges {
            if !edge.cost.is_finite() || edge.cost < 0.0 || edge.to >= snapshot.nodes.len() {
                continue;
            }
            if let Some(allowed) = &self.allowed {
                if !region(snapshot, edge.to).is_some_and(|r| allowed.contains(&r)) {
                    continue;
                }
            }
            let next_cost = item.cost + edge.cost;
            if !next_cost.is_finite() {
                continue;
            }
            self.frontier.offer(
                item.key,
                edge.to,
                next_cost,
                estimate(snapshot, req, edge.to),
            );
            let d = remaining(snapshot, edge.to, req.goal);
            if d < self.best_distance && edge.to != req.goal {
                self.best = edge.to;
                self.best_distance = d;
            }
        }
        if self.frontier.open.is_empty() {
            NodeStep::Exhausted
        } else {
            NodeStep::Continue
        }
    }
    fn route(&self, snapshot: &Snapshot, goal: usize, work: usize) -> Route {
        let nodes = self.frontier.path(goal).0;
        // Em weighted A*, um predecessor pode melhorar após a primeira
        // descoberta. Publica o custo das arestas na rota materializada.
        let cost = nodes
            .windows(2)
            .map(|w| {
                snapshot.nodes[w[0]]
                    .edges
                    .iter()
                    .filter(|e| e.to == w[1] && e.cost >= 0.0 && e.cost.is_finite())
                    .map(|e| e.cost)
                    .fold(f32::INFINITY, f32::min)
            })
            .sum();
        Route {
            nodes,
            cost,
            expansions: work,
            revision: snapshot.revision,
        }
    }
}

#[derive(Debug)]
enum Phase {
    Abstract(RegionSearch),
    Fine(NodeSearch),
    Finished,
}

#[derive(Debug)]
pub(crate) struct Job {
    pub(crate) req: Request,
    pub(crate) corridor: Option<Corridor>,
    phase: Phase,
    work: usize,
    ready: Option<Outcome>,
}

impl Job {
    pub(crate) fn new(snapshot: &Snapshot, req: Request, cached: Option<Corridor>) -> Self {
        let live = region(snapshot, req.start).zip(region(snapshot, req.goal));
        let mut job = Self {
            req,
            corridor: cached,
            phase: Phase::Finished,
            work: 0,
            ready: None,
        };
        match live {
            None => job.ready = Some(Outcome::ProvenUnreachable),
            Some(_) if req.start == req.goal => {
                job.ready = Some(Outcome::Complete(Route {
                    nodes: vec![req.start],
                    cost: 0.0,
                    expansions: 0,
                    revision: snapshot.revision,
                }));
            }
            Some(_) if req.max_expansions == 0 => job.ready = Some(Outcome::BudgetExceeded),
            Some((start, end))
                if req.kind == Kind::Hierarchical && start.0 != end.0 && job.corridor.is_none() =>
            {
                job.phase = Phase::Abstract(RegionSearch {
                    frontier: Frontier::new(start, 0.0),
                    target: end,
                });
            }
            _ => job.phase = Phase::Fine(NodeSearch::new(snapshot, req, job.corridor.as_ref())),
        }
        job
    }

    pub(crate) fn needs_index(&self) -> bool {
        matches!(self.phase, Phase::Abstract(_))
    }

    pub(crate) fn advance(
        &mut self,
        snapshot: &Snapshot,
        index: &RegionIndex,
        slice: usize,
    ) -> (usize, Option<Outcome>) {
        if let Some(outcome) = self.ready.take() {
            return (0, Some(outcome));
        }
        let limit = self.req.max_expansions.min(self.work.saturating_add(slice));
        let previous = self.work;
        while self.work < limit {
            self.work += 1;
            match &mut self.phase {
                Phase::Abstract(section) => match section.one(index) {
                    RegionStep::Continue => {}
                    RegionStep::Found(corridor) => {
                        self.corridor = Some(corridor);
                        self.phase = Phase::Fine(NodeSearch::new(
                            snapshot,
                            self.req,
                            self.corridor.as_ref(),
                        ));
                    }
                    RegionStep::Exhausted => {
                        // A ausência de corredor abstrato não é prova: pode
                        // haver arestas locais direcionadas entre regiões.
                        self.phase = Phase::Fine(NodeSearch::new(snapshot, self.req, None));
                    }
                },
                Phase::Fine(section) => match section.one(snapshot, self.req) {
                    NodeStep::Continue => {}
                    NodeStep::Found => {
                        return (
                            self.work - previous,
                            Some(Outcome::Complete(section.route(
                                snapshot,
                                self.req.goal,
                                self.work,
                            ))),
                        )
                    }
                    NodeStep::Exhausted if section.allowed.is_some() => {
                        self.corridor = None;
                        self.phase = Phase::Fine(NodeSearch::new(snapshot, self.req, None));
                    }
                    NodeStep::Exhausted => {
                        return (self.work - previous, Some(Outcome::ProvenUnreachable))
                    }
                },
                Phase::Finished => break,
            }
        }
        if self.work >= self.req.max_expansions {
            let outcome = match &self.phase {
                Phase::Fine(section) if section.best != self.req.start => {
                    Outcome::Partial(section.route(snapshot, section.best, self.work))
                }
                _ => Outcome::BudgetExceeded,
            };
            (self.work - previous, Some(outcome))
        } else {
            (self.work - previous, None)
        }
    }
}

pub fn find(snapshot: &Snapshot, request: Request) -> Outcome {
    let needs_index = request.kind == Kind::Hierarchical
        && region(snapshot, request.start)
            .zip(region(snapshot, request.goal))
            .is_some_and(|(a, b)| a.0 != b.0);
    let index = if needs_index {
        RegionIndex::build(snapshot)
    } else {
        RegionIndex::default()
    };
    let mut job = Job::new(snapshot, request, None);
    job.advance(snapshot, &index, request.max_expansions)
        .1
        .expect("find executa o orçamento integral")
}

/// Dijkstra limitado por custo e por remoções da fila. O escore é
/// aplicado só a nós realmente alcançados e liquidados pela busca.
/// Esgotar a distância especificada é concluir a consulta; esgotar o
/// orçamento computacional produz uma rota parcial (ou BudgetExceeded).
pub fn bounded_safe(
    snapshot: &Snapshot,
    start: usize,
    max_expansions: usize,
    max_cost: f32,
    mut score: impl FnMut(usize, f32) -> f32,
) -> Outcome {
    bounded_select(snapshot, start, max_expansions, max_cost, |settled| {
        let mut best = (start, f32::NEG_INFINITY, 0.0);
        for &(id, cost) in settled {
            let s = score(id, cost);
            if s > best.1 || (s == best.1 && (cost < best.2 || (cost == best.2 && id < best.0))) {
                best = (id, s, cost);
            }
        }
        best.0
    })
}

/// Aplica um seletor em lote aos nós liquidados. Permite separar uma
/// lista curta de candidatos antes de fazer consultas geométricas caras.
pub(crate) fn bounded_select(
    snapshot: &Snapshot,
    start: usize,
    max_expansions: usize,
    max_cost: f32,
    select: impl FnOnce(&[(usize, f32)]) -> usize,
) -> Outcome {
    if snapshot.nodes.get(start).is_none() {
        return Outcome::ProvenUnreachable;
    }
    if max_expansions == 0 {
        return Outcome::BudgetExceeded;
    }
    let max_cost = if max_cost.is_nan() {
        0.0
    } else {
        max_cost.max(0.0)
    };
    let mut frontier = Frontier::new(start, 0.0);
    let mut settled = Vec::with_capacity(max_expansions.min(128));
    let mut work = 0;
    while work < max_expansions {
        let Some(node) = frontier.open.pop() else {
            break;
        };
        work += 1;
        if !frontier.current(node) {
            continue;
        }
        settled.push((node.key, node.cost));
        for edge in &snapshot.nodes[node.key].edges {
            let cost = node.cost + edge.cost;
            if edge.to < snapshot.nodes.len() && edge.cost >= 0.0 && cost <= max_cost {
                frontier.offer(node.key, edge.to, cost, 0.0);
            }
        }
    }
    let chosen = select(&settled);
    debug_assert!(settled.iter().any(|&(id, _)| chosen == id));
    let (nodes, cost) = frontier.path(chosen);
    let route = Route {
        nodes,
        cost,
        expansions: work,
        revision: snapshot.revision,
    };
    if frontier.open.is_empty() {
        Outcome::Complete(route)
    } else if chosen != start {
        Outcome::Partial(route)
    } else {
        Outcome::BudgetExceeded
    }
}
