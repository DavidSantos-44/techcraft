use super::{Motion, Vec3};
use crate::{
    mobs::{Mob, MobKind},
    render::App,
};
const SEED: u64 = 20261230;
impl App {
    pub(in crate::render) fn duna_world(&self) -> bool {
        self.base_seed == SEED
            && self.world.dimension == crate::dimension::Dimension::Overworld
            && self
                .current_world
                .as_ref()
                .is_some_and(|w| w.slug == "astra-camelos")
    }
}
pub(in crate::render) fn demo(id: u64, m: &mut Motion) {
    if !(8300..8306).contains(&id) {
        return;
    }
    m.walk = 0.;
    m.sit = 0.;
    m.run = 0.;
    match id {
        8302 => m.sit = 1.,
        8303 => m.sit = 0.5,
        8304 => {
            m.walk = 1.;
            m.phase = m.t * 4.;
        }
        8305 => m.run = 1.,
        _ => {}
    }
}
pub(in crate::render) fn showcase(mobs: &mut [Mob]) {
    for m in mobs {
        if !(8300..8306).contains(&m.id) || m.kind != MobKind::Camel {
            continue;
        }
        let n = m.id - 8300;
        m.pos = Vec3::new(3. + 5. * (n % 3) as f32, 209., 4. + 5. * (n / 3) as f32);
        m.vel = Vec3::ZERO;
        m.yaw = 2.1;
    }
}
#[cfg(test)]
use crate::{math::IVec3, world::World};
#[test]
fn camel_save_reload() {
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
    let mut animals = Vec::new();
    for id in 8300..=8307 {
        let mut m = Mob::new(
            if id == 8307 {
                MobKind::Chicken
            } else {
                MobKind::Camel
            },
            Vec3::new(if id == 8307 { 9.5 } else { 8. }, 209., 12.5),
            id,
        );
        m.id = id;
        m.farm_kept = true;
        if id == 8301 {
            m.make_juvenile();
            assert!(!m.saddle_pig());
        }
        if id == 8302 {
            m.restore_camel_sitting();
        }
        if id >= 8304 && id <= 8306 {
            assert!(m.saddle_pig());
        }
        if id == 8307 {
            m.leash = Some(crate::vela_corda::LeashAnchor::Player);
        }
        animals.push(m);
    }
    showcase(&mut animals);
    let records = crate::farm_save::snapshot(&animals, 0);
    App::archive_leashes(&mut world, &animals);
    world.set_farm_records(&records).unwrap();
    assert!(world.set_pig_saddle_ids(&[8304, 8305, 8306]));
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let survival = SurvivalState::new();
    let feet = Vec3::new(8., 209., 14.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("duna-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Camelos", SEED, GameMode::Survival.name())
            .unwrap();
    assert_eq!(entry.slug, "astra-camelos");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    assert_eq!(loaded.world.farm_records(), records.as_slice());
    println!("DUNA_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Camelos",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Camelos", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        for m in &animals {
            let found = app.mobs.iter().find(|a| a.id == m.id).unwrap();
            assert_eq!(found.mount_saddled(), m.mount_saddled());
            assert_eq!(found.camel_sitting(), m.camel_sitting());
            assert_eq!(found.is_juvenile(), m.is_juvenile());
        }
    };
    open(&mut app);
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
    let i = app.mobs.iter().position(|m| m.id == 8306).unwrap();
    app.grabbed = true;
    app.ui_open = false;
    assert!(app.try_use_pig(i));
    assert_eq!(app.camel_guest, Some(8307));
    app.update_pig(0.03);
    let guest = |app: &App| app.mobs.iter().find(|m| m.id == 8307).unwrap().pos;
    assert!((guest(&app) - app.player.pos).length() > 0.5);
    app.keys.insert(winit::keyboard::KeyCode::ControlLeft);
    for x in [6, 9] {
        for z in 10..15 {
            for y in 209..213 {
                app.world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    for z in [11, 13] {
        for x in 6..10 {
            for y in 209..213 {
                app.world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    app.update_pig(0.03);
    assert!(app.pig_mount.is_some());
    for x in 6..10 {
        for z in 10..15 {
            for y in 209..213 {
                app.world
                    .set_block_quiet(IVec3::new(x, y, z), crate::block::AIR);
            }
        }
    }
    app.update_pig(0.03);
    assert!(app.pig_mount.is_none() && app.camel_guest.is_none());
    assert!((guest(&app) - app.player.pos).length() > 0.85);
}
