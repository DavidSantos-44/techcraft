use super::*;
use crate::{cave_vine::{self as vine,State},item::{ITEM_GLOW_BERRIES,ITEM_BONE_MEAL,ITEM_SHEARS},eating::EAT_TICKS};
#[test]
fn glow_vine_app_placement_pick_bonemeal_trim_food_reopen_and_chain(){
    let mut app=App::build(AudioEngine::silent_for_test);app.base_seed=792;app.world=World::new(792);app.eco=None;app.mobs.clear();
    let p=IVec3::new(8,153,8);let ceil=IVec3::new(8,154,8);let down=IVec3::new(0,-1,0);
    for x in 6..=10{for z in 6..=12{for y in 148..=155{
        app.world.set_block_quiet(IVec3::new(x,y,z),if y==148{STONE}else{crate::block::AIR});
    }}}
    app.world.set_block_quiet(ceil,STONE);
    let aim=|a:&mut App,point:Vec3|{a.player=Player::new(Vec3::new(8.5,149.,10.5));
        let d=point-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;};
    app.survival.mode=GameMode::Survival;app.survival.inventory.slots.fill(None);app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_GLOW_BERRIES,3));
    aim(&mut app,Vec3::new(8.5,154.01,8.5));
    let h=raycast(&app.world,app.player.eye(),app.player.look_dir(),4.5).unwrap();assert_eq!(h.block,ceil);assert_eq!(h.place_pos(),p);
    app.use_right(true);assert!(State::from_id(app.world.get_block(p)).unwrap().age.is_some());assert_eq!(app.held_stack().unwrap().count,2);
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE_MEAL,2));aim(&mut app,Vec3::new(8.5,153.5,8.5));
    app.use_right(true);assert!(State::from_id(app.world.get_block(p)).unwrap().berries);assert_eq!(app.world.get_light(p).1,14);
    assert_eq!(app.held_stack().unwrap().count,1);
    app.use_right(true);assert!(!State::from_id(app.world.get_block(p)).unwrap().berries);assert_eq!(app.world.get_light(p).1,0);
    assert_eq!(app.held_stack().unwrap().count,1);
    assert_eq!(app.drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SHEARS,1));let durability=app.held_stack().unwrap().durability.unwrap();
    app.use_right(true);assert_eq!(State::from_id(app.world.get_block(p)).unwrap().age,Some(25));assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert!(vine::grow(&mut app.world,p,0,0).is_empty());
    // Manual extension of a trimmed head is allowed, preserving the
    // existing head's berries as it becomes a body.
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_GLOW_BERRIES,2));
    // Target the lower face of the hanging vine.
    aim(&mut app,Vec3::new(8.5,153.02,8.5));
    let h=raycast(&app.world,app.player.eye(),app.player.look_dir(),4.5).unwrap();assert_eq!(h.block,p);
    // Pure placement proof covers alternate faces; use exact underside
    // with camera aligned directly below for actual input.
    app.player=Player::new(Vec3::new(8.5,149.,8.5));app.player.pitch=std::f32::consts::FRAC_PI_2;
    app.use_right(true);assert_eq!(State::from_id(app.world.get_block(p)).unwrap().age,None);
    assert!(State::from_id(app.world.get_block(p+down)).unwrap().age.is_some());assert_eq!(app.held_stack().unwrap().count,1);
    let root=std::env::temp_dir().join(format!("tc-glow-vine-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA bagas luminosas".into(),slug:"qa-bagas-luminosas".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());app.load_save_from(&path).unwrap();
    assert!(State::from_id(app.world.get_block(p)).unwrap().age.is_none());assert!(State::from_id(app.world.get_block(p+down)).unwrap().age.is_some());
    aim(&mut app,Vec3::new(8.5,156.,10.5));app.survival.hunger=8.;app.survival.saturation=0.;
    app.mouse_right=true;app.use_right(true);assert!(app.eating.is_active());for _ in 0..EAT_TICKS{app.tick_eating(0.05);}app.mouse_right=false;
    assert!(app.held_stack().is_none());assert_eq!(app.survival.hunger,10.);assert!((app.survival.saturation-0.4).abs()<1e-6);
    assert!(vine::bonemeal(&mut app.world,p+down));app.world.set_block(ceil,crate::block::AIR);app.pop_unsupported(ceil);app.pop_unsupported(ceil);
    assert_eq!(app.world.get_block(p),crate::block::AIR);assert_eq!(app.world.get_block(p+down),crate::block::AIR);assert_eq!(app.world.get_light(p+down).1,0);
    assert_eq!(app.drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>(),2);
    assert!(app.save_game());app.load_save_from(&path).unwrap();assert_eq!(app.world.get_block(p+down),crate::block::AIR);
    std::fs::remove_dir_all(root).unwrap();
    println!("GLOW_VINE_APP_OK place=2 harvest=1 meal=1 trim=1 wear=1 growth_stopped=1 food=2 sat=0.4 chain=2 drops=2 reopens=2");
}

#[test]
fn glow_vine_piston_reuses_plant_terminal_without_duplicate(){
    use crate::block::{piston_block,piston_info,LEVER_ON};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(792);app.base_seed=792;app.eco=None;
    app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;
    let base=IVec3::new(5,153,8);let p=base+IVec3::new(1,0,0);let up=p+IVec3::new(0,1,0);let down=p+IVec3::new(0,-1,0);
    app.world.set_block_quiet(base,piston_block(0,2));app.world.set_block_quiet(up,STONE);
    app.world.set_block_quiet(p,State{age:None,berries:true}.id());app.world.set_block_quiet(down,State{age:Some(2),berries:true}.id());
    app.world.set_block_quiet(base+IVec3::new(0,0,1),LEVER_ON);
    app.redstone.notify(base);app.redstone.tick(&mut app.world,0.05);app.refresh_piston_edits();app.refresh_piston_edits();
    assert_eq!(piston_info(app.world.get_block(base)),Some((1,2)));assert_eq!(piston_info(app.world.get_block(p)),Some((2,2)));
    assert_eq!(app.world.get_block(down),crate::block::AIR);assert_eq!(app.world.get_block(up),STONE);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_GLOW_BERRIES).map(|d|u32::from(d.stack.count)).sum::<u32>(),2);
    for _ in 0..8{app.redstone.tick(&mut app.world,0.05);app.refresh_piston_edits();}
    assert_eq!(app.drops.len(),2);
    println!("GLOW_VINE_PISTON_OK terminal=1 chain=1 drops=2 duplicate=0");
}

#[test]
fn glow_vine_shared_piston_terminal_sweet_berry_mature(){
    use crate::{block::{piston_block,piston_info,LEVER_ON,DIRT},sweet_berry as berry};
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(792);app.base_seed=792;app.eco=None;
    app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;
    let base=IVec3::new(5,153,8);let p=base+IVec3::new(1,0,0);let soil=p+IVec3::new(0,-1,0);
    app.world.set_block_quiet(base,piston_block(0,2));app.world.set_block_quiet(soil,DIRT);
    app.world.set_block_quiet(p,berry::id(3));app.world.set_block_quiet(base+IVec3::new(0,0,1),LEVER_ON);
    app.redstone.notify(base);app.redstone.tick(&mut app.world,0.05);app.refresh_piston_edits();
    assert_eq!(piston_info(app.world.get_block(base)),Some((1,2)));assert_eq!(piston_info(app.world.get_block(p)),Some((2,2)));
    assert_eq!(app.world.get_block(soil),DIRT);
    let count:u32=app.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_SWEET_BERRIES).map(|d|u32::from(d.stack.count)).sum();
    assert!((2..=3).contains(&count));for _ in 0..8{app.redstone.tick(&mut app.world,0.05);app.refresh_piston_edits();}
    assert_eq!(app.drops.len(),1);
    println!("GLOW_VINE_SHARED_PISTON_OK bush=1 mature_loot=1 duplicate=0");
}
