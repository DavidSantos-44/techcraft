//! Caminho App real da coguvaca, sem depender de recursos nem saves pessoais.
use super::*;
use crate::item::{ITEM_BOWL,ITEM_MUSHROOM_STEW,ITEM_BUCKET,ITEM_MILK_BUCKET,ITEM_SHEARS,ITEM_WHEAT,ITEM_RED_MUSHROOM,ITEM_BROWN_MUSHROOM};

mod fixture {
    use crate as jogo_voxel;
    include!("../../examples/dot_qa_coguvaca.rs");
}

#[test]
fn coguvaca_app_duas_variantes_tigela_leite_tesoura_e_save(){
    let (world,player)=fixture::scene();
    let dir=std::env::temp_dir().join(format!("techcraft-mooshroom-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let entry=crate::shell::create_world_entry(&dir.join("mundos"),fixture::NAME,fixture::SEED,GameMode::Survival.name()).unwrap();
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path).unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let index=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    assert_eq!(app.mobs[index(&app,fixture::RED)].kind,MobKind::MooshroomRed);
    assert_eq!(app.mobs[index(&app,fixture::BROWN)].kind,MobKind::MooshroomBrown);
    assert_eq!(app.mobs[index(&app,fixture::COW)].kind,MobKind::Cow);
    let aim=|a:&mut App,id|{
        let p=a.mobs[index(a,id)].pos;
        a.player=Player::new(Vec3::new(p.x,p.y,10.));
        let d=p+Vec3::new(0.,0.8,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let (i,_)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap();assert_eq!(a.mobs[i].id,id);
    };
    let total=|a:&App,item|a.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum::<u32>();
    app.survival.inventory.selected=0;
    assert_eq!(app.held_stack().unwrap().item,ITEM_BOWL);
    app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,2);assert_eq!(app.survival.inventory.count_item(ITEM_MUSHROOM_STEW),1);
    app.survival.inventory.selected=1;assert_eq!(app.held_stack().unwrap().item,ITEM_BUCKET);
    app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2);assert_eq!(app.survival.inventory.count_item(ITEM_MILK_BUCKET),1);
    app.survival.inventory.selected=3;assert_eq!(app.held_stack().unwrap().item,ITEM_WHEAT);
    app.use_right(true);app.use_right(true);assert_eq!(app.held_stack().unwrap().count,7);
    assert!(matches!(app.mobs[index(&app,fixture::RED)].breeding,crate::breeding::AnimalAge::InLove{..}));
    let red=app.mobs[index(&app,fixture::RED)];
    app.survival.inventory.selected=2;assert_eq!(app.held_stack().unwrap().item,ITEM_SHEARS);
    let durability=app.held_stack().unwrap().durability.unwrap();
    app.use_right(true);app.use_right(true);
    let converted=app.mobs[index(&app,fixture::RED)];
    assert_eq!((converted.kind,converted.id,converted.pos,converted.health),(MobKind::Cow,red.id,red.pos,red.health));
    assert_eq!(total(&app,ITEM_RED_MUSHROOM),5);assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    app.survival.inventory.selected=0;
    app.use_right(true);assert_eq!(app.held_stack().unwrap().count,2); // Cow não rende ensopado.
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());assert_eq!(save::load_game(&entry.save_path).unwrap().versao,66);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert_eq!(app.mobs[index(&app,fixture::RED)].kind,MobKind::Cow);
    assert_eq!(app.mobs[index(&app,fixture::BROWN)].kind,MobKind::MooshroomBrown);assert_eq!(total(&app,ITEM_RED_MUSHROOM),5);
    aim(&mut app,fixture::BROWN);
    app.survival.inventory.selected=0;app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.survival.inventory.count_item(ITEM_MUSHROOM_STEW),2);
    app.survival.inventory.selected=1;app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,1);assert_eq!(app.survival.inventory.count_item(ITEM_MILK_BUCKET),2);
    app.survival.inventory.selected=2;
    app.use_right(true);app.use_right(true);
    assert_eq!(app.held_stack().unwrap().durability,Some(durability-2));
    assert_eq!(total(&app,ITEM_RED_MUSHROOM),5);assert_eq!(total(&app,ITEM_BROWN_MUSHROOM),5);
    assert!(app.mobs.iter().all(|m|!m.kind.is_mooshroom()));
    assert!(app.save_game());assert_ne!(save::load_game(&entry.save_path).unwrap().versao,66);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    for id in [fixture::RED,fixture::BROWN,fixture::COW]{assert_eq!(app.mobs[index(&app,id)].kind,MobKind::Cow);}
    assert_eq!(total(&app,ITEM_RED_MUSHROOM),5);assert_eq!(total(&app,ITEM_BROWN_MUSHROOM),5);
    std::fs::remove_dir_all(&dir).unwrap();
    println!("MOOSHROOM_APP_OK variants=2 stews=2 milks=2 shears_uses=2 mushrooms_red=5 mushrooms_brown=5 cows=3 wheat=1 reopens=2 version_conditional=1");
}

#[cfg(feature="qa-mooshroom-stew-app")]
#[test]
fn mooshroom_stew_native_actual_ray_save_cold(){
    use crate::{alchemy::EffectKind,farm_save::FarmExtra};
    let (world,player)=fixture::scene();
    let dir=std::env::temp_dir().join(format!("techcraft-mooshroom-stew-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let entry=crate::shell::create_world_entry(&dir.join("mundos"),fixture::NAME,fixture::SEED,GameMode::Survival.name()).unwrap();
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path).unwrap();
    let legacy_bytes=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let i=|a:&App|a.mobs.iter().position(|m|m.id==fixture::BROWN).unwrap();
    let aim=|a:&mut App|{
        let p=a.mobs[i(a)].pos;a.player=Player::new(Vec3::new(p.x,p.y,10.));
        let d=p+Vec3::new(0.,0.8,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let (index,_)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap();
        assert_eq!(a.mobs[index].id,fixture::BROWN);
    };
    let flower=crate::vela_corda::flower_item(6);let item=crate::vela_corda::stew_from_flower(flower).unwrap();
    assert_eq!(crate::vela_corda::stew_effect(item).unwrap().0,EffectKind::Regeneration);
    aim(&mut app);app.survival.inventory.selected=5;app.survival.inventory.slots[5]=Some(ItemStack::new(&app.items,flower,2));
    app.use_right(true);app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.mobs[i(&app)].mooshroom_stew,Some(item));
    assert!(app.save_game());let raw=std::fs::read(&entry.save_path).unwrap();
    let saved=save::load_game(&entry.save_path).unwrap();let rows=saved.world.farm_records();
    assert!(rows.iter().any(|r|r.id==fixture::BROWN&&r.extra==Some(FarmExtra::MooshroomStew{item,origin_conflict:false})));
    let archive=crate::farm_save::encode(&rows).unwrap();assert!(archive.starts_with(b"FAR6"));
    if let Some(path)=std::env::var_os("TECHCRAFT_MOOSHROOM_STEW_WITNESS"){let path=std::path::PathBuf::from(path);std::fs::write(&path,&raw).unwrap();std::fs::write(path.with_extension("legacy"),&legacy_bytes).unwrap();}
    let mut stripped=archive.clone();stripped[..4].copy_from_slice(b"FAR5");assert!(crate::farm_save::decode(&stripped).is_err());
    let mut conflict=rows.clone();let index=conflict.iter().position(|r|r.id==fixture::BROWN).unwrap();
    conflict[index].extra=Some(FarmExtra::MooshroomStew{item,origin_conflict:true});assert!(crate::farm_save::encode(&conflict).is_err());
    conflict[index].extra=Some(FarmExtra::MooshroomStew{item:crate::item::ITEM_MUSHROOM_STEW,origin_conflict:false});assert!(crate::farm_save::encode(&conflict).is_err());
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert_eq!(app.mobs[i(&app)].mooshroom_stew,Some(item));assert_eq!(app.survival.inventory.count_item(flower),1);
    aim(&mut app);app.survival.inventory.selected=0;app.use_right(true);assert_eq!(app.survival.inventory.count_item(item),1);
    assert_eq!(app.mobs[i(&app)].mooshroom_stew,None);app.use_right(true);
    assert_eq!(app.survival.inventory.count_item(item),1);assert_eq!(app.survival.inventory.count_item(ITEM_MUSHROOM_STEW),1);
    // Eat the actual output of the cold-reopened cow, not an injected item.
    let bowl_count=app.survival.inventory.count_item(ITEM_BOWL);
    let slot=app.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==item)).unwrap();
    assert!(slot<9);app.survival.inventory.set_selected(slot);app.survival.hunger=10.;app.survival.health=10.;
    app.player.pitch=1.5;app.mouse_right=true;app.grabbed=true;app.ui_open=false;
    app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..crate::eating::EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.survival.inventory.count_item(item),1);
    assert!(!app.survival.effects.has(EffectKind::Regeneration));
    app.tick_eating(0.05);app.mouse_right=false;
    assert_eq!(app.survival.inventory.count_item(item),0);
    assert_eq!(app.survival.inventory.count_item(ITEM_BOWL),bowl_count+1);
    assert!(app.survival.effects.has(EffectKind::Regeneration));
    assert!(app.save_game());let after=save::load_game(&entry.save_path).unwrap();assert!(!crate::farm_save::encode(&after.world.farm_records()).unwrap().starts_with(b"FAR6"));
    assert!(after.player.as_ref().unwrap().survival.effects.has(EffectKind::Regeneration));
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    assert!(app.survival.effects.has(EffectKind::Regeneration));assert_eq!(app.survival.inventory.count_item(item),0);
    println!("MOOSHROOM_STEW_ACTUAL_EAT_OK one_real_output=1 pre_completion_intact=1 effect=1 bowl_returned=1 cold_effect=1 no_replay=1");
    aim(&mut app);app.survival.inventory.selected=5;app.use_right(true);assert!(app.held_stack().is_none());
    assert_eq!(app.mobs[i(&app)].mooshroom_stew,Some(item));app.survival.inventory.selected=2;app.use_right(true);
    assert_eq!(app.mobs[i(&app)].kind,MobKind::Cow);assert_eq!(app.mobs[i(&app)].mooshroom_stew,None);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_BROWN_MUSHROOM).map(|d|d.stack.count as u32).sum::<u32>(),5);
    assert!(app.save_game());app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(app.mobs[i(&app)].kind,MobKind::Cow);assert_eq!(app.mobs[i(&app)].mooshroom_stew,None);
    std::fs::remove_dir_all(&dir).unwrap();
    println!("MOOSHROOM_STEW_NATIVE_APP_OK actual_ray=1 one_flower_debit=1 FAR6_cold=1 exact_regeneration_item=1 normal_second_bowl=1 old_format_after_claim=1 shear_clears=1 stripped_refused=1");
}
#[cfg(not(feature="qa-mooshroom-stew-app"))]
#[test]
fn mooshroom_stew_native_old_reader_refuses_real_app_save(){
    let Some(path)=std::env::var_os("TECHCRAFT_MOOSHROOM_STEW_WITNESS")else{return;};
    let path=std::path::PathBuf::from(path);assert!(save::load_game(&path.with_extension("legacy")).is_ok());assert!(save::load_game(&path).is_err());
    println!("MOOSHROOM_STEW_NATIVE_OLD_READER_OK real_app_FAR6=1");
}

#[cfg(feature="qa-bovine-juvenile-feed")]
#[test]
fn bovine_juvenile_feed_actual_normal_ray_and_cold(){
    use crate::{breeding::{age,AnimalAge},item::ITEM_WHEAT};
    // Minecraft Help lists wheat for cow/mooshroom and feeding as growth:
    // https://help.minecraft.net/hc/en-us/articles/19827173448589
    // The generic whole-second 10% reduction is existing engine behavior
    // with prior Java 1.21.1 age-up source evidence. No new forcedAge or
    // growth-particle parity is claimed.
    let (mut world,player)=fixture::scene();
    let mut rows=world.farm_records();
    for r in &mut rows{if r.id==fixture::BROWN||r.id==fixture::COW{r.juvenile_ticks=24000;}}
    world.set_farm_records(&rows).unwrap();
    let dir=std::env::temp_dir().join(format!("techcraft-bovine-growth-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let entry=crate::shell::create_world_entry(&dir.join("mundos"),fixture::NAME,fixture::SEED,GameMode::Survival.name()).unwrap();
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let left=|a:&App,id|match age(&a.mobs[ix(a,id)],a.farm_clock){AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("bovine must remain juvenile")};
    let aim=|a:&mut App,id|{
        let pos=a.mobs[ix(a,id)].pos;
        a.player=Player::new(Vec3::new(pos.x,pos.y,10.));
        let d=pos+Vec3::new(0.,0.34,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let (i,_)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap();assert_eq!(a.mobs[i].id,id);
    };
    app.survival.inventory.selected=3;assert_eq!(app.held_stack().unwrap().item,ITEM_WHEAT);
    let stock=app.held_stack().unwrap().count;
    assert_eq!(left(&app,fixture::BROWN),24000);assert_eq!(left(&app,fixture::COW),24000);
    aim(&mut app,fixture::BROWN);app.use_right(true);assert_eq!(left(&app,fixture::BROWN),21600);
    app.use_right(true);assert_eq!(left(&app,fixture::BROWN),19440);
    assert_eq!(app.held_stack().unwrap().count,stock-2);
    aim(&mut app,fixture::COW);app.use_right(true);assert_eq!(left(&app,fixture::COW),21600);
    assert_eq!(app.held_stack().unwrap().count,stock-3);
    app.toggle_mode();assert!(app.survival.mode.is_creative());app.use_right(true);assert_eq!(left(&app,fixture::COW),19440);assert_eq!(app.held_stack().unwrap().count,stock-3);
    app.toggle_mode();
    let i=ix(&app,fixture::BROWN);app.mobs[i].breeding=AnimalAge::Juvenile{until:app.farm_clock+199};
    let i=ix(&app,fixture::COW);app.mobs[i].breeding=AnimalAge::Juvenile{until:app.farm_clock+200};
    aim(&mut app,fixture::BROWN);app.use_right(true);assert_eq!(left(&app,fixture::BROWN),199);
    aim(&mut app,fixture::COW);app.use_right(true);assert_eq!(left(&app,fixture::COW),180);
    assert_eq!(app.held_stack().unwrap().count,stock-5);
    assert!(app.save_game());let bytes=std::fs::read(&entry.save_path).unwrap();
    if let Some(path)=std::env::var_os("TECHCRAFT_BOVINE_GROWTH_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    let saved=save::load_game(&entry.save_path).unwrap();assert_eq!(saved.versao,save::SAVE_VERSION_MOOSHROOM);
    assert!(saved.world.farm_records().iter().any(|r|r.id==fixture::BROWN&&r.juvenile_ticks==199));
    assert!(saved.world.farm_records().iter().any(|r|r.id==fixture::COW&&r.juvenile_ticks==180));
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();assert_eq!(left(&app,fixture::BROWN),199);assert_eq!(left(&app,fixture::COW),180);
    assert_eq!(app.survival.inventory.count_item(ITEM_WHEAT),u32::from(stock-5));
    std::fs::remove_dir_all(&dir).unwrap();
    println!("BOVINE_JUVENILE_FEED_APP_OK actual_normal_ray=1 brown_two_feeds=1 cow_survival_creative=1 exact_24000_21600_19440=1 exact_199_200_boundary=1 survival_debit=5 creative_debit=0 cold_same_legacy_format=1");
}
#[cfg(not(feature="qa-bovine-juvenile-feed"))]
#[test]
fn bovine_juvenile_feed_old_reader_positive_legacy_format(){
    let Some(path)=std::env::var_os("TECHCRAFT_BOVINE_GROWTH_WITNESS")else{return;};
    let saved=save::load_game(std::path::Path::new(&path)).unwrap();
    assert_eq!(saved.versao,save::SAVE_VERSION_MOOSHROOM);
    assert!(saved.world.farm_records().iter().any(|r|r.id==fixture::BROWN&&r.juvenile_ticks==199));
    assert!(saved.world.farm_records().iter().any(|r|r.id==fixture::COW&&r.juvenile_ticks==180));
    println!("BOVINE_JUVENILE_FEED_OLD_READER_OK unchanged_format=1 same_remaining=1");
}
 
#[cfg(feature="qa-common-juvenile-feed")]
#[test]
fn common_juvenile_feed_normal_menu_all_foods_and_cold(){
    use crate::{breeding::{age,AnimalAge},item::{ItemId,ITEM_CARROT,ITEM_POTATO,ITEM_BEETROOT,ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_STICK}};
    // Official food references: minecraft.net articles Wheat, Potato,
    // Beetroot, Carrot, Chicken and Seeds; 1.21.1 Yarn AnimalEntity and
    // species interaction contracts. Reuse existing food membership and
    // quantized age growth; forced-age particles are not claimed.
    let (mut world,mut player)=fixture::scene();
    let mut rows=world.farm_records();assert_eq!(rows.len(),3);
    for (row,kind) in rows.iter_mut().zip([MobKind::Sheep,MobKind::Pig,MobKind::Chicken]){
        row.kind=kind;row.health=4.;row.juvenile_ticks=24000;row.egg_seconds_left=None;
    }
    world.set_farm_records(&rows).unwrap();
    let items=ItemRegistry::new();
    let foods=[ITEM_WHEAT,ITEM_CARROT,ITEM_POTATO,ITEM_BEETROOT,ITEM_SEEDS,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS,ITEM_BEETROOT_SEEDS,ITEM_STICK];
    for (i,item) in foods.into_iter().enumerate(){player.survival.inventory.slots[i]=Some(ItemStack::new(&items,item,3));}
    let dir=std::env::temp_dir().join(format!("techcraft-common-juvenile-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let entry=crate::shell::create_world_entry(&dir.join("mundos"),"Curral comum juvenil",fixture::SEED,GameMode::Survival.name()).unwrap();
    save::save_game(&world,&player,&HashMap::new(),&entry.save_path).unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let open=||{
        let mut a=App::build(AudioEngine::silent_for_test);assert!(a.current_world.is_none());
        a.open_world(entry.clone());
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);assert_eq!(a.current_world.as_ref().unwrap().save_path,entry.save_path);
        a.eco=None;a.grabbed=true;a.ui_open=false;
        a
    };
    let mut app=open();
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let remain=|a:&App,id|match age(&a.mobs[ix(a,id)],a.farm_clock){AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("expected juvenile")};
    let aim=|a:&mut App,id|{
        let m=a.mobs[ix(a,id)];let p=m.pos;
        a.player=Player::new(Vec3::new(p.x,p.y,10.));
        let aim_y=(m.aabb().max.y-m.aabb().min.y)*0.5;
        let d=p+Vec3::new(0.,aim_y,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let (i,dist)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap();assert_eq!(a.mobs[i].id,id);
        assert!(raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).is_none_or(|h|h.distance>=dist));
    };
    let feed=|a:&mut App,id,slot:usize,item:ItemId,after:u64|{
        aim(a,id);a.survival.inventory.set_selected(slot);let s=a.held_stack().unwrap();assert_eq!((s.item,s.count),(item,3));
        a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(remain(a,id),after);
    };
    for (id,kind) in [(fixture::RED,MobKind::Sheep),(fixture::BROWN,MobKind::Pig),(fixture::COW,MobKind::Chicken)]{
        assert_eq!(app.mobs[ix(&app,id)].kind,kind);assert_eq!(remain(&app,id),24000);
        aim(&mut app,id);app.survival.inventory.set_selected(8);app.use_right(true);
        assert_eq!(remain(&app,id),24000);assert_eq!(app.held_stack().unwrap().count,3);
    }
    feed(&mut app,fixture::RED,0,ITEM_WHEAT,21600);
    feed(&mut app,fixture::BROWN,1,ITEM_CARROT,21600);
    feed(&mut app,fixture::BROWN,2,ITEM_POTATO,19440);
    feed(&mut app,fixture::BROWN,3,ITEM_BEETROOT,17500);
    feed(&mut app,fixture::COW,4,ITEM_SEEDS,21600);
    feed(&mut app,fixture::COW,5,ITEM_MELON_SEEDS,19440);
    feed(&mut app,fixture::COW,6,ITEM_PUMPKIN_SEEDS,17500);
    feed(&mut app,fixture::COW,7,ITEM_BEETROOT_SEEDS,15760);
    app.toggle_mode();assert!(app.survival.mode.is_creative());aim(&mut app,fixture::RED);
    app.survival.inventory.set_selected(0);app.use_right(true);assert_eq!(remain(&app,fixture::RED),19440);assert_eq!(app.held_stack().unwrap().count,2);
    app.toggle_mode();assert!(!app.survival.mode.is_creative());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game(),"{}",app.error_message);
    if let Some(path)=std::env::var_os("TECHCRAFT_COMMON_JUVENILE_WITNESS"){std::fs::copy(&entry.save_path,path).unwrap();}
    let expected=[(fixture::RED,19440),(fixture::BROWN,17500),(fixture::COW,15760)];
    let saved=save::load_game(&entry.save_path).unwrap();
    for (id,left) in expected{assert!(saved.world.farm_records().iter().any(|r|r.id==id&&u64::from(r.juvenile_ticks)==left));}
    drop(app);let mut cold=open();
    for (id,left) in expected{assert_eq!(remain(&cold,id),left);}
    for i in 0..8{assert_eq!(cold.survival.inventory.slots[i].unwrap().count,2);}
    assert_eq!(cold.survival.inventory.slots[8].unwrap().count,3);
    // Boundaries use the actual interaction, not only the helper.
    let i=ix(&cold,fixture::RED);cold.mobs[i].breeding=AnimalAge::Juvenile{until:cold.farm_clock+199};
    let i=ix(&cold,fixture::BROWN);cold.mobs[i].breeding=AnimalAge::Juvenile{until:cold.farm_clock+200};
    aim(&mut cold,fixture::RED);cold.survival.inventory.set_selected(0);cold.use_right(true);assert_eq!(remain(&cold,fixture::RED),199);
    aim(&mut cold,fixture::BROWN);cold.survival.inventory.set_selected(1);cold.use_right(true);assert_eq!(remain(&cold,fixture::BROWN),180);
    assert_eq!(cold.survival.inventory.slots[0].unwrap().count,1);assert_eq!(cold.survival.inventory.slots[1].unwrap().count,1);
    std::fs::remove_dir_all(&dir).unwrap();
    println!("COMMON_JUVENILE_APP_OK normal_menu_cold=2 species=3 foods=8 survival_debit=8 creative_no_debit=1 wrong_item_refused=3 whole_second_boundary=1 no_replay=1");
}

#[cfg(not(feature="qa-common-juvenile-feed"))]
#[test]
fn common_juvenile_feature_off_reads_actual_save(){
    let Some(path)=std::env::var_os("TECHCRAFT_COMMON_JUVENILE_WITNESS")else{return;};
    let saved=save::load_game(std::path::Path::new(&path)).unwrap();
    for (id,kind,left) in [(fixture::RED,MobKind::Sheep,19440),(fixture::BROWN,MobKind::Pig,17500),(fixture::COW,MobKind::Chicken,15760)]{
        assert!(saved.world.farm_records().iter().any(|r|r.id==id&&r.kind==kind&&r.juvenile_ticks==left));
    }
    println!("COMMON_JUVENILE_OLD_READER_OK actual_save=1 three_legacy_bodies=1 no_new_codec=1");
}
 
#[cfg(all(feature="qa-common-juvenile-feed",feature="qa-mooshroom-stew-app"))]
#[test]
fn g80_manual_livestock_stage_real_menu_and_ray(){
    mod stage{use crate as jogo_voxel;include!("../../examples/qa_general80_livestock_stage.rs");}
    let Some(dir)=std::env::var_os("TECHCRAFT_G80_LIVESTOCK_STAGE")else{return;};let root=std::path::PathBuf::from(dir);
    assert_eq!(std::fs::read(root.join(stage::ROOT_MARKER)).unwrap(),stage::ROOT_VALUE);
    let entries=crate::shell::list_worlds(&root.join("mundos"));assert_eq!(entries.len(),1);let e=entries[0].clone();assert_eq!(e.name,stage::NAME);
    let original=std::fs::read(&e.save_path).unwrap();
    let open=||{let mut a=App::build(AudioEngine::silent_for_test);assert!(a.current_world.is_none());a.open_world(e.clone());assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        assert_eq!(a.current_world.as_ref().unwrap().save_path,e.save_path);assert!(a.gfx.is_none());a.eco=None;a.grabbed=true;a.ui_open=false;a};
    let mut a=open();assert_eq!(a.mobs.iter().filter(|m|m.farm_kept).count(),6);
    let ix=|a:&App,id|a.mobs.iter().position(|m|m.id==id).unwrap();
    let aim=|a:&mut App,id|{
        let b=a.mobs[ix(a,id)];let p=b.pos;let z=8.;
        a.player=Player::new(Vec3::new(p.x,p.y,z));
        let d=p+Vec3::new(0.,(b.aabb().max.y-b.aabb().min.y)*0.5,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        let (i,dist)=nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).unwrap();assert_eq!(a.mobs[i].id,id);
        assert!(raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).is_none_or(|h|h.distance>=dist));
    };
    let remaining=|a:&App,id|match crate::breeding::age(&a.mobs[ix(a,id)],a.farm_clock){crate::breeding::AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>panic!("juvenile expected")};
    for (id,slot) in [(stage::SHEEP,0),(stage::PIG,1),(stage::CHICKEN,2),(stage::COW,0),(stage::RED,0)]{
        assert_eq!(remaining(&a,id),1200);aim(&mut a,id);a.survival.inventory.set_selected(slot);let count=a.held_stack().unwrap().count;a.use_right(true);assert_eq!(remaining(&a,id),1080);assert_eq!(a.held_stack().unwrap().count,count-1);
    }
    assert!(!a.mobs[ix(&a,stage::BROWN)].is_juvenile());aim(&mut a,stage::BROWN);a.survival.inventory.set_selected(3);a.use_right(true);
    let stew=a.mobs[ix(&a,stage::BROWN)].mooshroom_stew.unwrap();assert_eq!(crate::vela_corda::stew_effect(stew).unwrap().0,crate::alchemy::EffectKind::Regeneration);assert_eq!(a.held_stack().unwrap().count,3);
    assert_eq!(std::fs::read(&e.save_path).unwrap(),original);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();for id in [stage::SHEEP,stage::PIG,stage::CHICKEN,stage::COW,stage::RED]{assert_eq!(remaining(&a,id),1080);}
    assert_eq!(a.mobs[ix(&a,stage::BROWN)].mooshroom_stew,Some(stew));aim(&mut a,stage::BROWN);a.survival.inventory.set_selected(4);a.use_right(true);assert_eq!(a.survival.inventory.count_item(stew),1);
    assert_eq!(a.mobs[ix(&a,stage::BROWN)].mooshroom_stew,None);a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_MUSHROOM_STEW),1);
    println!("G80_LIVESTOCK_STAGE_ACTUAL_OK normal_menu=2 juvenile_actual_rays=5 growth_1200_1080=1 cold_identity=5 pending_stew_cold=1 actual_output=1 second_bowl_normal=1");
}
