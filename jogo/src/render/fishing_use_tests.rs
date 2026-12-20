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
