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
