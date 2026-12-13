//! Comando local de manada e reserva de passagem, separados da física.
use crate::perception::Neighbors;
use crate::world::Vec3;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const COHESION: f32 = 0.22;
const SEPARATION: f32 = 0.55;
const FOLLOW_SPACING: f32 = 1.25;
const LOST_DISTANCE: f32 = 1.6;
const REJOIN_DISTANCE: f32 = 0.85;
const LOST_TICKS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Leader,
    Follower,
}

#[derive(Clone, Copy, Debug)]
pub struct Directive {
    pub role: Role,
    /// Direção preferida de steering, nunca deslocamento obrigatório.
    pub desire: Vec3,
    /// Pulso de pedido ao scheduler; a liderança tem sua própria política de rota.
    pub request_personal_route: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Follow {
    lost: u8,
    requested: bool,
}

#[derive(Debug)]
pub struct Herd {
    leader: u32,
    members: BTreeSet<u32>,
    follow: BTreeMap<u32, Follow>,
}

impl Herd {
    pub fn new(leader: u32) -> Self {
        Self {
            leader,
            members: BTreeSet::from([leader]),
            follow: BTreeMap::new(),
        }
    }
    pub fn leader(&self) -> u32 {
        self.leader
    }

    pub fn set_members(&mut self, members: &[u32]) {
        self.members.clear();
        self.members
            .extend(members.iter().copied().chain([self.leader]));
        self.follow
            .retain(|id, _| self.members.contains(id) && *id != self.leader);
    }

    pub fn set_leader(&mut self, leader: u32) {
        self.members.insert(leader);
        self.follow.remove(&leader);
        self.leader = leader;
    }

    pub fn directive(
        &mut self,
        id: u32,
        position: Vec3,
        leader_position: Vec3,
        steering_target: Vec3,
        corridor_error: f32,
        neighbors: &Neighbors,
    ) -> Directive {
        let (role, request) = if id == self.leader {
            (Role::Leader, false)
        } else if self.members.contains(&id) {
            let state = self.follow.entry(id).or_default();
            if !corridor_error.is_finite() || corridor_error > LOST_DISTANCE {
                state.lost = state.lost.saturating_add(1);
            } else if corridor_error < REJOIN_DISTANCE {
                *state = Follow::default();
            }
            let request = state.lost >= LOST_TICKS && !state.requested;
            if request {
                state.requested = true;
            }
            (Role::Follower, request)
        } else {
            (Role::Follower, false)
        };
        let mut repel = Vec3::new(0.0, 0.0, 0.0);
        let mut center = Vec3::new(0.0, 0.0, 0.0);
        let mut count = 0;
        for n in neighbors.as_slice() {
            let p = n.sample.pos;
            let delta = Vec3::new(p.x - position.x, 0.0, p.z - position.z);
            let d = delta.horizontal_length();
            if d > 0.0001 && d < FOLLOW_SPACING {
                repel = repel - delta * ((FOLLOW_SPACING - d) / (FOLLOW_SPACING * d));
            } else if d <= 0.0001 {
                repel = repel + Vec3::new(if id < n.sample.id { -1.0 } else { 1.0 }, 0.0, 0.0);
            }
            if self.members.contains(&n.sample.id) {
                center = center + delta;
                count += 1;
            }
        }
        if count > 0 {
            center = center * (1.0 / count as f32);
        }
        let target = flat(steering_target - position);
        let toward_leader = flat(leader_position - position);
        let cohesion =
            if role == Role::Follower && toward_leader.horizontal_length() > FOLLOW_SPACING {
                (normal(toward_leader) + normal(center)) * 0.5
            } else {
                Vec3::new(0.0, 0.0, 0.0)
            };
        let desire = normal(target) + repel * SEPARATION + cohesion * COHESION;
        Directive {
            role,
            desire: limit(desire),
            request_personal_route: request,
        }
    }

    /// Um pedido rejeitado por orçamento pode ser repetido; ao alcançar o
    /// corredor, a histerese rearma automaticamente a recuperação.
    pub fn retry_follower(&mut self, id: u32) {
        if let Some(state) = self.follow.get_mut(&id) {
            state.lost = 0;
            state.requested = false;
        }
    }
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}
fn normal(v: Vec3) -> Vec3 {
    let len = v.horizontal_length();
    if len > 1e-6 {
        v * (1.0 / len)
    } else {
        Vec3::new(0.0, 0.0, 0.0)
    }
}
fn limit(v: Vec3) -> Vec3 {
    let len = v.horizontal_length();
    if len > 1.0 {
        v * (1.0 / len)
    } else {
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
}

impl Direction {
    const fn idx(self) -> usize {
        match self {
            Self::Forward => 0,
            Self::Reverse => 1,
        }
    }
    const fn other(self) -> Self {
        match self {
            Self::Forward => Self::Reverse,
            Self::Reverse => Self::Forward,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant {
    pub id: u32,
    pub direction: Direction,
}

/// Uma direção ativa até todos os ocupantes confirmarem a saída. Ao surgir
/// demanda oposta, admite-se no máximo o saldo do lote na direção atual.
#[derive(Debug)]
pub struct Lane {
    capacity: usize,
    batch: usize,
    served: usize,
    active: Option<Direction>,
    next_turn: Direction,
    queue: [VecDeque<u32>; 2],
    waiting: BTreeMap<u32, Direction>,
    occupants: BTreeSet<u32>,
}

impl Lane {
    pub fn new(capacity: usize, batch_limit: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            batch: batch_limit.max(1),
            served: 0,
            active: None,
            next_turn: Direction::Forward,
            queue: std::array::from_fn(|_| VecDeque::new()),
            waiting: BTreeMap::new(),
            occupants: BTreeSet::new(),
        }
    }
    /// Idempotente para pedidos repetidos; trocar de direção exige cancelar.
    pub fn request(&mut self, id: u32, direction: Direction) -> bool {
        if self.waiting.contains_key(&id) || self.occupants.contains(&id) {
            return false;
        }
        self.waiting.insert(id, direction);
        self.queue[direction.idx()].push_back(id);
        true
    }
    pub fn grant(&mut self) -> Option<Grant> {
        if self.occupants.len() >= self.capacity {
            return None;
        }
        if self.occupants.is_empty() {
            match self.active {
                Some(current)
                    if !self.queue[current.idx()].is_empty()
                        && (self.queue[current.other().idx()].is_empty()
                            || self.served < self.batch) => {}
                _ => {
                    let best = if !self.queue[self.next_turn.idx()].is_empty() {
                        self.next_turn
                    } else {
                        self.next_turn.other()
                    };
                    if self.queue[best.idx()].is_empty() {
                        self.active = None;
                        self.served = 0;
                        return None;
                    }
                    self.active = Some(best);
                    self.served = 0;
                    self.next_turn = best.other();
                }
            }
        }
        let direction = self.active?;
        if self.served >= self.batch && !self.queue[direction.other().idx()].is_empty() {
            return None;
        }
        let id = self.queue[direction.idx()].pop_front()?;
        self.waiting.remove(&id);
        self.occupants.insert(id);
        self.served = self.served.saturating_add(1);
        Some(Grant { id, direction })
    }
    /// Só chamar depois de sair fisicamente da passagem ou remover a entidade.
    pub fn release(&mut self, id: u32) -> bool {
        self.occupants.remove(&id)
    }
    /// Nunca cancela passagem de quem ainda está fisicamente no corredor.
    pub fn cancel(&mut self, id: u32) -> bool {
        let Some(direction) = self.waiting.remove(&id) else {
            return false;
        };
        self.queue[direction.idx()].retain(|&other| other != id);
        true
    }
    pub fn queued(&self) -> usize {
        self.waiting.len()
    }
    pub fn in_flight(&self) -> usize {
        self.occupants.len()
    }
    pub fn active_direction(&self) -> Option<Direction> {
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perception::{Sample, SpatialHash};

    #[test]
    fn followers_request_only_after_losing_corridor_and_stop_spam() {
        let mut herd = Herd::new(1);
        herd.set_members(&[1, 2]);
        let a = Vec3::new(0.0, 1.0, 0.0);
        let b = Vec3::new(0.0, 1.0, 2.0);
        let target = Vec3::new(5.0, 1.0, 0.0);
        let mut index = SpatialHash::default();
        index.rebuild(&[Sample { id: 1, pos: b }, Sample { id: 2, pos: a }]);
        let neighbors = index.neighbors(2, a, 3.0);
        for _ in 0..10 {
            assert!(
                !herd
                    .directive(2, a, b, target, 0.5, &neighbors)
                    .request_personal_route
            );
        }
        for i in 0..7 {
            assert_eq!(
                herd.directive(2, a, b, target, 1.9, &neighbors)
                    .request_personal_route,
                i == 2
            );
        }
        assert!(
            !herd
                .directive(2, a, b, target, 0.4, &neighbors)
                .request_personal_route
        );
        for i in 0..3 {
            assert_eq!(
                herd.directive(2, a, b, target, 1.9, &neighbors)
                    .request_personal_route,
                i == 2
            );
        }
        assert_eq!(
            herd.directive(1, b, b, target, 3.0, &neighbors).role,
            Role::Leader
        );
    }

    #[test]
    fn lane_serves_12_in_one_direction_without_duplicates() {
        let mut lane = Lane::new(1, 3);
        for i in 0..12 {
            assert!(lane.request(i, Direction::Forward));
            assert!(!lane.request(i, Direction::Reverse));
        }
        for i in 0..12 {
            let grant = lane.grant().unwrap();
            assert_eq!(
                grant,
                Grant {
                    id: i,
                    direction: Direction::Forward
                }
            );
            assert!(!lane.cancel(i));
            assert!(lane.grant().is_none());
            assert!(lane.release(i));
        }
        assert!(lane.grant().is_none() && lane.queued() == 0);
    }

    #[test]
    fn lane_two_groups_finishes_and_direction_changes_on_finite_batches() {
        let mut lane = Lane::new(2, 2);
        for i in 0..12 {
            assert!(lane.request(
                i,
                if i < 6 {
                    Direction::Forward
                } else {
                    Direction::Reverse
                }
            ));
        }
        let mut completed = BTreeSet::new();
        for d in [Direction::Forward, Direction::Reverse]
            .into_iter()
            .cycle()
            .take(6)
        {
            let a = lane.grant().unwrap();
            let b = lane.grant().unwrap();
            assert_eq!((a.direction, b.direction), (d, d));
            assert!(lane.release(a.id));
            assert!(lane.grant().is_none()); // o fluxo oposto não sobrepõe um ocupante
            assert!(lane.release(b.id));
            assert!(completed.insert(a.id) && completed.insert(b.id));
        }
        assert_eq!(completed.len(), 12);
        assert!(lane.grant().is_none());
    }
}
