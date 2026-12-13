//! Seleção de destino alcançável de fuga; não confunde a direção de
//! afastamento geométrico com um caminho do corpo físico.
use crate::cache::scope;
use crate::graph::Snapshot;
use crate::perception::{ray, Ray};
use crate::search::{bounded_select, Outcome};
use crate::world::{Vec3, World};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug)]
pub struct FleeRequest {
    pub start: usize,
    /// Posição dos pés. A sonda de visibilidade parte de +1,0 bloco.
    pub threat: Vec3,
    pub herd: Option<Vec3>,
    pub max_expansions: usize,
    /// Distância no grafo em segundos, não distância euclidiana.
    pub max_cost: f32,
    pub max_rays: u16,
    pub max_ray_cells: u16,
}

#[derive(Clone, Debug)]
pub struct FleeResult {
    pub outcome: Outcome,
    pub raycasts: u16,
    pub cover_cache_hits: u16,
    pub stale: bool,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Key {
    threat: [u32; 3],
    destination: usize,
    cell_limit: u16,
}

pub struct FleePlanner {
    tag: Option<(u64, u64)>,
    cache: HashMap<Key, bool>,
    order: VecDeque<Key>,
    capacity: usize,
}

impl FleePlanner {
    pub fn new(cover_capacity: usize) -> Self {
        Self {
            tag: None,
            cache: HashMap::new(),
            order: VecDeque::new(),
            capacity: cover_capacity.min(4096),
        }
    }
    fn remember(&mut self, key: Key, covered: bool) {
        if self.capacity > 0 {
            if self.order.len() == self.capacity {
                self.cache
                    .remove(&self.order.pop_front().expect("cache não vazio"));
            }
            self.order.push_back(key);
            self.cache.insert(key, covered);
        }
    }
    pub fn plan(&mut self, world: &World, snapshot: &Snapshot, req: FleeRequest) -> FleeResult {
        let mut result = FleeResult {
            outcome: Outcome::BudgetExceeded,
            raycasts: 0,
            cover_cache_hits: 0,
            stale: world.revision() != snapshot.revision,
        };
        if result.stale || !finite(req.threat) || req.herd.is_some_and(|pos| !finite(pos)) {
            return result;
        }
        if self.tag != Some(scope(snapshot)) {
            self.cache.clear();
            self.order.clear();
            self.tag = Some(scope(snapshot));
        }
        let thr = [
            req.threat.x.to_bits(),
            req.threat.y.to_bits(),
            req.threat.z.to_bits(),
        ];
        let rays = req.max_rays.min(64);
        let cells = req.max_ray_cells.min(192);
        result.outcome = bounded_select(
            snapshot,
            req.start,
            req.max_expansions.min(2_048),
            req.max_cost,
            |reachable| {
                let mut best = req.start;
                let mut best_score = f32::NEG_INFINITY;
                let mut candidates = reachable
                    .iter()
                    .map(|&(id, cost)| {
                        let node = &snapshot.nodes[id];
                        let p = node.pos;
                        let dist = (p - req.threat).length().min(28.0);
                        let separation = req
                            .herd
                            .map_or(0.0, |h| (p - h).horizontal_length().min(20.0));
                        let water = world.water_depth(p);
                        let hazard = if node.swim {
                            2.6
                        } else {
                            0.45 * f32::from(water)
                        } + if node.edges.len() <= 1 { 0.55 } else { 0.0 };
                        // Mais longe não vence automaticamente um abrigo rápido.
                        let base = 0.82 * dist - 0.19 * separation - 1.30 * cost - hazard;
                        (id, base)
                    })
                    .collect::<Vec<_>>();
                candidates.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                // Cobertura vale até 4,2 unidades, então candidatos abaixo
                // desse limite em relação ao melhor não podem ganhar.
                const COVER: f32 = 4.2;
                for (id, base) in candidates {
                    if base + COVER < best_score {
                        break;
                    }
                    let key = Key {
                        threat: thr,
                        destination: id,
                        cell_limit: cells,
                    };
                    let covered = if rays == 0 || cells == 0 {
                        false
                    } else if let Some(&blocked) = self.cache.get(&key) {
                        result.cover_cache_hits += 1;
                        blocked
                    } else if result.raycasts < rays {
                        result.raycasts += 1;
                        let p = snapshot.nodes[id].pos;
                        let a = req.threat + Vec3::new(0.0, 1.0, 0.0);
                        let b = p + Vec3::new(0.0, 0.75 * snapshot.profile.height, 0.0);
                        match ray(world, a, b, cells) {
                            Ray::BudgetExceeded => false, // desconhecido não vira oclusão
                            Ray::Clear => {
                                self.remember(key, false);
                                false
                            }
                            Ray::Blocked => {
                                self.remember(key, true);
                                true
                            }
                        }
                    } else {
                        false
                    };
                    let score = base + if covered { COVER } else { 0.0 };
                    if score > best_score || (score == best_score && id < best) {
                        best_score = score;
                        best = id;
                    }
                }
                best
            },
        );
        result
    }
}

pub fn plan(world: &World, snapshot: &Snapshot, req: FleeRequest) -> FleeResult {
    FleePlanner::new(0).plan(world, snapshot, req)
}
fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}
