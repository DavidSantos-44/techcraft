use jogo_voxel::{
    crafting::{recipes, CraftingGrid},
    furnace::own_smelt_recipe,
    icones::icone_plano_do_nome,
    item::{
        ItemRegistry, ItemStack, ITEM_COD, ITEM_COOKED_COD, ITEM_FISHING_ROD, ITEM_STICK,
        ITEM_STRING,
    },
};
#[test]
fn vara_consume_tres_gravetos_e_duas_linhas_em_ambos_os_lados() {
    let r = ItemRegistry::new();
    let recipes = recipes();
    for mirrored in [false, true] {
        let mut grid = CraftingGrid::new(3, 3);
        for (x, y, id) in [
            (2, 0, ITEM_STICK),
            (1, 1, ITEM_STICK),
            (0, 2, ITEM_STICK),
            (2, 1, ITEM_STRING),
            (2, 2, ITEM_STRING),
        ] {
            let x = if mirrored { 2 - x } else { x };
            grid.cells[y * 3 + x] = Some(ItemStack::new(&r, id, 1));
        }
        let rod = grid.craft_once(&recipes, &r).unwrap();
        assert_eq!(rod.item, ITEM_FISHING_ROD);
        assert_eq!(rod.count, 1);
        assert_eq!(rod.durability, Some(64));
        assert!(grid.cells.iter().all(Option::is_none));
        assert!(!rod.can_merge(&rod, &r));
    }
}
#[test]
fn pesca_tem_itens_unicos_e_sprites_originais() {
    let r = ItemRegistry::new();
    let ids = r.ids().collect::<Vec<_>>();
    let sprites = [ITEM_FISHING_ROD, ITEM_COD, ITEM_COOKED_COD].map(|id| {
        assert_eq!(ids.iter().filter(|&&other| other == id).count(), 1);
        let p = icone_plano_do_nome(r.get(id).unwrap().name)
            .unwrap()
            .pixels();
        let opaque = p.iter().filter(|x| x[3] > 0).count();
        assert!((20..180).contains(&opaque));
        p
    });
    assert_ne!(sprites[1], sprites[2]);
    assert_eq!(own_smelt_recipe(ITEM_COD).unwrap().output, ITEM_COOKED_COD);
    assert!(
        r.get(ITEM_COOKED_COD).unwrap().food.unwrap().hunger
            > r.get(ITEM_COD).unwrap().food.unwrap().hunger
    );
}

#[test]
fn captura_gasta_uma_durabilidade_e_entrega_item_ou_drop() {
    use jogo_voxel::{
        fishing::{award_catch, Catch},
        item::{ITEM_ENCHANTED_BOOK, ITEM_STONE},
        survival::SurvivalState,
    };
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    s.inventory.slots[0] = Some(ItemStack::new(&r, ITEM_FISHING_ROD, 1));
    assert!(award_catch(Catch::Fish, &mut s, &r).is_none());
    assert_eq!(s.inventory.slots[0].unwrap().durability, Some(63));
    assert!(s
        .inventory
        .slots
        .iter()
        .flatten()
        .any(|i| i.item == ITEM_COD && i.count == 1));
    assert_eq!(s.experience.total, 1);
    for slot in &mut s.inventory.slots[1..] {
        *slot = Some(ItemStack::new(&r, ITEM_STONE, 64));
    }
    let overflow = award_catch(Catch::Treasure, &mut s, &r).unwrap();
    assert_eq!((overflow.item, overflow.count), (ITEM_ENCHANTED_BOOK, 1));
    assert!(!overflow.enchants.is_empty());
    assert_eq!(s.inventory.slots[0].unwrap().durability, Some(62));
    s.inventory.selected = 1;
    assert!(award_catch(Catch::Fish, &mut s, &r).is_none());
    assert_eq!(s.experience.total, 2);
}
