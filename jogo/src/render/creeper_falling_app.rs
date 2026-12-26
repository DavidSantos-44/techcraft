//! Signed terminal proof for delayed dry sand/gravel support notices.
//! The candidate finds an actual edge fixture before the real input;
//! it never modifies the selected cells or terminal RNG outcome.
use super::*;
use crate::{block::{self as b,AIR,DIRT,STONE,BEDROCK,SAND,GRAVEL},
    creeper_game_block_commit::TerrainRule,creeper_game_effect::Power,creeper_game_loot::DropRule,
    creeper_game_block_effect as cells,falling_blocks::FallRecord,
    slime_spawn::{SchedulerRandom,NaturalDraws}};
use super::{creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};

pub fn creeper_falling_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-creeper-falling-terminal-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER FALLING TERMINAL DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let data_root=root.join("authored-proof-data");let dir=data_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}"}}]}}]}}"#);
    for(key,item)in [("stone","cobblestone"),("dirt","dirt"),("sand","sand"),("gravel","gravel")]{std::fs::write(dir.join(format!("{key}.json")),table(item)).map_err(|e|e.to_string())?;}
    let data=crate::vanilla_data::load_from_path(&data_root)?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("falling-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary dry falling terminal control",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("missing ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{for y in 244..256{a.world.set_block_quiet(IVec3::new(x,y,z),
        if y==244{BEDROCK}else if y==249{STONE}else{AIR});}}}
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    let center=Vec3::new(8.5,250.,8.5);
    let tick=a.native_clock.ok_or("native clock absent")?.simulated_ticks()+30;
    let select=|world:&World|{
        let mut rng=SchedulerRandom::for_chunk(world.seed^931,tick,ChunkPos::new(0,0));
        cells::select(Power::Ordinary,[8.5,250.,8.5],|p|cells::actual_cell(world,p),||rng.unit())
    };
    let mut chosen:Vec<(IVec3,BlockId)>=Vec::new();
    for id in [SAND,GRAVEL]{
        let mut found=None;
        'search:for y in 252..=254{for x in 6..=10{for z in 6..=10{
            let pos=IVec3::new(x,y,z);let grain=pos+IVec3::new(0,1,0);
            if a.world.get_block(pos)!=AIR||a.world.get_block(grain)!=AIR||chosen.iter().any(|(p,_)|p.x==x&&p.z==z){continue;}
            a.world.set_block_quiet(pos,DIRT);a.world.set_block_quiet(grain,id);
            let eligible=select(&a.world).is_some_and(|plan|
                plan.nonempty().any(|(p,_)|*p==pos)&&!plan.cells.iter().any(|(p,_)|*p==grain)
                &&chosen.iter().all(|(base,_)|plan.nonempty().any(|(p,_)|p==base)
                    &&!plan.cells.iter().any(|(p,_)|*p==*base+IVec3::new(0,1,0))));
            if eligible{found=Some(pos);break 'search;}
            a.world.set_block_quiet(pos,AIR);a.world.set_block_quiet(grain,AIR);
        }}}
        chosen.push((found.ok_or("could not construct actual surviving falling edge")?,id));
    }
    println!("CREEPER_FALLING_FIXTURE chosen={chosen:?} tick={tick}");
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
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual dry falling terminal refused")?;
    let grains:Vec<_>=chosen.iter().map(|(p,id)|(*p+IVec3::new(0,1,0),*id)).collect();
    let expected:std::collections::HashSet<_>=grains.iter().map(|(p,_)|*p).collect();
    assert_eq!(result.falling_scheduled.iter().copied().collect::<std::collections::HashSet<_>>(),expected);
    assert!(result.blocked&&a.mobs.iter().all(|m|m.id!=931));
    for (base,_) in &chosen{assert_eq!(a.world.get_block(*base),AIR);}
    for(p,id)in &grains{assert_eq!(a.world.get_block(*p),*id);}
    let now=a.falling.saved_records(&a.world).ok_or("pending falling archive absent")?;
    assert_eq!(now.len(),2);assert!(now.iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:2,paused:false,..})));
    assert!(a.drops.iter().all(|d|!matches!(d.stack.item,crate::item::ITEM_SAND|crate::item::ITEM_GRAVEL)));
    let drops=a.drops.clone();
    a.tick_falling(0.05);
    for(p,id)in &grains{assert_eq!(a.world.get_block(*p),*id);}
    assert!(a.falling.saved_records(&a.world).unwrap().iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:1,paused:false,..})));
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    assert!(a.creeper_tick_probe.is_none());assert_eq!(a.drops,drops);
    for(p,id)in &grains{assert_eq!(a.world.get_block(*p),*id);}
    let pending=a.falling.saved_records(&a.world).unwrap();assert_eq!(pending.len(),2);
    assert!(pending.iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:1,paused:false,..})));
    a.reset_streaming_around_player();a.tick_falling(0.05);
    assert_eq!(a.falling.active().len(),2);for(p,_)in &grains{assert_eq!(a.world.get_block(*p),AIR);}
    let flying=a.falling.saved_records(&a.world).unwrap();assert_eq!(flying.len(),2);
    assert!(flying.iter().all(|r|matches!(r,FallRecord::Flying{paused:false,..})));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    assert_eq!(a.falling.saved_records(&a.world).unwrap(),flying);
    a.reset_streaming_around_player();
    for _ in 0..120{a.tick_falling(0.05);}
    assert!(a.falling.active().is_empty()&&a.falling.saved_records(&a.world).unwrap().is_empty());
    assert_eq!(a.drops,drops);
    for(p,id)in &grains{
        let count=(245..=255).filter(|y|a.world.get_block(IVec3::new(p.x,*y,p.z))==*id).count();
        assert_eq!(count,1,"exactly one settled block, not an extra loot drop");
    }
    assert!(a.world.get_block(IVec3::new(8,244,8))==b::BEDROCK);
    println!("CREEPER_DRY_FALL_TERMINAL_APP_OK actual_input=1 surviving_notices=2 delay_two_ticks=1 pending_cold=1 flying_cold=1 settled_once=2 no_falling_item_drop=1");
    Ok(())
}
