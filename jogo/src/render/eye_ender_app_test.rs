use super::*;
use crate::eye_ender_scope as qa;
struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn root()->std::path::PathBuf{
 std::env::temp_dir().join(format!("tc-eye-qa-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
}
fn prepared(root:&std::path::Path)->WorldEntry{
 std::fs::create_dir(root).unwrap();let mut world=World::new(qa::SEED);qa::prepare_room(&mut world);
 let mut state=SurvivalState::new();let r=ItemRegistry::new();let mut stack=ItemStack::new(&r,ITEM_EYE_OF_ENDER,32);
 stack.name=crate::item::ItemName::new("Meu olho");state.inventory.slots[0]=Some(stack);
 let feet=Vec3::new(5.5,150.,5.5);let player=crate::save::PlayerSave::new(feet,0.,1.35,feet,state);
 let e=crate::shell::create_world_entry(&root.join("mundos"),"QA olhos do Ender",qa::SEED,GameMode::Survival.name()).unwrap();
 crate::save::save_game(&world,&player,&std::collections::HashMap::new(),&e.save_path).unwrap();qa::sign_new(root,&e.save_path).unwrap();e
}
fn app_open(root:&std::path::Path,e:&WorldEntry)->App{
 let mut a=App::build(AudioEngine::silent_for_test);a.eye_test_root=Some(root.to_owned());
 a.load_save_in_preview_scope(&e.save_path,None).unwrap();assert!(a.eye_qa);a.eco=None;a.current_world=Some(e.clone());a
}
fn aim(p:&mut Player,target:Vec3){
 let d=target-p.eye();p.yaw=(-d.x).atan2(-d.z);p.pitch=d.y.atan2(d.x.hypot(d.z));
}
#[test]
fn eye_real_click_two_reopens_drop_break_and_no_duplicate(){
 let dir=root();let e=prepared(&dir);let _clean=Scratch(dir.clone());
 // Identical signed files and block signature do not enable ordinary App.
 let mut ordinary=App::build(AudioEngine::silent_for_test);ordinary.load_save_in_preview_scope(&e.save_path,None).unwrap();assert!(!ordinary.eye_qa);
 ordinary.player.pitch=1.35;ordinary.use_right(true);assert_eq!(ordinary.endgame.eye_counter,0);
 assert!(ordinary.endgame.projectiles[0].eye_flight.is_none());
 let mut a=app_open(&dir,&e);a.player.pitch=1.35;
 a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),31);
 assert_eq!(a.endgame.projectiles.len(),1);let f=a.endgame.projectiles[0].eye_flight.unwrap();assert_eq!(a.endgame.projectiles[0].vel,Vec3::ZERO);
 for _ in 0..20{a.tick_projectiles(0.05,false);}
 assert!(a.save_game(),"{}",a.error_message);assert_eq!(crate::save::save_version_of(&std::fs::read(&e.save_path).unwrap()),Some(116));
 assert!(ordinary.load_save_in_preview_scope(&e.save_path,None).is_err(),"ordinary V116 cannot be entered");
 assert!(!ordinary.eye_qa);assert_eq!(ordinary.endgame.eye_counter,0);assert!(ordinary.endgame.projectiles[0].eye_flight.is_none());
 assert_eq!(ordinary.survival.inventory.count_item(ITEM_EYE_OF_ENDER),31);
 let mut b=app_open(&dir,&e);assert_eq!(b.endgame.projectiles,a.endgame.projectiles);assert_eq!(b.endgame.eye_counter,a.endgame.eye_counter);
 for _ in 0..20{b.tick_projectiles(0.05,false);}assert!(b.save_game(),"{}",b.error_message);
 let mut c=app_open(&dir,&e);assert_eq!(c.endgame.projectiles,b.endgame.projectiles);assert_eq!(c.endgame.eye_counter,b.endgame.eye_counter);
 assert_eq!(c.endgame.projectiles[0].eye_flight.unwrap().ordinal,f.ordinal);
 assert_eq!(c.endgame.projectiles[0].eye_flight.unwrap().survives,f.survives);
 for _ in 0..41{c.tick_projectiles(0.05,false);}
 assert!(c.endgame.projectiles.is_empty());let mut dropped=usize::from(f.survives);let mut broken=usize::from(!f.survives);assert_eq!(c.drops.len(),dropped);
 c.player.pitch=1.35;
 for _ in 0..24{
    if dropped>0&&broken>0{break;}
    let before=c.survival.inventory.count_item(ITEM_EYE_OF_ENDER);let ordinal=c.endgame.eye_counter;c.use_right(true);
    assert_eq!(c.survival.inventory.count_item(ITEM_EYE_OF_ENDER),before-1);
    let f=c.endgame.projectiles[0].eye_flight.unwrap();assert!(f.ordinal>ordinal);
    for _ in 0..81{c.tick_projectiles(0.05,false);}assert!(c.endgame.projectiles.is_empty());
    dropped+=usize::from(f.survives);broken+=usize::from(!f.survives);assert_eq!(c.drops.len(),dropped);
 }
 assert!(dropped>0&&broken>0);
 for d in &c.drops{assert_eq!(d.stack.item,ITEM_EYE_OF_ENDER);assert_eq!(d.stack.count,1);assert_eq!(d.stack.name.unwrap().as_str(),"Meu olho");}
 let before=c.drops.len();for _ in 0..100{c.tick_projectiles(0.05,false);}assert_eq!(before,c.drops.len());
 assert_eq!(c.survival.inventory.count_item(ITEM_EYE_OF_ENDER),32-(dropped+broken)as u32);
 // Real frame click in the prepared ring. First two frames share north edge.
 let frames=crate::endgame::final_frame_positions(qa::FRAME_CENTER);
 let count=c.survival.inventory.count_item(ITEM_EYE_OF_ENDER);let ordinal=c.endgame.eye_counter;
 for (i,p) in frames[..2].iter().enumerate(){
    c.player=Player::new(Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32-0.5));
    aim(&mut c.player,Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5));
    assert_eq!(crate::raycast::raycast(&c.world,c.player.eye(),c.player.look_dir(),6.).unwrap().block,*p);
    c.use_right(true);assert_eq!(c.endgame.eye_counter,ordinal);assert!(c.endgame.projectiles.is_empty());
    assert_eq!(c.world.get_block(*p),crate::block::FINAL_FRAME_EYE);
    assert_eq!(c.survival.inventory.count_item(ITEM_EYE_OF_ENDER),count-i as u32);
 }
 println!("EYE_FRAME_FILLED_OK throw=0 consume=0 roll=0 empty_insert=1");
 println!("EYE_APP_OK clicks={} dropped={dropped} broken={broken} named=1 two_reopens=1 duplicate=0 signed=1 ordinary_off=1",dropped+broken);
}

#[test]
#[ignore="requires assembled signed Eye room"]
fn eye_prepared_scene_exact_menu_and_source_unchanged(){
 let source=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_EYE_ROOT").unwrap());
 let selected=crate::shell::list_worlds(&source.join("mundos")).into_iter().find(|e|e.slug==qa::WORLD_SLUG).unwrap();
 let original=std::fs::read(&selected.save_path).unwrap();let dir=root();
 let room=dir.join("mundos").join(qa::WORLD_SLUG);std::fs::create_dir_all(&room).unwrap();let _clean=Scratch(dir.clone());
 for m in [crate::shell::WORLD_SAVE_FILE,"meta.cfg",qa::WORLD_MARKER]{std::fs::copy(selected.dir.join(m),room.join(m)).unwrap();}
 std::fs::copy(source.join(qa::ROOT_MARKER),dir.join(qa::ROOT_MARKER)).unwrap();
 let rooms=crate::shell::list_worlds(&dir.join("mundos"));assert_eq!(rooms.len(),1);assert_eq!(rooms[0].slug,qa::WORLD_SLUG);
 let a=app_open(&dir,&rooms[0]);assert_eq!(a.survival.inventory.count_item(ITEM_EYE_OF_ENDER),32);assert_eq!(a.endgame.eye_counter,0);
 assert_eq!(a.world.get_block(crate::endgame::final_frame_positions(qa::FRAME_CENTER)[0]),crate::block::FINAL_FRAME_EYE);
 let mut normal=App::build(AudioEngine::silent_for_test);normal.load_save_in_preview_scope(&rooms[0].save_path,None).unwrap();assert!(!normal.eye_qa);
 assert_eq!(std::fs::read(&selected.save_path).unwrap(),original);
 println!("EYE_PREPARED_APP_OK slug=qa-olhos-do-ender signed=1 ordinary_off=1 eyes32=1 frame=1 source_unchanged=1");
}
