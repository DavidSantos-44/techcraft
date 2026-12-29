use super::{Motion, Vec3};
use crate::{
    mobs::{Mob, MobKind},
    render::App,
};
const SEED: u64 = 20261231;
impl App {
    pub(in crate::render) fn escarpa_world(&self) -> bool {
        self.base_seed == SEED
            && self.world.dimension == crate::dimension::Dimension::Overworld
            && self
                .current_world
                .as_ref()
                .is_some_and(|w| w.slug == "astra-cabras")
    }
}
pub(in crate::render) fn demo(id: u64, age: f32, m: &mut Motion) {
    if !(8400..8406).contains(&id) {
        return;
    }
    m.walk = 0.;
    m.run = 0.;
    m.jump = 0.;
    m.prep = false;
    if id == 8404 {
        m.phase = m.t * 5.;
        m.walk = 1.;
    }
    if id == 8405 {
        let x = age.rem_euclid(3.);
        m.jump = (x * (1. - x) * 9.).clamp(0., 1.);
        m.dip = if x > 2.8 {
            (x - 2.8) * 5.
        } else {
            (1. - (x - 1.).abs() * 6.).max(0.)
        };
    }
}
pub(in crate::render) fn showcase(mobs: &mut [Mob]) {
    for m in mobs {
        if m.kind != MobKind::Goat {
            continue;
        }
        if m.id == 8406 && m.goat_horns() == 2 && !m.goat_ramming() {
            m.yaw = 0.;
            m.goat_demo_ram();
        }
        if !(8400..8406).contains(&m.id) {
            continue;
        }
        let n = m.id - 8400;
        m.pos = Vec3::new(2. + 4. * (n % 3) as f32, 209., 4. + 5. * (n / 3) as f32);
        m.yaw = 2.42;
        m.vel = Vec3::ZERO;
        if n == 5 {
            let x = m.age.rem_euclid(3.).min(1.);
            m.pos.y += 12. * x * (1. - x);
            m.pos.z -= 1.6 * (std::f32::consts::PI * x).sin().powi(2);
            m.yaw = 0.;
        }
    }
}
#[cfg(test)]
use crate::{math::IVec3, world::World};
#[test]
fn goat_save_reload() {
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
    for id in 8400..=8407 {
        let mut m = Mob::new(
            MobKind::Goat,
            Vec3::new(if id == 8406 { 13.5 } else { 8. }, 209., 12.5),
            id,
        );
        m.id = id;
        m.farm_kept = true;
        m.restore_goat(if id == 8402 { 1 } else { 2 }, id == 8401);
        if id == 8403 {
            m.make_juvenile();
        }
        animals.push(m);
    }
    for y in 209..212 {
        world.set_block_quiet(IVec3::new(13, y, 6), STONE);
    }
    for x in 9..12 {
        for z in 6..9 {
            for y in 209..(217 - z) {
                world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    showcase(&mut animals);
    let mut charging = vec![animals[6]];
    let mut drops = 0;
    for _ in 0..50 {
        drops += crate::mobs::update_mobs(
            &mut charging,
            &world,
            Vec3::new(8., 209., 14.),
            false,
            0.5,
            0.03,
        )
        .horn_drops
        .len();
    }
    assert_eq!(drops, 1);
    assert_eq!(charging[0].goat_horns(), 1);
    let records = crate::farm_save::snapshot(&animals, 0);
    world.set_farm_records(&records).unwrap();
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(crate::item::ItemStack::new(
        &crate::item::ItemRegistry::new(),
        crate::item::ITEM_BUCKET,
        1,
    ));
    let feet = Vec3::new(8., 209., 14.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("escarpa-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Cabras", SEED, GameMode::Survival.name())
            .unwrap();
    assert_eq!(entry.slug, "astra-cabras");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    assert_eq!(loaded.world.farm_records(), records.as_slice());
    println!("ESCARPA_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Cabras",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Cabras", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        for m in &animals {
            let found = app.mobs.iter().find(|a| a.id == m.id).unwrap();
            assert_eq!(found.goat_mask(), m.goat_mask());
            assert_eq!(found.goat_screaming(), m.goat_screaming());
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
    app.player.pitch = -0.46;
    app.grabbed = true;
    app.ui_open = false;
    app.use_right(true);
    assert_eq!(
        app.survival.inventory.held().unwrap().item,
        crate::item::ITEM_MILK_BUCKET
    );
}
