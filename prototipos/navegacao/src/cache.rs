//! Caches de rota local, corredor abstrato e ausência comprovada.
//! Chaves densas só valem para a identidade/revisão do snapshot.
use crate::graph::Snapshot;
use crate::search::{region, Corridor, Kind, Outcome, RegionKey, Request, Route};
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

type Scope = (u64, u64);
pub(crate) fn scope(snapshot: &Snapshot) -> Scope {
    (snapshot.id, snapshot.revision)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CacheStats {
    pub route_hits: u64,
    pub corridor_hits: u64,
    pub negative_hits: u64,
}

#[derive(Debug)]
struct Bounded<K, V> {
    keys: VecDeque<K>,
    map: HashMap<K, V>,
    capacity: usize,
}
impl<K: Copy + Eq + Hash, V> Bounded<K, V> {
    fn new(capacity: usize) -> Self {
        Self {
            keys: VecDeque::new(),
            map: HashMap::new(),
            capacity,
        }
    }
    fn insert(&mut self, key: K, value: V) {
        if self.capacity == 0 {
            return;
        }
        if !self.map.contains_key(&key) {
            if self.keys.len() == self.capacity {
                self.map
                    .remove(&self.keys.pop_front().expect("cache não vazio"));
            }
            self.keys.push_back(key);
        }
        self.map.insert(key, value);
    }
    fn clear(&mut self) {
        self.map.clear();
        self.keys.clear();
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct PosKey {
    start: usize,
    goal: usize,
    kind: Kind,
    speed: u32,
}
impl From<Request> for PosKey {
    fn from(r: Request) -> Self {
        Self {
            start: r.start,
            goal: r.goal,
            kind: r.kind,
            speed: r.max_speed.to_bits(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Cache {
    scope: Option<Scope>,
    routes: Bounded<PosKey, Route>,
    corridors: Bounded<(RegionKey, RegionKey), Corridor>,
    negative: Bounded<(usize, usize), ()>,
    stats: CacheStats,
}
impl Cache {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            scope: None,
            routes: Bounded::new(capacity),
            corridors: Bounded::new(capacity),
            negative: Bounded::new(capacity),
            stats: CacheStats::default(),
        }
    }
    pub(crate) fn sync(&mut self, snapshot: &Snapshot) {
        let current = scope(snapshot);
        if self.scope != Some(current) {
            self.routes.clear();
            self.corridors.clear();
            self.negative.clear();
            self.scope = Some(current);
        }
    }
    pub(crate) fn stats(&self) -> CacheStats {
        self.stats
    }
    pub(crate) fn lookup(&mut self, r: Request) -> Option<Outcome> {
        if self.negative.map.contains_key(&(r.start, r.goal)) {
            self.stats.negative_hits += 1;
            return Some(Outcome::ProvenUnreachable);
        }
        let mut route = self.routes.map.get(&r.into())?.clone();
        route.expansions = 0;
        self.stats.route_hits += 1;
        Some(Outcome::Complete(route))
    }
    pub(crate) fn corridor(&mut self, snapshot: &Snapshot, r: Request) -> Option<Corridor> {
        if r.kind != Kind::Hierarchical {
            return None;
        }
        let key = (region(snapshot, r.start)?, region(snapshot, r.goal)?);
        let out = self.corridors.map.get(&key)?.clone();
        self.stats.corridor_hits += 1;
        Some(out)
    }
    pub(crate) fn store(
        &mut self,
        snapshot: &Snapshot,
        r: Request,
        outcome: &Outcome,
        corridor: Option<&Corridor>,
    ) {
        match outcome {
            Outcome::Complete(route) => {
                if route.nodes.len() <= 512 {
                    self.routes.insert(r.into(), route.clone());
                }
                if let (Some(c), Some(a), Some(b)) = (
                    corridor,
                    region(snapshot, r.start),
                    region(snapshot, r.goal),
                ) {
                    if c.len() <= 128 {
                        self.corridors.insert((a, b), c.clone());
                    }
                }
            }
            Outcome::ProvenUnreachable => self.negative.insert((r.start, r.goal), ()),
            Outcome::Partial(_) | Outcome::BudgetExceeded => {}
        }
    }
}
