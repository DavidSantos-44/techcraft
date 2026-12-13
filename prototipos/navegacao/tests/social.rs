//! Exercita reserva e LOD junto à física viva, não só tabelas de decisão.
use techcraft_navegacao::herd::{Direction, Lane};
use techcraft_navegacao::lod::{Interest, Lod, LodManager};
use techcraft_navegacao::physics::{body_clear, Body, DT, HZ};
use techcraft_navegacao::steering::{Intent, Steering};
use techcraft_navegacao::world::{Block, Profile, Vec3, World};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

#[derive(Debug)]
struct Traveler {
    body: Body,
    steering: Steering,
    path: [Vec3; 6],
    crossed: bool,
}

#[derive(Debug)]
struct LaneStats {
    arrived: usize,
    ticks: u32,
    max_wait_ticks: u32,
    wait_ticks: u32,
    involuntary_stall_ticks: u32,
    commanded_ticks: u32,
}

fn test_lane(opposing: bool) -> LaneStats {
    let mut world = World::flat(16, 20);
    for z in 0..20 {
        if z == 9 {
            continue;
        }
        for x in 5..=10 {
            for y in 1..=2 {
                world.set(x, y, z, Block::Solid);
            }
        }
    }
    let mut lane = Lane::new(1, 2);
    let mut travelers = Vec::new();
    for id in 0..12u32 {
        let backwards = opposing && (id >= 6);
        let direction = if backwards {
            Direction::Reverse
        } else {
            Direction::Forward
        };
        let start_x = if backwards { 14.5 } else { 1.5 };
        let portal_x = if backwards { 12.5 } else { 3.5 };
        let finish_x = if backwards { 3.5 } else { 12.5 };
        let park_x = if backwards { 2.5 } else { 13.5 };
        let start_z = 1.5 + if opposing { id % 6 } else { id } as f32;
        let park_z = if opposing {
            12.5 + (id % 6) as f32
        } else {
            1.5 + id as f32
        };
        let start = v(start_x, 1.0, start_z);
        travelers.push(Traveler {
            body: Body::new(start, Profile::SHEEP),
            steering: Steering::default(),
            path: [
                start,
                v(portal_x, 1.0, start_z),
                v(portal_x, 1.0, 9.5),
                v(finish_x, 1.0, 9.5),
                v(finish_x, 1.0, park_z),
                v(park_x, 1.0, park_z),
            ],
            crossed: false,
        });
        assert!(lane.request(id, direction));
    }
    let mut active = None;
    let mut tick = 0;
    let mut arr = 0;
    let mut intent = Intent::wait(false);
    let mut max_wait_ticks = 0;
    let mut wait_ticks = 0;
    let mut involuntary_stall_ticks = 0;
    let mut commanded_ticks = 0;
    // Mesma janela do teste de armadilha; travessias + fila, sem pular tempo.
    for i in 0..(120 * HZ) {
        if active.is_none() {
            active = lane.grant();
            if active.is_some() {
                max_wait_ticks = max_wait_ticks.max(i);
                wait_ticks += i;
            }
            intent = Intent::wait(false);
        }
        let Some(grant) = active else { break };
        let index = grant.id as usize;
        let actor = &mut travelers[index];
        if i % 3 == 0 {
            intent = actor.steering.intent_with_reservation(
                &world,
                &actor.body,
                &actor.path,
                &[],
                false,
                true,
            );
        }
        let k = actor.body.tick(&world, intent.wish, intent.jump, false);
        if !intent.waiting {
            commanded_ticks += 1;
            involuntary_stall_ticks += u32::from(k.delta.horizontal_length() < 0.001);
        }
        assert!(body_clear(&world, actor.body.pos, actor.body.profile));
        assert!(k.delta.horizontal_length() <= actor.body.profile.speed * DT + 1.0e-4);
        if (5.0..11.0).contains(&actor.body.pos.x) {
            assert!((9.0..10.0).contains(&actor.body.pos.z));
        }
        actor.crossed |= match grant.direction {
            Direction::Forward => actor.body.pos.x > 11.4,
            Direction::Reverse => actor.body.pos.x < 4.6,
        };
        if actor.steering.waypoint() == actor.path.len() {
            assert!(actor.crossed);
            assert!(lane.release(grant.id));
            active = None;
            arr += 1;
        }
        for (j, actor) in travelers.iter_mut().enumerate() {
            if j == index {
                continue;
            }
            let wait = actor.body.tick(&world, Vec3::default(), false, false);
            assert!(!wait.embedded && wait.delta.length() < 1e-4);
        }
        for (j, actor) in travelers.iter().enumerate() {
            for other in &travelers[j + 1..] {
                let d = actor.body.pos - other.body.pos;
                let half = (actor.body.profile.width + other.body.profile.width) * 0.5;
                assert!(
                    d.x.abs() >= half - 1.0e-4 || d.z.abs() >= half - 1.0e-4,
                    "AABBs sobrepostas: {i} {j}"
                );
            }
        }
        tick = i + 1;
        if arr == 12 {
            break;
        }
    }
    assert_eq!(lane.queued(), 0);
    assert_eq!(lane.in_flight(), 0);
    LaneStats {
        arrived: arr,
        ticks: tick,
        max_wait_ticks,
        wait_ticks,
        involuntary_stall_ticks,
        commanded_ticks,
    }
}

fn log_lane(direction: &str, r: &LaneStats) {
    println!(
        "lane={direction},arrived={},ticks={},sim_s={:.3},intentional_queue_wait_ticks={},max_wait_ticks={},involuntary_stall_ticks={},commanded_ticks={},illegal=0,overlaps=0",
        r.arrived, r.ticks, r.ticks as f32 / HZ as f32, r.wait_ticks, r.max_wait_ticks, r.involuntary_stall_ticks, r.commanded_ticks
    );
}

#[test]
fn one_voxel_lane_passes_twelve_one_way() {
    let r = test_lane(false);
    assert_eq!(r.arrived, 12);
    log_lane("forward", &r);
}

#[test]
fn one_voxel_lane_passes_two_opposing_groups() {
    let r = test_lane(true);
    assert_eq!(r.arrived, 12);
    log_lane("opposed", &r);
}

#[test]
fn cage_persists_through_all_lod_tiers_for_120_seconds() {
    let mut world = World::flat(7, 7);
    for z in 2..=4 {
        for x in 2..=4 {
            if x == 2 || x == 4 || z == 2 || z == 4 {
                world.set(x, 1, z, Block::Fence);
            }
        }
    }
    let mut actor = Body::new(v(3.5, 1.0, 3.5), Profile::RABBIT);
    let mut m = LodManager::default();
    let directions = [
        v(1.0, 0.0, 0.0),
        v(0.0, 0.0, 1.0),
        v(-1.0, 0.0, 0.0),
        v(0.0, 0.0, -1.0),
    ];
    let mut level = None;
    let mut changed = 0;
    let mut counts = [0; 3];
    let (mut lo_x, mut hi_x, mut lo_z, mut hi_z) = (3.5_f32, 3.5_f32, 3.5_f32, 3.5_f32);
    for i in 0..(120 * HZ) {
        let d = match (i / 180) % 3 {
            0 => 12.0,
            1 => 60.0,
            _ => 120.0,
        };
        let old_pos = actor.pos;
        let next = m.update(&[Interest {
            id: 42,
            distance: d,
            visible: false,
            combat: false,
            interaction: false,
        }])[0]
            .level
            .unwrap();
        assert_eq!(old_pos, actor.pos); // promoções não reconstroem o Body
        if Some(next) != level {
            changed += 1;
            level = Some(next);
        }
        counts[next as usize] += 1;
        let desired = directions[((i / 120) % 4) as usize] * actor.profile.speed;
        let k = if next == Lod::Abstract {
            actor.tick(&world, Vec3::default(), false, false)
        } else {
            actor.tick(&world, desired, true, false)
        };
        assert!(!k.embedded && body_clear(&world, actor.pos, actor.profile));
        assert!(k.delta.horizontal_length() <= actor.profile.speed * DT + 1e-4);
        assert!((3.0..=4.0).contains(&actor.pos.x) && (3.0..=4.0).contains(&actor.pos.z));
        lo_x = lo_x.min(actor.pos.x);
        hi_x = hi_x.max(actor.pos.x);
        lo_z = lo_z.min(actor.pos.z);
        hi_z = hi_z.max(actor.pos.z);
    }
    assert!(counts.iter().all(|&c| c > 0));
    println!("cage-envelope,x=[{lo_x:.4},{hi_x:.4}],z=[{lo_z:.4},{hi_z:.4}]");
    println!(
        "cage,ticks={},changes={changed},full={},reduced={},abstract={},escapes=0",
        120 * HZ,
        counts[0],
        counts[1],
        counts[2]
    );
}

/// Microbench de sensores/LOD/indicações de manada. O benchmark integrado do
/// executável adiciona física, scheduler e busca em separado.
#[test]
#[ignore = "microbenchmark manual; execute em release sem outros testes concorrentes"]
fn bench_social_only() {
    use std::hint::black_box;
    use std::time::Instant;
    use techcraft_navegacao::herd::Herd;
    use techcraft_navegacao::perception::{Sample, Sensor, SpatialHash};

    const FRAMES: u32 = 3600;
    let mut world = World::flat(36, 36);
    for z in (5..30).step_by(4) {
        world.set(16, 1, z, Block::Fence);
    }
    let sensor = Sensor::default();
    for capacity in [48_u32, 96, 256] {
        let samples: Vec<_> = (0..capacity)
            .map(|id| Sample {
                id,
                pos: v(
                    1.3 + 2.0 * (id % 16) as f32,
                    1.65,
                    1.3 + 2.0 * (id / 16) as f32,
                ),
            })
            .collect();
        let interests: Vec<_> = samples
            .iter()
            .map(|a| Interest {
                id: a.id,
                distance: (a.pos - v(17.0, 1.65, 15.0)).length(),
                visible: a.id % 4 == 0,
                combat: a.id % 31 == 0,
                interaction: a.id % 29 == 0,
            })
            .collect();
        let mut herd = Herd::new(0);
        herd.set_members(&(0..capacity).collect::<Vec<_>>());
        let mut index = SpatialHash::default();
        let mut lods = LodManager::default();
        index.rebuild(&samples);
        lods.update(&interests);
        let mut times = Vec::with_capacity(FRAMES as usize);
        let (mut scans, mut rays) = (0, 0);
        for f in 0..FRAMES {
            let t = Instant::now();
            if f % 9 == 0 {
                index.rebuild(&samples);
            }
            if f % 18 == 0 {
                lods.update(&interests);
            }
            for &sample in &samples {
                let Some(tier) = lods.level(sample.id) else {
                    continue;
                };
                let interval = match tier {
                    Lod::Full => 30,
                    Lod::Reduced => 60,
                    Lod::Abstract => continue,
                };
                if (f + sample.id) % interval == 0 {
                    let seen = sensor.vision(&world, &index, sample, v(1.0, 0.0, 0.0));
                    scans += 1;
                    rays += seen.rays as u32;
                    black_box(seen.as_slice());
                }
                if (f + sample.id) % (if tier == Lod::Full { 9 } else { 18 }) == 0 {
                    let nn = index.neighbors(sample.id, sample.pos, 2.5);
                    black_box(herd.directive(
                        sample.id,
                        sample.pos,
                        samples[0].pos,
                        sample.pos + v(1.0, 0.0, 0.0),
                        0.3,
                        &nn,
                    ));
                }
            }
            times.push(t.elapsed().as_nanos());
        }
        times.sort_unstable();
        let p = |pct: usize| times[times.len() * pct / 100] as f64 / 1_000_000.0;
        println!(
            "social,n={capacity},frames={FRAMES},p50_ms={:.6},p95_ms={:.6},p99_ms={:.6},scans={scans},rays={rays},index_lod_payload_bytes={}",
            p(50), p(95), p(99), index.reserved_bytes()+lods.reserved_bytes(),
        );
    }
}
