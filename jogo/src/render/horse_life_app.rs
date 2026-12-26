//! Ordinary disposable App proof: real inventory feed and native lifetime,
//! not yet natural reproduction or juvenile collision routing.
use super::*;
use crate::{horse::HorseRecord,horse_breeding::{Archive,Record,Life,Phenotype,Attributes}};
pub(super) fn ordinary_path(path:&Path)->bool{
    java_end_runtime::ordinary_path(path)&&path.parent().is_some_and(|d|{
        d.file_name().and_then(|n|n.to_str()).is_some_and(|n|!n.starts_with("qa-"))
            &&std::fs::read_dir(d).is_ok_and(|mut rows|rows.all(|r|r.is_ok_and(|e|!e.file_name().to_string_lossy().starts_with("qa-"))))
    })
}
pub fn horse_life_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-horse-life-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT HORSE LIFE DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("horse-life-audio.cfg"))));
    let seed=if cfg!(feature="qa-horse-spawn-native"){7}else{199};
    if !a.create_world_with_proof(&worlds,"Ordinary horse life",seed,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("New world absent")?;a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.mobs.clear();
    #[cfg(feature="qa-horse-spawn-native")]
    {
        assert!(a.horses.native_spawn_active());
        // A real natural chunk, not a hand-placed grass fixture.
        // Select a generated candidate that has a valid first site, then
        // reach it via the same prime/stream insertion used by the App.
        let (chunk,at)=crate::horse::qa_generated_spawn_candidate(seed).ok_or("No generated horse candidate")?;
        let at=at+Vec3::new(0.,2.,0.);
        a.player=Player::new(at);a.reset_streaming_around_player();
        let generated:Vec<_>=a.horses.records().iter().filter(|h|ChunkPos::from_world(h.pos.block_pos().x,h.pos.block_pos().z)==chunk)
            .map(|h|h.id).collect();assert!(!generated.is_empty());
        for id in &generated{let native=a.horses.native_record(*id).expect("Actual spawn without native traits");
            assert!(native.phenotype.valid());}
        let first=a.horses.native_archive().unwrap();
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let mut reopened=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("horse-life-audio.cfg"))));
        reopened.current_world=Some(entry.clone());reopened.load_save_from(&entry.save_path)?;
        assert!(reopened.horses.native_spawn_active());
        for record in first.records{assert_eq!(reopened.horses.native_record(record.id),Some(&record));}
        let before=reopened.horses.records().len();reopened.horses.spawn_chunk(&reopened.world,chunk);
        assert_eq!(before,reopened.horses.records().len());
        println!("HORSE_NATIVE_SPAWN_APP_OK fresh_world=1 generated_chunk=1 native_rows={} cold_reopen=1 duplicate=0",generated.len());
        // The following existing deliberately staged tests own their
        // horse rows. Don't let unrelated chunk arrivals contaminate them.
        reopened.horses.set_native_spawn(false);
        a=reopened;a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.mobs.clear();
    }
    for x in 1..10{for z in 1..10{
        a.world.set_block_quiet(IVec3::new(x,249,z),crate::block::STONE);
        for y in 250..254{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let horse=|id,z,tamed|HorseRecord{id,pos:Vec3::new(5.5,250.,z),yaw:0.,temper:3,tamed,saddled:false,health:20.,armor:None};
    let baby=horse(51,2.5,false);let adult=horse(53,7.5,true);
    let rec=|id,age|Record{id,life:Life{age,love:0},phenotype:Phenotype{color:4,markings:2},attributes:Attributes{health:24.,jump_strength:0.65,movement_speed:0.18}};
    let original=Archive{records:vec![rec(51,-41),rec(53,0)],phase:0.};
    assert!(a.horses.restore(&[baby,adult])&&a.horses.restore_native(Some(original.clone())));
    fn aim(a:&mut App,z:f32){
        a.player=Player::new(Vec3::new(2.5,250.,z));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=-0.16;a.player.on_ground=true;
    }
    aim(&mut a,2.5);a.reset_streaming_around_player();
    assert!(!a.horses.board(&a.world,51,a.player.pos));assert!(!a.horses.equip_saddle(51));
    a.survival=SurvivalState::new();a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_WHEAT,3));
    a.update(0.02);let partial=a.horses.native_archive().unwrap();assert_eq!(partial.records,original.records);assert!(partial.phase>0.);
    assert!(a.save_game(),"{}",a.error_message);
    let witness=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(crate::save::save_version_of(&witness),Some(u32::from_le_bytes(*b"HLF1")));
    let open=||->Result<Box<App>,String>{
        let mut b=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("horse-life-audio.cfg"))));
        b.current_world=Some(entry.clone());b.load_save_from(&entry.save_path)?;
        #[cfg(feature="qa-horse-spawn-native")] b.horses.set_native_spawn(false);
        b.eco=None;b.eco_texto=None;b.screen=ShellScreen::Playing;b.mobs.clear();Ok(b)
    };
    drop(a);let mut a=open()?;assert_eq!(a.horses.native_archive(),Some(partial));a.update(0.03);
    assert_eq!(a.horses.native_record(51).unwrap().life.age,-40);
    aim(&mut a,2.5);
    #[cfg(feature="qa-horse-body-native")]
    {
        assert_eq!(a.horses.native_visual(51),Some((0.5,4,2)));
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),None);
        a.player.pitch=-0.40;
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(51));
    }
    a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_WHEAT),2);
    assert_eq!(a.horses.native_record(51).unwrap().life.age,0);
    let body=a.horses.records().iter().find(|h|h.id==51).unwrap();assert_eq!((body.health,body.temper),(22.,6));
    #[cfg(feature="qa-horse-body-native")]
    {
        aim(&mut a,2.5);
        assert_eq!(a.horses.native_visual(51),Some((1.,4,2)));
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(51));
        println!("HORSE_NATIVE_BODY_APP_OK baby_high_miss=1 low_hit=1 mature_high_hit=1 phenotype_retained=1");
    }
    // A real golden carrot first heals and enters love, then a second
    // full-health in-love use cannot duplicate/reset it or spend food.
    aim(&mut a,7.5);a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_GOLDEN_CARROT,3));
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),2);
    let body=a.horses.records().iter().find(|h|h.id==53).unwrap();assert_eq!((body.health,body.temper),(24.,8));
    assert_eq!(a.horses.native_record(53).unwrap().life.love,600);
    a.use_right(true);assert_eq!(a.horses.native_record(53).unwrap().life.love,600);
    assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),2);
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert_eq!(a.horses.native_record(53).unwrap().life.love,600);
    a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.native_record(53).unwrap().life.love,599);
    #[cfg(feature="qa-slime-occupation-native")]
    let occupation=a.world.engine_occupation.clone().expect("known actual ordinary occupation");
    #[cfg(feature="qa-slime-occupation-native")]
    assert!(occupation.known()&&!occupation.records().is_empty()&&occupation.sampled_ticks()==a.native_clock.unwrap().simulated_ticks());
    let expected=a.horses.native_archive().unwrap();assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
    #[cfg(feature="qa-slime-occupation-native")]
    {
        assert_eq!(a.world.engine_occupation,Some(occupation));
        println!("HORSE_SLIME_COHORT_APP_OK ordinary=1 actual_ticks=1 horse_and_occupation_reopen=1");
    }
    assert_eq!(a.horses.native_archive(),Some(expected));assert_eq!(a.horses.native_record(53).unwrap().life.love,599);
    #[cfg(feature="qa-horse-birth-native")]
    {
        let mut a=a;
        // Two real full-health tamed parents placed on the clear disposable
        // floor. Inventory input, resident ticks, and save are the normal App path.
        let mut p=horse(61,4.5,true);p.health=24.;
        let mut q=horse(63,6.5,true);q.health=24.;
        let first=rec(61,0);let mut second=rec(63,0);second.phenotype=Phenotype{color:2,markings:4};
        assert!(a.horses.restore(&[p,q])&&a.horses.restore_native(Some(Archive{records:vec![first,second],phase:0.})));
        a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_GOLDEN_CARROT,3));
        a.orbs.clear();aim(&mut a,4.5);a.use_right(true);aim(&mut a,6.5);a.use_right(true);
        assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),1);
        for id in [61,63]{assert_eq!(a.horses.native_record(id).unwrap().life.love,600);}
        for _ in 0..59{assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.native_archive().unwrap().records.len(),2);}
        a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));
        a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));
        let archive=a.horses.native_archive().unwrap();assert_eq!(archive.records.len(),3);
        let child=archive.records.iter().find(|r|r.id!=61&&r.id!=63).unwrap();
        let child_id=child.id;assert_eq!(child.life.age,crate::horse_breeding::BABY_AGE);
        let foal=a.horses.records().iter().find(|h|h.id==child_id).unwrap();assert_eq!(foal.pos,p.pos);assert!(!foal.tamed);
        for id in [61,63]{assert_eq!(a.horses.native_record(id).unwrap().life.age,crate::horse_breeding::PARENT_COOLDOWN);}
        let xp:u32=a.orbs.iter().map(|o|o.amount).sum();assert!((1..=7).contains(&xp));
        assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
        assert_eq!(a.horses.native_archive(),Some(archive));assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),xp);
        assert!(a.update_world_if_playing(0.05));assert_eq!(a.horses.native_archive().unwrap().records.len(),3);
        assert_eq!(a.horses.native_record(child_id).unwrap().life.age,crate::horse_breeding::BABY_AGE+1);
        println!("HORSE_NATIVE_BIRTH_APP_OK feed_debit=2 wait59=1 paused=1 born=1 xp={xp} cold_reopen=1 duplicate=0");
        #[cfg(feature="qa-horse-approach-native")]
        {
            let mut p=horse(71,2.5,true);p.health=24.;
            let mut q=horse(73,8.5,true);q.health=24.;
            assert!(a.horses.restore(&[p,q])&&a.horses.restore_native(Some(Archive{records:vec![rec(71,0),rec(73,0)],phase:0.})));
            a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_GOLDEN_CARROT,3));
            a.orbs.clear();aim(&mut a,2.5);a.use_right(true);aim(&mut a,8.5);a.use_right(true);
            assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_GOLDEN_CARROT),1);
            let mut previous=p.pos;
            for _ in 0..59{
                assert!(a.update_world_if_playing(0.05));
                assert_eq!(a.horses.records().len(),2);
                let pos=a.horses.records()[0].pos;assert!((pos-previous).length()<=0.1801);previous=pos;
            }
            assert!((previous-p.pos).length()>3.);
            a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert_eq!(a.horses.records()[0].pos,previous);
            a.screen=ShellScreen::Playing;assert!(a.update_world_if_playing(0.05));
            assert_eq!(a.horses.records().len(),3);let child=a.horses.records()[2];
            assert_eq!(child.pos,a.horses.records()[0].pos);assert!((child.pos-q.pos).length()<3.);
            let expected=a.horses.native_archive();assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
            assert_eq!(a.horses.native_archive(),expected);assert_eq!(a.horses.records()[2],child);
            println!("HORSE_NATIVE_APPROACH_APP_OK feed_debit=2 moved=1 pause=1 birth60=1 cold_reopen=1");
            #[cfg(feature="qa-hay-native")]
            {
                let mut a=a;
                // Same real right-click path, now with the canonical hay item.
                let mut young=horse(81,4.5,false);young.health=5.;
                let mut row=rec(81,-5000);row.phenotype=Phenotype{color:6,markings:3};
                assert!(a.horses.restore(&[young])&&a.horses.restore_native(Some(Archive{records:vec![row],phase:0.})));
                a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::hay_native::ITEM,2));
                aim(&mut a,4.5);a.player.pitch=-0.40;
                assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(81));
                a.use_right(true);
                assert_eq!(a.horses.native_record(81).unwrap().life,Life{age:-1400,love:0});
                assert_eq!(a.horses.records()[0].health,24.);
                assert_eq!(a.horses.records()[0].temper,3);
                assert_eq!(a.survival.inventory.count_item(crate::hay_native::ITEM),1);
                let expected=a.horses.native_archive();
                // Keep a physical hay state in the exact ordinary save too.
                let bale=IVec3::new(8,251,8);a.world.set_block_quiet(bale,crate::hay_native::block(2));
                assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
                assert_eq!(a.horses.native_archive(),expected);
                assert_eq!(a.world.get_block(bale),crate::hay_native::block(2));
                assert_eq!(a.survival.inventory.count_item(crate::hay_native::ITEM),1);
                aim(&mut a,4.5);a.player.pitch=-0.40;a.use_right(true);
                assert_eq!(a.horses.native_record(81).unwrap().life,Life{age:0,love:0});
                assert_eq!(a.survival.inventory.count_item(crate::hay_native::ITEM),0);
                println!("HORSE_HAY_APP_OK heal20=1 growth3600=1 temper0=1 debit2=2 hay_axis_reopen=1 cold_reopen=1");
            }

        }

    }
    if let Some(p)=std::env::var_os("TECHCRAFT_HORSE_LIFE_WITNESS"){std::fs::write(p,witness).map_err(|e|e.to_string())?;}
    println!("HORSE_LIFE_APP_OK ordinary=1 native_adult_mature=1 baby_mount_refused=1 wheat_debit=1 gold_debit=1 no_reset=1 pause=1 split=1 cold_reopens=2 persisted_phenotype=1");
    Ok(())
}
