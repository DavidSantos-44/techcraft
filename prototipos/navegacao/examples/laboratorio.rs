use std::{collections::BTreeMap, hint::black_box, mem::size_of, time::Instant};
use techcraft_navegacao::{
    flee::{FleePlanner, FleeRequest},
    graph::Snapshot,
    incremental::Navigator,
    lod::{Interest, Lod, LodManager},
    perception::{Sample, Sensor, SpatialHash},
    physics::{self, Body},
    scheduler::{Priority, Scheduler},
    search::{self, Kind, Outcome, Request},
    steering::{Intent, Steering},
    world::{Block, Profile, Vec3, World},
};

fn quant(x: &[u128]) -> String {
    let mut s = x.to_vec();
    s.sort_unstable();
    let at = |p: usize| s[(p * s.len()).div_ceil(100) - 1];
    format!(
        "{:.6},{:.6},{:.6},{:.6},{:.6}",
        s.iter().sum::<u128>() as f64 / s.len() as f64 / 1e6,
        at(50) as f64 / 1e6,
        at(95) as f64 / 1e6,
        at(99) as f64 / 1e6,
        s.last().unwrap().to_owned() as f64 / 1e6
    )
}
fn request(s: &Snapshot, start: usize, goal: usize, kind: Kind) -> Request {
    Request {
        start,
        goal,
        kind,
        max_expansions: 20_000,
        max_speed: s.profile.speed,
    }
}
fn outcome_name(o: &Outcome) -> &'static str {
    match o {
        Outcome::Complete(_) => "complete",
        Outcome::Partial(_) => "partial",
        Outcome::BudgetExceeded => "budget",
        Outcome::ProvenUnreachable => "proven_unreachable",
    }
}
struct Actor {
    body: Body,
    way: Vec<Vec3>,
    steer: Steering,
    intent: Intent,
    stall: usize,
    asked: bool,
}
fn motion(n: usize, w: &World, s: &Snapshot, frames: usize) {
    let mut actors = Vec::with_capacity(n);
    for i in 0..n {
        let x = 2 + ((i % 8) * 3) as i32;
        let z = (i / 8) as i32;
        let start = s.at(x, 2, z).unwrap();
        let goal = s.at(85, 2, z).unwrap();
        let Outcome::Complete(route) = search::find(s, request(s, start, goal, Kind::Hierarchical))
        else {
            panic!("fixture not connected")
        };
        let body = Body::new(s.nodes[start].pos, s.profile);
        let way = route.nodes.iter().map(|&id| s.nodes[id].pos).collect();
        actors.push(Actor {
            body,
            way,
            steer: Steering::default(),
            intent: Intent::wait(false),
            stall: 0,
            asked: false,
        });
    }
    let sensor = Sensor {
        range: 10.0,
        fov_cos: -0.34,
        max_rays: 2,
        max_cells: 24,
    };
    let mut hash = SpatialHash::new(4.0);
    let mut lod = LodManager::default();
    let interests: Vec<_> = (0..n)
        .map(|i| Interest {
            id: i as u32,
            distance: if i < 48 {
                15.0
            } else if i < 128 {
                55.0
            } else {
                108.0
            },
            visible: false,
            combat: i < 48,
            interaction: false,
        })
        .collect();
    lod.update(&interests);
    let levels: Vec<_> = (0..n).map(|i| lod.level(i as u32)).collect();
    let mut samples = Vec::with_capacity(n);
    let mut durations = Vec::with_capacity(frames);
    let (mut rays, mut illegal, mut checked, mut moves, mut stall, mut teleports) =
        (0, 0, 0, 0, 0, 0);
    for f in 0..frames {
        let t = Instant::now();
        if f % 30 == 0 {
            black_box(lod.update(&interests));
        }
        if f % 9 == 0 {
            samples.clear();
            samples.extend(actors.iter().enumerate().map(|(i, a)| Sample {
                id: i as u32,
                pos: a.body.pos,
            }));
            hash.rebuild(&samples);
            for (i, actor) in actors.iter_mut().enumerate() {
                let hz = match levels[i] {
                    Some(Lod::Full) => 9,
                    Some(Lod::Reduced) => 18,
                    _ => continue,
                };
                if f % hz != 0 {
                    continue;
                }
                let list = hash.neighbors(i as u32, actor.body.pos, 2.5);
                let mut near = [Vec3::default(); 8];
                for (j, n) in list.as_slice().iter().enumerate() {
                    near[j] = n.sample.pos;
                }
                actor.intent = actor.steer.intent(
                    w,
                    &actor.body,
                    &actor.way,
                    &near[..list.as_slice().len()],
                    false,
                );
                actor.asked = actor.steer.waypoint() < actor.way.len();
            }
        }
        if f % 30 == 0 {
            for (i, actor) in actors.iter().enumerate() {
                if levels[i] != Some(Lod::Full) {
                    continue;
                }
                let mut sight = actor.body.pos;
                sight.y += 0.65;
                let v = sensor.vision(
                    w,
                    &hash,
                    Sample {
                        id: i as u32,
                        pos: sight,
                    },
                    Vec3::new(1.0, 0.0, 0.0),
                );
                rays += v.rays as u64;
                black_box(v.as_slice());
            }
        }
        if f % 3 == 0 {
            for (i, actor) in actors.iter_mut().enumerate() {
                if !matches!(levels[i], Some(Lod::Full | Lod::Reduced)) {
                    continue;
                }
                let d = actor.body.tick(
                    w,
                    actor.intent.wish,
                    actor.intent.jump,
                    actor.intent.swim_exit,
                );
                checked += 1;
                if d.embedded {
                    illegal += 1;
                }
                if d.delta.horizontal_length() > s.profile.speed / 60.0 + 0.001 {
                    teleports += 1;
                }
                if actor.asked {
                    moves += 1;
                    if d.delta.x <= 0.001 {
                        actor.stall += 1;
                    } else {
                        if actor.stall >= 30 {
                            stall += actor.stall;
                        }
                        actor.stall = 0;
                    }
                }
            }
        }
        let elapsed = t.elapsed().as_nanos();
        durations.push(elapsed);
    }
    for a in &actors {
        if a.stall >= 30 {
            stall += a.stall;
        }
    }
    let counts = lod.counts();
    let bytes = actors.capacity() * size_of::<Actor>()
        + actors
            .iter()
            .map(|a| a.way.capacity() * size_of::<Vec3>())
            .sum::<usize>();
    eprintln!("frame:agents={n},frames={frames},levels={}/{}/{},mean_p50_p95_p99_max_ms={},rays={rays},checks={checked},illegal={illegal},teleports={teleports},stalled_ticks={stall},motion_intent_ticks={moves},actor_route_payload_bytes={bytes}",
        counts.full,counts.reduced,counts.abstracted,quant(&durations));
    for (i, ns) in durations.into_iter().enumerate() {
        println!("frame_{n},{i},{ns},,,,,");
    }
}
fn scheduling(w: &World, s: &Snapshot) {
    let mut scheduler = Scheduler::new(256);
    let mut planner = FleePlanner::new(512);
    let mut requested = BTreeMap::new();
    let mut safety = Vec::new();
    let mut safety_results = BTreeMap::new();
    let bench_start = Instant::now();
    for i in 0..48 {
        let (x, z) = (9 + (i % 16), 2 + i / 3);
        let start = s.at(x, 2, z).unwrap();
        let q = FleeRequest {
            start,
            threat: Vec3::new(8.5, 1.0, z as f32 + 0.5),
            herd: Some(Vec3::new(20.0, 1.0, 16.0)),
            max_expansions: 96,
            max_cost: 6.0,
            max_rays: 6,
            max_ray_cells: 40,
        };
        let t = Instant::now();
        let r = planner.plan(w, s, q);
        safety.push(t.elapsed().as_nanos());
        *safety_results
            .entry(outcome_name(&r.outcome))
            .or_insert(0usize) += 1;
        let (Outcome::Complete(route) | Outcome::Partial(route)) = r.outcome else {
            continue;
        };
        let goal = *route.nodes.last().unwrap();
        let a = scheduler.submit(s, request(s, start, goal, Kind::Flee), Priority::Flee);
        requested.insert(a, ("critical", bench_start, start, goal));
        let b = scheduler.submit(
            s,
            request(s, start, s.at(82, 2, z).unwrap(), Kind::Hierarchical),
            Priority::Villager,
        );
        requested.insert(b, ("normal", bench_start, start, s.at(82, 2, z).unwrap()));
    }
    eprintln!(
        "flee_selection:mean_p50_p95_p99_max_ms={},sum_ms={:.6},early_decisions={:?}",
        quant(&safety),
        safety.iter().sum::<u128>() as f64 / 1e6,
        safety_results
    );
    for start in requested.values_mut() {
        start.1 = Instant::now();
    }
    let mut durations = Vec::new();
    let mut latencies = [Vec::new(), Vec::new()];
    let mut ticks = [Vec::new(), Vec::new()];
    let mut results = BTreeMap::new();
    let mut quota = 0;
    while scheduler.pending() != 0 {
        let t = Instant::now();
        let done = scheduler.tick(s, 96);
        let elapsed = t.elapsed().as_nanos();
        durations.push(elapsed);
        quota = quota.max(scheduler.last_expansions + scheduler.last_index_work);
        assert!(quota <= 96);
        for q in done {
            let (kind, created, start, goal) = requested.remove(&q.id).unwrap();
            let wall = created.elapsed().as_nanos();
            let ii = usize::from(kind != "critical");
            latencies[ii].push(wall);
            ticks[ii].push((q.finished_tick - q.submitted_tick) as u128);
            let name = outcome_name(&q.outcome);
            *results.entry((kind, name)).or_insert(0usize) += 1;
            println!(
                "request_{kind},{},{wall},{},{name},{start},{goal},{}",
                q.id,
                q.finished_tick - q.submitted_tick,
                q.stale
            );
        }
        assert!(durations.len() < 2000);
    }
    for (i, a) in durations.iter().enumerate() {
        println!("scheduler,{i},{a},,,,,");
    }
    for kind in 0..2 {
        let ticks_ns: Vec<_> = ticks[kind]
            .iter()
            .map(|&t| t * 1_000_000_000 / 180)
            .collect();
        let name = ["criticas", "normais"][kind];
        eprintln!("latencia_{name}:n={},wall_mean_p50_p95_p99_max_ms={},cadence_180_mean_p50_p95_p99_max_ms={}",
            ticks[kind].len(),quant(&latencies[kind]),quant(&ticks_ns));
    }
    eprintln!(
        "scheduler:work_quota_max={quota},ticks={},mean_p50_p95_p99_max_ms={},results={results:?}",
        durations.len(),
        quant(&durations)
    );
}
fn main() {
    let mut w = World::flat(96, 32);
    for z in 0..32 {
        if z % 8 == 7 {
            w.set(12, 1, z, Block::Slab);
            w.set(61, 1, z, Block::Slab);
        }
    }
    let t = Instant::now();
    let nav = Navigator::new(&w, &[Profile::SHEEP]);
    let builder = t.elapsed().as_nanos();
    let s = nav.snapshot(0);
    let mut mem: Vec<_> = w.chunks().map(|k| s.chunk_bytes(k)).collect();
    mem.sort_unstable();
    eprintln!("memoria:chunks={},nodes={},portals={},nav_snapshot_bytes={},snapshot_chunk_min_bytes={},snapshot_chunk_med_bytes={},snapshot_chunk_max_bytes={},navigator_payload_bytes={},voxel_payload_bytes={},build_ns={builder}",
        mem.len(),s.nodes.len(),s.portals.len(),s.graph_bytes(),mem[0],mem[mem.len()/2],mem.last().unwrap(),nav.bytes(),w.voxel_bytes());
    println!("category,id,wall_ns,wait_ticks,result,start_node,goal_node,stale");
    for n in [48, 96, 256] {
        motion(n, &w, &s, 1800);
    }
    scheduling(&w, &s);
    black_box(physics::HZ);
}
