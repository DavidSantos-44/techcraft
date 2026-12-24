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

#[test]
fn painel_livro_mantem_hitboxes_nas_janelas_larga_e_estreita() {
    use jogo_voxel::hud::{inventory_hit_test, java_inventory_layout, UiHit,
        recipe_book::{recipe_book_layout, recipe_book_hit, BookHit}};
    let center = |r: (f32,f32,f32,f32)| ((r.0+r.2)/2., (r.1+r.3)/2.);
    for (width,height) in [(1280,720),(360,220)] {
        let inv=java_inventory_layout(width,height);
        let (closed,book)=recipe_book_layout(width,&inv,false);
        assert_eq!(closed,inv);
        assert_eq!(recipe_book_hit(&book,center(book.toggle),false),Some(BookHit::Toggle));
        let (open,book)=recipe_book_layout(width,&inv,true);
        assert!(book.panel.0 >= -1. && book.panel.2 <= 1.);
        for (i,rect) in book.recipes.iter().enumerate() {
            assert_eq!(recipe_book_hit(&book,center(*rect),true),Some(BookHit::Recipe(i)));
        }
        assert_eq!(recipe_book_hit(&book,center(book.next),true),Some(BookHit::Next));
        if !book.narrow {
            assert!(book.panel.2 < open.panel.0);
            assert_eq!(recipe_book_hit(&book,center(open.inventory[0]),true),None);
            assert_eq!(inventory_hit_test(&open,center(open.inventory[0])),Some(UiHit::Inventory(0)));
        } else {
            assert_eq!(open,inv);
            assert!(recipe_book_hit(&book,center(open.craft[0]),true).is_some());
        }
    }
}

#[test]
fn lote_respeita_maximo_por_pilha_e_nao_mistura_madeira_numa_celula() {
    use jogo_voxel::crafting::book::replace_max;
    let registry=ItemRegistry::new();
    let recipes=crafting::recipes();
    let recipe=recipes.iter().find(|r|r.output==ITEM_CRAFTING_TABLE).unwrap();
    let mut inventory=Inventory::new();
    let mut grid=CraftingGrid::new(2,2);
    inventory.add(ItemStack::new(&registry,ITEM_PLANKS,7),&registry);
    inventory.add(ItemStack::new(&registry,ITEM_SPRUCE_PLANKS,5),&registry);
    // Três por célula é impossível: só há duas pilhas de 3 de
    // carvalho e uma de pinheiro. Duas por célula é a solução.
    assert_eq!(replace_max(recipe,&mut grid,&mut inventory,&registry),Ok(2));
    assert!(grid.cells.iter().all(|s|s.is_some_and(|s|s.count==2)));
    assert_eq!(inventory.count_item(ITEM_PLANKS)+inventory.count_item(ITEM_SPRUCE_PLANKS),4);
    let before=grid.clone();
    let mut filled=Inventory::new();
    filled.slots.fill(Some(ItemStack::new(&registry,ITEM_STONE,64)));
    let old=filled.slots;
    assert_eq!(replace_max(recipe,&mut grid,&mut filled,&registry),Err(PlaceError::InventoryFull));
    assert_eq!(grid,before);
    assert_eq!(filled.slots,old);
}

#[test]
fn lote_limita_ingrediente_nao_empilhavel_mesmo_com_varias_copias() {
    use jogo_voxel::crafting::book::replace_max;
    let registry=ItemRegistry::new();
    let recipes=crafting::recipes();
    let recipe=recipes.iter().find(|r|r.output==ITEM_CAKE).unwrap();
    let mut inventory=Inventory::new();
    let mut grid=CraftingGrid::new(3,3);
    for _ in 0..2 {
        for id in recipe.pattern.iter().copied().flatten() {
            assert!(inventory.add(ItemStack::new(&registry,id,1),&registry).is_none());
        }
    }
    assert_eq!(registry.max_stack(ITEM_MILK_BUCKET),1);
    assert_eq!(replace_max(recipe,&mut grid,&mut inventory,&registry),Ok(1));
    assert_eq!(inventory.count_item(ITEM_MILK_BUCKET),3);
    assert_eq!(grid.preview(&recipes,&registry).unwrap().item,ITEM_CAKE);
}

#[test]
fn busca_do_livro_ignora_acento_e_nao_revela_receita_travada() {
    use jogo_voxel::crafting::book::BookSession;
    let r=ItemRegistry::new();
    let recipes=crafting::recipes();
    let grid=CraftingGrid::new(3,3);
    let inv=Inventory::new();
    let mut view=BookSession::default();
    view.only_craftable=false;
    view.edit_search(Some("pá de ferro"));
    view.refresh(&recipes,&inv,&grid,&r,None);
    let matches=view.available.iter().map(|&i|recipes[i].output).collect::<Vec<_>>();
    assert_eq!(matches,&[ITEM_IRON_SHOVEL]);
    let mut allowed=vec![true;recipes.len()];
    allowed[view.available[0]]=false;
    view.invalidate();
    view.refresh(&recipes,&inv,&grid,&r,Some(&allowed));
    assert!(view.available.is_empty());
    view.edit_search(Some("a".repeat(80).as_str()));
    assert_eq!(view.search.chars().count(),32);
}

#[test]
fn aba_seleciona_categoria_da_fonte_local_em_vez_de_palpite() {
    use jogo_voxel::crafting::book::BookSession;
    use jogo_voxel::hud::{java_inventory_layout,recipe_book::{recipe_book_layout,recipe_book_hit_tabs,BookHit}};
    use jogo_voxel::vanilla_data::{self,RecipeBookCategory};
    let dir=std::env::temp_dir().join(format!("techcraft-aba-livro-{}",std::process::id()));
    let r=dir.join("data/minecraft/recipe");
    std::fs::create_dir_all(&r).unwrap();
    std::fs::write(r.join("teste_a.json"),br#"{"category":"building","type":"minecraft:crafting_shapeless",
        "ingredients":["minecraft:oak_log"],"result":{"id":"minecraft:oak_planks","count":4}}"#).unwrap();
    std::fs::write(r.join("teste_b.json"),br#"{"category":"redstone","type":"minecraft:crafting_shapeless",
        "ingredients":["minecraft:oak_planks"],"result":{"id":"minecraft:stick","count":4}}"#).unwrap();
    let data=vanilla_data::load_from_path(&dir).unwrap();
    let r=ItemRegistry::new();
    let inv=Inventory::new();
    let grid=CraftingGrid::new(2,2);
    let mut view=BookSession::default();
    view.only_craftable=false;
    view.category=Some(RecipeBookCategory::Redstone);
    view.refresh_with_data(&data.recipes,&inv,&grid,&r,None,Some(&data));
    assert_eq!(view.available.len(),1);
    assert_eq!(data.recipes[view.available[0]].output,ITEM_STICK);
    for (w,h) in [(1280,720),(360,220)] {
        let (_,layout)=recipe_book_layout(w,&java_inventory_layout(w,h),true);
        for (i,&(l,b,r,t)) in layout.tabs.iter().enumerate() {
            assert!(l>=-1. && r<=layout.panel.0);
            assert_eq!(recipe_book_hit_tabs(&layout,((l+r)*0.5,(b+t)*0.5),true,true),Some(BookHit::Tab(i)));
            assert_eq!(recipe_book_hit_tabs(&layout,((l+r)*0.5,(b+t)*0.5),true,false),None);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn aviso_de_descoberta_aparece_no_canto_e_expira() {
    use jogo_voxel::hud::recipe_book::{push_recipe_notice,RECIPE_NOTICE_SECONDS};
    let mut vertices=Vec::new();
    push_recipe_notice(&mut vertices,16./9.,0.5,None);
    assert!(!vertices.is_empty());
    assert!(vertices.iter().all(|v| (0.6..=1.0001).contains(&v.position[0])
        && (0.85..=0.96).contains(&v.position[1])));
    vertices.clear();
    push_recipe_notice(&mut vertices,16./9.,RECIPE_NOTICE_SECONDS,None);
    push_recipe_notice(&mut vertices,16./9.,f32::NAN,None);
    assert!(vertices.is_empty());
}

#[test]
fn livro_aceita_vara_nova_sem_consumir_usada_nomeada_ou_encantada(){
    use jogo_voxel::crafting::book::{BookSession,replace_max};
    let reg=ItemRegistry::new();let recipes=crafting::recipes();
    let i=recipes.iter().position(|r|r.output==ITEM_CARROT_ON_A_STICK).unwrap();let recipe=&recipes[i];
    let mut inv=Inventory::new();let fresh=ItemStack::new(&reg,ITEM_FISHING_ROD,1);
    assert!(fresh.durability.is_some());
    let mut used=fresh;used.durability=Some(fresh.durability.unwrap()-1);
    inv.slots[0]=Some(used);inv.slots[1]=Some(ItemStack::new(&reg,ITEM_CARROT,2));
    let mut named=fresh;named.name=ItemName::new("Vara reservada");inv.slots[4]=Some(named);
    let mut enchanted=fresh;enchanted.enchants.set(jogo_voxel::enchant::Enchantment::Unbreaking,1);inv.slots[5]=Some(enchanted);
    let mut grid=CraftingGrid::new(2,2);let untouched=inv.slots;
    assert_eq!(place_once(recipe,&mut grid,&mut inv,&reg),Err(PlaceError::MissingMaterials));
    assert_eq!(inv.slots,untouched);
    let mut session=BookSession::default();session.refresh(&recipes,&inv,&grid,&reg,None);assert!(!session.craftable.contains(&i));
    inv.slots[2]=Some(fresh);inv.slots[3]=Some(fresh);
    session.refresh(&recipes,&inv,&grid,&reg,None);assert!(session.craftable.contains(&i));
    assert_eq!(replace_max(recipe,&mut grid,&mut inv,&reg),Ok(1));
    assert!(grid.cells.contains(&Some(fresh)));assert_eq!(inv.slots[0],Some(used));assert_eq!(inv.count_item(ITEM_FISHING_ROD),4);
    assert_eq!(grid.craft_once(&recipes,&reg).unwrap().item,ITEM_CARROT_ON_A_STICK);
    assert_eq!(inv.slots[0],Some(used));
    assert_eq!(place_once(recipe,&mut grid,&mut inv,&reg),Ok(()));
    assert_eq!(grid.craft_once(&recipes,&reg).unwrap().item,ITEM_CARROT_ON_A_STICK);
    assert_eq!(inv.slots[0],Some(used));
    assert_eq!(inv.slots[4],Some(named));assert_eq!(inv.slots[5],Some(enchanted));
    println!("RECIPE_BOOK_DURABLE_INPUT_OK fresh=2 used_preserved=1 named=1 enchanted=1 max=1 craft=2");
}
