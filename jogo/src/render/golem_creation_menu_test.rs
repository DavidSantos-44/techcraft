// Real menu placement, ordinary construction survival and exclusive GQA1.
use super::*;
use crate::{block::{AIR,IRON_BLOCK,STONE},item::{ITEM_CARVED_PUMPKIN,ITEM_STONE},golem_creation_native_qa::{self as native,QA_SLUG,QA_WORLD_MARKER,QA_WORLD_MAGIC}};
mod fixture{
    use crate as jogo_voxel;
    include!("../../examples/dot_qa_golem_creation.rs");
}
struct Scratch(PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn aim(a:&mut App,target:Vec3){
    let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
}
#[test]
fn golem_creation_app_menu_head_last_and_private_native_reopen(){
    let work=std::env::temp_dir().join(format!("tc-golem-create-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let root=work.join("qa-end-nativo");let scene=fixture::prepare(&root).unwrap();let worlds=root.join("mundos");
    let neighbor=crate::shell::create_world_entry(&worlds,"Controle",82,GameMode::Survival.name()).unwrap();
    let control_pos=Vec3::new(1.5,150.,1.5);
    save::save_game(&World::new(82),&save::PlayerSave::new(control_pos,0.,0.,control_pos,SurvivalState::new()),&HashMap::new(),&neighbor.save_path).unwrap();
    let initial=std::fs::read(&scene.entry.save_path).unwrap();let control_bytes=std::fs::read(&neighbor.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    let menu=|a:&mut App,slug:&str|{
        a.refresh_worlds_at(&worlds,None,None);assert_eq!(a.worlds.len(),2);
        a.goto(ShellScreen::Worlds);a.world_selected=a.worlds.iter().position(|e|e.slug==slug).unwrap();
        assert!(!a.shell_key(KeyCode::Enter));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);assert_eq!(a.current_world.as_ref().unwrap().slug,slug);
        assert!(a.eco.is_none());
    };
    let head=scene.head;let middle=IVec3::new(head.x,head.y-1,head.z);
    // Same native room in an ordinary process has no creation hook.
    menu(&mut app,QA_SLUG);assert!(app.golem_creation_session.is_none());
    assert_eq!(app.world.get_block(middle),IRON_BLOCK);
    app.use_right(true);
    assert!(crate::pumpkin::face(app.world.get_block(head)).is_some());
    assert_eq!(app.world.get_block(middle),IRON_BLOCK);
    assert_eq!(app.survival.inventory.count_item(ITEM_CARVED_PUMPKIN),0);
    assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
    // Re-open initial room through the actual menu with the signed root.
    app.golem_creation_test_root=Some(root.clone());menu(&mut app,QA_SLUG);
    assert!(app.golem_creation_session.is_some());assert_eq!(app.world.get_block(head),AIR);
    assert_eq!(app.survival.inventory.count_item(ITEM_CARVED_PUMPKIN),1);
    let h=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();
    assert_eq!(h.block,middle);assert_eq!(h.normal,IVec3::new(0,1,0));
    app.use_right(true);
    assert_eq!(app.survival.inventory.count_item(ITEM_CARVED_PUMPKIN),0);
    for y in head.y-2..=head.y{for x in head.x-1..=head.x+1{assert_eq!(app.world.get_block(IVec3::new(x,y,head.z)),AIR);}}
    let (id,pos)={
        let session=app.golem_creation_session.as_ref().unwrap();let g=&session.created()[0];assert_eq!(session.created().len(),1);
        assert_eq!(g.origin(),crate::golem_creation_plan::Origin::PlayerCreated);assert_eq!(g.health(),100.);
        let mut vertices=Vec::new();app.mob_vertices(&mut vertices,g.display_mob());assert!(!vertices.is_empty());
        (g.id(),g.pos())
    };
    assert!(app.mobs.iter().any(|m|m.id==fixture::ORDINARY_ID));assert!(app.mobs.iter().all(|m|m.id!=id));
    for p in scene.control{assert_eq!(app.world.get_block(p),STONE);}
    // Another real ordinary block placement after creation, not test injection.
    app.player=Player::new(scene.feet);app.survival.inventory.selected=1;
    let target=scene.extra+IVec3::new(0,-1,0);
    aim(&mut app,Vec3::new(target.x as f32+0.5,target.y as f32+0.98,target.z as f32+0.5));
    let h=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).unwrap();assert_eq!(h.block,target);assert_eq!(h.normal,IVec3::new(0,1,0));
    app.use_right(true);assert_eq!(app.world.get_block(scene.extra),STONE);assert_eq!(app.survival.inventory.count_item(ITEM_STONE),1);
    assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
    let mut encoded=std::fs::read(&scene.entry.save_path).unwrap();assert_eq!(&encoded[..4],b"GQA1");
    assert!(save::load_game(&scene.entry.save_path).is_err());
    {
        let mut outsider=App::build(AudioEngine::silent_for_test);
        assert!(outsider.load_save_from(&scene.entry.save_path).is_err());assert!(outsider.golem_creation_session.is_none());
        assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    }
    let decoded=native::open(&encoded).unwrap();assert_eq!(decoded.created.len(),1);
    let base=save::game_from_bytes(&decoded.base).unwrap();
    assert_eq!(base.world.get_block(scene.extra),STONE);for p in scene.control{assert_eq!(base.world.get_block(p),STONE);}
    menu(&mut app,QA_SLUG);
    let g=&app.golem_creation_session.as_ref().unwrap().created()[0];assert_eq!((g.id(),g.pos(),g.health()),(id,pos,100.));
    assert_eq!(app.world.get_block(scene.extra),STONE);assert_eq!(app.survival.inventory.count_item(ITEM_STONE),1);
    assert!(app.mobs.iter().any(|m|m.id==fixture::ORDINARY_ID));assert!(app.mobs.iter().all(|m|m.id!=id));
    assert!(app.save_game(),"{}",app.error_message);encoded=std::fs::read(&scene.entry.save_path).unwrap();
    let again=native::open(&encoded).unwrap();assert_eq!(again.created[0].id(),id);
    assert_eq!(save::game_from_bytes(&again.base).unwrap().world.get_block(scene.extra),STONE);
    app.swap_to_dimension(Dimension::Infernal);assert_eq!(app.world.dimension,Dimension::Overworld);
    // Missing room marker cannot fall back to ordinary loading.
    let marker=scene.entry.dir.join(QA_WORLD_MARKER);std::fs::remove_file(&marker).unwrap();
    assert!(app.load_save_from(&scene.entry.save_path).is_err());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    std::fs::write(&marker,QA_WORLD_MAGIC).unwrap();
    // Deliberate corruption only in scratch fixture: reader refuses and
    // never rewrites the file. Restore verified bytes for the next proof.
    let mut bad=encoded.clone();let last=bad.len()-1;bad[last]^=1;
    std::fs::write(&scene.entry.save_path,&bad).unwrap();
    assert!(app.load_save_from(&scene.entry.save_path).is_err());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),bad);
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),bad);
    std::fs::write(&scene.entry.save_path,&encoded).unwrap();
    // Ordinary neighboring world remains ordinary and byte-intact.
    menu(&mut app,&neighbor.slug);assert!(app.golem_creation_session.is_none());
    assert_eq!(std::fs::read(&neighbor.save_path).unwrap(),control_bytes);
    menu(&mut app,QA_SLUG);assert_eq!(app.golem_creation_session.as_ref().unwrap().created()[0].id(),id);
    assert_eq!(app.world.get_block(scene.extra),STONE);
    // A new ordinary world must not inherit the private GQA1 carrier.
    app.new_game(82,GameMode::Survival,(1,150,1));
    assert!(app.golem_creation_session.is_none());
    #[cfg(feature="qa-golem-created-live")]
    assert!(app.mobs.iter().all(|m|m.golem_live_origin.is_none()));
    assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    println!("GOLEM_G31_NEW_GAME_CLEARS session=1 tagged=0 prior_unchanged=1");
    println!("GOLEM_CREATION_APP_OK ordinary_off=1 real_head_placement=1 debit=1 materials_consumed=5 created_origin=1 ordinary_mob_unchanged=1 mesh=1 extra_placement=1 constructions_preserved=3 menu_reopens=2 saves=2 old_reader_refused=1 normal_gqa_refused=1 dimension_refused=1 marker_refused=1 marker_save_refused=1 corruption_refused=1 corrupt_save_preserved=1 neighbor_unchanged=1 source_unchanged_before_save=1");
}

#[cfg(feature="qa-golem-created-live")]
#[test]
fn golem_created_live_actual_single_step_hostile_and_death_reopen(){
    use crate::golem_creation_plan::Origin;
    use crate::item::ITEM_IRON_INGOT;
    let work=std::env::temp_dir().join(format!("tc-golem-live-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let root=work.join("qa-end-nativo");let scene=fixture::prepare(&root).unwrap();let worlds=root.join("mundos");
    let initial=std::fs::read(&scene.entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.golem_creation_test_root=Some(root.clone());
    let menu=|a:&mut App|{
        a.refresh_worlds_at(&worlds,None,None);a.goto(ShellScreen::Worlds);
        a.world_selected=a.worlds.iter().position(|e|e.slug==QA_SLUG).unwrap();
        assert!(!a.shell_key(KeyCode::Enter));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        assert!(a.golem_creation_session.is_some()&&a.eco.is_none());a.grabbed=true;
    };
    menu(&mut app);app.use_right(true);
    let created=|a:&App|->native::CreatedGolem{
        let rows=a.golem_creation_session.as_ref().unwrap().created();assert_eq!(rows.len(),1);
        let g=rows[0];assert_eq!(g.origin(),Origin::PlayerCreated);
        assert!(a.mobs.iter().all(|m|m.id!=g.id()&&m.golem_live_origin.is_none()));g
    };
    let g0=created(&app);let id=g0.id();assert_eq!(g0.health(),100.);
    #[cfg(feature="qa-feather-runtime-room")]
    {
        // Adversarial owner flag: G31 must refuse rather than write an
        // unrelated private projection over the GQA1 base.
        app.feather_room_active=true;
        assert!(!app.begin_golem_live_tick());
        assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
        app.feather_room_active=false;app.screen=ShellScreen::Playing;app.grabbed=true;
        assert_eq!(created(&app).id(),id);
        println!("GOLEM_G31_MIXED_OWNER_REFUSED feather=1 native_unchanged=1 no_live=1");
    }
    // A failed save while the body is temporarily in the ordinary step
    // cannot publish a legacy golem or lose the private origin.
    assert!(app.begin_golem_live_tick());
    assert_eq!(app.mobs.iter().filter(|m|m.id==id&&m.golem_live_origin==Some(Origin::PlayerCreated)).count(),1);
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
    app.end_golem_live_tick();app.screen=ShellScreen::Playing;app.grabbed=true;
    assert_eq!(created(&app).id(),id);
    // Keep the ordinary village control outside this combat corridor.
    let ordinary=app.mobs.iter_mut().find(|m|m.id==fixture::ORDINARY_ID).unwrap();
    ordinary.pos=Vec3::new(100.5,scene.feet.y,100.5);ordinary.home_center=Some(ordinary.pos.block_pos());
    app.settings.difficulty=crate::shell::Difficulty::Normal;
    let hp=app.survival.health;let age=created(&app).display_mob().age;
    app.update(0.05);let after=created(&app);
    assert!((after.display_mob().age-age-0.05).abs()<0.00001,"one and only one existing mob step");
    assert_eq!(app.survival.health,hp);assert_eq!(after.id(),id);
    // Nearest Creeper must not steal the target of a PlayerCreated body.
    // A farther non-burning Husk is the actual hostile to approach.
    app.survival.mode=GameMode::Creative;
    let p=after.pos();let creeper_id=91012611;let husk_id=91012613;
    let creeper=Mob::new(MobKind::Creeper,p+Vec3::new(1.4,0.,0.),creeper_id);
    let husk=Mob::new(MobKind::Husk,p+Vec3::new(0.,0.,-4.),husk_id);
    let creeper_hp=creeper.health;let husk_hp=husk.health;app.mobs.push(creeper);app.mobs.push(husk);
    app.update(0.05);let first=created(&app);
    assert_eq!(first.display_mob().state,crate::mobs::MobState::Chase);
    assert!(first.display_mob().vel.z<0.&&first.display_mob().vel.z.abs()>first.display_mob().vel.x.abs(),
        "wrong target: {:?}",first.display_mob().vel);
    assert_eq!(app.mobs.iter().find(|m|m.id==creeper_id).unwrap().health,creeper_hp);
    // Remove the disposable Creeper fixture before testing prolonged melee.
    app.mobs.retain(|m|m.id==fixture::ORDINARY_ID||m.id==husk_id);
    let mut steps=0;
    while steps<100&&app.mobs.iter().find(|m|m.id==husk_id).is_some_and(|m|m.health==husk_hp){
        let prev=created(&app).display_mob().age;app.update(0.05);steps+=1;
        assert!((created(&app).display_mob().age-prev-0.05).abs()<0.00001);
        app.mobs.retain(|m|m.id==fixture::ORDINARY_ID||m.id==husk_id);
    }
    assert!(steps>0&&steps<100,"hostile never received actual melee");
    assert!(app.mobs.iter().find(|m|m.id==husk_id).is_none_or(|m|m.health<husk_hp));
    let moved=created(&app);assert!((moved.pos()-g0.pos()).length()>0.25);
    app.mobs.retain(|m|m.id==fixture::ORDINARY_ID);app.survival.mode=GameMode::Survival;
    assert!(app.save_game(),"{}",app.error_message);
    let encoded=std::fs::read(&scene.entry.save_path).unwrap();let private=native::open(&encoded).unwrap();
    assert_eq!(private.created.len(),1);assert_eq!((private.created[0].id(),private.created[0].pos(),private.created[0].health()),(id,moved.pos(),moved.health()));
    let base=save::game_from_bytes(&private.base).unwrap();
    assert!(base.village_mobs.iter().any(|m|m.id==fixture::ORDINARY_ID));
    assert!(base.village_mobs.iter().all(|m|m.id!=id&&m.golem_live_origin.is_none()));
    menu(&mut app);assert_eq!(created(&app).pos(),moved.pos());
    // No unsupported status/leash may disappear silently from GQA1.
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_unsupported_leash(true);
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_unsupported_leash(false);
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_unsupported_effect(true);
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),encoded);
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_unsupported_effect(false);
    app.screen=ShellScreen::Playing;app.grabbed=true;
    // Wounded test setup only: actual Survival hand attacks perform
    // damage, then kill and produce ordinary loot. No fake death event.
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_health(2.);
    let aim_created=|a:&mut App|{
        let p=created(a).pos();let floor=(scene.head.y-2)as f32;
        a.player=Player::new(Vec3::new(p.x,floor,p.z+2.4));
        aim(a,p+Vec3::new(0.,1.25,0.));a.survival.inventory.selected=3; // slot 2 now carries the prepared repair iron; slot 3 is empty
        a.attack_cooldown=0.;
    };
    aim_created(&mut app);assert!(app.held_stack().is_none());assert!(app.attack_tick());
    assert_eq!(created(&app).health(),1.);
    let hp=app.survival.health;
    for _ in 0..4{app.update(0.05);assert_eq!(created(&app).health(),1.);}
    assert_eq!(app.survival.health,hp,"created golem retaliated against player");
    assert!(app.save_game(),"{}",app.error_message);menu(&mut app);assert_eq!(created(&app).health(),1.);
    let iron=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_IRON_INGOT).map(|d|u32::from(d.stack.count)).sum::<u32>();
    let before=iron(&app);aim_created(&mut app);assert!(app.attack_tick());
    assert!(app.golem_creation_session.as_ref().unwrap().created().is_empty());
    assert!(app.mobs.iter().all(|m|m.id!=id&&m.golem_live_origin.is_none()));
    let dropped=iron(&app)-before;assert!(dropped>0);
    assert!(app.save_game(),"{}",app.error_message);
    let death=std::fs::read(&scene.entry.save_path).unwrap();assert_eq!(&death[..4],b"DVXL");
    let decoded=native::open(&death).unwrap();assert!(decoded.created.is_empty());
    assert_eq!(decoded.base,death);let base=save::game_from_bytes(&decoded.base).unwrap();
    assert!(base.village_mobs.iter().all(|m|m.id!=id));
    menu(&mut app);assert!(app.golem_creation_session.as_ref().unwrap().created().is_empty());
    assert_eq!(iron(&app),before+dropped);
    println!("GOLEM_CREATED_LIVE_APP_OK one_step=1 transit_save_refused=1 creeper_excluded=1 hostile_damage=1 movement=1 player_unharmed=1 real_melee=2 loot_once=1 reopens=3 native_downgrade=1 origin=1 ordinary_writer_excluded=1 unsupported_state_refused=2");
}

#[cfg(feature="qa-golem-created-repair")]
#[test]
fn golem_created_native_repair_reuses_real_click_and_preserves_origin(){
    use crate::{golem_creation_plan::Origin,item::ITEM_IRON_INGOT};
    let work=std::env::temp_dir().join(format!("tc-golem-created-repair-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let root=work.join("qa-end-nativo");let scene=fixture::prepare(&root).unwrap();let worlds=root.join("mundos");
    let initial=std::fs::read(&scene.entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.golem_creation_test_root=Some(root.clone());
    let menu=|a:&mut App|{
        a.refresh_worlds_at(&worlds,None,None);a.goto(ShellScreen::Worlds);
        a.world_selected=a.worlds.iter().position(|e|e.slug==QA_SLUG).unwrap();
        assert!(!a.shell_key(KeyCode::Enter));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);a.grabbed=true;
        assert!(a.golem_creation_session.is_some()&&a.eco.is_none());
    };
    menu(&mut app);app.use_right(true);
    let created=|a:&App|->native::CreatedGolem{
        let rows=a.golem_creation_session.as_ref().unwrap().created();assert_eq!(rows.len(),1);
        let g=rows[0];assert_eq!(g.origin(),Origin::PlayerCreated);
        assert!(a.mobs.iter().all(|m|m.id!=g.id()&&m.golem_live_origin.is_none()));g
    };
    let id=created(&app).id();assert_eq!(created(&app).health(),100.);
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_health(40.);
    app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,4));app.survival.inventory.selected=2;
    let ordinary=app.mobs.iter_mut().find(|m|m.id==fixture::ORDINARY_ID).unwrap();ordinary.health=40.;let op=ordinary.pos;
    let floor=(scene.head.y-2)as f32;
    // An ordinary golem in this creation room is not the signed repair
    // room nor a borrowed PlayerCreated body.
    app.player=Player::new(Vec3::new(op.x,floor,op.z-2.5));aim(&mut app,op+Vec3::new(0.,1.2,0.));
    app.use_right(true);assert_eq!(app.mobs.iter().find(|m|m.id==fixture::ORDINARY_ID).unwrap().health,40.);
    let verify=|a:&App,hp:f32,count:u32|{
        let g=created(a);assert_eq!((g.id(),g.health()),(id,hp));
        assert_eq!(a.survival.inventory.count_item(ITEM_IRON_INGOT),count);
        assert_eq!(a.mobs.iter().find(|m|m.id==fixture::ORDINARY_ID).unwrap().health,40.);
    };
    verify(&app,40.,4);
    let aim_created=|a:&mut App|{
        let p=created(a).pos();
        a.player=Player::new(Vec3::new(p.x+3.,floor,p.z));
        aim(a,p+Vec3::new(0.,1.2,0.));a.survival.inventory.selected=2;
    };
    aim_created(&mut app);
    let marker=scene.entry.dir.join(QA_WORLD_MARKER);std::fs::remove_file(&marker).unwrap();
    app.use_right(true);verify(&app,40.,4);
    std::fs::write(&marker,QA_WORLD_MAGIC).unwrap();
    for y in scene.head.y-2..=scene.head.y{app.world.set_block_quiet(IVec3::new(10,y,8),STONE);}
    app.use_right(true);verify(&app,40.,4);
    for y in scene.head.y-2..=scene.head.y{app.world.set_block_quiet(IVec3::new(10,y,8),AIR);}
    app.use_right(true);verify(&app,65.,3);
    assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
    assert!(app.save_game(),"{}",app.error_message);
    let bytes=std::fs::read(&scene.entry.save_path).unwrap();let private=native::open(&bytes).unwrap();
    assert_eq!(private.created.len(),1);assert_eq!((private.created[0].id(),private.created[0].health(),private.created[0].origin()),(id,65.,Origin::PlayerCreated));
    let base=save::game_from_bytes(&private.base).unwrap();assert!(base.village_mobs.iter().all(|m|m.id!=id));
    menu(&mut app);verify(&app,65.,3);aim_created(&mut app);
    app.survival.mode=GameMode::Creative;app.use_right(true);verify(&app,90.,3);
    app.survival.mode=GameMode::Survival;app.use_right(true);verify(&app,100.,2);
    app.use_right(true);verify(&app,100.,2);
    assert!(app.save_game(),"{}",app.error_message);menu(&mut app);verify(&app,100.,2);
    let bytes=std::fs::read(&scene.entry.save_path).unwrap();std::fs::remove_file(&marker).unwrap();
    assert!(!app.save_game());assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),bytes);
    println!("GOLEM_CREATED_REPAIR_APP_OK real_click=1 origin=1 same_id=1 health40_65_90_100=1 survival_debits=2 creative_debit0=1 full_refused=1 wall_refused=1 ordinary_refused=1 marker_refused=1 marker_save_refused=1 reopens=2 source_unchanged=1 base_excluded=1 shared_transaction=1");
}

#[cfg(feature="qa-golem-created-live")]
#[test]
fn golem_created_origin_refuses_player_despite_forced_anger(){
    use crate::golem_creation_plan::Origin;
    let work=std::env::temp_dir().join(format!("tc-golem-origin-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let root=work.join("qa-end-nativo");let scene=fixture::prepare(&root).unwrap();let worlds=root.join("mundos");
    let initial=std::fs::read(&scene.entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.golem_creation_test_root=Some(root.clone());
    app.refresh_worlds_at(&worlds,None,None);app.goto(ShellScreen::Worlds);
    app.world_selected=app.worlds.iter().position(|e|e.slug==QA_SLUG).unwrap();
    assert!(!app.shell_key(KeyCode::Enter));for _ in 0..8{app.shell_after_draw();}
    assert_eq!(app.screen,ShellScreen::Playing);app.grabbed=true;
    app.use_right(true);
    let p=app.golem_creation_session.as_ref().unwrap().created()[0].pos();
    let id=app.golem_creation_session.as_ref().unwrap().created()[0].id();
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_anger(20.);
    let floor=(scene.head.y-2)as f32;
    app.player=Player::new(Vec3::new(p.x+1.4,floor,p.z));
    assert!((p-app.player.pos).length()<2.4);
    app.settings.difficulty=crate::shell::Difficulty::Normal;
    assert_eq!(app.survival.mode,GameMode::Survival);
    let hp=app.survival.health;
    app.update(0.05);
    let g=&app.golem_creation_session.as_ref().unwrap().created()[0];
    assert_eq!((g.id(),g.origin()),(id,Origin::PlayerCreated));
    assert!(g.display_mob().aggro_timer>19.);
    assert_eq!(g.display_mob().attack_cooldown,0.);assert_eq!(app.survival.health,hp);
    assert!(app.mobs.iter().all(|m|m.golem_live_origin.is_none()));
    // Deliberately adversarial same timer on the untagged legacy control:
    // preserve its old engine response, not a claim of Java natural AI.
    app.golem_creation_session.as_mut().unwrap().fixture_created_mut()[0].fixture_anger(0.);
    let ordinary=app.mobs.iter_mut().find(|m|m.id==fixture::ORDINARY_ID).unwrap();
    ordinary.aggro_timer=20.;ordinary.attack_cooldown=0.;let q=ordinary.pos;
    app.player=Player::new(Vec3::new(q.x,floor,q.z-1.4));
    assert!((q-app.player.pos).length()<2.4);
    let hp=app.survival.health;
    app.update(0.05);
    let ordinary=app.mobs.iter().find(|m|m.id==fixture::ORDINARY_ID).unwrap();
    assert!(ordinary.golem_live_origin.is_none()&&ordinary.attack_cooldown>0.);
    assert!(app.survival.health<hp,"legacy natural control was incorrectly suppressed");
    assert_eq!(app.golem_creation_session.as_ref().unwrap().created()[0].id(),id);
    assert_eq!(std::fs::read(&scene.entry.save_path).unwrap(),initial);
    println!("GOLEM_ORIGIN_ADVERSARIAL_APP_OK forced_anger=1 close_player=1 created_damage0=1 created_cooldown0=1 natural_legacy_damage=1 natural_cooldown=1 origin=1 source_unchanged=1");
}

#[cfg(feature="qa-omen-app")]
#[test]
fn golem_creation_g31_selector_root_and_private_marker(){
    // Uses G31's existing real selector on the disposable synthetic T
    // fixture. The returned root is injected only into this App test;
    // no process OnceLock or package capability is changed.
    let work=std::env::temp_dir().join(format!("tc-golem-g31-selector-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let root=work.join("qa-end-nativo");let room=fixture::prepare(&root).unwrap();
    let binding=crate::launch_root::omen_test_binding(&work,&root).unwrap();
    assert_eq!(binding.mode(),"T");assert_eq!(binding.root(),root.canonicalize().unwrap());
    let source=std::fs::read(&room.entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_from(&room.entry.save_path).unwrap();assert!(app.golem_creation_session.is_none());
    app.golem_creation_test_root=Some(work.clone());
    app.load_save_from(&room.entry.save_path).unwrap();assert!(app.golem_creation_session.is_none());
    app.golem_creation_test_root=Some(binding.root().to_owned());
    let marker=room.entry.dir.join(QA_WORLD_MARKER);
    std::fs::write(&marker,b"wrong marker\n").unwrap();
    assert!(app.load_save_from(&room.entry.save_path).is_err());
    assert!(app.golem_creation_session.is_none());
    std::fs::write(&marker,QA_WORLD_MAGIC).unwrap();
    app.load_save_from(&room.entry.save_path).unwrap();
    app.current_world=Some(room.entry.clone());app.screen=ShellScreen::Playing;app.grabbed=true;
    assert!(app.golem_creation_save_compatible());assert!(app.golem_creation_session.is_some());
    app.use_right(true);assert_eq!(app.golem_creation_session.as_ref().unwrap().created().len(),1);
    assert_eq!(std::fs::read(&room.entry.save_path).unwrap(),source);
    println!("GOLEM_G31_SELECTOR_OK actual_t=1 normal_off=1 wrong_root_off=1 wrong_marker_refused=1 signed_room=1 source_unchanged=1 capability_future=1");
}
