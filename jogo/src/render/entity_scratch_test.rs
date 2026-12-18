use super::*;

fn scene() -> App {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.screen = ShellScreen::Playing;
    app.player = Player::new(Vec3::new(8.5, 80.0, 8.5));
    app.world = World::new_dimension(61, Dimension::Infernal);
    app
}

#[test]
fn scratch_entidades_mesmos_bytes_em_300_quadros_e_sem_crescer_apos_aquecer() {
    let mut app = scene();
    app.world = World::new(61);
    let stack = ItemStack::new(&app.items, crate::item::ITEM_DIAMOND, 1);
    for n in 0..48 {
        let offset = Vec3::new(n as f32 / 12.0, 0.5, -2.0);
        app.drops
            .push(DroppedItem::new(stack, app.player.pos + offset, Vec3::ZERO));
    }
    for n in 0..24 {
        let offset = Vec3::new(-2.5, 0.5, n as f32 / 8.0);
        app.orbs.push(XpOrb::new(7, app.player.pos + offset));
    }
    for n in 0..16 {
        let offset = Vec3::new(-3.5, 0.0, n as f32 / 2.0);
        let mut mob = Mob::new(
            if n % 2 == 0 {
                MobKind::Cow
            } else {
                MobKind::Sheep
            },
            app.player.pos + offset,
            100 + n,
        );
        // Full gait uses the fixed simulation phase, not the ambient idle clock.
        mob.vel.x = 16.0;
        app.mobs.push(mob);
    }
    let (mut fresh_growth, mut scratch_growth, mut peak) = (0, 0, 0);
    for n in 0..300 {
        let time = n as f32 / 60.0;
        for (i, mob) in app.mobs.iter_mut().enumerate() {
            mob.walk_phase = time * 2.0 + i as f32;
        }
        let fresh = app.entity_vertices(time, Vec::new());
        let capacity_before = app.entity_scratch.capacity();
        let frame = app.take_entity_frame(time);
        fresh_growth += usize::from(fresh.capacity() > 0);
        scratch_growth += usize::from(frame.capacity() > capacity_before);
        peak = peak.max(frame.len());
        let a: &[u8] = bytemuck::cast_slice(&fresh);
        let b: &[u8] = bytemuck::cast_slice(&frame);
        assert!(
            a == b,
            "quadro {n} mudou geometria: {} vs {} bytes",
            a.len(),
            b.len()
        );
        app.recycle_entity_frame(frame);
        assert!(app.entity_scratch.is_empty());
    }
    assert!(peak >= 48 * 36 + 24 * 36);
    assert_eq!((fresh_growth, scratch_growth), (300, 1));
    println!("300 quadros, pico {peak} vertices, crescimento de capacidade em {fresh_growth} quadros com vetor novo e {scratch_growth} com reuso; {} bytes retidos no teste.", app.entity_scratch.capacity() * std::mem::size_of::<GpuVertex>());
}

#[test]
fn scratch_entidades_limpa_quadro_vazio_e_descarta_pico_ao_voltar_ao_menu() {
    let mut app = scene();
    let stack = ItemStack::new(&app.items, crate::item::ITEM_DIAMOND, 1);
    app.drops
        .push(DroppedItem::new(stack, app.player.pos, Vec3::ZERO));
    let populated = app.take_entity_frame(0.0);
    assert!(!populated.is_empty());
    app.recycle_entity_frame(populated);
    app.drops.clear();
    let empty = app.take_entity_frame(1.0);
    assert!(empty.is_empty());
    app.recycle_entity_frame(empty);

    app.entity_scratch.reserve(ENTITY_CAPACITY + 1);
    let quiet = app.take_entity_frame(2.0);
    assert!(quiet.capacity() > ENTITY_CAPACITY);
    app.recycle_entity_frame(quiet);
    assert_eq!(app.entity_scratch.capacity(), 0);

    app.entity_scratch.reserve(ENTITY_CAPACITY + 1);
    app.drops
        .push(DroppedItem::new(stack, app.player.pos, Vec3::ZERO));
    app.screen = ShellScreen::Title;
    let menu = app.take_entity_frame(3.0);
    assert!(menu.is_empty());
    app.recycle_entity_frame(menu);
    assert_eq!(app.entity_scratch.capacity(), 0);
}
