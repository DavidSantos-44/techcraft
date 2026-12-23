use super::*;
use crate::{cocoa::State,item::{ITEM_COOKIE,ITEM_WHEAT,ITEM_BONE_MEAL},dye_palette::COCOA_BEANS_ITEM as BEANS,eating::EAT_TICKS};

#[test]
fn cocoa_app_plant_grow_harvest_craft_eat_and_reopen(){
    let mut app=App::build(AudioEngine::silent_for_test);app.base_seed=72;app.world=World::new(72);
    let log=IVec3::new(8,150,8);let pod=IVec3::new(8,150,9);
    app.world.set_block_quiet(log,crate::block::JUNGLE_LOG);
    for x in 6..=10{for z in 6..=13{app.world.set_block_quiet(IVec3::new(x,148,z),STONE);}}
    let aim=|a:&mut App|{a.player=Player::new(Vec3::new(8.5,149.,11.5));a.player.yaw=0.;a.player.pitch=0.;a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.eco=None;a.mobs.clear();};
    aim(&mut app);app.survival.mode=GameMode::Survival;
    app.survival.inventory.slots.fill(None);app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,BEANS,2));
    assert_eq!(raycast(&app.world,app.player.eye(),app.player.look_dir(),4.5).unwrap().block,log);
    app.use_right(true);assert_eq!(app.world.get_block(pod),State{age:0,facing:0}.id());assert_eq!(app.held_stack().unwrap().count,1);
    app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_BONE_MEAL,3));
    app.use_right(true);assert_eq!(app.world.get_block(pod),State{age:1,facing:0}.id());assert_eq!(app.held_stack().unwrap().count,2);
    app.use_right(true);assert_eq!(app.world.get_block(pod),State{age:2,facing:0}.id());assert_eq!(app.held_stack().unwrap().count,1);
    app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
    let root=std::env::temp_dir().join(format!("tc-cocoa-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA cacau".into(),slug:"qa-cacau".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game(),"{}",app.error_message);let version=save::load_game(&path).unwrap().versao;
    app.load_save_from(&path).unwrap();aim(&mut app);
    assert_eq!(app.base_seed,72);assert_eq!(app.world.get_block(pod),State{age:2,facing:0}.id());assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.inventory.slots[0]=None;app.mouse_left=true;
    for _ in 0..16{app.break_tick(0.05);if app.world.get_block(pod)==crate::block::AIR{break;}}
    app.mouse_left=false;assert_eq!(app.world.get_block(pod),crate::block::AIR);assert_eq!(app.world.get_block(log),crate::block::JUNGLE_LOG);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),3);
    assert!(app.orbs.is_empty());
    // Another young pod, grown separately and removed by loss of support.
    // Creative emplacement consumes no bean; a creative direct break
    // gives no drop, whereas indirect destruction of attached crop does.
    app.survival.mode=GameMode::Creative;app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,BEANS,1));
    app.use_right(true);assert_eq!(app.world.get_block(pod),State{age:0,facing:0}.id());assert_eq!(app.held_stack().unwrap().count,1);
    app.world.set_block(log,crate::block::AIR);app.pop_unsupported(log);app.pop_unsupported(log);
    assert_eq!(app.world.get_block(pod),crate::block::AIR);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),4);
    app.survival.mode=GameMode::Survival;app.craft_grid=crate::crafting::CraftingGrid::new(3,3);
    for (i,id) in [ITEM_WHEAT,BEANS,ITEM_WHEAT].into_iter().enumerate(){app.craft_grid.cells[i]=Some(ItemStack::new(&app.items,id,1));}
    app.survival.inventory.slots[0]=None;
    assert!(app.craft_grid.quick_move_output(&mut app.survival.inventory,&app.recipes,&app.items).is_empty());
    assert_eq!(app.held_stack(),Some(ItemStack::new(&app.items,ITEM_COOKIE,8)));
    app.survival.hunger=7.;app.survival.saturation=0.;app.mouse_right=true;
    app.use_right(true);assert!(app.eating.is_active());
    for _ in 1..EAT_TICKS{app.tick_eating(0.05);}
    assert_eq!(app.held_stack().unwrap().count,8);
    app.tick_eating(0.05);app.mouse_right=false;assert_eq!(app.held_stack().unwrap().count,7);
    assert_eq!(app.survival.hunger,9.);assert!((app.survival.saturation-0.4).abs()<1e-6);
    assert!(app.save_game(),"{}",app.error_message);let saved=save::load_game(&path).unwrap();
    assert_eq!(version,save::SAVE_VERSION);
    // Quebrar aplica exaustão e promove para o rodapé já existente v49.
    assert_eq!(saved.versao,save::SAVE_VERSION_FOOD_EXHAUSTION);app.load_save_from(&path).unwrap();
    assert_eq!(app.held_stack().unwrap().count,7);assert_eq!(app.world.get_block(pod),crate::block::AIR);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),4);
    std::fs::remove_dir_all(root).unwrap();
    println!("COCOA_COOKIE_APP_OK plant=1 creative_free=1 bone_meal=2 mature_refused=1 harvest=3 indirect=1 reopens=2 duplicate=0 craft=8 consume=1 nutrition=2 saturation=0.4 existing_versions=16,49");
}

#[test]
fn cocoa_app_cold_support_arrives_and_drops_once_after_save(){
    use crate::chunk::Chunk;
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(72);app.base_seed=72;app.eco=None;
    app.screen=ShellScreen::Playing;app.grabbed=true;app.survival.mode=GameMode::Survival;
    let near=ChunkPos::new(0,0);let far=ChunkPos::new(1,0);let pod=IVec3::new(16,150,8);
    let mut b=Chunk::new(far);b.set(0,150,8,State{age:2,facing:3}.id());b.set(1,148,8,STONE);
    app.world.insert_chunk(b);app.player=Player::new(Vec3::new(17.5,149.,8.5));
    app.check_block_support_on_arrival(far);assert_eq!(app.world.get_block(pod),State{age:2,facing:3}.id());assert!(app.drops.is_empty());
    // The support chunk was modified while cold; when it arrives,
    // the attached block is removed rather than waiting for a random tick.
    let mut a=Chunk::new(near);a.edited=true;app.world.insert_chunk(a);
    app.check_block_support_on_arrival(near);app.check_block_support_on_arrival(far);
    assert_eq!(app.world.get_block(pod),crate::block::AIR);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),3);
    let root=std::env::temp_dir().join(format!("tc-cocoa-cold-app-{}",std::process::id()));std::fs::create_dir(&root).unwrap();
    let path=root.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA apoio frio cacau".into(),slug:"qa-cacau-frio".into(),dir:root.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game(),"{}",app.error_message);app.load_save_from(&path).unwrap();app.eco=None;
    app.check_block_support_on_arrival(near);app.check_block_support_on_arrival(far);
    assert_eq!(app.world.get_block(pod),crate::block::AIR);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),3);
    std::fs::remove_dir_all(root).unwrap();
    println!("COCOA_COLD_APP_OK pending=1 removed=1 drops=3 reopen=1 duplicate=0");
}
