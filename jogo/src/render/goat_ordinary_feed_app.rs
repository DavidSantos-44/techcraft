use super::*;
#[cfg(feature="qa-goat-ordinary-juvenile-feed-proof")]
pub fn goat_ordinary_feed_process_proof()->Result<(),String>{
    use crate::{block::{AIR,GRASS},breeding::{AnimalAge,COURTSHIP_TICKS},farm_save::FarmExtra,item::ITEM_WHEAT};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-goat-ordinary-feed-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT GOAT ORDINARY FEED DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("goat-ordinary-feed-audio.cfg"))));
    let cp=ChunkPos::new(0,0);let p=Vec3::new(5.5,250.,5.5);let q=Vec3::new(7.,250.,5.5);
    let child_pos=Vec3::new(7.5,250.,11.5);
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;
        a.player.on_ground=true;a.keys.clear();a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    let aim=|a:&mut App,pos:Vec3,height:f32|{
        a.player=Player::new(pos+Vec3::new(0.,0.,2.5));
        a.player.on_ground=true;
        let d=pos+Vec3::new(0.,height,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary food-born goat",209,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{GRASS}else{AIR});
    }}}
    a.world.relight_area(cp);
    aim(&mut a,p,0.65);setup(&mut a);
    a.mobs=vec![Mob::new(MobKind::Goat,p,901),Mob::new(MobKind::Goat,q,903)];
    a.drops.clear();a.orbs.clear();a.survival.mode=GameMode::Survival;
    a.survival.inventory.slots.fill(None);a.survival.inventory.selected=0;
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_WHEAT,5));
    assert!(a.ordinary_armadillo_world());
    for (pos,id) in [(p,901),(q,903)]{
        aim(&mut a,pos,0.65);
        assert!(nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).is_some_and(|(i,_)|a.mobs[i].id==id));
        a.use_right(true);
        assert!(a.mobs.iter().find(|m|m.id==id).unwrap().farm_kept);
    }
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),3);
    assert_eq!(a.mobs.len(),2);
    // Real existing contact/courtship scheduler, not a fabricated child.
    for _ in 0..COURTSHIP_TICKS-1{a.farm_clock+=1;a.tick_livestock_births();}
    assert_eq!(a.mobs.len(),2);
    a.farm_clock+=1;a.tick_livestock_births();
    assert_eq!(a.mobs.len(),3);
    let child=a.mobs.iter().find(|m|m.is_juvenile()).ok_or("actual ordinary birth missing")?;
    let id=child.id;
    assert!(child.ordinary_bred_goat_juvenile());
    assert!(!child.egg_spawned()&&child.goat_source_traits_for_age(true).is_none());
    let remaining=|m:&Mob,now:u64| match m.breeding{AnimalAge::Juvenile{until}=>until-now,_=>0};
    assert_eq!(remaining(child,a.farm_clock),24000);
    // Preserve legacy horn/damage state. This slice only fixes food/age.
    let horns=child.goat_horns();let screaming=child.goat_screaming();let damage=child.def().damage;
    let index=|a:&App|a.mobs.iter().position(|m|m.id==id).expect("born ordinary goat");
    let i=index(&a);a.mobs[i].pos=child_pos;
    aim(&mut a,child_pos,0.30);
    assert!(nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).is_some_and(|(i,_)|a.mobs[i].id==id));
    let stock=a.survival.inventory.held().unwrap();
    let mut invalid=stock;invalid.count=0;
    a.survival.inventory.slots[0]=Some(invalid);
    let age_before=a.mobs[index(&a)].breeding;
    a.use_right(true);
    assert_eq!(a.mobs[index(&a)].breeding,age_before);
    assert_eq!(a.survival.inventory.slots[0],Some(invalid));
    a.survival.inventory.slots[0]=Some(stock);
    a.use_right(false);assert_eq!(a.mobs[index(&a)].breeding,age_before);
    a.use_right(true);
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),21600);
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),2);
    assert_eq!(a.mobs[index(&a)].goat_horns(),horns);
    assert_eq!(a.mobs[index(&a)].def().damage,damage);
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    let rows=g.world.farm_records();assert_eq!(rows.len(),3);
    let child_row=*rows.iter().find(|r|r.id==id).unwrap();
    assert_eq!(child_row.juvenile_ticks,21600);
    assert_eq!(child_row.extra,Some(FarmExtra::Goat{horns,screaming}));
    let encoded=crate::farm_save::encode(&rows).map_err(|e|format!("{e:?}"))?;
    if let Some(path)=std::env::var_os("TECHCRAFT_GOAT_ORDINARY_FEED_JUVENILE"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    // Existing unknown marker: ordinary feed must refuse after cold load
    // while preserving the old legacy juvenile and save bytes.
    let foreign=entry.dir.join("foreign-ordinary-cena.cfg");
    let bytes=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    std::fs::write(&foreign,b"foreign scope witness").map_err(|e|e.to_string())?;
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert!(!a.ordinary_armadillo_world());
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.30);
    a.use_right(true);
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),21600);
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),2);
    drop(a);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,bytes);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert!(a.ordinary_armadillo_world());
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),21600);
    assert_eq!(crate::farm_save::encode(&a.world.farm_records()).map_err(|e|format!("{e:?}"))?,encoded);
    assert_eq!(a.mobs[index(&a)].goat_horns(),horns);
    assert_eq!(a.mobs[index(&a)].def().damage,damage);
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),2);
    a.toggle_mode();assert!(a.survival.mode.is_creative());
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.30);
    a.use_right(true);
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),19440);
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),2);
    let until=match a.mobs[index(&a)].breeding{AnimalAge::Juvenile{until}=>until,_=>unreachable!()};
    a.farm_clock=until-1;a.tick_livestock_births();
    assert!(a.mobs[index(&a)].is_juvenile());
    assert!(a.update_world_if_playing(0.05));
    assert!(!a.mobs[index(&a)].is_juvenile());
    assert_eq!(a.mobs[index(&a)].goat_horns(),horns);
    assert_eq!(a.mobs[index(&a)].def().damage,damage);
    assert_eq!(a.mobs[index(&a)].goat_screaming(),screaming);
    assert!(a.mobs[index(&a)].goat_source_traits_for_age(false).is_none());
    assert_eq!(a.mobs.iter().filter(|m|m.id==id).count(),1);
    assert!(a.save_game(),"{}",a.error_message);
    if let Some(path)=std::env::var_os("TECHCRAFT_GOAT_ORDINARY_FEED_ADULT"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert!(!a.mobs[index(&a)].is_juvenile());
    assert_eq!(a.mobs[index(&a)].goat_horns(),horns);
    assert_eq!(a.mobs[index(&a)].def().damage,damage);
    assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),2);
    for _ in 0..12{assert!(a.update_world_if_playing(0.05));}
    assert_eq!(a.mobs.iter().filter(|m|m.id==id).count(),1);
    assert_eq!(a.mobs[index(&a)].goat_horns(),horns);
    assert!(a.drops.iter().all(|d|d.stack.item!=crate::item::ITEM_GOAT_HORN));
    println!("GOAT_ORDINARY_FEED_OK parent_rays=2 actual_birth=1 survival_debit=1 creative_no_debit=1 malformed_refused=1 held_repeat_refused=1 ages_24000_21600_19440=1 cold_FARM=2 age_boundary=1 old_traits_unchanged=1 foreign_refused=1 no_replay=1 no_new_format=1");
    Ok(())
}

#[cfg(all(test,not(feature="qa-goat-ordinary-juvenile-feed")))]
#[test]
fn goat_ordinary_feed_prior_reader_actual_farm(){
    use crate::farm_save::FarmExtra;
    let mut first=None;let mut n=0;
    for (key,ticks) in [("TECHCRAFT_GOAT_ORDINARY_FEED_JUVENILE",21600),("TECHCRAFT_GOAT_ORDINARY_FEED_ADULT",0)]{
        let Some(path)=std::env::var_os(key)else{continue;};
        let g=save::load_game(Path::new(&path)).unwrap();
        let rows=g.world.farm_records();assert_eq!(rows.len(),3);
        let child=rows.iter().find(|r|r.id>>63!=0).unwrap();
        assert_eq!(child.juvenile_ticks,ticks);
        assert!(matches!(child.extra,Some(FarmExtra::Goat{..})));
        if let Some((id,extra))=first{assert_eq!((child.id,child.extra),(id,extra));}
        else{first=Some((child.id,child.extra));}
        let bytes=crate::farm_save::encode(&rows).unwrap();
        let (round,consumed)=crate::farm_save::decode(&bytes).unwrap();
        assert_eq!(consumed,bytes.len());let mut ordered=rows.clone();ordered.sort_unstable_by_key(|r|r.id);assert_eq!(round,ordered);
        assert_eq!(crate::farm_save::encode(&round).unwrap(),bytes);n+=1;
    }
    if n==0{return;}assert_eq!(n,2);assert!(first.is_some());
    println!("GOAT_ORDINARY_FEED_PREVIOUS_READER_OK actual_legacy_FARM=2 byte_reencode=1 unchanged_traits=1");
}
