//! Signed actual input/terminal witness for dry single-ground plants.
//! The authored fixture is not the Java loot distribution. The optional
//! exact source data witness must be supplied by the caller, never fetched.
use super::*;
use crate::{
    block::{self as b,AIR,DIRT,STONE},creeper_game_block_commit::TerrainRule,
    creeper_game_effect::Power,creeper_game_loot::DropRule,
    creeper_torch_support::RemovalKind,damage_window::DamageWindow,
    slime_spawn::SchedulerRandom,
};
use super::{creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};

pub fn creeper_plant_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-creeper-plant-terminal-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER PLANT TERMINAL DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let data_root=root.join("authored-proof-data");
    let dir=data_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for (key,item,count) in [
        ("stone","cobblestone",1),("dirt","dirt",1),("poppy","poppy",16),("dandelion","dandelion",16),
        ("oak_sapling","oak_sapling",16),("birch_sapling","birch_sapling",16),("short_grass","short_grass",16),
    ]{std::fs::write(dir.join(format!("{key}.json")),table(item,count)).map_err(|e|e.to_string())?;}
    let source_path=std::env::var_os("TECHCRAFT_PLANT_REFERENCE_JAR").map(std::path::PathBuf::from);
    let source_reference=source_path.is_some();
    let data_path=source_path.as_deref().unwrap_or(&data_root);
    let ordinary=crate::vanilla_data::load_from_path(data_path)?;
    let data=crate::vanilla_data::load_native_plant_support_from_path(data_path)?;
    assert!(!ordinary.plant_support_catalog()&&data.plant_support_catalog());
    assert_eq!(crate::vanilla_loot::block_vanilla_id(b::TALL_GRASS),Some("tall_grass"));
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("plant-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary dry plant terminal control",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("missing ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{for y in 244..255{a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});}}}
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    let center=Vec3::new(8.5,250.,8.5);
    let plants=[
        (7,7,b::FLOWER),(8,7,b::DANDELION),(9,7,b::SAPLING),
        (7,9,crate::betula::SAPLING),(8,9,b::TALL_GRASS),(9,9,b::FLOWER),
        (9,8,b::SAPLING),(8,6,crate::betula::SAPLING),(8,10,b::DANDELION),
    ];
    for x in 6..=10{for z in 6..=10{a.world.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
    for (x,z,id) in plants{a.world.set_block_quiet(IVec3::new(x,250,z),id);}
    let hp=a.survival.health;let mut window=DamageWindow::default();
    // A standard data catalog cannot borrow the exact selected plant
    // mapping, even if some of its flowers happen to have valid loot.
    assert!(a.apply_creeper_terminal_inner(931,center,3,11,&mut window,TerrainRule::Change,
        Some((&ordinary,DropRule::Decay(Power::Ordinary))),None,true).is_none());
    assert_eq!(a.survival.health,hp);assert_eq!(window,DamageWindow::default());assert!(a.drops.is_empty());
    // Unsupported original soil refuses the full transaction before
    // player damage, terrain updates or drops can be published.
    let invalid=IVec3::new(8,249,7);a.world.set_block_quiet(invalid,STONE);
    assert!(a.apply_creeper_terminal_inner(931,center,3,11,&mut window,TerrainRule::Change,
        Some((&data,DropRule::Decay(Power::Ordinary))),None,true).is_none());
    assert_eq!(a.world.get_block(invalid),STONE);assert_eq!(a.world.get_block(IVec3::new(8,250,7)),b::DANDELION);
    assert_eq!(a.survival.health,hp);assert_eq!(window,DamageWindow::default());assert!(a.drops.is_empty());
    a.world.set_block_quiet(invalid,DIRT);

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
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual plant terminal refused")?;
    let removals=result.support.as_ref().ok_or("no support receipt")?;
    let plant_kind=|id|plants.iter().any(|&(_,_,p)|p==id);
    let indirect=removals.iter().filter(|r|r.kind==RemovalKind::LostSupport&&plant_kind(r.block)).count();
    assert!(indirect>0,"expected actual indirect plant support removal: {removals:?}");
    assert_eq!(result.destroyed,removals.iter().map(|r|(r.pos,r.block)).collect::<Vec<_>>());
    for r in removals{assert_eq!(a.world.get_block(r.pos),AIR);}
    for (x,z,id) in plants{if a.world.get_block(IVec3::new(x,250,z))==id{assert_eq!(a.world.get_block(IVec3::new(x,249,z)),DIRT);}}
    let expected=[
        (b::FLOWER,crate::item::ITEM_FLOWER),(b::DANDELION,crate::dye_palette::DANDELION_ITEM),
        (b::SAPLING,crate::item::ITEM_SAPLING),(crate::betula::SAPLING,crate::betula::ITEM_SAPLING),
        (b::TALL_GRASS,if source_reference{crate::item::ITEM_SEEDS}else{crate::item::ITEM_TALL_GRASS}),
    ];
    for (block,item) in expected{
        let attached=removals.iter().filter(|r|r.block==block&&r.kind==RemovalKind::LostSupport).count();
        let count=a.drops.iter().filter(|d|d.stack.item==item).map(|d|usize::from(d.stack.count)).sum::<usize>();
        if !source_reference{assert!(count>=16*attached);}
        else if block!=b::TALL_GRASS{assert!(count>=attached);}
        assert!(count<=removals.iter().filter(|r|r.block==block).count()*if source_reference{1}else{16});
    }
    if source_reference{assert!(a.drops.iter().all(|d|d.stack.item!=crate::item::ITEM_TALL_GRASS));}
    assert!(result.blocked&&a.survival.health==hp);assert!(!a.mobs.iter().any(|m|m.id==931));
    let removed=result.destroyed.clone();let drops=a.drops.clone();
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);
    drop(a);let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.drops,drops);assert!(!cold.mobs.iter().any(|m|m.id==931));
    for (p,_) in removed{assert_eq!(cold.world.get_block(p),AIR);}
    assert!(cold.creeper_tick_probe.is_none());
    println!("CREEPER_PLANT_TERMINAL_APP_OK source_reference={} actual_input=1 indirect={indirect} ordinary_catalog_refused=1 invalid_ground_atomic=1 exact_receipt=1 no_orphan=1 cold_save=1 no_replay=1 signed_only=1",u8::from(source_reference));
    Ok(())
}
