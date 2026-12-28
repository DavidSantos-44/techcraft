// The isolated gallery follows cat_arena's convention: markers under each pad
// record appearance and orders without changing the DVXL format.
use super::{super::App, Motion, Vec3};
use crate::{
    block::{BEDROCK, DIAMOND_BLOCK, GOLD_BLOCK},
    cat_qa::{use_cat, Cat, CatUse, Pet, PlayerUse},
    dye_palette::DyeColor,
    math::IVec3,
    world::World,
};
use std::num::{NonZeroU32, NonZeroU64};
const SEED: u64 = 20261227;
fn cell(i: usize, y: i32) -> IVec3 {
    IVec3::new(2 + 3 * (i % 4) as i32, 209 + y, 4 + 3 * (i / 4) as i32)
}
fn read(w: &World, i: usize) -> Option<(Cat, u8, DyeColor)> {
    let mut cat = Cat::spawn(w, NonZeroU32::new(i as u32 + 1)?, cell(i, 0))?;
    let coat = DyeColor::from_block(w.get_block(cell(i, -2)))? as u8;
    if coat >= 11 {
        return None;
    }
    let collar = DyeColor::from_block(w.get_block(cell(i, -3)))?;
    let state = w.get_block(cell(i, -4));
    if state == GOLD_BLOCK || state == DIAMOND_BLOCK {
        cat.restore_qa_pet(Some(Pet {
            owner: NonZeroU64::MIN,
            ordered_sit: state == GOLD_BLOCK,
        }))
    } else if state != BEDROCK {
        return None;
    }
    Some((cat, coat, collar))
}
impl App {
    fn felpa_world(&self) -> bool {
        self.base_seed == SEED
            && self.world.dimension == crate::dimension::Dimension::Overworld
            && self
                .current_world
                .as_ref()
                .is_some_and(|w| w.slug == "astra-gatos")
    }
    pub(in crate::render) fn felpa_click(&mut self, eye: Vec3, dir: Vec3) -> bool {
        if !self.felpa_world() {
            return false;
        }
        let Some(id) = crate::vehicle::target(
            &self.world,
            eye,
            dir,
            4.5,
            (0..12).filter_map(|i| {
                let (c, _, _) = read(&self.world, i)?;
                Some((c.id().get(), c.pos(), c.bounds()))
            }),
        ) else {
            return false;
        };
        let i = id as usize - 1;
        let Some((mut cat, _, color)) = read(&self.world, i) else {
            return false;
        };
        let mode = self.survival.mode;
        let (p, block) = if let Some(d) = self.held_stack().and_then(|s| DyeColor::from_dye(s.item))
        {
            if cat.pet().is_none() || d == color {
                return true;
            }
            let inv = &mut self.survival.inventory;
            if !mode.is_creative() && !inv.consume_from(inv.selected, 1) {
                return true;
            }
            (cell(i, -3), d.block())
        } else {
            let result = use_cat(
                &self.world,
                std::slice::from_mut(&mut cat),
                &mut self.survival.inventory,
                PlayerUse {
                    player: NonZeroU64::MIN,
                    mode,
                    eye,
                    direction: dir,
                    reach: 4.5,
                },
                || 0,
            );
            match result {
                CatUse::Tamed(_) | CatUse::OrderedSit(true) => (cell(i, -4), GOLD_BLOCK),
                CatUse::OrderedSit(false) => (cell(i, -4), DIAMOND_BLOCK),
                _ => return true,
            }
        };
        self.world.set_block(p, block);
        self.queue_affected(p);
        true
    }
    pub(in crate::render) fn felpa_gallery(&self, t: f32) {
        if !self.felpa_world() {
            return;
        }
        let mut frame = self.felpa.borrow_mut();
        for i in 0..12 {
            let Some((cat, coat, color)) = read(&self.world, i) else {
                continue;
            };
            let sit = cat.pet().is_some_and(|p| p.ordered_sit);
            let mut pos = cat.pos();
            let mut m = Motion {
                t: t + i as f32 * 1.73,
                coat,
                baby: i == 11,
                collar: cat.pet().map(|_| color as u8),
                sit: sit as u8 as f32,
                ..Default::default()
            };
            if !sit {
                match i {
                    2 | 8 => m.sleep = ((t % 15.) < 11.) as u8 as f32,
                    4 | 6 => {
                        let cycle = t % 4.;
                        let u = ((cycle - 1.6) / 0.46).clamp(0., 1.);
                        let land = ((cycle - 2.35) / 1.6).clamp(0., 1.);
                        m.hunt = super::smooth(cycle / 0.6) * (1. - super::smooth(u));
                        pos.y += 1.52 * u * (1. - u);
                        pos.z += 0.82 * (u - land);
                        m.phase = land * 14.;
                        m.walk = if land > 0. && land < 1. { 1. } else { 0. };
                    }
                    0 | 10 => {
                        pos.z += 0.52 * t.sin();
                        m.walk = t.cos().abs();
                        m.phase = 8. * t.sin();
                    }
                    _ => {}
                }
            }
            frame.add(
                100 + i as u32,
                pos,
                self.player.eye(),
                std::f32::consts::PI,
                self.light_at(pos),
                m,
            )
        }
    }
}
#[test]
fn felpa_save_reload() {
    use crate::{
        block::{GLOWSTONE, STONE},
        item::{ItemRegistry, ItemStack, ITEM_COD},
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
    for i in 0..12 {
        world.set_block_quiet(cell(i, -2), DyeColor::ALL[i % 11].block());
        world.set_block_quiet(cell(i, -3), DyeColor::ALL[(14 + i) % 16].block());
        world.set_block_quiet(
            cell(i, -4),
            if i == 10 {
                BEDROCK
            } else if i % 2 == 1 {
                GOLD_BLOCK
            } else {
                DIAMOND_BLOCK
            },
        );
    }
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    let mut survival = SurvivalState::new();
    let items = ItemRegistry::new();
    for (i, dye) in DyeColor::ALL.iter().enumerate() {
        survival.inventory.slots[i + 1] = Some(ItemStack::new(&items, dye.dye(), 3));
    }
    survival.inventory.slots[17] = Some(ItemStack::new(&items, ITEM_COD, 4));
    let feet = Vec3::new(7., 209., 13.5);
    let player = PlayerSave::new(feet, 0., -0.22, feet, survival);
    let dir = std::env::temp_dir().join(format!("felpa-{}", std::process::id()));
    let entry =
        crate::shell::create_world_entry(&dir, "Astra Gatos", SEED, GameMode::Survival.name())
            .unwrap();
    assert_eq!(entry.slug, "astra-gatos");
    save_game(&world, &player, &Default::default(), &entry.save_path).unwrap();
    let loaded = load_game(&entry.save_path).unwrap();
    for i in 0..12 {
        assert_eq!(read(&loaded.world, i).unwrap(), read(&world, i).unwrap());
    }
    println!("FELPA_SAVE {}", dir.display());
    // Exercise the app on a second copy so the distributed gallery stays pristine.
    use crate::render::{shell_ui::PendingAction, ShellScreen};
    let copy = crate::shell::create_world_entry(
        &dir.join("roundtrip"),
        "Astra Gatos",
        SEED,
        GameMode::Survival.name(),
    )
    .unwrap();
    std::fs::copy(&entry.save_path, &copy.save_path).unwrap();
    let mut app = App::build(crate::audio::AudioEngine::silent_for_test);
    let open = |app: &mut App| {
        app.start_loading("Astra Gatos", PendingAction::Open(copy.clone()));
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing);
        assert!(app.felpa_world());
    };
    open(&mut app);
    app.felpa_gallery(0.4);
    assert_eq!(
        app.felpa
            .borrow()
            .counts
            .iter()
            .map(|n| n[0])
            .sum::<usize>(),
        12
    );
    let eye = app.player.eye();
    let aim = |i| (read(&world, i).unwrap().0.pos() + Vec3::new(0., 0.3, 0.) - eye).normalized();
    app.survival.inventory.selected = 1;
    assert!(app.felpa_click(eye, aim(9)));
    app.survival.inventory.selected = 0;
    assert!(app.felpa_click(eye, aim(9)));
    app.survival.inventory.slots.swap(17, 0);
    assert!(app.felpa_click(eye, aim(10)));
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
    for i in 0..12 {
        let (cat, coat, dye) = read(&app.world, i).unwrap();
        assert_eq!(coat, (i % 11) as u8);
        assert_eq!(
            dye,
            if i == 9 {
                DyeColor::White
            } else {
                DyeColor::ALL[(14 + i) % 16]
            }
        );
        assert_eq!(
            cat.pet().unwrap().ordered_sit,
            i == 10 || (i % 2 == 1 && i != 9)
        );
    }
}
