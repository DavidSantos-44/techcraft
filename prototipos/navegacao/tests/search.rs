use std::cmp::Ordering;
use std::collections::BinaryHeap;
use techcraft_navegacao::flee::{FleePlanner, FleeRequest};
use techcraft_navegacao::graph::Snapshot;
use techcraft_navegacao::incremental::Navigator;
use techcraft_navegacao::scheduler::{Priority, Scheduler};
use techcraft_navegacao::search::{bounded_safe, find, Kind, Outcome, Request, Route};
use techcraft_navegacao::world::{hash, Block, Profile, Vec3, World};

fn req(graph: &Snapshot, start: usize, goal: usize, kind: Kind, max: usize) -> Request {
    Request {
        start,
        goal,
        kind,
        max_expansions: max,
        max_speed: graph.profile.speed,
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Distance(u32, usize);
impl Ord for Distance {
    fn cmp(&self, r: &Self) -> Ordering {
        r.0.cmp(&self.0).then_with(|| r.1.cmp(&self.1))
    }
}
impl PartialOrd for Distance {
    fn partial_cmp(&self, r: &Self) -> Option<Ordering> {
        Some(self.cmp(r))
    }
}
/// Referência independente da busca de produção, sem heurística/corredor.
fn reference(g: &Snapshot, start: usize, goal: usize) -> Option<f32> {
    let mut dist = vec![f32::INFINITY; g.nodes.len()];
    dist[start] = 0.0;
    let mut queue = BinaryHeap::from([Distance(0, start)]);
    while let Some(Distance(bits, node)) = queue.pop() {
        let cost = f32::from_bits(bits);
        if cost > dist[node] {
            continue;
        }
        if node == goal {
            return Some(cost);
        }
        for e in &g.nodes[node].edges {
            let next = cost + e.cost;
            if next < dist[e.to] {
                dist[e.to] = next;
                queue.push(Distance(next.to_bits(), e.to));
            }
        }
    }
    None
}

fn route_ok(g: &Snapshot, r: &Route, start: usize, end: usize) {
    assert_eq!(r.revision, g.revision);
    assert_eq!(r.nodes.first(), Some(&start));
    assert_eq!(r.nodes.last(), Some(&end));
    let mut cost = 0.0;
    for pair in r.nodes.windows(2) {
        cost += g.nodes[pair[0]]
            .edges
            .iter()
            .find(|e| e.to == pair[1])
            .unwrap()
            .cost;
    }
    assert!((cost - r.cost).abs() <= 0.0005);
}

#[test]
fn seeded_world_properties_astar_cost_and_hierarchy_reachability() {
    let mut comparisons = 0;
    let mut cross_chunk = 0;
    let mut committed = 0;
    let mut no_route = 0;
    let mut detours = 0;
    let mut worst_ratio = 1.0_f32;
    for seed in 71..79 {
        let world = World::procedural(seed, 3, 2);
        let profiles = [Profile::SHEEP, Profile::WOLF];
        let nav = Navigator::new(&world, &profiles);
        for p in 0..2 {
            let g = nav.snapshot(p);
            assert!(g.nodes.len() >= 1000);
            for case in 0..48 {
                let n = g.nodes.len();
                let a = hash(seed, case, 11) as usize % n;
                let b = hash(seed, case, 97) as usize % n;
                let base = reference(&g, a, b);
                let cap = n * 32;
                let l = find(&g, req(&g, a, b, Kind::Local, cap));
                let h = find(&g, req(&g, a, b, Kind::Hierarchical, cap));
                cross_chunk += usize::from(g.nodes[a].chunk != g.nodes[b].chunk);
                match (base, l, h) {
                    (Some(cost), Outcome::Complete(l), Outcome::Complete(h)) => {
                        committed += 1;
                        route_ok(&g, &l, a, b);
                        route_ok(&g, &h, a, b);
                        assert!((cost - l.cost).abs() < 0.001);
                        assert!(h.cost >= cost - 0.001);
                        if cost > 0.0 && h.cost > cost + 0.001 {
                            detours += 1;
                            worst_ratio = worst_ratio.max(h.cost / cost);
                        }
                    }
                    (None, Outcome::ProvenUnreachable, Outcome::ProvenUnreachable) => no_route += 1,
                    (base, l, h) => {
                        panic!("{seed}/{p}/{case}: base={base:?} local={l:?} hpa={h:?}")
                    }
                }
                comparisons += 1;
            }
        }
    }
    assert_eq!(comparisons, 768);
    assert!(cross_chunk > 450 && committed > 450 && no_route > 0);
    eprintln!("comparações={comparisons} entre_chunks={cross_chunk} completos={committed} inacessíveis={no_route} desvios_hpa={detours} pior_custo_relativo={worst_ratio:.4}");
}

#[test]
fn budgets_partial_and_cache_version_do_not_prove_false_negatives() {
    let mut world = World::flat(48, 1);
    let mut nav = Navigator::new(&world, &[Profile::SHEEP]);
    let old = nav.snapshot(0);
    let a = old.at(0, 2, 0).unwrap();
    let b = old.at(47, 2, 0).unwrap();
    assert_eq!(
        find(&old, req(&old, a, b, Kind::Hierarchical, 1)),
        Outcome::BudgetExceeded
    );
    let Outcome::Partial(part) = find(&old, req(&old, a, b, Kind::Local, 5)) else {
        panic!("busca limitada não retornou seu prefixo alcançável");
    };
    let end = *part.nodes.last().unwrap();
    assert_ne!(end, b);
    route_ok(&old, &part, a, end);
    let mut scheduler = Scheduler::new(32);
    scheduler.submit(&old, req(&old, a, b, Kind::Hierarchical, 1), Priority::Flee);
    let done = scheduler.tick(&old, 100);
    assert_eq!(done[0].outcome, Outcome::BudgetExceeded);
    scheduler.submit(
        &old,
        req(&old, a, b, Kind::Hierarchical, 128),
        Priority::Flee,
    );
    assert!(matches!(
        scheduler.tick(&old, 100)[0].outcome,
        Outcome::Complete(_)
    ));
    let c = old.at(1, 2, 0).unwrap();
    scheduler.submit(
        &old,
        req(&old, c, b, Kind::Hierarchical, 128),
        Priority::Herd,
    );
    assert!(matches!(
        scheduler.tick(&old, 100)[0].outcome,
        Outcome::Complete(_)
    ));
    assert_eq!(scheduler.cache_stats().corridor_hits, 1);
    scheduler.submit(
        &old,
        req(&old, c, b, Kind::Hierarchical, 128),
        Priority::Herd,
    );
    let Outcome::Complete(cached) = &scheduler.tick(&old, 100)[0].outcome else {
        panic!()
    };
    assert_eq!(cached.expansions, 0);
    assert_eq!(scheduler.cache_stats().route_hits, 1);

    scheduler.submit(
        &old,
        req(&old, a, b, Kind::Hierarchical, 128),
        Priority::Flee,
    );
    for y in 1..=4 {
        nav.note_edit(world.set(23, y, 0, Block::Solid).unwrap());
    }
    nav.flush(&world, 32);
    let blocked = nav.snapshot(0);
    let a = blocked.at(0, 2, 0).unwrap();
    let b = blocked.at(47, 2, 0).unwrap();
    scheduler.submit(
        &blocked,
        req(&blocked, a, b, Kind::Hierarchical, 128),
        Priority::Flee,
    );
    let out = scheduler.tick(&blocked, 100);
    assert_eq!(out.len(), 2);
    assert!(out[0].stale);
    assert_eq!(out[0].outcome, Outcome::BudgetExceeded);
    assert_eq!(out[1].outcome, Outcome::ProvenUnreachable);
    scheduler.submit(
        &blocked,
        req(&blocked, a, b, Kind::Local, 128),
        Priority::Flee,
    );
    assert_eq!(
        scheduler.tick(&blocked, 100)[0].outcome,
        Outcome::ProvenUnreachable
    );
    assert_eq!(scheduler.cache_stats().negative_hits, 1);

    for y in 1..=4 {
        nav.note_edit(world.set(23, y, 0, Block::Air).unwrap());
    }
    nav.flush(&world, 32);
    let open = nav.snapshot(0);
    let a = open.at(0, 2, 0).unwrap();
    let b = open.at(47, 2, 0).unwrap();
    scheduler.submit(&open, req(&open, a, b, Kind::Local, 128), Priority::Flee);
    assert!(matches!(
        scheduler.tick(&open, 100)[0].outcome,
        Outcome::Complete(_)
    ));
    assert_eq!(scheduler.cache_stats().negative_hits, 1);
}

#[test]
fn continued_critical_jobs_reserve_normal_progress() {
    let g = Navigator::new(&World::flat(48, 1), &[Profile::SHEEP]).snapshot(0);
    let a = g.at(0, 2, 0).unwrap();
    let close = g.at(5, 2, 0).unwrap();
    let far = g.at(47, 2, 0).unwrap();
    let mut s = Scheduler::new(0);
    let normal_id = s.submit(
        &g,
        req(&g, a, close, Kind::Local, 128),
        Priority::Background,
    );
    for _ in 0..48 {
        s.submit(&g, req(&g, a, far, Kind::Hierarchical, 128), Priority::Flee);
    }
    let mut normal = None;
    for _ in 0..4 {
        for done in s.tick(&g, 16) {
            if done.id == normal_id {
                normal = Some(done);
            }
        }
        assert!(s.last_expansions + s.last_index_work <= 16);
    }
    let normal = normal.expect("pedido normal não recebeu a cota");
    assert!(normal.finished_tick - normal.submitted_tick <= 2);
    assert!(matches!(normal.outcome, Outcome::Complete(_)));
    assert!(s.pending() >= 46);
}

#[test]
fn bounded_safe_and_weighted_flee_choose_reachable_projections_and_cap_rays() {
    let mut world = World::flat(48, 3);
    for z in 0..3 {
        for y in 1..=4 {
            world.set(23, y, z, Block::Solid);
        }
    }
    let g = Navigator::new(&world, &[Profile::SHEEP]).snapshot(0);
    let start = g.at(10, 2, 1).unwrap();
    let req_flee = FleeRequest {
        start,
        threat: Vec3::new(9.5, 1.0, 1.5),
        herd: Some(Vec3::new(14.5, 1.0, 1.5)),
        max_expansions: 128,
        max_cost: 10.0,
        max_rays: 4,
        max_ray_cells: 64,
    };
    let mut p = FleePlanner::new(32);
    let a = p.plan(&world, &g, req_flee);
    let Outcome::Complete(route) = a.outcome else {
        panic!("fuga não executou: {:?}", a.outcome)
    };
    let exit = *route.nodes.last().unwrap();
    assert!(g.nodes[exit].pos.x > g.nodes[start].pos.x);
    assert!(g.nodes[exit].pos.x < 23.0);
    assert!(a.raycasts > 0 && a.raycasts <= 4);
    let b = p.plan(&world, &g, req_flee);
    assert!(b.cover_cache_hits > 0);
    route_ok(&g, &route, start, exit);
    assert!(matches!(
        find(&g, req(&g, start, exit, Kind::Flee, 128)),
        Outcome::Complete(_)
    ));
    let Outcome::Complete(limited) = bounded_safe(&g, start, 128, 1.0, |i, _| g.nodes[i].pos.x)
    else {
        panic!()
    };
    assert!(limited.cost <= 1.0);
    assert!(g.nodes[*limited.nodes.last().unwrap()].pos.x < 14.0);

    world.set(12, 1, 1, Block::Solid);
    let c = p.plan(&world, &g, req_flee);
    assert!(c.stale);
    assert_eq!(c.outcome, Outcome::BudgetExceeded);
    assert_eq!(c.raycasts, 0);
}

#[test]
fn deterministic_geometry_and_search_alternative_orders() {
    let a = Navigator::new(&World::procedural(2091, 3, 2), &[Profile::WOLF]).snapshot(0);
    let b = Navigator::new(&World::procedural(2091, 3, 2), &[Profile::WOLF]).snapshot(0);
    assert_eq!(a.canonical(), b.canonical());
    for i in 0..16 {
        let start = hash(77, i, 1) as usize % a.nodes.len();
        let goal = hash(77, i, 3) as usize % a.nodes.len();
        let req = req(&a, start, goal, Kind::Hierarchical, a.nodes.len() * 16);
        assert_eq!(find(&a, req), find(&b, req));
    }
}

#[test]
fn portal_index_is_interruptible_and_partial_does_not_poison_cache() {
    let g = Navigator::new(&World::flat(33, 16), &[Profile::SHEEP]).snapshot(0);
    let a = g.at(1, 2, 4).unwrap();
    let b = g.at(32, 2, 8).unwrap();
    assert!(g.portals.len() > 64);
    let mut s = Scheduler::new(8);
    let id = s.submit(&g, req(&g, a, b, Kind::Hierarchical, 4096), Priority::Flee);
    assert!(s.tick(&g, 1).is_empty());
    assert_eq!(s.last_index_work, 1);
    assert_eq!(s.last_expansions, 0);
    let mut found = false;
    for _ in 0..256 {
        for d in s.tick(&g, 7) {
            assert_eq!(d.id, id);
            let Outcome::Complete(route) = d.outcome else {
                panic!()
            };
            route_ok(&g, &route, a, b);
            found = true;
        }
        assert!(s.last_index_work + s.last_expansions <= 7);
        if found {
            break;
        }
    }
    assert!(found);
}
