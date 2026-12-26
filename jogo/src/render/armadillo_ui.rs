use super::*;
impl App{
    pub(super) fn use_armadillo_qa(&mut self,index:usize)->bool{
        if self.mobs[index].kind!=MobKind::Armadillo{return false;}
        // While curled or at the archival cap do not eat. Otherwise let the
        // existing livestock ray/courtship transaction handle adult feeding.
        // Selected juvenile acceleration is gated in the breeding core.
        if self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_SPIDER_EYE){
            return self.mobs[index].armadillo_rolled()||
                self.mobs.iter().filter(|m|m.kind==MobKind::Armadillo&&m.health>0.).count()>=crate::armadillo::CAP;
        }
        if !self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_BRUSH){return false;}
        #[cfg(feature="qa-armadillo-brush-atomic")]
        if self.mobs[index].armadillo_source_threat_selected(){
            let _=crate::armadillo::brush_selected_atomic(&self.mobs[index],&mut self.survival,&self.items,&mut self.drops);
            return true;
        }
        if let Some(scute)=crate::armadillo::brush_held(&self.mobs[index],&mut self.survival,&self.items){
            let p=self.mobs[index].pos+Vec3::new(0.,0.45,0.);
            self.drops.push(DroppedItem::new(scute,p,Vec3::new(0.,1.8,0.)));
        }
        true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ITEM_ARMADILLO_SCUTE,ITEM_BRUSH,ITEM_SPIDER_EYE};
    #[test]
    fn tatu_app_roll_eye_brush_break_and_reopen(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(114);
        for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
        let p=Vec3::new(8.5,150.,8.5);app.mobs=vec![Mob::new(MobKind::Armadillo,p,901)];
        app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
        app.survival.mode=GameMode::Survival;
        app.player=Player::new(p+Vec3::new(0.,0.,3.5));
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SPIDER_EYE,2));
        app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_BRUSH,1));
        app.survival.inventory.selected=0;
        for _ in 0..10{app.update(0.05);}
        let index=|a:&App|a.mobs.iter().position(|m|m.id==901).unwrap();
        let moved=app.mobs[index(&app)].pos;
        assert!(moved.z>p.z+0.1,"eye attraction did not move tatu");
        let mut unrolled=Vec::new();app.mob_vertices(&mut unrolled,&app.mobs[index(&app)]);
        app.keys.insert(KeyCode::ShiftLeft);app.keys.insert(KeyCode::KeyW);app.update(0.05);app.keys.clear();
        assert!(app.mobs[index(&app)].armadillo_rolled());
        let rolled_pos=app.mobs[index(&app)].pos;
        let mut rolled=Vec::new();app.mob_vertices(&mut rolled,&app.mobs[index(&app)]);
        assert!(!rolled.is_empty()&&rolled.len()<unrolled.len(),"head/feet must be hidden");
        for _ in 0..79{app.update(0.05);}
        assert!(app.mobs[index(&app)].armadillo_rolled());
        assert!((app.mobs[index(&app)].pos-rolled_pos).length()<0.05);
        app.update(0.05);assert!(!app.mobs[index(&app)].armadillo_rolled());
        assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),2);
        let p=app.mobs[index(&app)].pos;app.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-app.player.eye();
        app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        app.survival.inventory.selected=1;
        app.use_right(true);app.use_right(true);
        assert_eq!(app.held_stack().unwrap().durability,Some(32));
        let drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).map(|d|d.stack.count as u32).sum::<u32>();
        assert_eq!(drops(&app),2);
        let dir=std::env::temp_dir().join(format!("techcraft-tatu-app-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
        app.current_world=Some(crate::shell::WorldEntry{name:"QA tatu".into(),slug:"qa-tatu".into(),dir:dir.clone(),
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,81);
        app.load_save_from(&path).unwrap();
        assert_eq!(drops(&app),2);assert_eq!(app.held_stack().unwrap().durability,Some(32));
        assert!(!app.mobs[index(&app)].armadillo_rolled());
        let p=app.mobs[index(&app)].pos;app.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(16));
        app.use_right(true);assert!(app.held_stack().is_none());assert_eq!(drops(&app),4);
        app.use_right(true);assert_eq!(drops(&app),4);
        app.survival.mode=GameMode::Creative;app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_BRUSH,1));
        app.use_right(true);assert_eq!(app.held_stack().unwrap().durability,Some(64));assert_eq!(drops(&app),5);
        std::fs::remove_dir_all(dir).unwrap();
        println!("ARMADILLO_APP_OK eye=1 rolled_ticks=80 hidden_parts=1 survival_scutes=4 durability=64:32:16:0 creative=1 reopened=1");
    }
}

#[cfg(test)]
#[test]
fn tatu_app_breeds_after_uncurl_and_preserves_ages(){
    use crate::item::ITEM_SPIDER_EYE;
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(114);
    for x in 1..=14{for z in 1..=14{app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);}}
    let p=Vec3::new(7.5,150.,8.5);let q=Vec3::new(9.2,150.,8.5);
    app.mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(MobKind::Armadillo,q,903)];
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_SPIDER_EYE,3));
    app.survival.inventory.selected=0;
    let aim=|a:&mut App,target:Vec3|{
        a.player=Player::new(target+Vec3::new(0.,0.,2.5));
        let d=target+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut app,p);app.keys.insert(KeyCode::ShiftLeft);app.keys.insert(KeyCode::KeyW);app.update(0.05);app.keys.clear();
    assert!(app.mobs.iter().all(Mob::armadillo_rolled));
    aim(&mut app,p);app.use_right(true);assert_eq!(app.held_stack().unwrap().count,3);
    for _ in 0..80{app.update(0.05);}
    assert!(app.mobs.iter().all(|m|!m.armadillo_rolled()));
    let a=app.mobs.iter().find(|m|m.id==901).unwrap().pos;aim(&mut app,a);app.use_right(true);
    let b=app.mobs.iter().find(|m|m.id==903).unwrap().pos;aim(&mut app,b);app.use_right(true);
    assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.inventory.selected=1;app.player=Player::new(Vec3::new(13.,150.,13.));
    for _ in 0..100{app.update(0.05);}
    let rows=crate::armadillo::snapshot(&app.mobs,app.farm_clock);assert_eq!(rows.len(),3);
    assert_eq!(rows.iter().filter(|r|r.juvenile_ticks>0).count(),1);
    assert_eq!(rows.iter().filter(|r|r.cooldown_ticks>0).count(),2);
    assert!(rows.iter().any(|r|r.juvenile_ticks>23900&&r.juvenile_ticks<=24000));
    assert!(rows.iter().filter(|r|r.cooldown_ticks>0).all(|r|r.cooldown_ticks>5900&&r.cooldown_ticks<=6000));
    assert!(crate::farm_save::snapshot(&app.mobs,app.farm_clock).is_empty(),"no FAR duplicates");
    let dir=std::env::temp_dir().join(format!("techcraft-tatu-cria-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA cria tatu".into(),slug:"qa-cria-tatu".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game());assert_eq!(save::load_game(&path).unwrap().versao,85);
    app.load_save_from(&path).unwrap();
    let mut before=rows;before.sort_by_key(|r|r.id);
    let mut after=crate::armadillo::snapshot(&app.mobs,app.farm_clock);after.sort_by_key(|r|r.id);
    assert_eq!(before,after);assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),1);
    std::fs::remove_dir_all(dir).unwrap();
    println!("ARMADILLO_BREED_APP_OK rolled_refused=1 parents=2 baby=1 eyes=2 cooldown=2 reopened=1 far_duplicates=0");
}

#[cfg(test)]
#[test]
#[ignore="requires disposable world prepared by dot_qa_tatu_cria"]
fn tatu_breed_prepared_app_and_reload(){
    use crate::item::ITEM_SPIDER_EYE;
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_ARMADILLO_BREED_ROOT").unwrap());
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.slug=="qa-tatu-e-filhote").unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    let first=(1u64<<63)|501;let second=first+2;
    assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),8);
    // Prepared initial camera aims at first adult. Move normally for the second.
    app.use_right(true);
    let q=app.mobs.iter().find(|m|m.id==second).unwrap().pos;
    app.player=Player::new(q+Vec3::new(0.,0.,2.5));
    let d=q+Vec3::new(0.,0.35,0.)-app.player.eye();app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    app.use_right(true);assert_eq!(app.held_stack().unwrap().count,6);
    assert!(app.mobs.iter().any(|m|m.id==first));
    app.survival.inventory.selected=3;
    app.player=Player::new(Vec3::new(13.,q.y,13.));
    for _ in 0..100{app.update(0.05);}
    let mut before=crate::armadillo::snapshot(&app.mobs,app.farm_clock);before.sort_by_key(|r|r.id);
    assert_eq!(before.len(),3);assert_eq!(before.iter().filter(|r|r.juvenile_ticks>0).count(),1);
    assert_eq!(before.iter().filter(|r|r.cooldown_ticks>0).count(),2);
    assert!(crate::farm_save::snapshot(&app.mobs,app.farm_clock).is_empty());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    assert!(app.save_game());assert_eq!(save::load_game(&entry.save_path).unwrap().versao,85);
    app.load_save_from(&entry.save_path).unwrap();
    let mut after=crate::armadillo::snapshot(&app.mobs,app.farm_clock);after.sort_by_key(|r|r.id);
    assert_eq!(after,before);assert_eq!(app.survival.inventory.count_item(ITEM_SPIDER_EYE),6);
    println!("GENERAL_ARMADILLO_BREED_APP_OK adults=2 baby=1 eyes=2 cooldown=2 reopened=1 source_before_save_unchanged=1 far_duplicates=0");
}

#[cfg(all(test,feature="qa-armadillo-threat-contract"))]
#[test]
fn tatu_app_undead_threat_lead_actual_input_and_cold(){
    use crate::{item::ITEM_LEAD,vela_corda::LeashAnchor};
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));app.world=World::new(119);
    for x in 1..=14{for z in 1..=14{
        app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        for y in 150..155{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let p=Vec3::new(8.5,150.,8.5);
    app.mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(MobKind::Husk,p+Vec3::new(2.,0.,0.),903)];
    assert!(app.mobs[0].select_armadillo_source_threat_qa());
    app.screen=ShellScreen::Playing;app.grabbed=true;app.eco=None;app.ui_open=false;
    app.survival.mode=GameMode::Survival;app.player=Player::new(p+Vec3::new(0.,0.,2.5));
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_LEAD,1));
    app.survival.inventory.selected=0;
    let index=|a:&App|a.mobs.iter().position(|m|m.id==901).unwrap();
    let aim=|a:&mut App|{
        let p=a.mobs[index(a)].pos;
        a.player=Player::new(p+Vec3::new(0.,0.,2.5));
        let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    aim(&mut app);
    app.update_armadillo_threats_qa(0.05);
    assert!(app.mobs[index(&app)].armadillo_rolled());
    app.use_right(true);
    assert_eq!(app.survival.inventory.count_item(ITEM_LEAD),0);
    assert_eq!(app.mobs[index(&app)].leash,Some(LeashAnchor::Player));
    app.update_armadillo_threats_qa(0.05);
    assert!(!app.mobs[index(&app)].armadillo_rolled());
    let dir=std::env::temp_dir().join(format!("techcraft-tatu-threat-lead-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    app.current_world=Some(crate::shell::WorldEntry{name:"QA tatu trela".into(),slug:"qa-tatu-trela".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game(),"{}",app.error_message);
    app.load_save_from(&path).unwrap();
    assert_eq!(app.mobs.iter().filter(|m|m.id==901).count(),1);
    assert_eq!(app.mobs[index(&app)].leash,Some(LeashAnchor::Player));assert!(!app.mobs[index(&app)].armadillo_rolled());
    assert!(!app.mobs[index(&app)].armadillo_source_threat_selected());
    let ix=index(&app);assert!(app.mobs[ix].select_armadillo_source_threat_qa());
    assert_eq!(app.survival.inventory.count_item(ITEM_LEAD),0);
    // Only the armadillo and its leash are under test. A new authored
    // threat after cold load exercises type classification again.
    app.mobs.retain(|m|m.id==901);
    let p=app.mobs[0].pos;app.mobs.push(Mob::new(MobKind::Bogged,p+Vec3::new(2.,0.,0.),905));
    aim(&mut app);app.update_armadillo_threats_qa(0.05);assert!(!app.mobs[index(&app)].armadillo_rolled());
    app.survival.inventory.selected=8;app.use_right(true);
    assert!(app.mobs[index(&app)].leash.is_none());assert_eq!(app.survival.inventory.count_item(ITEM_LEAD),1);
    app.update_armadillo_threats_qa(0.05);assert!(app.mobs[index(&app)].armadillo_rolled());
    std::fs::remove_dir_all(dir).unwrap();
    println!("ARMADILLO_THREAT_APP_OK actual_husk=1 actual_bogged=1 lead_click=1 unroll=1 cold_single_body=1 leash_restore=1 detach_once=1 threat_reacquired=1");
}

#[cfg(all(test,feature="qa-armadillo-source-shell"))]
#[test]
fn tatu_app_source_shell_real_melee(){
    use crate::item::ITEM_STONE_SWORD;
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(120);
    for x in 1..=14{for z in 1..=14{
        a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        for y in 150..155{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let p=Vec3::new(8.5,150.,8.5);
    a.mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(MobKind::Husk,p+Vec3::new(2.,0.,0.),903)];
    assert!(a.mobs[0].select_armadillo_source_threat_qa());
    a.eco=None;a.ui_open=false;a.screen=ShellScreen::Playing;a.grabbed=true;
    a.survival.mode=GameMode::Survival;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.update_armadillo_threats_qa(0.05);assert!(a.mobs[0].armadillo_rolled());
    let hp=a.mobs[0].health;
    a.survival.inventory.selected=8;assert!(a.attack_tick());assert_eq!(a.mobs[0].health,hp);
    assert!(a.drops.is_empty());assert_eq!(a.mobs.len(),2);
    a.attack_cooldown=0.;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_STONE_SWORD,1));
    a.survival.inventory.selected=0;
    let raw=crate::item::attack_damage(a.held_stack(),&a.items);
    assert_eq!(raw,5.);let dur=a.held_stack().unwrap().durability.unwrap();
    assert!(a.attack_tick());assert_eq!(a.mobs[0].health,hp-2.);
    assert_eq!(a.held_stack().unwrap().durability,Some(dur-1));
    assert!(a.drops.is_empty()&&a.mobs.len()==2);
    println!("ARMADILLO_SOURCE_SHELL_APP_OK real_bare_hand=1 no_hp_loss=1 real_stone_sword=1 raw5_adjusted2=1 tool_wear=1 no_death=1");
}

#[cfg(all(test,feature="qa-armadillo-brush-atomic"))]
#[test]
fn tatu_app_brush_selected_archive_atomic(){
    use crate::{drops::DROP_ARCHIVE_LIMIT,item::{ITEM_BRUSH,ITEM_ARMADILLO_SCUTE}};
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(120);
    for x in 1..=14{for z in 1..=14{
        a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        for y in 150..155{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let p=Vec3::new(8.5,150.,8.5);a.mobs=vec![Mob::new(MobKind::Armadillo,p,901)];
    assert!(a.mobs[0].select_armadillo_source_threat_qa());
    a.eco=None;a.ui_open=false;a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Survival;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.35,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_BRUSH,1));
    let item=DroppedItem::new(ItemStack::new(&a.items,ITEM_ARMADILLO_SCUTE,1),p,Vec3::ZERO);
    a.drops=vec![item;DROP_ARCHIVE_LIMIT];
    let initial=a.held_stack().unwrap();let drops=a.drops.clone();let counter=a.survival.use_counter;
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert_eq!(a.drops,drops);assert_eq!(a.survival.use_counter,counter);
    a.drops.clear();a.drops.push(DroppedItem{age:f32::NAN,..item});
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert!(a.drops[0].age.is_nan());assert_eq!(a.survival.use_counter,counter);
    a.drops.clear();a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);assert!(a.mobs[0].armadillo_rolled());
    for i in 1..=4{a.use_right(true);assert_eq!(a.drops.len(),i);assert!(a.drops.iter().all(|d|d.stack.item==ITEM_ARMADILLO_SCUTE));
        assert_eq!(a.held_stack().and_then(|s|s.durability),if i==4{None}else{Some(64-16*i as u16)});}
    a.use_right(true);assert_eq!(a.drops.len(),4);
    a.survival.mode=GameMode::Creative;a.survival.inventory.slots[0]=Some(initial);
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert_eq!(a.drops.len(),5);
    println!("ARMADILLO_BRUSH_ATOMIC_APP_OK full_refused=1 invalid_refused=1 rolled=1 survival_scutes=4 break_once=1 creative_no_wear=1");
}

#[cfg(all(test,feature="qa-armadillo-juvenile-feed"))]
#[test]
fn tatu_app_juvenile_feed_selected_exact_cold(){
    use crate::{breeding::{age,AnimalAge},item::ITEM_SPIDER_EYE};
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(121);
    for x in 1..=14{for z in 1..=14{
        a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
        for y in 150..155{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let p=Vec3::new(8.5,150.,8.5);a.mobs=vec![Mob::new(MobKind::Armadillo,p,901)];
    a.farm_clock=100;let now=a.farm_clock;
    a.mobs[0].breeding=AnimalAge::Juvenile{until:now+24000};
    a.eco=None;a.ui_open=false;a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Survival;
    a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=p+Vec3::new(0.,0.2,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_SPIDER_EYE,4));
    // Legacy body refuses juvenile food, selected body uses source
    // quantization. No scope promotion via saved data.
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,4);assert_eq!(age(&a.mobs[0],now),AnimalAge::Juvenile{until:now+24000});
    assert!(a.mobs[0].select_armadillo_source_threat_qa());
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,3);assert_eq!(age(&a.mobs[0],now),AnimalAge::Juvenile{until:now+21600});
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(age(&a.mobs[0],now),AnimalAge::Juvenile{until:now+19440});
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);assert!(a.mobs[0].armadillo_rolled());
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(age(&a.mobs[0],now),AnimalAge::Juvenile{until:now+19440});
    a.player.sprinting=false;for _ in 0..80{a.update_armadillo_threats_qa(0.05);}
    assert!(!a.mobs[0].armadillo_rolled());
    let dir=std::env::temp_dir().join(format!("techcraft-arm-growth-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    a.current_world=Some(crate::shell::WorldEntry{name:"QA crescimento do tatu".into(),slug:"qa-tatu-growth".into(),dir:dir.clone(),
        save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);
    let saved=save::load_game(&path).unwrap();assert_eq!(saved.world.armadillo_records()[0].juvenile_ticks,19440);
    a.load_save_from(&path).unwrap();let ix=a.mobs.iter().position(|m|m.id==901).unwrap();
    assert_eq!(crate::armadillo::snapshot(&a.mobs,a.farm_clock)[0].juvenile_ticks,19440);
    assert!(!a.mobs[ix].armadillo_source_threat_selected());assert_eq!(a.held_stack().unwrap().count,2);
    // Explicitly reselect this disposable body, verify rounding boundary.
    assert!(a.mobs[ix].select_armadillo_source_threat_qa());
    a.mobs[ix].breeding=AnimalAge::Juvenile{until:a.farm_clock+199};
    let before=a.farm_clock;let pos=a.mobs[ix].pos;
    a.player=Player::new(pos+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
    let d=pos+Vec3::new(0.,0.2,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,1);assert_eq!(age(&a.mobs[ix],before),AnimalAge::Juvenile{until:before+199});
    a.mobs[ix].breeding=AnimalAge::Juvenile{until:a.farm_clock+200};a.use_right(true);
    assert!(a.held_stack().is_none());assert_eq!(age(&a.mobs[ix],before),AnimalAge::Juvenile{until:before+180});
    std::fs::remove_dir_all(dir).unwrap();
    println!("ARMADILLO_GROWTH_APP_OK legacy_refused=1 selected=1 ticks24000_21600_19440=1 rolled_refused=1 cold_exact=1 marker_clear=1 round199_200=1");
}
