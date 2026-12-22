//! Exercita o save criado pelo preparador, sem alterar a cópia original.
use super::*;

#[test]
#[ignore = "precisa do save criado por dot_qa_estacoes"]
fn estacoes_abre_caminha_descarta_renomeia_e_reabre() {
    use crate::{
        furnace::FurnaceKind,
        enchant::Enchantment,
        item::{ITEM_BOOK, ITEM_ENCHANTED_BOOK, ITEM_IRON_SWORD, ITEM_LAPIS, ITEM_SUGAR},
        math::IVec3,
    };
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let fixture = PathBuf::from(std::env::var_os("TECHCRAFT_TEST_STATION_ROOM").unwrap());
    let source = list_worlds(&fixture.join(WORLDS_DIR))
        .into_iter()
        .find(|entry| entry.name == "QA Recipientes e Bigorna")
        .expect("a sala de estações não foi incluída");
    let original = fs::read(&source.save_path).unwrap();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        Temp(std::env::temp_dir().join(format!("tc-estacoes-app-{}-{nonce}", std::process::id())));
    fs::create_dir(&root.0).unwrap();
    let worlds = root.0.join(WORLDS_DIR);
    let entry =
        crate::shell::create_world_entry(&worlds, &source.name, 42081, GameMode::Survival.name())
            .unwrap();
    fs::copy(&source.save_path, &entry.save_path).unwrap();

    fn open(app: &mut App, worlds: &Path) {
        app.goto(ShellScreen::Worlds);
        app.worlds = list_worlds(worlds);
        assert_eq!(app.worlds.len(), 1);
        app.world_selected = 0;
        assert!(!app.shell_key(KeyCode::Enter));
        for _ in 0..8 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_title);
        assert_eq!(app.survival.mode, GameMode::Survival);
        assert_eq!(app.world.seed, 42081);
    }

    let mut app = App::build(AudioEngine::silent_for_test);
    open(&mut app, &worlds);
    let center = |(l, b, r, t): (f32, f32, f32, f32)| ((l + r) / 2., (b + t) / 2.);
    let interact = |app: &mut App, x: i32| {
        for _ in 0..20 {
            let dx = x as f32 + 0.5 - app.player.pos.x;
            if dx.abs() < 0.16 { break; }
            app.player
                .update(&app.world, Vec3::new(dx.signum(), 0., 0.), false, false, 0.05);
        }
        assert!((app.player.pos.x - (x as f32 + 0.5)).abs() < 0.18);
        assert!((app.player.pos.y - 151.).abs() < 0.02);
        assert!(!app.player.flying);
        let at = IVec3::new(x, 151, 4);
        let aim = Vec3::new(x as f32 + 0.5, 151.45, 4.5) - app.player.eye();
        app.player.yaw = (-aim.x).atan2(-aim.z);
        app.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
        app.use_right(true);
        assert!(app.ui_open);
        at
    };
    let level = app.survival.experience.level;
    for (x, kind) in [(3, FurnaceKind::Furnace), (6, FurnaceKind::Smoker)] {
        let at = interact(&mut app, x);
        assert_eq!(app.furnace_open, Some(at));
        app.mouse_ndc = center(app.furnace_layout_for(kind).0.output);
        app.drop_key();
        assert_eq!(app.furnaces[&at].output.unwrap().count, 3);
        assert_eq!(app.furnaces[&at].xp_pending, 0.);
        app.close_ui();
    }
    let brew = interact(&mut app, 9);
    assert_eq!(app.brewing_open, Some(brew));
    let layout = app.brewing_layout_for().0;
    app.mouse_ndc = center(layout.ingredient);
    app.keys.insert(KeyCode::ControlLeft);
    app.drop_key();
    app.keys.remove(&KeyCode::ControlLeft);
    assert!(app.brewing[&brew].ingredient.is_none());
    assert_eq!(app.brewing[&brew].fuel_charges, 17);
    assert_eq!(app.drops.last().unwrap().stack.item, ITEM_SUGAR);
    assert_eq!(app.drops.last().unwrap().stack.count, 4);
    app.close_ui();

    let anvil = interact(&mut app, 12);
    assert_eq!(app.anvil_open, Some(anvil));
    let layout = app.anvil_layout_for().0;
    app.mouse_ndc = center(layout.inventory[0]);
    app.ui_click(false);
    assert_eq!(app.cursor_stack.unwrap().item, ITEM_IRON_SWORD);
    app.mouse_ndc = center(layout.left);
    app.ui_click(false);
    assert!(app.anvil_key(KeyCode::KeyA, Some("Aço do Açude")));
    app.mouse_ndc = center(layout.output);
    app.keys.insert(KeyCode::ShiftLeft);
    app.ui_click(false);
    app.keys.remove(&KeyCode::ShiftLeft);
    assert!(app.cursor_stack.is_none());
    assert_eq!(app.survival.experience.level, level - 1);
    let renamed = |app: &App| {
        app.survival.inventory.slots.iter().flatten().any(|stack| {
            stack.item == ITEM_IRON_SWORD
                && stack.name.is_some_and(|n| n.as_str() == "Aço do Açude")
        })
    };
    assert!(renamed(&app));
    app.close_ui();

    let drops: Vec<_> = app.drops.iter().map(|drop| drop.stack).collect();
    assert_eq!(drops.len(), 3);
    assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(), 6);
    app.goto(ShellScreen::Paused);
    assert!(!app.activate(ButtonId::SaveAndTitle));
    assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
    open(&mut app, &worlds);
    assert!(renamed(&app));
    assert_eq!(app.survival.experience.level, level - 1);
    assert_eq!(
        app.drops.iter().map(|drop| drop.stack).collect::<Vec<_>>(),
        drops
    );
    assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(), 6);
    assert_eq!(app.brewing[&brew].fuel_charges, 17);
    assert_eq!(fs::read(&source.save_path).unwrap(), original);
    println!("STATION_ROOM_APP_OK stations=4 drops=3 furnace_xp=6 anvil_cost=1 reopened=1 source_unchanged=1");
    let table = interact(&mut app, 13);
    assert_eq!(app.enchant_open, Some(table));
    let layout = app.enchant_layout_for().0;
    let select = |app: &mut App, rect| {
        app.mouse_ndc = center(rect);
        app.ui_click(false);
    };
    let slot_of = |app: &App, id| app.survival.inventory.slots.iter()
        .position(|s| s.is_some_and(|stack| stack.item == id)).unwrap();
    for (id, destination) in [(ITEM_BOOK, layout.item), (ITEM_LAPIS, layout.lapis)] {
        let slot = slot_of(&app, id);
        select(&mut app, layout.inventory[slot]);
        select(&mut app, destination);
    }
    assert!(app.cursor_stack.is_none());
    let before = app.survival.experience.level;
    select(&mut app, layout.options[0]);
    let made = app.enchanting[&table].item.unwrap();
    assert_eq!(made.item, ITEM_ENCHANTED_BOOK);
    let sharpness = made.enchants.level(Enchantment::Sharpness);
    assert!((1..=2).contains(&sharpness));
    assert_eq!(made.enchants.iter().count(), 1);
    assert_eq!(app.survival.experience.level, before - 1);
    app.close_ui();

    let at = interact(&mut app, 12);
    assert_eq!(app.anvil_open, Some(at));
    let layout = app.anvil_layout_for().0;
    let old = app.survival.inventory.slots[slot_of(&app, ITEM_IRON_SWORD)].unwrap();
    for (id, destination) in [(ITEM_IRON_SWORD, layout.left), (ITEM_ENCHANTED_BOOK, layout.right)] {
        let slot = slot_of(&app, id);
        select(&mut app, layout.inventory[slot]);
        select(&mut app, destination);
    }
    let preview = app.anvils[&at].preview(&app.items).unwrap();
    assert_eq!(preview.output.enchants.level(Enchantment::Sharpness), sharpness);
    assert_eq!(preview.output.durability, old.durability);
    assert_eq!(preview.output.name, old.name);
    let xp = app.survival.experience.level;
    app.keys.insert(KeyCode::ShiftLeft);
    select(&mut app, layout.output);
    select(&mut app, layout.output); // não pode cobrar ou gerar outro
    app.keys.remove(&KeyCode::ShiftLeft);
    assert!(app.cursor_stack.is_none());
    assert_eq!(app.survival.experience.level, xp - preview.level_cost);
    app.close_ui();

    app.goto(ShellScreen::Paused);
    assert!(!app.activate(ButtonId::SaveAndTitle));
    assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_title);
    open(&mut app, &worlds);
    assert_eq!(app.survival.experience.level, xp - preview.level_cost);
    assert_eq!(app.survival.inventory.count_item(ITEM_LAPIS), 2);
    assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOOK), 0);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_SWORD), 1);
    assert!(app.survival.inventory.slots.contains(&Some(preview.output)));
    assert_eq!(app.drops.iter().map(|drop| drop.stack).collect::<Vec<_>>(), drops);
    assert_eq!(fs::read(&source.save_path).unwrap(), original);
    println!("STATION_BOOK_APP_OK stations=5 book_made=1 book_used=1 sword=1 lapis=2 reopened=2 source_unchanged=1");
}
