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

#[test]
fn cocoa_piston_destroys_varying_age_and_keeps_prefix_and_save(){
    use crate::block::{piston_block,piston_info,LEVER_ON};
    for (age,prefix,count) in [(0u8,0,1u32),(1,1,1),(2,12,3)]{
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(72);a.base_seed=72;a.eco=None;
        a.survival.mode=GameMode::Survival;a.screen=ShellScreen::Playing;
        let base=IVec3::new(4,150,8);let front=base+IVec3::new(1,0,0);
        let pod=base+IVec3::new(prefix+1,0,0);let log=pod+IVec3::new(0,0,-1);let lever=base+IVec3::new(0,0,1);
        a.world.set_block_quiet(base,piston_block(0,2));
        for i in 1..=prefix{a.world.set_block_quiet(base+IVec3::new(i,0,0),STONE);}
        a.world.set_block_quiet(log,crate::block::JUNGLE_LOG);a.world.set_block_quiet(pod,State{age,facing:0}.id());
        a.world.set_block_quiet(lever,LEVER_ON);a.redstone.notify(base);
        a.redstone.tick(&mut a.world,0.05);a.refresh_piston_edits();a.refresh_piston_edits();
        assert_eq!(piston_info(a.world.get_block(base)),Some((1,2)));
        assert_eq!(piston_info(a.world.get_block(front)),Some((2,2)));
        for i in 2..=prefix+1{assert_eq!(a.world.get_block(base+IVec3::new(i,0,0)),STONE);}
        assert_eq!(a.world.get_block(log),crate::block::JUNGLE_LOG);assert!(State::from_id(a.world.get_block(pod)).is_none());
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),count);
        for _ in 0..8{a.redstone.tick(&mut a.world,0.05);a.refresh_piston_edits();}
        assert_eq!(a.drops.len(),1);
        if age==2{
            let root=std::env::temp_dir().join(format!("tc-cocoa-piston-{}",std::process::id()));std::fs::create_dir(&root).unwrap();
            let path=root.join("mundo.dvxl");a.current_world=Some(crate::shell::WorldEntry{name:"QA pistão cacau".into(),slug:"qa-cacau-pistao".into(),dir:root.clone(),
                save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
            assert!(a.save_game(),"{}",a.error_message);a.load_save_from(&path).unwrap();a.eco=None;
            for _ in 0..8{a.redstone.tick(&mut a.world,0.05);a.refresh_piston_edits();}
            assert_eq!(a.drops.iter().filter(|d|d.stack.item==BEANS).map(|d|d.stack.count as u32).sum::<u32>(),3);
            assert_eq!(a.world.get_block(pod),STONE);assert_eq!(a.world.get_block(log),crate::block::JUNGLE_LOG);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    println!("COCOA_PISTON_APP_OK ages=3 prefix=0,1,12 drops=1,1,3 reopens=1 duplicate=0 log_unchanged=1");
}
