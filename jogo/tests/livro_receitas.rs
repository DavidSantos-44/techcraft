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
