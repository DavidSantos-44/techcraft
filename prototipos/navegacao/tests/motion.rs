use techcraft_navegacao::physics::{body_clear, edge_motion, swept_clear, Body, Motion, DT, HZ};
use techcraft_navegacao::steering::{Recovery, Steering};
use techcraft_navegacao::world::{Block, Profile, Vec3, World};

fn pos(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

#[test]
fn wall_inserted_between_ticks_uses_live_voxel_and_never_tunnels() {
    let mut w = World::flat(9, 4);
    let p = Profile::WOLF;
    let mut a = Body::new(pos(3.5, 1.0, 1.5), p);
    assert!(swept_clear(&w, a.pos, pos(6.5, 1.0, 1.5), p));
    let wish = pos(10.0, 0.0, 0.0);
    for _ in 0..3 {
        a.tick(&w, wish, false, false);
    }
    let hit_plane = 4.0 - p.width * 0.5;
    assert!(a.pos.x < hit_plane);
    for y in 1..5 {
        w.set(4, y, 1, Block::Solid);
    }
    assert!(!swept_clear(&w, a.pos, pos(6.5, 1.0, 1.5), p));
    let mut saw_collision = false;
    for _ in 0..120 {
        let r = a.tick(&w, wish, false, false);
        saw_collision |= r.hit_horizontal;
        assert!(a.pos.x <= hit_plane + 1e-4);
        assert!(body_clear(&w, a.pos, p));
        assert!(r.delta.horizontal_length() <= p.speed * DT + 1e-4);
    }
    assert!(saw_collision);
}

#[test]
fn floor_removed_gravity_lands_below_the_removed_block() {
    let mut w = World::flat(3, 3);
    w.set(1, 1, 1, Block::Solid);
    w.set(1, 2, 1, Block::Solid);
    let mut a = Body::new(pos(1.5, 3.0, 1.5), Profile::VILLAGER);
    let empty = Vec3::default();
    assert_eq!(a.tick(&w, empty, false, false).delta.y, 0.0);
    w.set(1, 2, 1, Block::Air);
    w.set(1, 1, 1, Block::Air);
    assert!(a.tick(&w, empty, false, false).delta.y < 0.0);
    for _ in 0..60 {
        a.tick(&w, empty, false, false);
    }
    assert!((a.pos.y - 1.0).abs() < 1e-4 && a.grounded);
}

#[test]
fn slab_steps_clear_and_a_low_roof_rejects_an_otherwise_executable_jump() {
    let mut w = World::flat(6, 4);
    w.set(2, 1, 1, Block::Slab);
    let from = pos(1.5, 1.0, 1.5);
    let p = Profile::VILLAGER;
    assert_eq!(
        edge_motion(&w, from, pos(2.5, 1.5, 1.5), p),
        Some(Motion::Step)
    );
    w.set(2, 1, 1, Block::Solid);
    let goal = pos(2.5, 2.0, 1.5);
    assert_eq!(edge_motion(&w, from, goal, p), Some(Motion::Jump));
    w.set(1, 3, 1, Block::Solid);
    assert!(body_clear(&w, from, p) && body_clear(&w, goal, p));
    assert!(edge_motion(&w, from, goal, p).is_none());
}

#[test]
fn swept_body_rejects_squeezing_diagonal_between_two_corners() {
    let mut w = World::flat(5, 5);
    for y in 1..3 {
        w.set(2, y, 1, Block::Solid);
        w.set(1, y, 2, Block::Solid);
    }
    let (a, b) = (pos(1.5, 1.0, 1.5), pos(2.5, 1.0, 2.5));
    assert!(edge_motion(&w, a, b, Profile::RABBIT).is_none());
    assert!(edge_motion(&w, a, b, Profile::VILLAGER).is_none());
}

#[test]
fn fenced_trap_has_no_escape_in_7200_ticks_and_recovery_does_not_eject() {
    let mut w = World::flat(7, 7);
    for z in 2..=4 {
        for x in 2..=4 {
            if x == 2 || x == 4 || z == 2 || z == 4 {
                w.set(x, 1, z, Block::Fence);
            }
        }
    }
    let mut a = Body::new(pos(3.5, 1.0, 3.5), Profile::RABBIT);
    let mut steering = Steering::default();
    let mut saw_confined = false;
    let directions = [
        pos(1.0, 0.0, 0.0),
        pos(0.0, 0.0, 1.0),
        pos(-1.0, 0.0, 0.0),
        pos(0.0, 0.0, -1.0),
    ];
    for i in 0..120 * HZ {
        let d = directions[(i as usize / 120) % directions.len()];
        let r = a.tick(&w, d * 3.5, true, false);
        saw_confined |=
            steering.observe(r.delta.horizontal_length(), false) == Recovery::WaitConfined;
        assert!((3.0..=4.0).contains(&a.pos.x) && (3.0..=4.0).contains(&a.pos.z));
        assert!(body_clear(&w, a.pos, a.profile));
    }
    // Changing the wish direction can create motion within a cage but may not
    // bypass the obstacle. Explicitly monitor an exhausted blocked route too.
    for _ in 0..9 * HZ {
        saw_confined |= steering.observe(0.0, false) == Recovery::WaitConfined;
    }
    assert!(saw_confined);
}

#[test]
fn steering_advances_waypoints_and_refuses_deep_water_without_an_exit() {
    let mut w = World::flat(10, 3);
    let mut a = Body::new(pos(1.5, 1.0, 1.5), Profile::WOLF);
    let path = [
        a.pos,
        pos(2.5, 1.0, 1.5),
        pos(4.5, 1.0, 1.5),
        pos(6.5, 1.0, 1.5),
    ];
    let mut s = Steering::default();
    let mut old = s.waypoint();
    let mut intent = techcraft_navegacao::steering::Intent::wait(false);
    for tick in 0..120 {
        if tick % 3 == 0 {
            intent = s.intent(&w, &a, &path, &[], false);
        }
        assert!(s.waypoint() >= old);
        old = s.waypoint();
        a.tick(&w, intent.wish, intent.jump, intent.swim_exit);
    }
    assert_eq!(s.waypoint(), path.len());
    for x in 3..6 {
        for z in 0..3 {
            w.set(x, 0, z, Block::Water);
            w.set(x, 1, z, Block::Water);
        }
    }
    for x in [1, 2, 6, 7] {
        for z in 0..3 {
            w.set(x, 1, z, Block::Solid);
        }
    }
    let from = pos(2.5, 2.0, 1.5);
    let bank = pos(6.5, 2.0, 1.5);
    assert_eq!(
        edge_motion(&w, from, pos(3.5, 2.0, 1.5), Profile::WOLF),
        Some(Motion::Swim)
    );
    assert!(edge_motion(&w, from, pos(3.5, 2.0, 1.5), Profile::SHEEP).is_none());
    let mut a = Body::new(from, Profile::WOLF);
    for _ in 0..120 {
        a.tick(&w, pos(8.0, 0.0, 0.0), false, false);
    }
    assert!(a.pos.x < 3.0 && (a.pos.y - 2.0).abs() < 1e-4);
    for _ in 0..250 {
        let d = (bank - a.pos).horizontal_length();
        if d <= 0.05 {
            break;
        }
        a.tick(&w, pos(8.0, 0.0, 0.0), false, true);
    }
    assert!(
        (bank - a.pos).horizontal_length() < 0.1,
        "actual={:?}",
        a.pos
    );
    assert!(body_clear(&w, a.pos, a.profile));
}

#[test]
fn stepped_ditch_exits_by_physically_executing_every_waypoint() {
    let mut w = World::flat(7, 3);
    // A única trilha usa meio-bloco, bloco, meio-bloco em alturas crescentes.
    w.set(2, 1, 1, Block::Slab);
    w.set(3, 1, 1, Block::Solid);
    w.set(4, 1, 1, Block::Solid);
    w.set(4, 2, 1, Block::Slab);
    for x in 0..7 {
        for z in [0, 2] {
            for y in 1..4 {
                w.set(x, y, z, Block::Solid);
            }
        }
    }
    let p = Profile::SHEEP;
    let route = [
        pos(1.5, 1.0, 1.5),
        pos(2.5, 1.5, 1.5),
        pos(3.5, 2.0, 1.5),
        pos(4.5, 2.5, 1.5),
    ];
    assert!(route
        .windows(2)
        .all(|pair| edge_motion(&w, pair[0], pair[1], p) == Some(Motion::Step)));
    let mut a = Body::new(route[0], p);
    let mut s = Steering::default();
    let mut intent = techcraft_navegacao::steering::Intent::wait(false);
    for tick in 0..300 {
        if tick % 3 == 0 {
            intent = s.intent(&w, &a, &route, &[], false);
        }
        let moved = a.tick(&w, intent.wish, intent.jump, false);
        assert!(moved.delta.horizontal_length() <= p.speed * DT + 1e-4);
        assert!(moved.delta.y <= p.step + 1e-4);
        assert!(body_clear(&w, a.pos, p), "actual={:?}", a.pos);
    }
    assert_eq!(s.waypoint(), route.len());
    assert!((a.pos.y - 2.5).abs() < 1e-4);
}

#[test]
fn jump_apex_respects_declared_profile_height() {
    let w = World::flat(3, 3);
    let p = Profile::RABBIT;
    let mut a = Body::new(pos(1.5, 1.0, 1.5), p);
    let mut apex = a.pos.y;
    for tick in 0..60 {
        a.tick(&w, Vec3::default(), tick == 0, false);
        apex = apex.max(a.pos.y);
    }
    assert!(apex <= 1.0 + p.jump + 1e-4);
    assert!(apex > 1.0 + p.jump - 0.01);
    assert!(a.grounded && (a.pos.y - 1.0).abs() < 1e-4);
}

#[test]
fn ditch_graph_route_executes_end_to_end_without_teleport() {
    use techcraft_navegacao::fixtures;
    use techcraft_navegacao::incremental::Navigator;
    use techcraft_navegacao::search::{self, Kind, Outcome, Request};
    let w = fixtures::ditch();
    let p = Profile::SHEEP;
    let nav = Navigator::new(&w, &[p]);
    let s = nav.snapshot(0);
    let start = s.at(1, 2, 0).expect("pé da valeta");
    let goal = s.at(8, 6, 0).expect("topo da valeta");
    let r = search::find(
        &s,
        Request {
            start,
            goal,
            kind: Kind::Hierarchical,
            max_expansions: 10_000,
            max_speed: p.speed,
        },
    );
    let Outcome::Complete(r) = r else {
        panic!("valeta deveria conectar: {r:?}");
    };
    let path: Vec<_> = r.nodes.iter().map(|&id| s.nodes[id].pos).collect();
    let mut a = Body::new(path[0], p);
    let mut steer = Steering::default();
    let mut intent = techcraft_navegacao::steering::Intent::wait(false);
    let (mut max_xz, mut max_y, mut max_jump) = (0.0_f32, 0.0_f32, 0.0_f32);
    let (mut overlap, mut teleport) = (0, 0);
    let mut arrival_tick = 0;
    for tick in 0..600 {
        if tick % 3 == 0 {
            intent = steer.intent(&w, &a, &path, &[], false);
        }
        let result = a.tick(&w, intent.wish, intent.jump, intent.swim_exit);
        max_xz = max_xz.max(result.delta.horizontal_length());
        max_y = max_y.max(result.delta.y.abs());
        max_jump = max_jump.max(result.delta.length());
        overlap += usize::from(result.embedded || !body_clear(&w, a.pos, p));
        teleport += usize::from(
            result.delta.horizontal_length() > p.speed * DT + 1e-4
                || result.delta.y.abs() > p.step + 1e-4,
        );
        if steer.waypoint() == path.len() {
            arrival_tick = tick + 1;
            break;
        }
    }
    println!(
        "ditchnav,waypoints={},expansions={},ticks={},seconds={:.3},max_xz={:.6},max_y={:.6},max_displacement={:.6},illegal_overlap={},teleports={}",
        path.len(), r.expansions, arrival_tick, arrival_tick as f32 / HZ as f32, max_xz, max_y, max_jump, overlap, teleport
    );
    assert!(arrival_tick != 0);
    assert!((path[path.len() - 1] - a.pos).length() <= 0.16);
    assert_eq!((overlap, teleport), (0, 0));
}
