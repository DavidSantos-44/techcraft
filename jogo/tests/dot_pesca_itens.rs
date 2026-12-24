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

#[test]
fn inquebravel_da_vara_so_poupa_desgaste_na_captura() {
    use jogo_voxel::{
        enchant::{anvil_preview, Enchantment},
        fishing::{award_catch, Catch},
        item::ITEM_ENCHANTED_BOOK,
        survival::{unbreaking_spares, GameMode, SurvivalState},
    };
    let items = ItemRegistry::new();
    let mut worn = ItemStack::new(&items, ITEM_FISHING_ROD, 1);
    worn.durability = Some(1);
    let mut book = ItemStack::new(&items, ITEM_ENCHANTED_BOOK, 1);
    book.enchants.set(Enchantment::Unbreaking, 1);
    let rod = anvil_preview(worn, Some(book), "", &items).unwrap().output;
    let mut spared = 0;
    let mut worn_out = 0;
    for counter in 0..256 {
        let mut s = SurvivalState::new();
        s.use_counter = counter;
        s.inventory.slots[0] = Some(rod);
        assert!(award_catch(Catch::Fish, &mut s, &items).is_none());
        if unbreaking_spares(1, counter) {
            assert_eq!(s.inventory.slots[0], Some(rod));
            spared += 1;
        } else {
            // Quebrar a vara não cancela a recompensa. A pilha pode
            // ocupar o primeiro slot vazio, inclusive o da vara.
            assert_eq!(s.inventory.count_item(ITEM_FISHING_ROD), 0);
            worn_out += 1;
        }
        assert_eq!(s.use_counter, counter + 1);
        assert_eq!(s.inventory.count_item(ITEM_COD), 1);
        assert_eq!(s.experience.total, 1);
    }
    assert!(spared > 0 && worn_out > 0);
    assert_eq!(spared + worn_out, 256);

    let mut creative = SurvivalState::new();
    creative.mode = GameMode::Creative;
    creative.use_counter = 7;
    creative.inventory.slots[0] = Some(rod);
    assert!(award_catch(Catch::Fish, &mut creative, &items).is_none());
    assert_eq!(creative.inventory.slots[0], Some(rod));
    assert_eq!(creative.inventory.count_item(ITEM_COD), 1);
    assert_eq!(creative.experience.total, 0);
    assert_eq!(creative.use_counter, 7);
    println!("FISH_ROD_UNBREAKING_OK cases=256 spared={spared} broken={worn_out} reward=256");
}
