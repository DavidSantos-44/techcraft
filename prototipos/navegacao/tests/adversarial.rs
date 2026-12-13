use techcraft_navegacao::{
    fixtures::{self, River},
    graph::Snapshot,
    incremental::Navigator,
    physics::{self, Body, Motion},
    search::{find, Kind, Outcome, Request, Route},
    steering::Steering,
    world::{Block, Profile, Vec3, World},
};
fn complete(s: &Snapshot, start: usize, goal: usize) -> Route {
    let out = find(
        s,
        Request {
            start,
            goal,
            kind: Kind::Hierarchical,
            max_expansions: 30_000,
            max_speed: s.profile.speed,
        },
    );
    match out {
        Outcome::Complete(r) => r,
        other => panic!("{other:?}"),
    }
}
fn find_route(s: &Snapshot, start: usize, goal: usize) -> Outcome {
    find(
        s,
        Request {
            start,
            goal,
            kind: Kind::Hierarchical,
            max_expansions: 30_000,
            max_speed: s.profile.speed,
        },
    )
}

#[test]
fn wall_on_active_route_obeys_physics_before_publication() {
    let mut w = World::flat(20, 1);
    let mut nav = Navigator::new(&w, &[Profile::SHEEP]);
    let old = nav.snapshot(0);
    let route = complete(&old, old.at(2, 2, 0).unwrap(), old.at(18, 2, 0).unwrap());
    let mut body = Body::new(Vec3::new(7.66, 1.0, 0.5), Profile::SHEEP);
    let v = Vec3::new(3.2, 0.0, 0.0);
    for y in 1..=3 {
        let edit = w.set(8, y, 0, Block::Solid).unwrap();
        nav.note_edit(edit);
    }
    let hit = body.tick(&w, v, false, false);
    assert!(hit.hit_horizontal && body.pos.x < 7.671);
    assert!(physics::body_clear(&w, body.pos, body.profile));
    assert_eq!(old.revision, nav.snapshot(0).revision);
    for _ in 0..200 {
        body.tick(&w, v, false, false);
        assert!(body.pos.x < 7.671);
    }
    nav.flush(&w, 20);
    let s = nav.snapshot(0);
    assert_eq!(
        find_route(&s, s.at(2, 2, 0).unwrap(), s.at(18, 2, 0).unwrap()),
        Outcome::ProvenUnreachable
    );
    assert!(s.resolve(old.nodes[old.at(2, 2, 0).unwrap()].id).is_none());
    println!(
        "parede:path_nodes={},blocked_tick=1,illegal=0,next_revision={},old_revision={}",
        route.nodes.len(),
        s.revision,
        old.revision
    );
}

#[test]
fn river_bridge_wade_swim_and_bad_exit() {
    for (kind, expect, nodes_needed) in [
        (River::Bridge, [true, true], Motion::Walk),
        (River::Shallow, [true, true], Motion::Wade),
        (River::Deep, [false, true], Motion::Swim),
    ] {
        let w = fixtures::river(kind);
        let y2 = if matches!(kind, River::Shallow) { 2 } else { 8 };
        let nav = Navigator::new(&w, &[Profile::SHEEP, Profile::WOLF]);
        for (i, &expected) in expect.iter().enumerate() {
            let s = nav.snapshot(i);
            let r = find_route(&s, s.at(2, y2, 1).unwrap(), s.at(12, y2, 1).unwrap());
            assert_eq!(matches!(r, Outcome::Complete(_)), expected, "{kind:?} {i}");
            if let Outcome::Complete(r) = r {
                assert!(r.nodes.windows(2).any(|p| s.nodes[p[0]]
                    .edges
                    .iter()
                    .any(|e| e.to == p[1] && e.motion == nodes_needed)));
                if matches!(kind, River::Deep) {
                    let path: Vec<_> = r.nodes.iter().map(|&id| s.nodes[id].pos).collect();
                    let mut b = Body::new(path[0], Profile::WOLF);
                    let mut steer = Steering::default();
                    let mut ticks = 0;
                    while ticks < 900 && (b.pos - path.last().copied().unwrap()).length() > 0.18 {
                        let m = steer.intent(&w, &b, &path, &[], true);
                        let r = b.tick(&w, m.wish, m.jump, m.swim_exit);
                        assert!(!r.embedded && physics::body_clear(&w, b.pos, b.profile));
                        ticks += 1;
                    }
                    assert!(ticks < 900, "{b:?}");
                    println!("rio_deep_wolf:physics_ticks={ticks},illegal=0");
                }
                println!(
                    "rio:{kind:?},profile={i},route_nodes={},cost_s={:.4}",
                    r.nodes.len(),
                    r.cost
                );
            } else {
                assert_eq!(r, Outcome::ProvenUnreachable);
                println!("rio:{kind:?},profile={i},unreachable_proven=true");
            }
        }
    }
    let w = fixtures::river(River::NoBank);
    let s = Navigator::new(&w, &[Profile::WOLF]).snapshot(0);
    assert!(s.nodes.is_empty());
    println!("rio_no_bank:exposed_nodes=0");
}

#[test]
fn stacked_cave_never_connects_to_roof_y_of_same_column() {
    let w = fixtures::stacked();
    let s = Navigator::new(&w, &[Profile::VILLAGER]).snapshot(0);
    assert!(s.portals.iter().any(|p| s.nodes[p.from].pos.y == 1.0));
    assert!(s.portals.iter().any(|p| s.nodes[p.from].pos.y == 5.0));
    assert_eq!(
        find_route(&s, s.at(5, 2, 4).unwrap(), s.at(5, 10, 4).unwrap()),
        Outcome::ProvenUnreachable
    );
    let c = complete(&s, s.at(3, 2, 4).unwrap(), s.at(19, 2, 4).unwrap());
    assert!(c.nodes.iter().all(|&id| s.nodes[id].pos.y == 1.0));
    println!(
        "caverna:nos={},portais={},caminho_inferior={},conexoes_falsas=0",
        s.nodes.len(),
        s.portals.len(),
        c.nodes.len()
    );
}

#[test]
fn diagonal_and_jump_under_low_ceiling() {
    let w = fixtures::diagonal();
    let s = Navigator::new(&w, &[Profile::SHEEP]).snapshot(0);
    let a = s.at(1, 2, 1).unwrap();
    let b = s.at(2, 2, 2).unwrap();
    assert!(!s.nodes[a].edges.iter().any(|e| e.to == b));
    let detour = complete(&s, a, b);
    assert!(detour.nodes.len() > 2);
    let w = fixtures::low_ceiling();
    let s = Navigator::new(&w, &[Profile::WOLF]).snapshot(0);
    let a = s.at(1, 2, 0).unwrap();
    let b = s.at(2, 4, 0).unwrap();
    assert!(!s.nodes[a].edges.iter().any(|e| e.to == b));
    println!(
        "diagonal:path_nodes={},corner_cut=0; teto:illegal_jump_edge=0",
        detour.nodes.len()
    );
}

#[test]
fn fence_predator_followed_180_ticks_without_crossing() {
    let mut w = World::flat(15, 6);
    for z in 0..6 {
        w.set(7, 1, z, Block::Fence);
    }
    let s = Navigator::new(&w, &[Profile::WOLF]).snapshot(0);
    assert_eq!(
        find_route(&s, s.at(6, 2, 2).unwrap(), s.at(9, 2, 2).unwrap()),
        Outcome::ProvenUnreachable
    );
    let mut b = Body::new(Vec3::new(6.5, 1.0, 2.5), Profile::WOLF);
    for i in 0..180 {
        b.tick(&w, Vec3::new(4.3, 0.0, 0.0), i % 42 == 0, false);
        assert!(b.pos.x <= 7.0 - Profile::WOLF.width * 0.5 + 0.001);
    }
    println!(
        "fence:chase_ticks=180,max_crossings=0,final_x={:.5}",
        b.pos.x
    );
}

#[test]
fn removed_support_falls_to_real_floor() {
    let mut w = World::flat(4, 4);
    w.set(1, 3, 1, Block::Solid);
    let mut b = Body::new(Vec3::new(1.5, 4.0, 1.5), Profile::SHEEP);
    let _ = w.set(1, 3, 1, Block::Air);
    let first = b.tick(&w, Vec3::default(), false, false);
    assert!(first.delta.y < 0.0);
    let mut max_delta = first.delta.y.abs();
    let mut i = 1;
    while i < 150 && b.pos.y > 1.001 {
        let t = b.tick(&w, Vec3::default(), false, false);
        assert!(b.pos.y >= 0.9999 && !t.embedded);
        max_delta = max_delta.max(t.delta.y.abs());
        i += 1;
    }
    assert!((b.pos.y - 1.0).abs() < 0.001 && i < 150);
    println!(
        "floor:fall_tick_start=1,landing_tick={i},max_y_delta={max_delta:.6},final_y={:.6}",
        b.pos.y
    );
}

#[test]
fn one_hundred_edits_per_second_incremental_matches_full() {
    let mut w = World::flat(64, 32);
    for x in [15, 16, 31] {
        for z in [4, 10, 16] {
            w.set(x, 1, z, Block::Slab);
        }
    }
    let profiles = [Profile::SHEEP, Profile::WOLF];
    let mut nav = Navigator::new(&w, &profiles);
    let base = nav.snapshot(0);
    let far = base.nodes[base.at(60, 2, 30).unwrap()].id;
    let mut maxima = 0u128;
    let mut durations = Vec::new();
    let (mut geometries, mut edges) = (0, 0);
    for batch in 0..20 {
        for i in 0..10 {
            let (x, z) = (14 + (i % 4), 4 + i);
            let a = if (batch + i) % 2 == 0 {
                Block::Fence
            } else {
                Block::Slab
            };
            nav.note_edit(w.set(x, 1, z, a).unwrap());
        }
        let t = std::time::Instant::now();
        let mut work = 0;
        while nav.dirty() > 0 {
            let stat = nav.flush(&w, 1);
            assert!(stat.geometry_chunks + stat.edge_chunks <= 1);
            geometries += stat.geometry_chunks;
            edges += stat.edge_chunks;
            work += 1;
            assert!(work < 25);
        }
        let elapsed = t.elapsed().as_nanos();
        maxima = maxima.max(elapsed);
        durations.push(elapsed);
        let expected = Navigator::new(&w, &profiles);
        for i in 0..profiles.len() {
            let got = nav.snapshot(i);
            assert_eq!(got.canonical(), expected.snapshot(i).canonical());
            assert_eq!(got.revision, w.revision());
        }
        assert!(nav.snapshot(0).resolve(far).is_some());
    }
    durations.sort_unstable();
    println!("edicoes:edits=200,simulated_s=2,batches=20,geometry_chunks={geometries},edge_chunks={edges},batch_p50_ns={},batch_max_ns={maxima},mismatches=0",durations[10]);
}

#[test]
fn audit_edges_on_fixtures_and_procedural_profiles() {
    let worlds = [
        fixtures::ditch(),
        fixtures::stacked(),
        fixtures::river(River::Deep),
        World::procedural(7005, 2, 1),
        World::procedural(7006, 2, 1),
    ];
    let profiles = [
        Profile::SHEEP,
        Profile::WOLF,
        Profile::VILLAGER,
        Profile::MONSTER,
        Profile::RABBIT,
    ];
    let mut edges = 0;
    for w in worlds {
        let nav = Navigator::new(&w, &profiles);
        for (i, &p) in profiles.iter().enumerate() {
            let s = nav.snapshot(i);
            for n in &s.nodes {
                for e in &n.edges {
                    let to = s.nodes[e.to].pos;
                    assert_eq!(physics::edge_motion(&w, n.pos, to, p), Some(e.motion));
                    assert!(e.cost >= (to - n.pos).horizontal_length() / p.speed - 0.00001);
                    if matches!(e.motion, Motion::Walk | Motion::Wade) {
                        for t in 0..=8 {
                            assert!(physics::body_clear(
                                &w,
                                n.pos + (to - n.pos) * (t as f32 / 8.0),
                                p
                            ));
                        }
                    }
                    edges += 1;
                }
            }
        }
    }
    println!("auditoria:arestas={edges},perfis=5,fixtures_e_seeds=5,ilegais=0");
}
