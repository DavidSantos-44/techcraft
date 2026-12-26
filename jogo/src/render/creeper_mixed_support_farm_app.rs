//! Signed combined terminal witness: actual juvenile/adult farm bodies
//! and dry directional attachments publish together or not at all.
use super::*;
use crate::{
    block::{self as b,AIR,DIRT,SAND,STONE,TORCH},
    creeper_game_block_commit::TerrainRule,creeper_game_damage::FarmReceiver,
    creeper_game_effect::Power,creeper_game_loot::DropRule,
    creeper_torch_support::RemovalKind,damage_window::DamageWindow,
    slime_spawn::SchedulerRandom,
};
use super::{creeper_farm_app::FarmScope,creeper_terminal_app::TerminalEffects,creeper_tick_app::Probe};
use std::collections::BTreeMap;

pub fn creeper_mixed_support_farm_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-creeper-mixed-support-farm-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER MIXED SUPPORT FARM DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let data_root=root.join("authored-proof-data");
    let dir=data_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for (key,item,count) in [("stone","cobblestone",1),("dirt","dirt",1),("torch","torch",16),("ladder","ladder",16)]{
        std::fs::write(dir.join(format!("{key}.json")),table(item,count)).map_err(|e|e.to_string())?;
    }
    let data=crate::vanilla_data::load_from_path(&data_root)?;
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("mixed-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary Creeper mixed support and farm",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("missing ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(9.5,250.,8.5));a.player.on_ground=true;a.reset_streaming_around_player();
    a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{for y in 244..255{a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});}}}
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    let center=Vec3::new(8.5,250.,8.5);
    let mut cow=Mob::new(MobKind::Cow,Vec3::new(11.5,250.,8.5),101);cow.make_juvenile();cow.farm_kept=true;
    let mut sheep=Mob::new(MobKind::Sheep,Vec3::new(8.5,250.,11.5),103);sheep.farm_kept=true;sheep.restore_sheared(true);
    let mut pig=Mob::new(MobKind::Pig,Vec3::new(14.3,250.,8.5),105);pig.make_juvenile();pig.farm_kept=true;
    let mut rabbit=Mob::new(MobKind::Rabbit,Vec3::new(9.5,250.,10.5),107);rabbit.make_juvenile();rabbit.farm_kept=true;rabbit.health=1.;
    assert!(!cow.source_farm_dimensions_selected());assert_eq!(cow.visual_scale(),0.55);
    for m in [&mut cow,&mut pig,&mut rabbit]{assert!(m.select_source_farm_dimensions());assert_eq!(m.visual_scale(),0.5);}
    a.mobs.extend([cow,sheep,pig,rabbit]);
    let scope=FarmScope{receivers:[cow,sheep,pig,rabbit].iter().map(|m|(m.id,FarmReceiver::fresh_observed(m))).collect(),
        catalog:Some(crate::creeper_farm_loot::signed_process_fixture()?),do_mob_loot:true,
        observed_fire:BTreeMap::from([(cow.id,false),(sheep.id,false),(pig.id,false),(rabbit.id,false)]),
        health_witness:[cow,sheep,pig,rabbit].iter().map(|m|(m.id,m.health.to_bits())).collect(),invalidated:false};
    let mut effects=TerminalEffects::new(TerrainRule::Change);effects.farm=Some(scope);effects.torch_support=true;
    a.creeper_tick_probe=Some(Probe::for_room(931,effects));
    a.survival.inventory.selected=8;a.survival.inventory.slots[8]=None;
    fn look(a:&mut App,m:Mob){
        let d=m.pos+Vec3::new(0.,m.def().height*0.5,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
    }
    // Actual hand hits a previously wounded juvenile. No legacy drops,
    // XP or receiver remain, including after the next accepted hit.
    look(&mut a,rabbit);assert!(a.attack_tick());assert!(a.mobs.iter().all(|m|m.id!=107));assert!(a.drops.is_empty()&&a.orbs.is_empty());
    a.attack_cooldown=0.;look(&mut a,cow);assert!(a.attack_tick());
    assert_eq!(a.mobs.iter().find(|m|m.id==101).unwrap().health,cow.health-1.);
    let mut probe=a.creeper_tick_probe.take().unwrap();
    let scope=probe.effects.as_mut().unwrap().farm.as_mut().unwrap();
    assert!(!scope.receivers.contains_key(&107));assert_eq!(scope.receivers[&101].recent.loot_player_credit(),Some(true));
    assert_eq!(scope.receivers[&101].window.last_hurt(),1.);

    for x in 6..=10{for z in 6..=10{a.world.set_block_quiet(IVec3::new(x,249,z),DIRT);}}
    let posts=[IVec3::new(8,250,7),IVec3::new(9,250,9)];
    for p in posts{a.world.set_block_quiet(p,DIRT);a.world.set_block_quiet(p+IVec3::new(0,1,0),TORCH);}
    let ladders=[
        (IVec3::new(7,250,7),b::LADDER_WEST),(IVec3::new(9,250,7),b::LADDER_EAST),
        (IVec3::new(8,250,6),b::LADDER_NORTH),(IVec3::new(8,250,9),b::LADDER_WEST),
        (IVec3::new(10,250,9),b::LADDER_EAST),(IVec3::new(9,250,10),b::LADDER_SOUTH),
    ];
    for (p,id) in ladders {a.world.set_block_quiet(p,id);assert!(crate::building::ladder_supported(&a.world,p));}
    for (x,z) in [(7,9),(8,10),(9,8)]{a.world.set_block_quiet(IVec3::new(x,250,z),TORCH);}
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    let hp=a.survival.health;let before:Vec<_>=a.mobs.iter().map(|m|(m.id,m.health,m.vel)).collect();
    let prior=scope.receivers.clone();let mut window=DamageWindow::default();
    // Unproved falling neighbor invalidates the whole staged transaction.
    let unknown=posts[0]+IVec3::new(0,1,0);
    #[cfg(not(feature="qa-creeper-falling-support"))] let unsupported=SAND;
    #[cfg(feature="qa-creeper-falling-support")] let unsupported=b::DRAGON_EGG;
    a.world.set_block_quiet(unknown,unsupported);
    assert!(a.apply_creeper_terminal_inner(931,center,3,11,&mut window,TerrainRule::Change,
        Some((&data,DropRule::Decay(Power::Ordinary))),Some(&mut *scope),true).is_none());
    assert_eq!(a.world.get_block(unknown),unsupported);assert_eq!(a.world.get_block(posts[0]),DIRT);
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.health,m.vel)).collect::<Vec<_>>(),before);
    assert_eq!(scope.receivers,prior);assert_eq!(a.survival.health,hp);assert_eq!(window,DamageWindow::default());
    assert!(a.drops.is_empty()&&a.orbs.is_empty());
    a.world.set_block_quiet(unknown,TORCH);

    let mut source=Mob::new(MobKind::Creeper,center,931);
    let mut rng=SchedulerRandom::for_chunk(201,12,ChunkPos::new(0,0));assert!(crate::creeper_finalize::apply(&mut source,&mut rng));
    source.positive_ordinary_spawn();assert!(source.begin_native_creeper_room(1));a.mobs.push(source);
    probe.effects.as_mut().unwrap().loot=Some((data,DropRule::Decay(Power::Ordinary)));
    a.creeper_tick_probe=Some(probe);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_SHIELD,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert!(a.mobs.iter().any(|m|m.id==931));assert!(a.drops.is_empty()&&a.orbs.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual mixed terminal refused")?;
    let farm=result.farm.as_ref().ok_or("actual farm receipt absent")?;
    assert_eq!(farm.deaths,vec![101,103]);assert_eq!(farm.struck,vec![101,103,105]);assert_eq!(farm.drops,1);assert_eq!(farm.xp_points,0);
    assert!(result.blocked&&a.survival.health==hp);assert!(a.orbs.is_empty());
    assert!(a.mobs.iter().all(|m|!matches!(m.id,101|103|107|931)));
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_RAW_MUTTON).count(),1);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_RAW_BEEF).count(),0);
    let live=a.mobs.iter().find(|m|m.id==105).ok_or("surviving juvenile absent")?;
    let remaining=live.health;assert!(live.is_juvenile()&&remaining>0.&&remaining<pig.health);
    let removals=result.support.as_ref().ok_or("actual support receipt absent")?;
    let indirect_ladders=removals.iter().filter(|r|r.kind==RemovalKind::LostSupport&&b::ladder_facing(r.block).is_some()).count();
    assert!(indirect_ladders>0,"expected actual indirect ladder: {removals:?}");
    let ladder_count=a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_LADDER).map(|d|usize::from(d.stack.count)).sum::<usize>();
    assert!(ladder_count>=16*indirect_ladders);
    assert_eq!(result.destroyed,removals.iter().map(|r|(r.pos,r.block)).collect::<Vec<_>>());
    for (p,id) in ladders {if a.world.get_block(p)==id{assert!(crate::building::ladder_supported(&a.world,p));}}
    let removed=result.destroyed.clone();let drops=a.drops.clone();
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);assert!(a.orbs.is_empty());
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.drops,drops);assert!(cold.orbs.is_empty()&&cold.creeper_tick_probe.is_none());
    assert!(cold.mobs.iter().all(|m|!matches!(m.id,101|103|107|931)));
    let survivor=cold.mobs.iter().find(|m|m.id==105).ok_or("cold juvenile missing")?;
    assert!(survivor.is_juvenile());assert_eq!(survivor.health,remaining);
    // Ordinary cold restore never manufactures the signed geometry marker.
    assert!(!survivor.source_farm_dimensions_selected());assert_eq!(survivor.visual_scale(),0.55);
    for (p,_) in removed{assert_eq!(cold.world.get_block(p),AIR);}
    println!("CREEPER_MIXED_SUPPORT_FARM_APP_OK actual_melee_juvenile=1 juvenile_no_xp_or_loot=1 adult_drop_once=1 juvenile_survivor=1 indirect_ladders={indirect_ladders} synthetic_ladder_count={ladder_count} atomic_unknown=1 shield=1 cold_save=1 ordinary_geometry_unchanged=1 no_replay=1");
    Ok(())
}
