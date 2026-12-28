use super::*;
use crate::{math::IVec3, panda::Personalidade, render::App, world::World};
#[test]
fn bambu_save_reload() {
    use crate::{
        block::{GLOWSTONE, STONE},
        save::{load_game, save_game, PlayerSave},
        survival::{GameMode, SurvivalState},
    };
    let mut world = World::new(SEED);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(
                IVec3::new(x, 208, z),
                if x % 3 == 0 && z % 3 == 0 {
                    GLOWSTONE
                } else {
                    STONE
                },
            );
        }
    }

    let genes = [0, 1, 2, 3, 4, 5, 6, 5, 0, 1, 2, 0, 0, 1, 2];
    let mut animals = Vec::new();
    for (i, g) in genes.into_iter().enumerate() {
        let gene = Personalidade::ALL[g];
        let mut m = Mob::new(MobKind::Panda, Vec3::ZERO, 8200 + i as u64);
        m.id = 8200 + i as u64;
        m.farm_kept = true;
        m.set_panda_genes(gene, gene);
        if i == 7 || i >= 11 {
            m.make_juvenile();
        }
        animals.push(m);
    }
    showcase(&mut animals);
    let records = crate::farm_save::snapshot(&animals, 0);
    world.set_farm_records(&records).unwrap();
    for z in 2..12 {
        world.set_block_quiet(IVec3::new(0, 209, z), crate::panda::CAULE);
    }
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let survival = SurvivalState::new();
    let feet = Vec3::new(8., 209., 14.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("bambu-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Pandas", SEED, GameMode::Survival.name())
            .unwrap();
    assert_eq!(entry.slug, "astra-pandas");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    assert_eq!(loaded.world.farm_records(), records.as_slice());
    println!("BAMBU_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Pandas",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Pandas", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        for m in &animals {
            let found = app.mobs.iter().find(|a| a.id == m.id).unwrap();
            assert_eq!(found.panda_genes(), m.panda_genes());
            assert_eq!(found.is_juvenile(), m.is_juvenile());
        }
    };
    open(&mut app);
    for m in &app.mobs {
        if slot(m).is_some() {
            app.bambu
                .borrow_mut()
                .panda(m, app.player.eye(), 0.4, [1., 0.], true);
        }
    }
    assert_eq!(
        app.bambu
            .borrow()
            .counts
            .iter()
            .map(|n| n[0])
            .sum::<usize>(),
        15
    );
    app.goto(ShellScreen::Paused);
    let button = crate::shell::pause_buttons(16. / 9.)
        .into_iter()
        .find(|b| b.id == crate::shell::ButtonId::SaveAndTitle)
        .unwrap();
    app.mouse_ndc = (
        (button.rect.x0 + button.rect.x1) * 0.5,
        (button.rect.y0 + button.rect.y1) * 0.5,
    );
    assert!(!app.shell_click());
    assert_eq!(app.screen, ShellScreen::Title);
    open(&mut app);
}
#[test]
fn panda_mesh() {
    let mut f = Frame::default();
    for l in 0..3 {
        let mesh = sculpt::build(l);
        for gene in 0..8 {
            f.clear();
            let eating = gene == 7;
            let m = Motion {
                gene: gene % 7,
                sit: eating as u8 as f32,
                food: if eating { 2. } else { 0. },
                ..Default::default()
            };
            f.pose(Vec3::ZERO, 0., [1., 0.], l, m);
            let tris = mesh
                .spans
                .iter()
                .enumerate()
                .map(|(i, s)| s.len() / 3 * f.counts[l][i])
                .sum::<usize>();
            println!("Bambu lod {l} variant {gene} tris {tris}");
            if l == 0 {
                assert_eq!(
                    tris,
                    [18496, 18580, 18604, 18604, 18722, 18668, 18496, 18750][gene]
                );
            }
            assert_eq!(f.counts[l][18], eating as usize);
            if gene == 0 && l == 0 {
                assert_eq!(tris, 18496);
            }
            if l == 2 {
                assert_eq!(f.counts[l][16], 0);
            }
        }
    }
    for (d, l) in [
        (7., 0),
        (10.9, 0),
        (11.1, 1),
        (20.9, 1),
        (21.2, 2),
        (20.3, 2),
        (19.9, 1),
        (9.9, 0),
    ] {
        f.add(
            0,
            Vec3::ZERO,
            V(d, 0., 0.),
            0.,
            [1., 0.],
            Default::default(),
        );
        assert_eq!(f.tracks[0].level, l);
    }
}

#[test]
fn panda_sneeze_storm() {
    let mut world = World::new(7);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(IVec3::new(x, 100, z), crate::block::GRASS);
        }
    }
    let mut mobs: Vec<_> = (0..3)
        .map(|i| Mob::new(MobKind::Panda, V(4. + i as f32 * 2., 101., 4.), 100 + i))
        .collect();
    mobs[0].make_juvenile();
    mobs[0].set_panda_genes(Personalidade::Fraco, Personalidade::Fraco);
    mobs[0].set_panda_sneeze_left(0.01);
    mobs[2].set_panda_genes(Personalidade::Preocupado, Personalidade::Normal);
    mobs[2].panda_thunder = true;
    let result = crate::mobs::update_mobs(&mut mobs, &world, V(14., 101., 14.), false, 0.5, 0.05);
    assert!(result.panda_fx.iter().any(|e| e.1));
    assert!(mobs[1].vel.y > 0.);
    assert_eq!(mobs[2].state, crate::mobs::MobState::Flee);
    assert!(mobs[2].vel.x < 0.);
}
#[test]
fn panda_ground_contact() {
    let mesh = sculpt::build(0);
    ground::init(&mesh);
    let mut f = Frame::default();
    for baby in [false, true] {
        for sleep in [false, true] {
            for tick in 0..=64 {
                let t = tick as f32 / 64.;
                let mut m = Motion {
                    baby,
                    ..Default::default()
                };
                if sleep {
                    m.sleep = t
                } else {
                    m.roll = t
                }
                f.clear();
                f.pose(Vec3::ZERO, 0., [1., 0.], 0, m);
                let mut min = f32::MAX;
                for (i, s) in mesh.spans.iter().take(10).enumerate() {
                    let part = f.items[i * CAP];
                    for &j in &mesh.indices[s.start as usize..s.end as usize] {
                        let [x, y, z] = mesh.vertices[j as usize].pos;
                        let h = part.origin[1]
                            + x * part.basis[0][1]
                            + y * part.basis[1][1]
                            + z * part.basis[2][1];
                        assert!(h.is_finite());
                        min = min.min(h);
                    }
                }
                assert!(min.abs() < 0.008, "{t} {min}");
            }
        }
    }
}
