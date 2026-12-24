use super::*;
use crate::{sweet_berry as berry,item::{ITEM_SWEET_BERRIES,ITEM_BONE_MEAL},eating::EAT_TICKS};
#[test]
fn sweet_berry_app_plant_bonemeal_pick_food_support_and_reopen(){
    let mut app=App::build(AudioEngine::silent_for_test);app.base_seed=791;app.world=World::new(791);app.eco=None;app.mobs.clear();
    let p=IVec3::new(8,150,8);let soil=IVec3::new(8,149,8);
    for x in 6..=10{for z in 6..=12{for y in 149..=154{
        app.world.set_block_quiet(IVec3::new(x,y,z),if y==149{crate::block::DIRT}else{crate::block::AIR});
    }}}
    let aim=|a:&mut App,point:Vec3|{a.player=Player::new(Vec3::new(8.5,150.,11.5));
        let d=point-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;};
    let mut counts=0u32;
    app.survival.mode=GameMode::Survival;app.survival.inventory.slots.fill(None);app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SWEET_BERRIES,3));
    aim(&mut app,Vec3::new(8.5,149.99,8.5));
    assert_eq!(raycast(&app.world,app.player.eye(),app.player.look_dir(),4.5).unwrap().block,soil);
    app.use_right(true);assert_eq!(app.world.get_block(p),berry::id(0));assert_eq!(app.held_stack().unwrap().count,2);
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE_MEAL,4));
    aim(&mut app,Vec3::new(8.5,150.3,8.5));
    for a in 1..=3{app.use_right(true);assert_eq!(app.world.get_block(p),berry::id(a));}
    assert_eq!(app.held_stack().unwrap().count,1);
    // Mature + meal harvests without consuming meal.
    app.use_right(true);assert_eq!(app.world.get_block(p),berry::id(1));assert_eq!(app.held_stack().unwrap().count,1);
    let n:u32=app.drops.iter().map(|s|u32::from(s.stack.count)).sum();assert!((2..=3).contains(&n));counts+=n;
    app.use_right(true);assert_eq!(app.world.get_block(p),berry::id(2));assert!(app.held_stack().is_none());
    app.use_right(true);assert_eq!(app.world.get_block(p),berry::id(1));
    let n:u32=app.drops.iter().map(|s|u32::from(s.stack.count)).sum();assert!((1..=2).contains(&(n-counts)));counts=n;
    app.use_right(true);assert_eq!(app.drops.iter().map(|s|u32::from(s.stack.count)).sum::<u32>(),counts);
    let root=std::env::temp_dir().join(format!("tc-sweet-berry-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA bagas".into(),slug:"qa-bagas".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SWEET_BERRIES,3));
    assert!(app.save_game());app.load_save_from(&path).unwrap();assert_eq!(app.world.get_block(p),berry::id(1));
    assert_eq!(app.held_stack().unwrap().count,3);
    // Eating in air, not placement against a block.
    aim(&mut app,Vec3::new(8.5,154.,8.5));app.survival.hunger=8.;app.survival.saturation=0.;app.mouse_right=true;
    app.use_right(true);assert!(app.eating.is_active());
    for _ in 0..EAT_TICKS{app.tick_eating(0.05);}app.mouse_right=false;
    assert_eq!(app.held_stack().unwrap().count,2);assert_eq!(app.survival.hunger,10.);assert!((app.survival.saturation-0.4).abs()<1e-5);
    app.survival.mode=GameMode::Survival;app.world.set_block(p,berry::id(3));app.world.set_block(soil,crate::block::AIR);
    app.pop_unsupported(soil);app.pop_unsupported(soil);
    assert_eq!(app.world.get_block(p),crate::block::AIR);
    let n:u32=app.drops.iter().map(|s|u32::from(s.stack.count)).sum();assert!((2..=3).contains(&(n-counts)));
    assert!(app.save_game());app.load_save_from(&path).unwrap();assert_eq!(app.world.get_block(p),crate::block::AIR);assert_eq!(app.held_stack().unwrap().count,2);
    std::fs::remove_dir_all(root).unwrap();
    println!("SWEET_BERRY_APP_OK planted=1 stages=4 harvests=2 mature_meal_preserved=1 repeat=0 nutrition=2 saturation=0.4 support_removed=1 reopens=2");
}
