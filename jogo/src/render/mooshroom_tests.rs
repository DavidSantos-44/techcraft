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
