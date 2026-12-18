use jogo_voxel::crafting::{self, CraftingGrid, book::{place_once, PlaceError}};
use jogo_voxel::item::*;

#[test]
fn arranque_2x2_usa_madeiras_validas_sem_duplicar() {
    let registry=ItemRegistry::new();
    let recipes=crafting::recipes();
    let bench=recipes.iter().find(|r| r.output==ITEM_CRAFTING_TABLE).unwrap();
    let mut inv=Inventory::new();
    inv.add(ItemStack::new(&registry,ITEM_PLANKS,2),&registry);
    inv.add(ItemStack::new(&registry,ITEM_SPRUCE_PLANKS,2),&registry);
    let mut grid=CraftingGrid::new(2,2);
    assert_eq!(place_once(bench,&mut grid,&mut inv,&registry),Ok(()));
    assert_eq!(inv.count_item(ITEM_PLANKS)+inv.count_item(ITEM_SPRUCE_PLANKS),0);
    assert_eq!(grid.preview(&recipes,&registry).unwrap().item,ITEM_CRAFTING_TABLE);
    assert_eq!(place_once(bench,&mut grid,&mut inv,&registry),Err(PlaceError::GridOccupied));
    assert_eq!(grid.craft_once(&recipes,&registry).unwrap().count,1);
    assert!(grid.cells.iter().all(Option::is_none));
}

#[test]
fn porta_2x2_e_material_insuficiente_nao_movem_pilhas() {
    let registry=ItemRegistry::new();
    let recipes=crafting::recipes();
    let door=recipes.iter().find(|r| r.output==ITEM_WOODEN_DOOR).unwrap();
    let mut inv=Inventory::new();
    inv.add(ItemStack::new(&registry,ITEM_PLANKS,5),&registry);
    let original=inv.slots;
    let mut personal=CraftingGrid::new(2,2);
    assert_eq!(place_once(door,&mut personal,&mut inv,&registry),Err(PlaceError::NotInGrid));
    let mut bench=CraftingGrid::new(3,3);
    assert_eq!(place_once(door,&mut bench,&mut inv,&registry),Err(PlaceError::MissingMaterials));
    assert_eq!(inv.slots,original);
    assert!(personal.cells.iter().all(Option::is_none) && bench.cells.iter().all(Option::is_none));
}

#[test]
fn receitas_do_livro_materializam_a_mesma_saida_da_grade_manual() {
    let registry = ItemRegistry::new();
    let recipes = crafting::recipes();
    for recipe in &recipes {
        let mut inventory = Inventory::new();
        for id in recipe.ingredients.iter().copied().chain(recipe.pattern.iter().copied().flatten()) {
            assert!(inventory.add(ItemStack::new(&registry, id, 1), &registry).is_none());
        }
        let mut grid = CraftingGrid::new(3,3);
        place_once(recipe, &mut grid, &mut inventory, &registry)
            .unwrap_or_else(|err| panic!("{}: {err:?}", recipe.name));
        let output = grid.preview(&recipes, &registry)
            .unwrap_or_else(|| panic!("{} não casa com o crafting", recipe.name));
        assert_eq!((output.item, output.count), (recipe.output, recipe.output_count),
            "catálogo divergiu do crafting na receita {}", recipe.name);
        assert_eq!(inventory.slots.iter().flatten().count(), 0);
    }
}

#[test]
fn troca_da_receita_recolhe_a_grade_ou_preserva_tudo() {
    use jogo_voxel::crafting::book::replace_once;
    let registry = ItemRegistry::new();
    let recipes = crafting::recipes();
    let bench = recipes.iter().find(|r| r.output == ITEM_CRAFTING_TABLE).unwrap();
    let mut inventory = Inventory::new();
    let mut grid = CraftingGrid::new(2,2);
    grid.cells[0] = Some(ItemStack::new(&registry, ITEM_PLANKS, 2));
    grid.cells[1] = Some(ItemStack::new(&registry, ITEM_DIAMOND, 1));
    inventory.add(ItemStack::new(&registry, ITEM_PLANKS, 1), &registry);
    let slots = inventory.slots;
    let old = grid.clone();
    assert_eq!(replace_once(bench,&mut grid,&mut inventory,&registry), Err(PlaceError::MissingMaterials));
    assert_eq!(grid, old);
    assert_eq!(inventory.slots, slots);
    inventory.add(ItemStack::new(&registry, ITEM_SPRUCE_PLANKS, 1), &registry);
    assert_eq!(replace_once(bench,&mut grid,&mut inventory,&registry), Ok(()));
    assert_eq!(grid.preview(&recipes,&registry).unwrap().item, ITEM_CRAFTING_TABLE);
    assert_eq!(inventory.count_item(ITEM_DIAMOND),1);
    assert_eq!(inventory.count_item(ITEM_PLANKS)+inventory.count_item(ITEM_SPRUCE_PLANKS),0);
    let mut filled = Inventory::new();
    filled.slots.fill(Some(ItemStack::new(&registry, ITEM_COBBLESTONE, 64)));
    let old = grid.clone();
    let slots = filled.slots;
    assert_eq!(replace_once(bench,&mut grid,&mut filled,&registry), Err(PlaceError::InventoryFull));
    assert_eq!(grid, old);
    assert_eq!(filled.slots, slots);
}
