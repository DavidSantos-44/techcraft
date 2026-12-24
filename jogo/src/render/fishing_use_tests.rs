use super::*;
use crate::{
    fishing::Phase,
    item::{ItemStack, ITEM_FISHING_ROD, ITEM_STONE},
    math::Vec3,
    survival::GameMode,
};

fn shore() -> App {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.screen = ShellScreen::Playing;
    app.world = World::new(17);
    app.player = Player::new(Vec3::new(8.5, 211.0, 8.5));
    app.survival.mode = GameMode::Survival;
    app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_FISHING_ROD, 1));
    app.survival.inventory.slots[1] = Some(ItemStack::new(&app.items, ITEM_STONE, 1));
    app
}

#[test]
fn pesca_gesto_so_no_clique_consumido_e_termina_apos_recolha_vazia() {
    let mut app = shore();
    let inventory = app.survival.inventory.clone();
    let still = app.fishing_held_pose();
    app.use_right(false);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    assert_eq!(app.fishing_use_elapsed, None);
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Cast);
    assert_eq!(app.fishing_use_elapsed, Some(0.0));
    assert!(!app.viewmodel.is_swinging());
    app.tick_fishing(0.025);
    assert_ne!(app.fishing_held_pose(), still);
    assert_eq!(app.fishing.phase(), Phase::Cast);

    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    assert_eq!(app.fishing_use_elapsed, Some(0.0));
    app.tick_fishing(0.04);
    assert_ne!(app.fishing_held_pose(), still);
    for _ in 0..20 {
        app.tick_fishing(0.02);
    }
    assert_eq!(app.fishing_use_elapsed, None);
    assert_eq!(app.fishing_held_pose(), still);
    assert_eq!(app.survival.inventory.slots, inventory.slots);
    assert!(app.drops.is_empty());
}

#[test]
fn pesca_invalida_nao_anima_e_troca_do_slot_nao_leva_gesto_para_outro_item() {
    let mut app = shore();
    let eye = app.player.eye();
    app.use_fishing_rod(eye, Vec3::ZERO);
    assert_eq!(app.fishing_use_elapsed, None);

    app.use_right(true);
    app.tick_fishing(0.025);
    app.survival.inventory.selected = 1;
    assert_eq!(app.fishing_held_pose(), app.viewmodel.transform());
    app.tick_fishing(0.0);
    assert_eq!(app.fishing_use_elapsed, None);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    app.survival.inventory.selected = 0;
    app.use_right(true);
    assert_eq!(app.fishing_use_elapsed, Some(0.0));

    // When the epoch becomes invalid, reeling cancels rather than replaying the gesture.
    app.fishing_use_elapsed = None;
    app.stream_epoch = app.stream_epoch.wrapping_add(1);
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    assert_eq!(app.fishing_use_elapsed, None);
}

#[test]
fn ponta_da_linha_e_da_vara_coincidem_com_fov_e_pitch_diferentes() {
    let mut app = shore();
    let eye = app.player.eye();
    let sprite = crate::viewmodel::sprite_atlas()
        .itens
        .get(&ITEM_FISHING_ROD)
        .unwrap();
    let local = sprite.ponto_ponta_vara.unwrap();
    let pose = crate::viewmodel::pose(sprite.categoria);
    let mut last = None;
    for fov in [55.0f32, 70.0, 100.0] {
        app.settings.fov_deg = fov;
        for pitch in [-0.65, 0.0, 0.4] {
            app.player.pitch = pitch;
            app.player.yaw = 1.2;
            let forward = app.player.look_dir();
            let right = forward.cross(Vec3::new(0., 1., 0.)).normalized();
            let up = right.cross(forward);
            for elapsed in [0.0, 0.075, 0.20] {
                app.fishing_use_elapsed = Some(elapsed);
                let (offset, rot) = app.fishing_held_pose();
                let p = Vec3::new(
                    pose.pos[0] + offset[0],
                    pose.pos[1] + offset[1],
                    pose.pos[2] + offset[2],
                ) + crate::mob_model::rotate(
                    local,
                    rot[0] + pose.rot[0],
                    rot[1] + pose.rot[1],
                    rot[2] + pose.rot[2],
                );
                let line = app.fishing_line_world_tip(eye, forward, right).unwrap() - eye;
                let vm = perspective(VIEWMODEL_FOV_DEG.to_radians(), 16. / 9., 0.05, 10.);
                let world = perspective(fov.to_radians(), 16. / 9., 0.1, 100.);
                let px = line.dot(right) * world[0][0] / line.dot(forward);
                let py = line.dot(up) * world[1][1] / line.dot(forward);
                assert!((px - p.x * vm[0][0] / -p.z).abs() < 0.00008);
                assert!((py - p.y * vm[1][1] / -p.z).abs() < 0.00008);
                if let Some(last) = last {
                    assert_ne!(line, last);
                }
                last = Some(line);
            }
        }
    }
}

#[test]
fn pesca_dois_cliques_entrega_salmao_sem_premiar_recolha_precoce() {
    use crate::{block::WATER, fishing::MAX_WAIT, item::ITEM_SALMON, math::IVec3};
    let mut app = shore();
    app.player.pos = Vec3::new(3.5, 211.5, 8.5);
    app.player.yaw = -std::f32::consts::FRAC_PI_2;
    app.player.pitch = (-0.36_f32).atan();
    app.fishing = crate::fishing::Fishing::new(2);
    for z in 3..14 {
        for x in 6..15 {
            for y in [209, 210] {
                app.world.set_block_quiet(IVec3::new(x, y, z), WATER);
            }
        }
    }
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Cast);
    assert!((0..MAX_WAIT + 40).any(|_| {
        app.tick_fishing(0.05);
        app.fishing.phase() == Phase::Biting
    }));
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    assert_eq!(app.survival.inventory.count_item(ITEM_SALMON), 1);
    assert_eq!(app.survival.experience.total, 1);
    assert_eq!(app.held_stack().unwrap().durability, Some(63));
    assert!(app.drops.is_empty());
    app.use_right(true);
    app.use_right(true);
    assert_eq!(app.survival.inventory.count_item(ITEM_SALMON), 1);
    assert_eq!(app.held_stack().unwrap().durability, Some(63));
    println!("SALMON_APP_CLICK_OK seed=2 fish=1 xp=1");
}

#[test]
fn tesouro_pescado_cai_salva_reabre_e_e_consumido_na_bigorna() {
    use crate::{
        block::{ANVIL, STONE, WATER},
        drops::update_drops,
        enchant::Enchantment,
        fishing::{Fishing, MAX_WAIT},
        item::{ITEM_ENCHANTED_BOOK, ITEM_IRON_PICKAXE},
        math::IVec3,
        shell::{create_world_entry, list_worlds, pause_buttons, ButtonId},
    };

    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("tc-pesca-tesouro-{}-{now}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let root = Scratch(root);
    let base = root.0.join("mundos");
    let entry = create_world_entry(&base, "QA Livro Pescado", 17, GameMode::Survival.name()).unwrap();
    let mut app = shore();
    app.current_world = Some(entry.clone());
    app.player.pos = Vec3::new(3.5, 211.5, 8.5);
    app.player.yaw = -std::f32::consts::FRAC_PI_2;
    app.player.pitch = (-0.36_f32).atan();
    app.spawn = app.player.pos;
    app.world_spawn = app.player.pos;
    app.fishing = Fishing::new(10);

    for z in 3..14 {
        for x in 6..15 {
            for y in [209, 210] {
                app.world.set_block_quiet(IVec3::new(x, y, z), WATER);
            }
        }
    }
    app.world.set_block_quiet(IVec3::new(3, 210, 8), STONE);
    let anvil = IVec3::new(3, 212, 6);
    app.world.set_block_quiet(anvil, ANVIL);

    let mut pick = ItemStack::new(&app.items, ITEM_IRON_PICKAXE, 1);
    pick.durability = Some(137);
    pick.name = crate::item::ItemName::new("Pico de teste");
    app.survival.inventory.slots[1..].fill(Some(ItemStack::new(&app.items, ITEM_STONE, 64)));
    app.survival.inventory.slots[2] = Some(pick);
    app.survival.experience.add(100);
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Cast);
    assert!((0..MAX_WAIT + 40).any(|_| {
        app.tick_fishing(0.05);
        app.fishing.phase() == Phase::Biting
    }));
    app.use_right(true);
    assert_eq!(app.fishing.phase(), Phase::Idle);
    assert_eq!(app.held_stack().unwrap().durability, Some(63));
    assert_eq!(app.survival.experience.total, 101);
    assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
    assert_eq!(app.drops.len(), 1);
    let book = app.drops[0].stack;
    assert_eq!((book.item, book.count), (ITEM_ENCHANTED_BOOK, 1));
    assert_eq!(book.enchants.level(Enchantment::Unbreaking), 1);

    let save_and_reopen = |app: &mut App| {
        app.goto(ShellScreen::Paused);
        app.menu_nav.selected = pause_buttons(16. / 9.).iter()
            .position(|button| button.id == ButtonId::SaveAndTitle).unwrap();
        assert!(!app.shell_key(KeyCode::Enter));
        assert_eq!(app.screen, ShellScreen::Title, "{}", app.error_message);
        assert!(entry.save_path.is_file());
        app.goto(ShellScreen::Worlds);
        app.worlds = list_worlds(&base);
        app.world_selected = app.worlds.iter()
            .position(|world| world.slug == entry.slug).unwrap();
        assert!(!app.shell_key(KeyCode::Enter));
        assert_eq!(app.screen, ShellScreen::Loading);
        for _ in 0..5 {
            app.shell_after_draw();
        }
        assert_eq!(app.screen, ShellScreen::Playing, "{}", app.error_message);
        assert_eq!(app.current_world.as_ref().unwrap().save_path, entry.save_path);
    };

    save_and_reopen(&mut app);
    assert_eq!(app.drops.len(), 1);
    assert_eq!(app.drops[0].stack, book);
    assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
    app.survival.inventory.slots[1] = None;
    for _ in 0..20 {
        update_drops(&mut app.drops, &app.world, app.player.pos, &mut app.survival.inventory, &app.items, 0.05);
    }
    assert!(app.drops.is_empty());
    assert_eq!(app.survival.inventory.slots[1], Some(book));

    let aim = Vec3::new(3.5, 212.35, 6.5) - app.player.eye();
    app.player.yaw = (-aim.x).atan2(-aim.z);
    app.player.pitch = aim.y.atan2(aim.x.hypot(aim.z));
    app.use_right(true);
    assert_eq!(app.anvil_open, Some(anvil));
    let (layout, _) = app.anvil_layout_for();
    let tap = |app: &mut App, rect: (f32, f32, f32, f32)| {
        app.mouse_ndc = ((rect.0 + rect.2) / 2., (rect.1 + rect.3) / 2.);
        app.ui_click(false);
    };
    for (index, slot) in [(2, layout.left), (1, layout.right)] {
        tap(&mut app, layout.inventory[index]);
        tap(&mut app, slot);
    }
    let cost = app.anvils[&anvil].preview(&app.items).unwrap().level_cost;
    let xp = app.survival.experience.level;
    tap(&mut app, layout.output);
    let enchanted = app.cursor_stack.unwrap();
    assert_eq!(enchanted.enchants.level(Enchantment::Unbreaking), 1);
    assert_eq!(enchanted.durability, pick.durability);
    assert_eq!(enchanted.name, pick.name);
    assert_eq!(app.survival.experience.level, xp - cost);
    assert!(app.anvils[&anvil].left.is_none() && app.anvils[&anvil].right.is_none());
    tap(&mut app, layout.inventory[2]);
    tap(&mut app, layout.output);
    assert!(app.cursor_stack.is_none() && app.close_ui_key(KeyCode::Escape));

    save_and_reopen(&mut app);
    assert_eq!(app.survival.inventory.slots[2], Some(enchanted));
    assert_eq!(app.survival.experience.level, xp - cost);
    assert_eq!(app.survival.inventory.count_item(ITEM_ENCHANTED_BOOK), 0);
    assert!(app.drops.is_empty());
    println!("FISH_TREASURE_APP_OK seed=10 drops=1 reopens=2 anvil_books=1");
}
