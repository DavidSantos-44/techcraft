use super::*;
use crate::item::{ITEM_RABBIT_STEW,ITEM_COOKED_RABBIT,ITEM_RAW_RABBIT,ITEM_BAKED_POTATO,ITEM_BOWL,ITEM_CARROT,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_STONE};
use crate::eating::EAT_TICKS;

#[test]
fn rabbit_stew_app_crafts_eats_reopens_full_inventory(){
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(118);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    let setup=|mushroom|[ITEM_BOWL,ITEM_CARROT,mushroom,ITEM_BAKED_POTATO,ITEM_COOKED_RABBIT];
    for mushroom in [ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM]{
        let mut grid=crate::crafting::CraftingGrid::new(3,3);
        for (i,id) in [0usize,2,4,6,8].into_iter().zip(setup(mushroom)){
            grid.cells[i]=Some(ItemStack::new(&app.items,id,1));
        }
        let out=grid.craft_once(&app.recipes,&app.items).unwrap();
        assert_eq!(out,ItemStack::new(&app.items,ITEM_RABBIT_STEW,1));
        assert!(grid.cells.iter().all(Option::is_none));
    }
    let mut wrong=crate::crafting::CraftingGrid::new(3,3);
    for (i,id) in [0usize,2,4,6,8].into_iter().zip(setup(ITEM_RED_MUSHROOM)){
        wrong.cells[i]=Some(ItemStack::new(&app.items,id,1));
    }
    wrong.cells[8]=Some(ItemStack::new(&app.items,ITEM_RAW_RABBIT,1));
    assert!(wrong.preview(&app.recipes,&app.items).is_none());
    app.craft_grid=crate::crafting::CraftingGrid::new(3,3);
    for (i,id) in [0usize,2,4,6,8].into_iter().zip(setup(ITEM_BROWN_MUSHROOM)){
        app.craft_grid.cells[i]=Some(ItemStack::new(&app.items,id,1));
    }
    let stone=ItemStack::new(&app.items,ITEM_STONE,64);
    app.survival.inventory.slots.fill(Some(stone));
    let before=app.craft_grid.clone();
    assert!(app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items).is_empty());
    assert_eq!(app.craft_grid,before);
    app.survival.inventory.selected=0;app.survival.inventory.slots[0]=None;
    assert!(app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items).is_empty());
    assert!(app.craft_grid.cells.iter().all(Option::is_none));
    assert_eq!(app.held_stack().unwrap().item,ITEM_RABBIT_STEW);
    assert_eq!(app.items.max_stack(ITEM_RABBIT_STEW),1);
    app.survival.hunger=5.;app.survival.saturation=0.;
    let dir=std::env::temp_dir().join(format!("techcraft-ensopado-coelho-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA ensopado coelho".into(),slug:"qa-ensopado-coelho".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());let version=save::load_game(&path).unwrap().versao;
    app.load_save_from(&path).unwrap();assert_eq!(app.held_stack().unwrap().item,ITEM_RABBIT_STEW);
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let original=app.survival.inventory.slots;
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.survival.inventory.slots,original);assert_eq!(app.survival.hunger,5.);
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_BOWL,1)));
    assert_eq!(app.survival.hunger,15.);assert_eq!(app.survival.saturation,12.);
    assert!(app.survival.inventory.slots[1..].iter().all(|s|*s==Some(stone)));
    assert!(app.drops.is_empty());assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,version);
    app.load_save_from(&path).unwrap();assert_eq!(app.held_stack().unwrap().item,ITEM_BOWL);
    assert_eq!((app.survival.hunger,app.survival.saturation),(15.,12.));
    assert_eq!(app.survival.inventory.count_item(ITEM_RABBIT_STEW),0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),1);
    assert!(app.survival.inventory.slots[1..].iter().all(|s|*s==Some(stone)));
    std::fs::remove_dir_all(dir).unwrap();
    println!("RABBIT_STEW_APP_OK recipes=2 ingredients_each=5 raw_refused=1 full_craft_refused=1 nutrition=10 saturation=12 bowl=1 full_inventory=1 reopens=2 same_save_version=1");
}

#[test]
fn pumpkin_pie_app_shapeless_eat_stack_save(){
    use crate::item::{ITEM_PUMPKIN_PIE,ITEM_PUMPKIN,ITEM_CARVED_PUMPKIN,ITEM_SUGAR,ITEM_EGG};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(118);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    // All 24 placements of three distinct ingredients in the 2x2 grid.
    let mut placements=0;
    for a in 0..4{for b in 0..4{for c in 0..4{
        if a==b||a==c||b==c{continue;}
        let mut grid=crate::crafting::CraftingGrid::new(2,2);
        for (slot,id) in [(a,ITEM_PUMPKIN),(b,ITEM_SUGAR),(c,ITEM_EGG)]{
            grid.cells[slot]=Some(ItemStack::new(&app.items,id,1));
        }
        assert_eq!(grid.craft_once(&app.recipes,&app.items).unwrap(),ItemStack::new(&app.items,ITEM_PUMPKIN_PIE,1));
        assert!(grid.cells.iter().all(Option::is_none));placements+=1;
    }}}
    assert_eq!(placements,24);
    let mut bad=crate::crafting::CraftingGrid::new(2,2);
    for (i,id) in [ITEM_CARVED_PUMPKIN,ITEM_SUGAR,ITEM_EGG].into_iter().enumerate(){bad.cells[i]=Some(ItemStack::new(&app.items,id,1));}
    assert!(bad.preview(&app.recipes,&app.items).is_none());
    assert_eq!(app.items.max_stack(ITEM_PUMPKIN_PIE),64);
    assert!(app.items.food_remainder(ITEM_PUMPKIN_PIE).is_none());
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_PUMPKIN_PIE,2));app.survival.inventory.selected=0;
    app.survival.hunger=20.;app.mouse_right=true;app.use_right(true);assert!(!app.eating.is_active());
    app.mouse_right=false;app.survival.hunger=3.;app.survival.saturation=0.;
    let dir=std::env::temp_dir().join(format!("techcraft-torta-abobora-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA torta abobora".into(),slug:"qa-torta-abobora".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());let version=save::load_game(&path).unwrap().versao;
    app.load_save_from(&path).unwrap();app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    assert_eq!(app.held_stack().unwrap().count,2);
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.held_stack().unwrap().count,2);app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.survival.hunger,11.);assert!((app.survival.saturation-4.8).abs()<1e-6);
    assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,version);
    app.load_save_from(&path).unwrap();assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.held_stack().unwrap().item,ITEM_PUMPKIN_PIE);assert_eq!(app.survival.hunger,11.);
    assert!((app.survival.saturation-4.8).abs()<1e-6);assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),0);
    std::fs::remove_dir_all(dir).unwrap();
    println!("PUMPKIN_PIE_APP_OK placements_2x2=24 carved_refused=1 full_hunger_refused=1 nutrition=8 saturation=4.8 stack=64 consumed=1 reopens=2 same_save_version=1");
}

#[test]
fn poisonous_potato_app_effect_and_saved_counter(){
    use crate::{item::ITEM_POISONOUS_POTATO,alchemy::EffectKind,survival::SurvivalState};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(118);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;app.survival.hunger=3.;app.survival.saturation=0.;
    let mut poison_count=0;let mut example=None;
    for seed in 1..=1024{
        let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.hunger=3.;st.saturation=0.;
        st.enchant_seed=seed;st.use_counter=0;
        st.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_POISONOUS_POTATO,1));st.inventory.selected=0;
        assert!(st.eat_selected(&app.items));assert_eq!(st.use_counter,1);
        assert_eq!(st.hunger,5.);assert!((st.saturation-1.2).abs()<1e-6);
        if let Some(effect)=st.effects.get(EffectKind::Poison){
            assert_eq!(effect.amplifier,0);assert!((effect.remaining-5.).abs()<1e-6);
            poison_count+=1;example.get_or_insert(seed);
        }
    }
    assert!((540..680).contains(&poison_count),"observed {poison_count}/1024");
    app.survival.enchant_seed=example.unwrap();app.survival.use_counter=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_POISONOUS_POTATO,2));app.survival.inventory.selected=0;
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.survival.use_counter,0);assert!(!app.survival.effects.has(EffectKind::Poison));
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.survival.use_counter,1);
    let effect=app.survival.effects.get(EffectKind::Poison).unwrap();assert_eq!(effect.amplifier,0);assert!((effect.remaining-5.).abs()<1e-6);
    let dir=std::env::temp_dir().join(format!("techcraft-batata-venenosa-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA batata venenosa".into(),slug:"qa-batata-venenosa".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_POISONOUS_POTATO);assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.survival.use_counter,1);assert_eq!(app.survival.hunger,5.);
    assert_eq!(app.survival.effects.amplifier(EffectKind::Poison),Some(0));
    assert!((app.survival.effects.get(EffectKind::Poison).unwrap().remaining-5.).abs()<1e-6);
    std::fs::remove_dir_all(dir).unwrap();
    println!("POISONOUS_POTATO_APP_OK nutrition=2 saturation=1.2 poison_ticks=100 chance=60 own_rng_samples=1024 counter_saved=1 reopened=1");
}

#[test]
fn mushroom_stew_app_shapeless_full_inventory_and_two_reopens(){
    use crate::item::ITEM_MUSHROOM_STEW;
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(625);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    let mut placements=0;
    for a in 0..4{for b in 0..4{for c in 0..4{
        if a==b||a==c||b==c{continue}
        let mut grid=crate::crafting::CraftingGrid::new(2,2);
        for (slot,id) in [(a,ITEM_BROWN_MUSHROOM),(b,ITEM_RED_MUSHROOM),(c,ITEM_BOWL)]{grid.cells[slot]=Some(ItemStack::new(&app.items,id,1));}
        let out=grid.craft_once_with_remainders(&app.recipes,&app.items).unwrap();
        assert_eq!(out.output,ItemStack::new(&app.items,ITEM_MUSHROOM_STEW,1));assert!(out.overflow.is_empty());
        assert!(grid.cells.iter().all(Option::is_none));placements+=1;
    }}}
    assert_eq!(placements,24);
    for wrong in [ITEM_RED_MUSHROOM,ITEM_BROWN_MUSHROOM]{
        let mut g=crate::crafting::CraftingGrid::new(2,2);
        for (i,id) in [wrong,wrong,ITEM_BOWL].into_iter().enumerate(){g.cells[i]=Some(ItemStack::new(&app.items,id,1));}
        assert!(g.preview(&app.recipes,&app.items).is_none());
    }
    app.craft_grid=crate::crafting::CraftingGrid::new(2,2);
    for (i,id) in [ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_BOWL].into_iter().enumerate(){app.craft_grid.cells[i]=Some(ItemStack::new(&app.items,id,1));}
    let stone=ItemStack::new(&app.items,ITEM_STONE,64);app.survival.inventory.slots.fill(Some(stone));app.survival.inventory.selected=0;
    let before=app.craft_grid.clone();assert!(app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items).is_empty());assert_eq!(app.craft_grid,before);
    app.survival.inventory.slots[0]=None;app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items);
    assert!(app.craft_grid.cells.iter().all(Option::is_none));assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_MUSHROOM_STEW,1)));
    assert_eq!(app.items.max_stack(ITEM_MUSHROOM_STEW),1);
    app.survival.hunger=20.;app.mouse_right=true;app.use_right(true);assert!(!app.eating.is_active());
    app.mouse_right=false;app.survival.hunger=8.;app.survival.saturation=0.;
    let root=std::env::temp_dir().join(format!("tc-mushroom-stew-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA ensopado cogumelos".into(),slug:"qa-ensopado-cogumelos".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());let version=save::load_game(&path).unwrap().versao;app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_MUSHROOM_STEW);
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    let inventory=app.survival.inventory.slots;
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.survival.inventory.slots,inventory);assert_eq!(app.survival.hunger,8.);
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_BOWL,1)));
    assert_eq!(app.survival.hunger,14.);assert!((app.survival.saturation-7.2).abs()<1e-6);
    assert_eq!(app.survival.inventory.slots[1..],inventory[1..]);assert!(app.drops.is_empty());
    assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,version);app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_BOWL);assert_eq!(app.survival.inventory.count_item(ITEM_MUSHROOM_STEW),0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),1);assert_eq!(app.survival.inventory.slots[1..],inventory[1..]);
    std::fs::remove_dir_all(root).unwrap();
    println!("MUSHROOM_STEW_APP_OK placements=24 same_mushroom_refused=2 full_craft_refused=1 full_hunger_refused=1 stack=1 hunger=6 saturation=7.2 bowl=1 full_inventory=1 reopens=2 same_version=1");
}

#[test]
fn beetroot_soup_app_shapeless_full_inventory_and_two_reopens(){
    use crate::item::{ITEM_BEETROOT_SOUP,ITEM_BEETROOT};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(635);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    let mut placements=0;
    for empty_a in 0..9 { for empty_b in empty_a+1..9 { for bowl in 0..9 {
        if bowl==empty_a || bowl==empty_b {continue}
        let mut g=crate::crafting::CraftingGrid::new(3,3);
        for slot in 0..9{
            if slot==empty_a || slot==empty_b{continue}
            g.cells[slot]=Some(ItemStack::new(&app.items,if slot==bowl{ITEM_BOWL}else{ITEM_BEETROOT},1));
        }
        let result=g.craft_once_with_remainders(&app.recipes,&app.items).unwrap();
        assert_eq!(result.output,ItemStack::new(&app.items,ITEM_BEETROOT_SOUP,1));
        assert!(result.overflow.is_empty());assert!(g.cells.iter().all(Option::is_none));placements+=1;
    }}}
    assert_eq!(placements,252);
    for count in [5,7]{let mut g=crate::crafting::CraftingGrid::new(3,3);
        g.cells[8]=Some(ItemStack::new(&app.items,ITEM_BOWL,1));
        for slot in 0..count{g.cells[slot]=Some(ItemStack::new(&app.items,ITEM_BEETROOT,1));}
        assert!(g.preview(&app.recipes,&app.items).is_none());
    }
    let mut small=crate::crafting::CraftingGrid::new(2,2);
    small.cells[0]=Some(ItemStack::new(&app.items,ITEM_BOWL,1));
    for i in 1..4{small.cells[i]=Some(ItemStack::new(&app.items,ITEM_BEETROOT,2));}
    assert!(small.preview(&app.recipes,&app.items).is_none());
    app.craft_grid=crate::crafting::CraftingGrid::new(3,3);
    for slot in 0..6{app.craft_grid.cells[slot]=Some(ItemStack::new(&app.items,ITEM_BEETROOT,1));}
    app.craft_grid.cells[8]=Some(ItemStack::new(&app.items,ITEM_BOWL,1));
    let stone=ItemStack::new(&app.items,ITEM_STONE,64);app.survival.inventory.slots.fill(Some(stone));app.survival.inventory.selected=0;
    let before=app.craft_grid.clone();assert!(app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items).is_empty());assert_eq!(app.craft_grid,before);
    app.survival.inventory.slots[0]=None;app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items);
    assert!(app.craft_grid.cells.iter().all(Option::is_none));assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_BEETROOT_SOUP,1)));
    assert_eq!(app.items.max_stack(ITEM_BEETROOT_SOUP),1);
    app.survival.hunger=20.;app.mouse_right=true;app.use_right(true);assert!(!app.eating.is_active());
    app.mouse_right=false;app.survival.hunger=8.;app.survival.saturation=0.;
    let root=std::env::temp_dir().join(format!("tc-beetroot-soup-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA sopa beterraba".into(),slug:"qa-sopa-beterraba".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());let version=save::load_game(&path).unwrap().versao;app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_BEETROOT_SOUP);
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    let inventory=app.survival.inventory.slots;
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.survival.inventory.slots,inventory);assert_eq!(app.survival.hunger,8.);
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_BOWL,1)));
    assert_eq!(app.survival.hunger,14.);assert!((app.survival.saturation-7.2).abs()<1e-6);
    assert_eq!(app.survival.inventory.slots[1..],inventory[1..]);assert!(app.drops.is_empty());
    assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,version);app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_BOWL);assert_eq!(app.survival.inventory.count_item(ITEM_BEETROOT_SOUP),0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),1);assert_eq!(app.survival.inventory.slots[1..],inventory[1..]);
    std::fs::remove_dir_all(root).unwrap();
    println!("BEETROOT_SOUP_APP_OK placements=252 invalid_recipe_refused=3 full_craft_refused=1 full_hunger_refused=1 stack=1 hunger=6 saturation=7.2 bowl=1 full_inventory=1 reopens=2 same_version=1");
}

#[test]
fn enchanted_golden_apple_app_consumes_and_saves_four_effects(){
    use crate::{alchemy::EffectKind,item::ITEM_ENCHANTED_GOLDEN_APPLE};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(797);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_ENCHANTED_GOLDEN_APPLE,2));
    app.survival.inventory.selected=0;app.survival.hunger=20.;app.survival.saturation=0.;
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);assert_eq!(app.survival.absorption(),0.);}
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.survival.absorption(),16.);
    assert_eq!(app.survival.effects.amplifier(EffectKind::Absorption),Some(3));
    let (applied,_)=app.survival.damage_reduced(5.,&app.items);assert!((applied-4.).abs()<1e-6);
    assert_eq!(app.survival.absorption(),12.);
    let effects=app.survival.effects.clone();
    let root=std::env::temp_dir().join(format!("tc-enchanted-golden-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA maca encantada".into(),slug:"qa-maca-encantada".into(),dir:root.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();assert_eq!(app.survival.absorption(),12.);
    assert_eq!(app.survival.effects,effects);assert_eq!(app.held_stack().unwrap().item,ITEM_ENCHANTED_GOLDEN_APPLE);
    assert_eq!(app.held_stack().unwrap().count,1);std::fs::remove_dir_all(root).unwrap();
    println!("ENCHANTED_GOLDEN_APPLE_APP_OK full_hunger=1 eat=32 effects=4 shield_before=16 shield_after=12 reopen=1");
}

#[test]
fn honey_bottle_app_exact_ticks_container_and_poison_only(){
    use crate::{alchemy::EffectKind,item::{ITEM_HONEY_BOTTLE,ITEM_GLASS_BOTTLE}};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(723);
    app.world.set_block_quiet(IVec3::new(8,149,8),crate::block::GRASS);
    app.player=Player::new(Vec3::new(8.5,150.,8.5));app.player.pitch=0.9;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.slots.fill(Some(ItemStack::new(&app.items,ITEM_STONE,64)));
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_HONEY_BOTTLE,2));app.survival.inventory.selected=0;
    app.survival.hunger=12.;app.survival.saturation=0.;
    app.survival.effects.apply(EffectKind::Poison,0,10.);app.survival.effects.apply(EffectKind::Regeneration,0,10.);
    assert_eq!(app.items.max_stack(ITEM_HONEY_BOTTLE),16);
    assert!(!app.eating.begin(&app.survival,&app.items));assert!(!app.survival.eat_selected(&app.items));
    app.mouse_right=true;app.use_right(true);assert!(app.drink.is_some());
    for _ in 0..20{app.drink_tick(0.05);}
    app.mouse_right=false;app.drink_tick(0.05);assert!(app.drink.is_none());assert_eq!(app.held_stack().unwrap().count,2);
    assert!(app.survival.effects.has(EffectKind::Poison));assert!(app.drops.is_empty());
    app.mouse_right=true;app.use_right(true);
    for _ in 0..39{app.drink_tick(0.05);}
    assert!(app.drink.is_some());assert_eq!(app.held_stack().unwrap().count,2);assert_eq!(app.survival.hunger,12.);
    app.drink_tick(0.05);app.mouse_right=false;
    assert!(app.drink.is_none());assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!((app.survival.hunger,app.survival.saturation),(18.,1.2));
    assert!(!app.survival.effects.has(EffectKind::Poison));assert!(app.survival.effects.has(EffectKind::Regeneration));
    assert_eq!(app.drops.len(),1);assert_eq!(app.drops[0].stack,ItemStack::new(&app.items,ITEM_GLASS_BOTTLE,1));
    // A última garrafa vale mesmo com fome cheia e devolve o vidro na própria vaga.
    app.survival.hunger=20.;app.mouse_right=true;app.use_right(true);
    for _ in 0..40{app.drink_tick(0.05);}
    app.mouse_right=false;assert!(app.drink.is_none());
    assert_eq!(app.held_stack().unwrap().item,ITEM_GLASS_BOTTLE);assert_eq!(app.drops.len(),1);
    let root=std::env::temp_dir().join(format!("tc-honey-bottle-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA mel".into(),slug:"qa-mel".into(),dir:root.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().item,ITEM_GLASS_BOTTLE);assert_eq!(app.drops.len(),1);
    assert_eq!(app.drops[0].stack,ItemStack::new(&app.items,ITEM_GLASS_BOTTLE,1));
    std::fs::remove_dir_all(root).unwrap();
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Creative;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_HONEY_BOTTLE,1));
    app.survival.effects.apply(EffectKind::Poison,0,10.);
    app.mouse_right=true;app.use_right(true);for _ in 0..40{app.drink_tick(0.05);}
    app.mouse_right=false;assert_eq!(app.held_stack().unwrap().item,ITEM_HONEY_BOTTLE);
    assert_eq!(app.drops.len(),1);assert!(!app.survival.effects.has(EffectKind::Poison));
    println!("HONEY_BOTTLE_APP_OK stack=16 cancel=1 shortcut_refused=1 ticks=40 poison_only=1 glass_drop=1 glass_held=1 reopen=1 creative_no_dup=1");
}

#[test]
#[ignore="requires a disposable kitchen prepared by dot_qa_cozinha"]
fn prepared_kitchen_crafts_food_drinks_and_reopens(){
    use crate::{alchemy::EffectKind,item::{ITEM_BEETROOT,ITEM_BEETROOT_SOUP,ITEM_MUSHROOM_STEW,
        ITEM_SPIDER_EYE,ITEM_HONEY_BOTTLE,ITEM_ENCHANTED_GOLDEN_APPLE,ITEM_MILK_BUCKET,ITEM_BUCKET,ITEM_GLASS_BOTTLE}};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_KITCHEN_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-cozinha-e-efeitos").unwrap();
    let source=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.use_right(true);assert!(app.ui_open);assert_eq!((app.craft_grid.width,app.craft_grid.height),(3,3));
    let ingredients: [&[crate::item::ItemId];2]=[&[ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_BOWL],
        &[ITEM_BEETROOT,ITEM_BEETROOT,ITEM_BEETROOT,ITEM_BEETROOT,ITEM_BEETROOT,ITEM_BEETROOT,ITEM_BOWL]];
    for (list,out) in ingredients.into_iter().zip([ITEM_MUSHROOM_STEW,ITEM_BEETROOT_SOUP]){
        for (i,&id) in list.iter().enumerate(){
            let slot=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==id)).unwrap();
            assert!(app.survival.inventory.consume_from(slot,1));app.craft_grid.cells[i]=Some(ItemStack::new(&app.items,id,1));
        }
        app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items);
        assert_eq!(app.survival.inventory.count_item(out),1);assert!(app.craft_grid.cells.iter().all(Option::is_none));
    }
    app.close_ui();app.player.yaw+=std::f32::consts::PI;app.player.pitch=0.;
    let select=|a:&mut App,id|{let slot=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==id)).unwrap();if slot>=9{a.survival.inventory.slots.swap(slot,8);a.survival.inventory.selected=8;}else{a.survival.inventory.selected=slot;}};
    let eat=|a:&mut App,id|{select(a,id);a.mouse_right=true;a.use_right(true);assert!(a.eating.is_active());
        for _ in 0..EAT_TICKS{a.tick_eating(0.05);}a.mouse_right=false;};
    eat(&mut app,ITEM_MUSHROOM_STEW);eat(&mut app,ITEM_BEETROOT_SOUP);
    assert_eq!(app.survival.hunger,19.);assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),4);
    eat(&mut app,ITEM_SPIDER_EYE);assert!(app.survival.effects.has(EffectKind::Poison));
    select(&mut app,ITEM_HONEY_BOTTLE);app.mouse_right=true;app.use_right(true);assert!(app.drink.is_some());
    for _ in 0..40{app.drink_tick(0.05);}app.mouse_right=false;
    assert!(!app.survival.effects.has(EffectKind::Poison));assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE),1);
    eat(&mut app,ITEM_ENCHANTED_GOLDEN_APPLE);assert_eq!(app.survival.absorption(),16.);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),source);assert!(app.save_game());
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());
    assert_eq!(app.survival.absorption(),16.);assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),4);
    assert_eq!(app.survival.inventory.count_item(ITEM_GLASS_BOTTLE),1);
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    select(&mut app,ITEM_MILK_BUCKET);app.mouse_right=true;app.use_right(true);assert!(app.drink.is_some());
    for _ in 0..31{app.drink_tick(0.05);}
    assert_eq!(app.survival.absorption(),16.);assert!(app.drink.is_some());
    app.drink_tick(0.05);app.mouse_right=false;
    assert_eq!(app.survival.absorption(),0.);assert!(app.survival.effects.is_empty());assert_eq!(app.held_stack().unwrap().item,ITEM_BUCKET);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();assert!(app.survival.effects.is_empty());
    println!("GENERAL_FOOD_KITCHEN_APP_OK soups=2 bowls=4 honey=1 glass=1 poison_removed=1 apple=1 milk=1 reopens=2 source_before_save_unchanged=1");
}

#[test]
fn chorus_cooldown_app_failed_teleport_and_hotbar_switch(){
    use crate::{item::ITEM_CHORUS_FRUIT,chunk::Chunk};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new_dimension(204,Dimension::Final);
    app.world.insert_chunk(Chunk::new(ChunkPos::new(0,0))); // vazio sem apoio
    app.player=Player::new(Vec3::new(8.5,50.,8.5));app.player.pitch=0.7;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;app.survival.hunger=20.;
    for slot in 0..2{app.survival.inventory.slots[slot]=Some(ItemStack::new(&app.items,ITEM_CHORUS_FRUIT,2));}
    app.survival.inventory.selected=0;
    let origin=app.player.pos;
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 0..EAT_TICKS{app.tick_eating(0.05);}
    app.mouse_right=false;
    assert_eq!(app.player.pos,origin);assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.eating.chorus_remaining_ticks(),20);
    app.select_hotbar(1);app.mouse_right=true;app.use_right(true);
    assert!(!app.eating.is_active());app.mouse_right=false;
    for _ in 0..19{app.tick_eating(0.05);}
    app.mouse_right=true;app.use_right(true);assert!(!app.eating.is_active());app.mouse_right=false;
    app.tick_eating(0.05);assert_eq!(app.eating.chorus_remaining_ticks(),0);
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 0..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.player.pos,origin);
    assert_eq!(app.chorus_counter,2);assert_eq!(app.world.chunk_count(),1);
    println!("CHORUS_COOLDOWN_APP_OK ticks=20 failed_teleport=1 slots=2 uses=2 chunks=1");
}

#[test]
fn chorus_overlay_app_new_world_slot_and_dimension(){
    use crate::{item::{ITEM_CHORUS_FRUIT,ITEM_BREAD},chunk::Chunk};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new_dimension(204,Dimension::Final);
    app.world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    app.player=Player::new(Vec3::new(8.5,50.,8.5));app.player.pitch=0.7;
    app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    app.survival.mode=GameMode::Survival;app.survival.hunger=20.;
    for slot in [0,1,9]{app.survival.inventory.slots[slot]=Some(ItemStack::new(&app.items,ITEM_CHORUS_FRUIT,2));}
    app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_BREAD,2));
    app.survival.inventory.selected=0;
    let rows=|a:&App,slot|a.slot_view(a.survival.inventory.slots[slot]).cooldown_rows;
    assert_eq!(rows(&app,0),0);app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());
    for _ in 0..EAT_TICKS{app.tick_eating(0.05);}
    app.mouse_right=false;assert_eq!(rows(&app,0),16);assert_eq!(rows(&app,1),16);assert_eq!(rows(&app,9),16);assert_eq!(rows(&app,2),0);
    app.select_hotbar(1);assert_eq!(rows(&app,1),16);
    app.swap_to_dimension(Dimension::Infernal);assert_eq!(rows(&app,1),16);
    assert_eq!(app.world.dimension,Dimension::Infernal);
    for _ in 0..10{app.tick_eating(0.05);}
    assert_eq!(rows(&app,0),8);assert_eq!(rows(&app,9),8);assert_eq!(rows(&app,2),0);
    for _ in 0..10{app.tick_eating(0.05);}
    assert_eq!(rows(&app,0),0);
    app.survival.mode=GameMode::Creative;app.mouse_right=true;app.grabbed=true;
    // Start and complete directly through the continuous-use state;
    // teleport is not relevant to verifying session reset.
    assert!(app.eating.begin(&app.survival,&app.items));
    for _ in 0..EAT_TICKS{app.eating.advance(0.05,true,&mut app.survival,&app.items);}
    assert_eq!(rows(&app,1),16);
    app.new_game(205,GameMode::Creative,(8,150,8));
    assert_eq!(app.eating.chorus_remaining_ticks(),0);
    assert!(!app.eating.is_active());
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_CHORUS_FRUIT,1));
    assert_eq!(rows(&app,0),0);
    assert!(app.eating.begin(&app.survival,&app.items));
    println!("CHORUS_OVERLAY_APP_OK slots=3 unrelated=1 dimension=1 ticks=20 new_world_reset=1");
}
