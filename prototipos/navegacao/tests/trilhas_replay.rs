//! Verifica se rotas abstratas procedurais viram deslocamento físico útil.
use techcraft_navegacao::{
    incremental::Navigator,
    physics::{body_clear, Body, HZ},
    search::{find, Kind, Outcome, Request},
    steering::{Intent, Steering},
    world::{hash, Profile, Vec3, World},
};

#[test]
fn replay_procedural_report() {
    let (
        mut selected,
        mut complete,
        mut illegal,
        mut teleports,
        mut stall_ticks,
        mut total_ticks,
        mut max_ticks,
    ) = (0, 0, 0, 0, 0, 0, 0);
    for seed in 61..=68 {
        let w = World::procedural(seed, 2, 2);
        let profiles = [Profile::SHEEP, Profile::WOLF];
        let nav = Navigator::new(&w, &profiles);
        for (j, &p) in profiles.iter().enumerate() {
            let s = nav.snapshot(j);
            let mut picked = 0;
            for try_i in 0..256 {
                if picked >= 12 {
                    break;
                }
                let start = (hash(seed, try_i, 14) % s.nodes.len() as u64) as usize;
                let a = s.nodes[start].pos;
                let x = (a.x.floor() as i32 + (hash(seed, try_i, 21) % 17) as i32 - 8).clamp(0, 31);
                let z = (a.z.floor() as i32 + (hash(seed, try_i, 29) % 17) as i32 - 8).clamp(0, 31);
                let Some(goal) = s.nearest(Vec3::new(x as f32 + 0.5, a.y, z as f32 + 0.5), 2.2)
                else {
                    continue;
                };
                let out = find(
                    &s,
                    Request {
                        start,
                        goal,
                        kind: Kind::Hierarchical,
                        max_expansions: 10_000,
                        max_speed: p.speed,
                    },
                );
                let Outcome::Complete(route) = out else {
                    continue;
                };
                if !(4..=16).contains(&route.nodes.len()) {
                    continue;
                }
                picked += 1;
                selected += 1;
                let points: Vec<_> = route.nodes.iter().map(|&i| s.nodes[i].pos).collect();
                let mut b = Body::new(points[0], p);
                let mut steering = Steering::default();
                let mut intent = Intent::wait(false);
                let (mut ok, mut n, mut episode) = (false, 0, 0);
                while n < 12 * HZ {
                    if n % 3 == 0 {
                        intent = steering.intent(&w, &b, &points, &[], false);
                    }
                    let d = b.tick(&w, intent.wish, intent.jump, intent.swim_exit);
                    n += 1;
                    if d.embedded || !body_clear(&w, b.pos, p) {
                        illegal += 1;
                    }
                    if d.delta.horizontal_length() > p.speed / 60.0 + 0.001 {
                        teleports += 1;
                    }
                    if d.delta.length() < 0.001 {
                        episode += 1;
                    } else {
                        if episode >= HZ / 2 {
                            stall_ticks += episode;
                        }
                        episode = 0;
                    }
                    let tail = b.pos - points[points.len() - 1];
                    if tail.horizontal_length() <= 0.19 && tail.y.abs() <= 0.19 {
                        ok = true;
                        break;
                    }
                }
                if episode >= HZ / 2 {
                    stall_ticks += episode;
                }
                total_ticks += n;
                max_ticks = max_ticks.max(n);
                if ok {
                    complete += 1;
                } else {
                    println!("replay_failure:seed={seed},perfil={j},inicio={:?},meta={:?},last={:?},waypoint={},len={}",points[0],points.last().unwrap(),b.pos,steering.waypoint(),points.len());
                }
            }
        }
    }
    assert_eq!(selected, 192);
    assert_eq!(illegal, 0);
    assert_eq!(teleports, 0);
    println!("replay_procedural:route_complete={complete}/{selected},involuntary_stalled_ticks={stall_ticks},motion_ticks={total_ticks},max_ticks={max_ticks},illegal={illegal},teleports={teleports}");
}
