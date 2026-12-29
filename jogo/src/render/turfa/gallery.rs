use super::*;
#[test]
fn turfa_mesh() {
    for l in 0..3 {
        let m = sculpt::build(l);
        println!("TURFA {l} {}", m.indices.len() / 3);
        assert_eq!(m.spans.len(), 26);
        assert!(m.spans.iter().all(|s| !s.is_empty()));
        if l == 0 {
            assert_eq!(m.indices.len() / 3, 46842)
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
    let mut f = Frame::default();
    for baby in [false, true] {
        for j in 0..120 {
            f.clear();
            f.pose(
                Vec3::ZERO,
                0.,
                [1., 0.],
                0,
                Motion {
                    baby,
                    walk: 1.,
                    phase: j as f32 / 120.,
                    ..Default::default()
                },
            );
            let mut ground = 0;
            for k in 0..6 {
                let foot = f.items[(10 + 3 * k) * CAP];
                assert!(
                    (foot.origin[0]
                        - reference::POSES[0][10 + 3 * k][0] * if baby { 0.45 } else { 1. })
                    .abs()
                        < 0.001
                );
                let h = foot.origin[1] - foot.basis[2][1] * 0.125;
                assert!(h >= 0.);
                if h < 0.001 {
                    ground += 1
                }
            }
            assert!(ground >= 3);
        }
    }
}
#[test]
fn turfa_save() {
    use crate::{
        block::GRASS,
        math::IVec3,
        mobs::{Mob, MobKind},
        save::{load_game, save_game, PlayerSave},
        survival::{GameMode, SurvivalState},
        world::World,
    };
    let mut world = World::new(20270102);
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
        (6., 10.),
        (10., 10.),
        (14., 10.),
        (3., 12.),
        (7., 5.),
        (11., 5.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut h = Mob::new(MobKind::Sniffer, V(x, 209., z), 901 + i as u64);
        h.id = 901 + i as u64;
        h.farm_kept = true;
        h.yaw = 0.;
        if i == 4 {
            h.make_juvenile()
        }
        herd.push(h);
    }
    let records = crate::farm_save::snapshot(&herd, 0);
    world.set_farm_records(&records).unwrap();
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let feet = V(8., 209., 2.);
    let mut inv = SurvivalState::new();
    inv.inventory.slots[0] = Some(crate::item::ItemStack::new(
        &crate::item::ItemRegistry::new(),
        crate::item::ITEM_TORCHFLOWER_SEEDS,
        16,
    ));
    let player = PlayerSave::new(feet, 3.14, -0.1, feet, inv);
    let dir = std::env::temp_dir().join(format!("turfa-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Turfa", 20270102, GameMode::Survival.name())
            .unwrap();
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    let mut restored = vec![];
    crate::farm_save::restore(&mut restored, &loaded.world.farm_records(), 0);
    assert_eq!(restored.len(), 7);
    assert_eq!(restored.iter().filter(|m| m.is_juvenile()).count(), 1);
    let mut pair: Vec<_> = restored
        .into_iter()
        .filter(|m| !m.is_juvenile())
        .take(2)
        .collect();
    pair[0].pos = V(6., 209., 5.);
    pair[1].pos = V(7.95, 209., 5.);
    for h in &mut pair {
        assert!(crate::breeding::feed(
            h,
            crate::item::ITEM_TORCHFLOWER_SEEDS,
            1
        ));
    }
    let mut eggs = 0;
    crate::breeding::advance_with_birth_events(
        &mut pair,
        &world,
        1 + crate::breeding::COURTSHIP_TICKS,
        true,
        |_, kind| {
            assert_eq!(kind, MobKind::Sniffer);
            eggs += 1;
        },
    );
    assert_eq!(eggs, 1);
    assert_eq!(pair.len(), 2);
    println!("TURFA_SAVE {}", dir.display());
}
