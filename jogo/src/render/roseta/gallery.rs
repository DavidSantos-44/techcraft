use super::{super::App, Motion, Vec3};
use crate::{
    block::{DIAMOND_BLOCK, GOLD_BLOCK},
    math::IVec3,
    world::World,
};
const SEED: u64 = 20261228;
fn cell(i: usize) -> IVec3 {
    IVec3::new(2 + 3 * (i % 4) as i32, 207, 4 + 4 * (i / 4) as i32)
}
fn read(w: &World, i: usize) -> Option<bool> {
    match w.get_block(cell(i)) {
        GOLD_BLOCK => Some(false),
        DIAMOND_BLOCK => Some(true),
        _ => None,
    }
}
#[derive(Default)]
pub(super) struct Visitor {
    pos: Option<Vec3>,
    time: f32,
    flee: f32,
    phase: f32,
    yaw: f32,
}
impl Visitor {
    fn update(&mut self, t: f32, player: Vec3, speed: f32) -> (Vec3, f32, Motion) {
        let dt = (t - self.time).clamp(0., 0.1);
        self.time = t;
        let mut p = self.pos.unwrap_or(Vec3::new(7., 209., 10.));
        let delta = Vec3::new(player.x - p.x, 0., player.z - p.z);
        let d = delta.length();
        if speed > 3. && d < 5. {
            self.flee = t + 1.3;
        }
        let run = self.flee > t;
        let v: f32 = if run {
            -3.4
        } else if d > 1.4 {
            0.52
        } else {
            0.
        };
        if d > 0.001 {
            let dir = delta.normalized() * if run { -1. } else { 1. };
            let target = (-dir.x).atan2(-dir.z);
            let a = target - self.yaw;
            self.yaw += a.sin().atan2(a.cos()) * (dt * 12.).min(1.);
            let old = p;
            p = p + dir * (dt * v.abs());
            p.x = p.x.clamp(1., 15.);
            p.z = p.z.clamp(1., 15.);
            self.phase += (p - old).length() * if run { 8. } else { 17. };
        }
        self.pos = Some(p);
        (
            p,
            self.yaw,
            Motion {
                t,
                phase: self.phase,
                walk: (v != 0.) as u8 as f32,
                sit: (v == 0.) as u8 as f32,
                hunt: 1.,
                run: run as u8 as f32,
                baby: false,
            },
        )
    }
}
impl App {
    fn roseta_world(&self) -> bool {
        self.base_seed == SEED
            && self.world.dimension == crate::dimension::Dimension::Overworld
            && self
                .current_world
                .as_ref()
                .is_some_and(|w| w.slug == "astra-jaguatiricas")
    }
    pub(in crate::render) fn roseta_gallery(&self, t: f32) {
        let mut frame = self.roseta.borrow_mut();
        frame.clear();
        if !self.roseta_world() {
            return;
        }
        for i in 0..8 {
            let Some(baby) = read(&self.world, i) else {
                continue;
            };
            let c = cell(i);
            let k = i % 4;
            let mut p = Vec3::new(c.x as f32 + 0.5, 209., c.z as f32 + 0.5);
            let phase = t * if k == 2 { 13. } else { 5. };
            let mut m = Motion {
                t,
                phase,
                baby,
                ..Default::default()
            };
            match k {
                1 => {
                    m.hunt = 1.;
                    m.walk = 0.55;
                    let u = (t % 7. - 5.).clamp(0., 0.6) / 0.6;
                    p.y += 1.6 * u * (1. - u);
                    p.z += 0.6 * u * (7. - t % 7.).min(1.);
                }
                2 => m.run = 1.,
                3 => m.sit = 1.,
                _ => {}
            }
            frame.add(i as u32, p, self.player.eye(), 2.8, self.light_at(p), m);
        }
        let v = self.player.vel;
        let (p, yaw, m) = frame.visitor.update(t, self.player.pos, v.x.hypot(v.z));
        frame.add(8, p, self.player.eye(), yaw, self.light_at(p), m);
    }
}
#[test]
fn roseta_flight() {
    let mut v = Visitor::default();
    let p = Vec3::new(7., 209., 12.);
    for i in 1..30 {
        v.update(i as f32 / 10., p, 0.);
    }
    assert_eq!(v.update(3., p, 0.).2.sit, 1.);
    assert_eq!(v.update(3.1, p, 5.).2.run, 1.);
}
#[test]
fn roseta_save_reload() {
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
    for i in 0..8 {
        world.set_block_quiet(cell(i), if i >= 4 { DIAMOND_BLOCK } else { GOLD_BLOCK });
    }
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let survival = SurvivalState::new();
    let feet = Vec3::new(7., 209., 13.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("roseta-{}", std::process::id()));
    let entry = crate::shell::create_world_entry(
        &dir,
        "Astra Jaguatiricas",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    assert_eq!(entry.slug, "astra-jaguatiricas");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    for i in 0..8 {
        assert_eq!(read(&loaded.world, i).unwrap(), read(&world, i).unwrap());
    }
    println!("ROSETA_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Jaguatiricas",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Jaguatiricas", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        assert!(app.roseta_world());
    };
    open(&mut app);
    app.roseta_gallery(0.4);
    assert_eq!(
        app.roseta
            .borrow()
            .counts
            .iter()
            .map(|n| n[0])
            .sum::<usize>(),
        9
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
    for i in 0..8 {
        assert_eq!(read(&app.world, i), Some(i >= 4));
    }
}
