use jogo_voxel::{
    enchant::Enchantment,
    item::{ItemRegistry, ItemStack, ITEM_IRON_PICKAXE, ITEM_IRON_SWORD},
    survival::{damage_held_on_melee_hit, damage_held_tool, unbreaking_spares, GameMode, SurvivalState},
};

#[test]
fn picareta_gasta_dois_ao_bater_e_um_ao_minerar() {
    let registry = ItemRegistry::new();
    let mut state = SurvivalState::new();
    let mut pick = ItemStack::new(&registry, ITEM_IRON_PICKAXE, 1);
    pick.durability = Some(2);
    state.inventory.slots[0] = Some(pick);
    assert!(!damage_held_tool(&mut state, &registry));
    assert_eq!(state.inventory.slots[0].unwrap().durability, Some(1));
    state.inventory.slots[0] = Some(pick);
    assert!(damage_held_on_melee_hit(&mut state, &registry));
    assert!(state.inventory.slots[0].is_none());
    assert!(!damage_held_on_melee_hit(&mut state, &registry));
}

#[test]
fn espada_e_criativo_preservam_comportamento() {
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    let mut sword = ItemStack::new(&r, ITEM_IRON_SWORD, 1);
    sword.durability = Some(2);
    s.inventory.slots[0] = Some(sword);
    assert!(!damage_held_on_melee_hit(&mut s, &r));
    assert_eq!(s.inventory.slots[0].unwrap().durability, Some(1));
    let p = ItemStack::new(&r, ITEM_IRON_PICKAXE, 1);
    s.inventory.slots[0] = Some(p);
    s.mode = GameMode::Creative;
    let old_counter = s.use_counter;
    assert!(!damage_held_on_melee_hit(&mut s, &r));
    assert_eq!(s.inventory.slots[0], Some(p));
    assert_eq!(s.use_counter, old_counter);
}

#[test]
fn inquebravel_rola_uma_vez_por_ponto_do_golpe() {
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    let mut p = ItemStack::new(&r, ITEM_IRON_PICKAXE, 1);
    p.durability = Some(12);
    p.enchants.set(Enchantment::Unbreaking, 3);
    let mut kinds = 0u8;
    for counter in 0..256 {
        s.use_counter = counter;
        s.inventory.slots[0] = Some(p);
        let wear = [counter, counter + 1].into_iter().filter(|&c| !unbreaking_spares(3, c)).count() as u16;
        kinds |= 1 << wear;
        assert!(!damage_held_on_melee_hit(&mut s, &r));
        assert_eq!(s.inventory.slots[0].unwrap().durability, Some(12 - wear));
        assert_eq!(s.use_counter, counter + 2);
    }
    assert_eq!(kinds, 0b111);
}
