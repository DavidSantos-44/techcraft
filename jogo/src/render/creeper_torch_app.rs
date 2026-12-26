//! Signed ordinary-App proof for the standing torch support transaction.
//! All loot fixtures here are authored solely for disposable validation.
use super::*;
use crate::{block::{AIR,STONE,DIRT,TORCH},creeper_game_block_commit::TerrainRule,
    creeper_game_effect::Power,creeper_game_loot::DropRule,
    creeper_torch_support::RemovalKind,slime_spawn::SchedulerRandom};
use super::{creeper_tick_app::Probe,creeper_terminal_app::TerminalEffects};

pub fn creeper_torch_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-creeper-torch-terminal-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER TORCH TERMINAL DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let data_root=root.join("authored-proof-data");
    let dir=data_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    std::fs::write(dir.join("stone.json"),table("cobblestone",1)).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("dirt.json"),table("dirt",1)).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("torch.json"),table("torch",16)).map_err(|e|e.to_string())?;
    let data=crate::vanilla_data::load_from_path(&data_root)?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("torch-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary standing torch terminal control",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("missing ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{for y in 244..255{a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});}}}
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    let center=Vec3::new(8.5,250.,8.5);
    let torches=[(7,7),(8,7),(9,7),(7,9),(8,9),(9,9),(9,8),(8,6),(8,10)];
    // A lower-resistance floor patch makes both the attachments and
    // their actual supports eligible in the same ordinary plan. The
    // stone-only fixture selected only the central support, without a torch.
    for x in 6..=10{for z in 6..=10{a.world.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
    for (x,z) in torches{a.world.set_block_quiet(IVec3::new(x,250,z),TORCH);}
    let mut source=Mob::new(MobKind::Creeper,center,931);
    let mut rng=SchedulerRandom::for_chunk(201,12,ChunkPos::new(0,0));assert!(crate::creeper_finalize::apply(&mut source,&mut rng));
    source.positive_ordinary_spawn();assert!(source.begin_native_creeper_room(1));a.mobs.push(source);
    let mut effects=TerminalEffects::new(TerrainRule::Change);
    effects.torch_support=true;effects.loot=Some((data,DropRule::Decay(Power::Ordinary)));
    a.creeper_tick_probe=Some(Probe::for_room(931,effects));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_SHIELD,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert!(a.mobs.iter().any(|m|m.id==931));assert!(a.drops.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual support terminal refused")?;
    let removals=result.support.as_ref().ok_or("no support receipt")?;
    let indirect=removals.iter().filter(|r|r.kind==RemovalKind::LostSupport).count();
    assert!(indirect>0,"expected actual indirect support removals: {removals:?}");
    assert_eq!(result.destroyed,removals.iter().map(|r|(r.pos,r.block)).collect::<Vec<_>>());
    for r in removals{assert_eq!(a.world.get_block(r.pos),AIR);}
    let count=a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_TORCH).map(|d|usize::from(d.stack.count)).sum::<usize>();
    assert!(count>=16*indirect);
    for (x,z) in torches{let p=IVec3::new(x,250,z);if a.world.get_block(p)==TORCH{assert_eq!(a.world.get_block(IVec3::new(x,249,z)),DIRT);}}
    let removed=result.destroyed.clone();let drops=a.drops.clone();
    assert!(result.blocked);assert!(!a.mobs.iter().any(|m|m.id==931));
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);
    drop(a);let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.drops,drops);assert!(!cold.mobs.iter().any(|m|m.id==931));
    for (p,_) in removed{assert_eq!(cold.world.get_block(p),AIR);}
    println!("CREEPER_TORCH_APP_OK actual_native_input=1 indirect={indirect} torches_dropped={count} exact_receipt=1 no_orphan=1 cold_save=1 no_replay=1 signed_only=1");
    Ok(())
}
