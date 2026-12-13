//! Scheduler determinístico: trabalhadores retomáveis em fatias.
//! Um scheduler atende um snapshot/perfil por tick; mudança de identidade
//! cancela trabalhos antigos, e os IDs precisam ser reprojetados.
use crate::cache::{scope, Cache, CacheStats};
use crate::graph::Snapshot;
use crate::search::{Job, Outcome, RegionIndex, Request};
use std::collections::VecDeque;

#[repr(usize)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Priority {
    Flee = 0,
    Combat = 1,
    Stuck = 2,
    Herd = 3,
    Villager = 4,
    Background = 5,
}

#[derive(Debug)]
struct Pending {
    id: u64,
    submitted_tick: u64,
    scope: (u64, u64),
    request: Request,
    job: Option<Job>,
}

#[derive(Clone, Debug)]
pub struct Finished {
    pub id: u64,
    pub outcome: Outcome,
    pub submitted_tick: u64,
    pub finished_tick: u64,
    /// Snapshot mudou; o resultado não é prova e a rota deve ser pedida de novo.
    pub stale: bool,
}

#[derive(Debug)]
struct IndexBuild {
    tag: (u64, u64),
    cursor: usize,
    index: RegionIndex,
}
#[derive(Debug)]
pub struct Scheduler {
    queue: [VecDeque<Pending>; 6],
    index: Option<IndexBuild>,
    cache: Cache,
    tick: u64,
    next_id: u64,
    slot: usize,
    critical_slot: usize,
    pub last_expansions: usize,
    /// Soma ao trabalho de busca: uma unidade indexa até 8 portais.
    pub last_index_work: usize,
}
impl Scheduler {
    pub fn new(cache_entries: usize) -> Self {
        Self {
            queue: Default::default(),
            index: None,
            cache: Cache::new(cache_entries),
            tick: 0,
            next_id: 1,
            slot: 0,
            critical_slot: 0,
            last_expansions: 0,
            last_index_work: 0,
        }
    }
    pub fn pending(&self) -> usize {
        self.queue.iter().map(VecDeque::len).sum()
    }
    pub fn cache_stats(&self) -> CacheStats {
        self.cache.stats()
    }
    pub fn submit(&mut self, snapshot: &Snapshot, request: Request, priority: Priority) -> u64 {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .expect("IDs do scheduler esgotados");
        self.queue[priority as usize].push_back(Pending {
            id,
            submitted_tick: self.tick,
            scope: scope(snapshot),
            request,
            job: None,
        });
        id
    }
    fn pick(&mut self, reserved: bool) -> Option<usize> {
        // No segmento reservado, as prioridades críticas repartem
        // 4:2:1; o resto do tick oferece slot às filas normais.
        // Se o segmento estiver ocioso, empresta capacidade ao outro.
        const CRITICAL: [usize; 7] = [0, 0, 0, 0, 1, 1, 2];
        if reserved || self.queue[3..].iter().all(VecDeque::is_empty) {
            for _ in 0..CRITICAL.len() {
                let p = CRITICAL[self.critical_slot];
                self.critical_slot = (self.critical_slot + 1) % CRITICAL.len();
                if !self.queue[p].is_empty() {
                    return Some(p);
                }
            }
        }
        for _ in 0..3 {
            let p = 3 + self.slot;
            self.slot = (self.slot + 1) % 3;
            if !self.queue[p].is_empty() {
                return Some(p);
            }
        }
        None
    }
    /// Cada unidade cobre uma remoção da fila de busca ou a retirada de
    /// um pedido imediato, ou até oito portais indexados no snapshot.
    /// Limite de trabalho, não deadline do relógio.
    /// Para orçamentos >=2 há ao menos uma unidade não reservada.
    pub fn tick(&mut self, snapshot: &Snapshot, budget: usize) -> Vec<Finished> {
        self.tick += 1;
        self.last_expansions = 0;
        self.last_index_work = 0;
        let current = scope(snapshot);
        self.cache.sync(snapshot);
        if self
            .index
            .as_ref()
            .is_some_and(|build| build.tag != current)
        {
            self.index = None;
        }
        let mut total = budget;
        let mut priority_work = if budget == 1 {
            usize::from(self.tick % 4 != 0)
        } else {
            (budget.saturating_mul(3) / 4).min(budget.saturating_sub(1))
        };
        let mut finished = Vec::new();
        while total > 0 {
            let Some(p) = self.pick(priority_work > 0) else {
                break;
            };
            let mut task = self.queue[p].pop_front().expect("fila escolhida não vazia");
            let mut consumed = 0;
            let stale = task.scope != current;
            let outcome = if stale {
                Some(Outcome::BudgetExceeded)
            } else {
                if task.job.is_none() {
                    if let Some(done) = self.cache.lookup(task.request) {
                        finished.push(Finished {
                            id: task.id,
                            outcome: done,
                            submitted_tick: task.submitted_tick,
                            finished_tick: self.tick,
                            stale: false,
                        });
                        total -= 1;
                        priority_work = priority_work.saturating_sub(1);
                        continue;
                    }
                    let cached = self.cache.corridor(snapshot, task.request);
                    task.job = Some(Job::new(snapshot, task.request, cached));
                }
                let head = task.job.as_mut().expect("busca inicializada");
                let unit = if priority_work > 0 {
                    priority_work
                } else {
                    total
                }
                .min(8);
                if head.needs_index() {
                    let build = self.index.get_or_insert_with(|| IndexBuild {
                        tag: current,
                        cursor: 0,
                        index: RegionIndex::default(),
                    });
                    let ports = snapshot.portals.len();
                    while build.cursor < ports && consumed < unit {
                        let next = (build.cursor + 8).min(ports);
                        build.index.extend(snapshot, build.cursor..next);
                        build.cursor = next;
                        consumed += 1;
                    }
                    self.last_index_work += consumed;
                }
                if consumed < unit {
                    let empty_index = RegionIndex::default();
                    let idx = self.index.as_ref().map_or(&empty_index, |b| &b.index);
                    let (n, result) = head.advance(snapshot, idx, unit - consumed);
                    self.last_expansions += n;
                    consumed += n;
                    result
                } else {
                    None
                }
            };
            total -= consumed.max(1);
            priority_work = priority_work.saturating_sub(consumed.max(1));
            if let Some(done) = outcome {
                if !stale {
                    self.cache.store(
                        snapshot,
                        task.request,
                        &done,
                        task.job.as_ref().and_then(|j| j.corridor.as_ref()),
                    );
                }
                finished.push(Finished {
                    id: task.id,
                    outcome: done,
                    submitted_tick: task.submitted_tick,
                    finished_tick: self.tick,
                    stale,
                });
            } else {
                self.queue[p].push_back(task);
            }
        }
        finished
    }
}
