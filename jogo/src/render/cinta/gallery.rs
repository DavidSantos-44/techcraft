use super::*;
#[test]
fn cinta_geometry() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        println!("CINTA {l} {}", mesh.indices.len() / 3);
        assert_eq!(mesh.spans.len(), 24);
        if l == 0 {
            assert_eq!(mesh.indices.len() / 3, 13240);
        }
        let mut f = Frame::default();
        for curl in [0., 0.45, 1.] {
            f.clear();
            f.pose(
                Vec3::ZERO,
                0.,
                [1., 0.],
                l,
                Motion {
                    curl,
                    ..Default::default()
                },
            );
            let mut max = 0f32;
            let mut min = 1f32;
            for (i, r) in mesh.spans.iter().enumerate() {
                assert!(!r.is_empty());
                assert_eq!(f.counts[l][i], 1);
                let ins = f.items[(l * N + i) * CAP];
                for &idx in &mesh.indices[r.start as usize..r.end as usize] {
                    let a = mesh.vertices[idx as usize].pos;
                    let world = |k: usize| {
                        ins.origin[k] + (0..3).map(|j| a[j] * ins.basis[j][k]).sum::<f32>()
                    };
                    min = min.min(world(1));
                    max = max.max(V(world(0), world(1) - 0.213, world(2)).length());
                }
            }
            println!("CINTA radius {l} {curl} {max} min {min}");
        }
    }
    for k in [0, 3, 4] {
        for i in 1..=9 {
            let q = reference::POSES[k][i];
            let (y, z, r) = arc(
                reference::POSES[0][i][1],
                match k {
                    0 => 0.,
                    3 => 0.45,
                    _ => 1.,
                },
            );
            assert!(
                (y - q[1]).abs() < 0.00001
                    && (z - q[2]).abs() < 0.00001
                    && (r.to_degrees() - q[3]).abs() < 0.0001
            );
        }
    }
    assert_eq!(
        [
            level(0, 10.7),
            level(1, 10.2),
            level(1, 21.),
            level(2, 20.1)
        ],
        [0, 1, 2, 2]
    );
}
#[test]
fn cinta_save() {
    use crate::{
        block::GRASS,
        math::IVec3,
        mobs::{Mob, MobKind},
        save::{load_game, save_game, PlayerSave},
        survival::{GameMode, SurvivalState},
        world::World,
    };
    let mut world = World::new(20270103);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(IVec3::new(x, 208, z), GRASS);
            if x == 0 || z == 0 || x == 15 || z == 15 {
                world.set_block_quiet(IVec3::new(x, 209, z), crate::block::OAK_FENCE);
            }
        }
    }
    let mut herd = vec![];
    for (i, (x, z)) in [
        (2., 10.),
        (5., 10.),
        (8., 10.),
        (11., 10.),
        (14., 10.),
        (3., 12.),
        (7., 5.),
        (11., 5.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut h = Mob::new(MobKind::Armadillo, V(x, 209., z), 901 + i as u64);
        h.id = 901 + i as u64;
        h.farm_kept = true;
        h.yaw = 0.;
        if i == 5 {
            h.make_juvenile()
        }
        if i == 4 {
            h.armadillo_threat_tick(true, true, 0.05)
        }
        herd.push(h);
    }
    let records = crate::armadillo::snapshot(&herd, 0);
    assert!(world.set_armadillo_records(&records));
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let feet = V(8., 209., 2.);
    let mut inv = SurvivalState::new();
    inv.inventory.slots[0] = Some(crate::item::ItemStack::new(
        &crate::item::ItemRegistry::new(),
        crate::item::ITEM_SPIDER_EYE,
        16,
    ));
    let player = PlayerSave::new(feet, 3.14, -0.1, feet, inv);
    let dir = std::env::temp_dir().join(format!("cinta-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Cinta", 20270103, GameMode::Survival.name())
            .unwrap();
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    let mut restored = vec![];
    assert!(crate::armadillo::restore(
        &mut restored,
        loaded.world.armadillo_records(),
        0
    ));
    assert_eq!(records, crate::armadillo::snapshot(&restored, 0));
    assert_eq!(restored.len(), 8);
    assert!(restored[5].is_juvenile());
    assert!(restored[4].armadillo_rolled());
    let hp = restored[4].health;
    restored[4].hurt(5., Vec3::ZERO);
    assert_eq!(restored[4].health, hp - 2.);
    assert!(restored[0].shed_scute(601.));
    assert!(!restored[5].shed_scute(601.));
    println!("CINTA_SAVE {}", dir.display());
}
// Sweep the full motion, then cast rays from the center of the closed shell.
// The last intersection may be the underside or a plate, never a limb.
#[test]
fn cinta_closure() {
    for l in 0..3 {
        let mesh = sculpt::build(l);
        let mut f = Frame::default();
        for baby in [false, true] {
            let scale = if baby { 0.55 } else { 1. };
            let mut low = (10., 0, 0);
            for step in 0..=100 {
                let curl = step as f32 / 100.;
                f.clear();
                f.pose(
                    Vec3::ZERO,
                    0.,
                    [1., 0.],
                    l,
                    Motion {
                        curl,
                        baby,
                        ..Default::default()
                    },
                );
                let mut verts = vec![];
                let mut max = 0f32;
                for (i, r) in mesh.spans.iter().enumerate() {
                    let ins = f.items[(l * N + i) * CAP];
                    for &idx in &mesh.indices[r.start as usize..r.end as usize] {
                        let a = mesh.vertices[idx as usize].pos;
                        let world = |k: usize| {
                            (ins.origin[k] + (0..3).map(|j| a[j] * ins.basis[j][k]).sum::<f32>())
                                / scale
                        };
                        if world(1) < low.0 {
                            low = (world(1), i, step)
                        }
                        if step == 100 {
                            let v = V(world(0), world(1) - 0.213, world(2));
                            max = max.max(v.length());
                            verts.push((i, v));
                        }
                    }
                }
                if step != 100 {
                    continue;
                }
                let mut hits = [0; 25];
                for k in 0..2048 {
                    let z = (k as f32 + 0.5) / 1024. - 1.;
                    let a = k as f32 * 2.399963;
                    let r = (1. - z * z).sqrt();
                    let d = V(a.cos() * r, a.sin() * r, z);
                    let mut best = 0.;
                    let mut hit = 24;
                    for tri in verts.chunks_exact(3) {
                        let o = tri[0].1;
                        let e = tri[1].1 - o;
                        let g = tri[2].1 - o;
                        let h = d.cross(g);
                        let det = e.dot(h);
                        if det.abs() < 1e-9 {
                            continue;
                        }
                        let u = -o.dot(h) / det;
                        if !(0.0..=1.).contains(&u) {
                            continue;
                        }
                        let q = e.cross(o);
                        let v = d.dot(q) / det;
                        if v < 0. || u + v > 1. {
                            continue;
                        }
                        let t = g.dot(q) / det;
                        if t > best {
                            best = t;
                            hit = tri[0].0;
                        }
                    }
                    hits[hit] += 1;
                }
                assert!(low.0 >= -0.00001, "{l} {baby} {low:?}");
                assert!(max <= 0.30001, "{l} {max}");
                assert_eq!(hits[10..].iter().sum::<i32>(), 0, "{l} {baby} {hits:?}");
                assert!(hits[1..10].iter().all(|&n| n > 0));
            }
        }
    }
}
#[test]
fn cinta_stride() {
    let mut f = Frame::default();
    for j in 0..120 {
        f.clear();
        f.pose(
            Vec3::ZERO,
            0.,
            [1., 0.],
            0,
            Motion {
                walk: 1.,
                phase: j as f32 / 120.,
                ..Default::default()
            },
        );
        let h = [14, 16, 18, 20].map(|i| f.items[i * CAP].origin[1] - 3. / 32.);
        assert!(h.iter().all(|z| *z >= 0.));
        assert_eq!(h[0], h[3]);
        assert_eq!(h[1], h[2]);
        assert!(h[0].min(h[1]) < 0.002);
    }
}
