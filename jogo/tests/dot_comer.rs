use jogo_voxel::{
    alchemy::EffectKind,
    eating::{EatingCompletion, EatingUse, EAT_TICKS},
    item::{
        ItemId, ItemName, ItemRegistry, ItemStack, ITEM_BAKED_POTATO, ITEM_BOWL, ITEM_CHORUS_FRUIT,
        ITEM_GOLDEN_APPLE, ITEM_MILK_BUCKET, ITEM_MUSHROOM_STEW, ITEM_STONE,
    },
    survival::{GameMode, SurvivalState, MAX_HUNGER},
};

fn player(reg: &ItemRegistry, item: ItemId, count: u8) -> SurvivalState {
    let mut state = SurvivalState::new();
    state.hunger = 8.0;
    state.saturation = 0.0;
    state.inventory.slots[0] = Some(ItemStack::new(reg, item, count));
    state
}

fn advance(e: &mut EatingUse, n: u32, p: &mut SurvivalState, r: &ItemRegistry) -> Vec<EatingCompletion> {
    (0..n).filter_map(|_| e.advance(0.05, true, p, r)).collect()
}

#[test]
fn trinta_e_dois_ticks_sem_gasto_antes_e_um_efeito_so() {
    let r = ItemRegistry::new();
    let mut p = player(&r, ITEM_BAKED_POTATO, 3);
    let mut e = EatingUse::default();
    assert_eq!(EAT_TICKS, 32);
    assert!(e.begin(&p, &r));
    let before = p.inventory.clone();
    assert!(advance(&mut e, 21, &mut p, &r).is_empty());
    assert!(!e.begin(&p, &r), "cliques repetidos não reiniciam");
    assert!(advance(&mut e, 10, &mut p, &r).is_empty());
    assert!(e.is_active() && e.progress() > 0.95 && e.progress() < 1.0);
    assert_eq!(p.inventory, before);
    assert_eq!(p.hunger, 8.0);
    assert_eq!(advance(&mut e, 1, &mut p, &r), vec![EatingCompletion { item: ITEM_BAKED_POTATO, consumed: true }]);
    assert!(!e.is_active());
    assert_eq!(e.progress(), 0.0);
    assert_eq!(p.inventory.count_item(ITEM_BAKED_POTATO), 2);
    assert_eq!(p.hunger, 13.0);
    assert_eq!(p.saturation, 6.0);
    assert!(advance(&mut e, 100, &mut p, &r).is_empty());
    assert_eq!(p.inventory.count_item(ITEM_BAKED_POTATO), 2);
}

#[test]
fn cadencia_independe_da_frequencia_da_tela() {
    let r = ItemRegistry::new();
    for fps in [20u32, 30, 60, 120, 180, 240] {
        let mut e = EatingUse::default();
        let mut p = player(&r, ITEM_BAKED_POTATO, 2);
        assert!(e.begin(&p, &r));
        let expected = fps * 8 / 5;
        for frame in 1..=expected {
            let event = e.advance(1.0 / fps as f32, true, &mut p, &r);
            assert_eq!(event.is_some(), frame == expected, "{fps} fps passo {frame}");
        }
        assert_eq!(p.inventory.count_item(ITEM_BAKED_POTATO), 1);
    }
}

#[test]
fn soltura_foco_gui_troca_renomear_modo_e_morte_cancelam_no_ultimo_tick() {
    let r = ItemRegistry::new();
    for reason in 0..7 {
        let mut p = player(&r, ITEM_BAKED_POTATO, 2);
        let mut e = EatingUse::default();
        assert!(e.begin(&p, &r));
        assert!(advance(&mut e, 31, &mut p, &r).is_empty());
        let mut allowed = true;
        match reason {
            0 => allowed = false, // soltar, desfocar ou abrir GUI
            1 => p.inventory.set_selected(1),
            2 => p.inventory.slots[0].as_mut().unwrap().name = ItemName::new("batata renomeada"),
            3 => p.mode = GameMode::Creative,
            4 => p.health = 0.0,
            5 => e.cancel(), // reset explícito de mundo
            6 => p.hunger = MAX_HUNGER,
            _ => unreachable!(),
        }
        let snapshot = p.inventory.clone();
        assert!(e.advance(0.05, allowed, &mut p, &r).is_none());
        assert_eq!(p.inventory, snapshot);
        assert!(!e.is_active());
        if reason == 0 || reason == 5 {
            assert!(e.begin(&p, &r));
            assert!(advance(&mut e, 31, &mut p, &r).is_empty());
            assert_eq!(p.inventory, snapshot);
        }
    }
}

#[test]
fn ensopado_volta_tigela_no_slot_cheio_so_na_conclusao() {
    let r = ItemRegistry::new();
    let mut p = player(&r, ITEM_MUSHROOM_STEW, 1);
    let mut e = EatingUse::default();
    for slot in &mut p.inventory.slots[1..] {
        *slot = Some(ItemStack::new(&r, ITEM_STONE, 64));
    }
    let before = p.inventory.clone();
    assert!(e.begin(&p, &r));
    assert!(advance(&mut e, 31, &mut p, &r).is_empty());
    assert_eq!(p.inventory, before);
    assert_eq!(advance(&mut e, 1, &mut p, &r), vec![EatingCompletion { item: ITEM_MUSHROOM_STEW, consumed: true }]);
    assert_eq!(p.inventory.slots[0].unwrap().item, ITEM_BOWL);
    assert_eq!(p.inventory.slots[1..], before.slots[1..]);
    assert_eq!(p.hunger, 14.0);
    assert!((p.saturation - 7.2).abs() < 1e-6);
    assert!(advance(&mut e, 64, &mut p, &r).is_empty());
    assert_eq!(p.inventory.count_item(ITEM_BOWL), 1);
}

#[test]
fn excecoes_coro_e_maca_dourada_alimentam_cheios_e_so_no_final() {
    let r = ItemRegistry::new();
    for item in [ITEM_GOLDEN_APPLE, ITEM_CHORUS_FRUIT] {
        let mut p = player(&r, item, 2);
        let mut e = EatingUse::default();
        p.hunger = MAX_HUNGER;
        assert!(e.begin(&p, &r));
        assert!(advance(&mut e, 31, &mut p, &r).is_empty());
        assert_eq!(p.inventory.count_item(item), 2);
        assert!(!p.effects.has(EffectKind::Regeneration));
        assert_eq!(advance(&mut e, 1, &mut p, &r), vec![EatingCompletion { item, consumed: true }]);
        assert_eq!(p.inventory.count_item(item), 1);
        assert_eq!(p.effects.has(EffectKind::Regeneration), item == ITEM_GOLDEN_APPLE);
    }
    let mut p = player(&r, ITEM_CHORUS_FRUIT, 1);
    p.mode = GameMode::Creative;
    p.hunger = MAX_HUNGER;
    let mut e = EatingUse::default();
    assert!(e.begin(&p, &r));
    assert_eq!(advance(&mut e, 32, &mut p, &r), vec![EatingCompletion { item: ITEM_CHORUS_FRUIT, consumed: false }]);
    assert_eq!(p.inventory.count_item(ITEM_CHORUS_FRUIT), 1);
    assert_eq!(p.saturation, 0.0);
}

#[test]
fn leite_nao_entra_e_frame_longo_nao_completa_sozinho() {
    let r = ItemRegistry::new();
    let mut p = player(&r, ITEM_MILK_BUCKET, 1);
    let mut e = EatingUse::default();
    assert!(!e.begin(&p, &r));
    let mut p = player(&r, ITEM_BAKED_POTATO, 1);
    p.hunger = MAX_HUNGER;
    assert!(!e.begin(&p, &r));
    p.hunger = 8.0;
    assert!(e.begin(&p, &r));
    assert!(e.advance(f32::NAN, true, &mut p, &r).is_none());
    assert_eq!(e.progress(), 0.0);
    assert!(e.advance(20.0, true, &mut p, &r).is_none());
    assert!(e.progress() > 0.0 && e.progress() < 0.1);
    assert_eq!(p.inventory.count_item(ITEM_BAKED_POTATO), 1);
}
