use super::*;
#[cfg(feature="qa-goat-ordinary-horn-proof")]
pub fn goat_ordinary_horn_process_proof()->Result<(),String>{
    use crate::{block::{AIR,GRASS,STONE,DIRT},item::{ITEM_WHEAT,ITEM_GOAT_HORN},farm_save::FarmExtra};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-goat-ordinary-horn-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT GOAT ORDINARY HORN DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("goat-ordinary-horn-audio.cfg"))));
    let cp=ChunkPos::new(0,0);let p=Vec3::new(5.5,250.,8.5);
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.survival.mode=GameMode::Survival;
        a.player.on_ground=true;a.keys.clear();a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    let index=|a:&App|a.mobs.iter().position(|m|m.id==901&&m.kind==MobKind::Goat).unwrap();
    let horns=|a:&App|a.mobs[index(a)].goat_horns();
    let drop_count=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_GOAT_HORN).map(|d|u32::from(d.stack.count)).sum::<u32>();
    for (name,wall,expected,witness) in [
        ("Ordinary retained goat stone",STONE,1u8,"TECHCRAFT_GOAT_ORDINARY_STONE_WITNESS"),
        ("Ordinary retained goat dirt",DIRT,2u8,"TECHCRAFT_GOAT_ORDINARY_DIRT_WITNESS")
    ]{
        let mut a=build();
        if !a.create_world_with_proof(&worlds,name,209,GameMode::Survival,None)?{return Err(a.error_message.clone());}
        let entry=a.current_world.clone().ok_or("world absent")?;
        a.world.generate_area(cp,2);
        for x in 0..16{for z in 0..16{for y in 245..256{
            a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{GRASS}else{AIR});
        }}}
        a.world.relight_area(cp);
        a.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.55,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        setup(&mut a);a.mobs=vec![Mob::new(MobKind::Goat,p,901)];a.drops.clear();a.orbs.clear();
        assert_eq!(horns(&a),2);assert!(!a.mobs[index(&a)].farm_kept);
        a.survival.inventory.slots.fill(None);a.survival.inventory.selected=0;
        a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_WHEAT,1));
        // Existing actual feeding ray establishes the ordinary FARM carrier.
        a.use_right(true);
        assert!(a.mobs[index(&a)].farm_kept);
        assert_eq!(a.survival.inventory.count_item(ITEM_WHEAT),0);
        assert!(a.ordinary_armadillo_leash_allowed());
        let i=index(&a);a.mobs[i].set_goat_ram_cooldown(0.); // fixture clock only, no ram flag set
        a.player=Player::new(Vec3::new(12.5,250.,8.5));a.player.on_ground=true;
        // Actual legacy AI sees a clear target, starts preparation, then
        // a wall is introduced before contact. No selected stage nor fake terminal.
        for _ in 0..12{a.update(0.05);if a.mobs[index(&a)].goat_preparing(){break;}}
        assert!(a.mobs[index(&a)].goat_preparing(),"actual legacy AI did not prepare");
        for y in 250..=252{for z in 6..=10{a.world.set_block_quiet(IVec3::new(9,y,z),wall);}}
        let mut ran=false;
        for _ in 0..70{
            a.update(0.05);
            ran|=a.mobs[index(&a)].goat_ramming();
            if ran&&!a.mobs[index(&a)].goat_ramming(){break;}
        }
        assert!(ran,"actual legacy ram never started");
        assert!(!a.mobs[index(&a)].goat_ramming(),"actual legacy ram did not terminate");
        assert_eq!(horns(&a),expected,"source wall material");
        assert_eq!(drop_count(&a),u32::from(2-expected));
        assert!(a.save_game(),"{}",a.error_message);
        let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
        let rows=g.world.farm_records();assert_eq!(rows.len(),1);assert_eq!(rows[0].id,901);
        let saved=rows[0];assert!(matches!(saved.extra,Some(FarmExtra::Goat{horns,..}) if horns==expected));
        assert_eq!(g.world.drop_records().iter().filter(|d|d.stack.item==ITEM_GOAT_HORN).map(|d|u32::from(d.stack.count)).sum::<u32>(),u32::from(2-expected));
        if let Some(path)=std::env::var_os(witness){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
        drop(g);drop(a);
        let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
        assert_eq!(horns(&a),expected);assert_eq!(drop_count(&a),u32::from(2-expected));
        assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),vec![saved]);
        a.update(0.05);assert_eq!(horns(&a),expected);assert_eq!(drop_count(&a),u32::from(2-expected));
        assert_eq!(a.mobs.iter().filter(|m|m.id==901).count(),1);
        drop(a);
        let foreign=entry.dir.join("goat-horn-cena.cfg");
        std::fs::write(&foreign,b"foreign scope witness").map_err(|e|e.to_string())?;
        #[cfg(feature="qa-general81-ordinary-composite")]
        let foreign={
            // The named horn room now has a signed loader. An invalid
            // marker refuses cold load and keeps the original save exact.
            let before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
            let mut refused=build();refused.current_world=Some(entry.clone());
            assert!(refused.load_save_from(&entry.save_path).is_err());
            assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,before);
            drop(refused);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
            let foreign=entry.dir.join("foreign-ordinary-cena.cfg");
            std::fs::write(&foreign,b"foreign scope witness").map_err(|e|e.to_string())?;
            foreign
        };
        #[cfg(feature="qa-general81-ordinary-composite")]
        let foreign_before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
        let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
        assert!(!a.ordinary_armadillo_leash_allowed());drop(a);
        std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
        #[cfg(feature="qa-general81-ordinary-composite")]
        assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,foreign_before);
    }
    println!("GOAT_ORDINARY_HORN_OK ordinary_feed_ray=1 actual_legacy_prepare_ram=1 stone_horn1=1 dirt_horn2=1 atomic_drop=1 cold_two=1 no_replay=1 foreign_scope_off=1 wild_unchanged=1 no_new_format=1");
    Ok(())
}
#[cfg(all(test,not(feature="qa-goat-ordinary-horn")))]
#[test]
fn goat_ordinary_horn_previous_reader_accepts(){
    use crate::{item::ITEM_GOAT_HORN,farm_save::FarmExtra};
    let mut n=0;
    for (key,expected) in [("TECHCRAFT_GOAT_ORDINARY_STONE_WITNESS",1u8),("TECHCRAFT_GOAT_ORDINARY_DIRT_WITNESS",2u8)]{
        let Some(path)=std::env::var_os(key)else{continue;};
        let g=save::load_game(Path::new(&path)).unwrap();
        let rows=g.world.farm_records();assert_eq!(rows.len(),1);assert_eq!(rows[0].id,901);
        assert!(matches!(rows[0].extra,Some(FarmExtra::Goat{horns,..}) if horns==expected));
        assert_eq!(g.world.drop_records().iter().filter(|d|d.stack.item==ITEM_GOAT_HORN).map(|d|u32::from(d.stack.count)).sum::<u32>(),u32::from(2-expected));
        n+=1;
    }
    if n>0{assert_eq!(n,2);println!("GOAT_ORDINARY_HORN_PREVIOUS_READER_OK native_FARM_ALG1=2 ground_exact=1 no_new_format=1");}
}
