//! Signed disposable App proof: a dry bank removed by the native
//! Creeper game terminal must wake the existing approved fluid runtime.
//! No special fluid flow algorithm, direct fluid removal, or normal
//! activation. Authored proof tables do not claim the source loot law.
use super::*;
use crate::{block::{self as b,AIR,DIRT,OBSIDIAN,WATER},
    creeper_game_block_commit::TerrainRule,creeper_game_effect::Power,
    creeper_game_loot::DropRule,creeper_game_block_effect as cells,
    slime_spawn::{SchedulerRandom,NaturalDraws}};
use super::{creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};

pub fn creeper_water_bank_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let mark=root.join("qa-creeper-water-bank-proof.txt");
    if !mark.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&mark).ok().as_deref()!=Some(b"TECHCRAFT CREEPER WATER BANK DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let data_root=root.join("authored-water-bank-proof");let dir=data_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("dirt.json"),r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:dirt"}]}]}"#).map_err(|e|e.to_string())?;
    let catalog=crate::vanilla_data::load_from_path(&data_root)?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("water-bank-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary water bank proof",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    let center=Vec3::new(8.5,250.,8.5);
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{OBSIDIAN}else{AIR});
    }}}
    let bank=IVec3::new(9,250,8);let spring=IVec3::new(10,250,8);
    for p in [IVec3::new(11,250,8),IVec3::new(10,250,7),IVec3::new(10,250,9)]{
        a.world.set_block_quiet(p,OBSIDIAN);
    }
    a.world.set_block_quiet(bank,DIRT);a.world.set_block_quiet(spring,WATER);
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    // A fresh fluid queue isolates the causal wake from world creation.
    // The actual terminal must notify it; the proof never does so.
    a.fluids=FluidSystem::new();
    let terminal_tick=a.native_clock.ok_or("native clock absent")?.simulated_ticks()+30;
    let mut witness_rng=SchedulerRandom::for_chunk(a.world.seed^931,terminal_tick,ChunkPos::new(0,0));
    let plan=cells::select(Power::Ordinary,[8.5,250.,8.5],|p|cells::actual_cell(&a.world,p),||witness_rng.unit()).ok_or("unknown fixture")?;
    assert_eq!(plan.nonempty().copied().collect::<Vec<_>>(),vec![(bank,DIRT)]);
    assert!(plan.cells.iter().all(|(p,_)|*p!=spring));
    let mut source=Mob::new(MobKind::Creeper,center,931);
    let mut rng=SchedulerRandom::for_chunk(201,12,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut source,&mut rng));source.positive_ordinary_spawn();assert!(source.begin_native_creeper_room(1));a.mobs.push(source);
    let mut effects=TerminalEffects::new(TerrainRule::Change);
    effects.torch_support=true;effects.loot=Some((catalog,DropRule::Decay(Power::Ordinary)));
    a.creeper_tick_probe=Some(Probe::for_room(931,effects));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_SHIELD,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert_eq!(a.world.get_block(bank),DIRT);assert_eq!(a.world.get_block(spring),WATER);
    assert!(a.mobs.iter().any(|m|m.id==931));assert!(a.drops.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual water bank terminal refused")?;
    assert!(result.blocked&&a.mobs.iter().all(|m|m.id!=931));
    assert_eq!(result.destroyed,vec![(bank,DIRT)]);assert!(result.falling_scheduled.is_empty());
    assert_eq!(a.world.get_block(bank),AIR);assert_eq!(a.world.get_block(spring),WATER);
    assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_DIRT);
    // Run the actual App frame owner. Keep the player out of pickup range.
    // Observe the delay and subsequent fill; no test calls fluid.notify.
    a.mouse_right=false;a.player=Player::new(Vec3::new(4.5,250.,11.5));a.player.on_ground=true;
    a.keys.clear();a.update(0.05);
    assert_eq!(a.world.get_block(bank),AIR,"no immediate fill");
    for _ in 0..4{a.update(0.05);}
    assert_eq!(a.world.get_block(bank),AIR,"native delay not elapsed");
    let mut first_fill=None;
    for n in 6..=25{a.update(0.05);if b::is_water(a.world.get_block(bank)){first_fill=Some(n);break;}}
    let fill=first_fill.ok_or("native water wake absent")?;
    assert_eq!(a.world.get_block(spring),WATER);
    assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_DIRT);
    let before=a.drops.clone();let water_level=a.world.get_block(bank);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert!(cold.creeper_tick_probe.is_none());assert_eq!(cold.drops,before);
    assert_eq!(cold.world.get_block(spring),WATER);assert_eq!(cold.world.get_block(bank),water_level);
    assert!(cold.mobs.iter().all(|m|m.id!=931));
    println!("CREEPER_WATER_BANK_APP_OK actual_input=1 bank_once=1 source_preserved=1 fill_tick={fill} actual_frame=1 cold_save=1 no_replay=1");
    Ok(())
}
