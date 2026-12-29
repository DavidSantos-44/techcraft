use super::Motion;
pub(super) fn station(i: usize, m: &mut Motion) {
    if m.speed > 0.15 {
        return;
    }
    match i / 2 {
        1 => {
            m.speed = 2.;
            m.phase = (m.t * 1.4).fract();
        }
        2 => {
            m.speed = 7.;
            m.phase = 0.;
        }
        3 => m.rear = 1.,
        _ => {}
    }
}
#[cfg(test)]
use super::super::App;
#[cfg(test)]
use super::Vec3;
#[cfg(test)]
const SEED: u64 = 20261231;
#[cfg(test)]
use crate::{math::IVec3, world::World};
#[test]
fn night_horse_save_reload() {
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
    use crate::horse::{HorseFleet, Night};
    let mut horses = HorseFleet::new(SEED);
    for i in 0..8 {
        let p = Vec3::new(2. + i as f32 % 2. * 4., 209., 13. - 3. * (i / 2) as f32);
        horses
            .night_spawn(
                if i % 2 == 0 { Night::Bone } else { Night::Rot },
                p,
                i / 2 != 1,
            )
            .unwrap();
    }
    let trap = Vec3::new(11.5, 209., 4.5);
    horses.storm_steed(&world, trap);
    assert_eq!(horses.records().len(), 9);
    let id = horses.records()[8].id;
    assert!(world.set_horse_records(horses.records()));
    world.night_horses = horses.night.clone();
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(crate::item::ItemStack::new(
        &crate::item::ItemRegistry::new(),
        crate::item::ITEM_SADDLE,
        1,
    ));
    let feet = Vec3::new(8., 209., 14.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("vigilia-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Vigilia", SEED, GameMode::Survival.name())
            .unwrap();
    assert_eq!(entry.slug, "astra-vigilia");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    assert_eq!(loaded.world.night_horses, horses.night);
    println!("VIGILIA_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Vigilia",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Vigilia", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        for i in 0..8 {
            assert_eq!(app.horses.records()[i].saddled, i / 2 != 1);
        }
    };
    open(&mut app);
    assert_eq!(app.horses.night[&id], Night::Trap);
    assert_eq!(app.horses.riders(&app.world, &mut app.mobs, feet), None);
    assert_eq!(
        app.horses
            .riders(&app.world, &mut app.mobs, trap + Vec3::new(0., 0., 5.)),
        Some(trap)
    );
    assert_eq!(
        app.mobs
            .iter()
            .filter(|m| crate::horse::mounted(m.id))
            .count(),
        4
    );
    assert!(!app.horses.board(&app.world, id, trap));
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
    assert_eq!(app.horses.records().len(), 12);
    assert_eq!(app.horses.night[&id], Night::Guard);
    assert_eq!(app.horses.riders(&app.world, &mut app.mobs, trap), None);
    let rider = app.mobs.iter().find(|m| m.id as u32 == id).unwrap().id;
    app.horses.rider_dead(rider);
    assert_eq!(app.horses.night[&id], Night::Bone);
    assert!(app
        .horses
        .board(&app.world, id, trap + Vec3::new(0., 0., 2.)));
}
