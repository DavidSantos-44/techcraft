use super::*;
impl App{
    // The dynamic capability checks run without touching the filesystem.
    // A staged room always keeps its existing owner, regardless of path.
    #[cfg(feature="qa-armadillo-ordinary-interactions")]
    fn ordinary_armadillo_live_scope(&self)->bool{
        if self.eco.is_some()||self.world.dimension!=Dimension::Overworld{return false;}
        #[cfg(feature="qa-spawn-egg-app")] if self.spawn_egg_room.is_some(){return false;}
        #[cfg(feature="qa-equine-cargo-app")] if self.horses.equine_stage_active(){return false;}
        #[cfg(feature="qa-armadillo-scute-app")] if self.armadillo_scute_room.is_some(){return false;}
        #[cfg(feature="qa-goat-native-ram-app")] if self.goat_native_session.is_some(){return false;}
        #[cfg(feature="qa-creeper-tick-app")] if self.creeper_tick_probe.is_some(){return false;}
        #[cfg(feature="qa-parrot-native-app")] if self.parrot_room.is_some(){return false;}
        #[cfg(feature="qa-parrot-natural-app")] if self.parrot_natural.is_some(){return false;}
        #[cfg(feature="qa-ocelot-app")] if self.ocelot_session.is_some(){return false;}
        #[cfg(feature="qa-ocelot-breed-app")] if self.ocelot_breed_session.is_some(){return false;}
        #[cfg(feature="qa-ocelot-natural-app")] if self.ocelot_natural_session.is_some(){return false;}
        #[cfg(feature="qa-donkey-natural-app")] if self.donkey_natural.is_some(){return false;}
        #[cfg(feature="qa-skeleton-trap-app")] if self.skeleton_trap.is_some(){return false;}
        #[cfg(feature="qa-general66-stage")] if self.feedback_slime_room{return false;}
        true
    }
    // Only on a targeted click or the first cached path check. All
    // scene marker names, unknown directory entries and IO errors fail
    // closed. The package root can contain other signed scenes.
    #[cfg(feature="qa-armadillo-ordinary-interactions")]
    pub(super) fn ordinary_armadillo_world(&self)->bool{
        if !self.ordinary_armadillo_live_scope(){return false;}
        let Some(entry)=self.current_world.as_ref()else{return false;};
        if entry.save_path.parent()!=Some(entry.dir.as_path())||!java_end_runtime::ordinary_path(&entry.save_path){return false;}
        if !matches!(entry.dir.join("qa-end-java-world.txt").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return false;}
        if !std::fs::read_dir(&entry.dir).is_ok_and(|mut rows|rows.all(|r|r.is_ok_and(|e|
            e.file_name().to_str().is_some_and(|n|{let n=n.to_ascii_lowercase();!n.ends_with("-cena.cfg")&&!n.starts_with("qa-")})))){return false;}
        #[cfg(feature="qa-spawn-egg-app")] if spawn_egg_app::claims(&entry.save_path){return false;}
        #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::claims(&entry.save_path){return false;}
        true
    }
    #[cfg(feature="qa-armadillo-ordinary-interactions")]
    pub(super) fn ordinary_armadillo_active(&self,index:usize)->bool{
        let m=&self.mobs[index];let p=m.pos.block_pos();
        #[cfg(feature="qa-armadillo-threat-contract")] if m.armadillo_source_threat_selected(){return false;}
        m.kind==MobKind::Armadillo&&m.eco_id.is_none()&&m.id!=0&&m.health.is_finite()&&m.health>0.
            &&self.world.is_resident(p)&&self.streamer.is_active(ChunkPos::from_world(p.x,p.z))
    }
    // Check the ordinary root once per world/path, not on every frame.
    // App clears this cache on load and stream/dimension reset.
    #[cfg(feature="qa-armadillo-ordinary-leash")]
    pub(super) fn ordinary_armadillo_leash_allowed(&mut self)->bool{
        if !self.ordinary_armadillo_live_scope(){return false;}
        let Some(entry)=self.current_world.as_ref()else{
            self.armadillo_ordinary_leash_scope=None;return false;
        };
        if let Some((path,allowed))=&self.armadillo_ordinary_leash_scope{
            if path==&entry.save_path{return *allowed;}
        }
        let path=entry.save_path.clone();
        let allowed=self.ordinary_armadillo_world();
        self.armadillo_ordinary_leash_scope=Some((path,allowed));allowed
    }
    pub(super) fn use_armadillo_qa(&mut self,index:usize)->bool{
        if self.mobs[index].kind!=MobKind::Armadillo{return false;}
        // While curled or at the archival cap do not eat. Otherwise let the
        // existing livestock ray/courtship transaction handle adult feeding.
        // Selected juvenile acceleration is gated in the breeding core.
        if self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_SPIDER_EYE){
            #[cfg(feature="qa-armadillo-ordinary-interactions")]
            if self.ordinary_armadillo_world()
                &&{
                    #[cfg(feature="qa-armadillo-threat-contract")] { !self.mobs[index].armadillo_source_threat_selected() }
                    #[cfg(not(feature="qa-armadillo-threat-contract"))] { true }
                }
                &&matches!(crate::breeding::age(&self.mobs[index],self.farm_clock),crate::breeding::AnimalAge::Juvenile{..}){
                // Stage/foreign, dead/inactive, curled and capacity refusals
                // leave both item and body unchanged. Commit only after debit.
                if !self.ordinary_armadillo_active(index)||self.mobs[index].armadillo_rolled()
                    ||self.mobs.iter().filter(|m|m.kind==MobKind::Armadillo&&m.health>0.).count()>=crate::armadillo::CAP
                    ||(!self.mobs[index].farm_kept&&self.mobs.iter().filter(|m|m.farm_kept).count()>=crate::farm_save::CAP){return true;}
                let held=self.held_stack().unwrap();
                if !crate::item::persistable_stack(held,&self.items){return true;}
                let mut staged=self.mobs[index];
                if crate::breeding::feed_armadillo_juvenile_ordinary(&mut staged,held.item,self.farm_clock)
                    &&(self.survival.mode.is_creative()||self.survival.inventory.consume_from(self.survival.inventory.selected,1)){
                    self.mobs[index]=staged;self.farm_active=true;
                }
                return true;
            }
            return self.mobs[index].armadillo_rolled()||
                self.mobs.iter().filter(|m|m.kind==MobKind::Armadillo&&m.health>0.).count()>=crate::armadillo::CAP;
        }
        if !self.held_stack().is_some_and(|s|s.item==crate::item::ITEM_BRUSH){return false;}
        #[cfg(feature="qa-armadillo-brush-atomic")]
        if self.mobs[index].armadillo_source_threat_selected(){
            let _=crate::armadillo::brush_selected_atomic(&self.mobs[index],&mut self.survival,&self.items,&mut self.drops);
            return true;
        }
        #[cfg(feature="qa-armadillo-ordinary-interactions")]
        if self.ordinary_armadillo_world(){
            if self.ordinary_armadillo_active(index){
                let _=crate::armadillo::brush_ordinary_atomic(&self.mobs[index],&mut self.survival,&self.items,&mut self.drops);
            }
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

#[cfg(feature="qa-armadillo-ordinary-interaction-proof")]
pub fn armadillo_ordinary_interaction_process_proof()->Result<(),String>{
    use crate::{breeding::{age,AnimalAge},drops::DROP_ARCHIVE_LIMIT,
        item::{ITEM_BRUSH,ITEM_ARMADILLO_SCUTE,ITEM_SPIDER_EYE}};
    // Marker authorizes the disposable binary proof, not ordinary gameplay.
    // No marker is placed inside the ordinary save's directory.
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-armadillo-ordinary-interaction-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT ARMADILLO ORDINARY INTERACTION DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-ordinary-proof-audio.cfg"))));
    let mut a=build();let seed=207;
    if !a.create_world_with_proof(&worlds,"Ordinary armadillo interactions",seed,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    assert!(java_end_runtime::ordinary_path(&entry.save_path));
    assert!(std::fs::read_dir(&entry.dir).unwrap().all(|e|!e.unwrap().file_name().to_string_lossy().contains("cena.cfg")));
    let cp=ChunkPos::new(0,0);a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{crate::block::GRASS}else{crate::block::AIR});
    }}}
    a.world.relight_area(cp);
    let adult=Vec3::new(5.5,250.,5.5);let child=Vec3::new(11.5,250.,5.5);let control=Vec3::new(11.5,250.,12.5);
    let aim=|a:&mut App,target:Vec3,h:f32|{
        a.player=Player::new(target+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
        let d=target+Vec3::new(0.,h,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    aim(&mut a,adult,0.35);setup(&mut a);
    a.mobs=vec![Mob::new(MobKind::Armadillo,adult,901),Mob::new(MobKind::Armadillo,child,903),Mob::new(MobKind::Armadillo,control,905)];
    let now=a.farm_clock;
    a.mobs[1].breeding=AnimalAge::Juvenile{until:now+24000};
    a.mobs[2].breeding=AnimalAge::Juvenile{until:now+24000};
    let index=|a:&App,id:u64|a.mobs.iter().position(|m|m.id==id).unwrap();
    let count=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).map(|d|u32::from(d.stack.count)).sum::<u32>();
    let remaining=|a:&App,id:u64|match age(&a.mobs[index(a,id)],a.farm_clock){AnimalAge::Juvenile{until}=>until-a.farm_clock,_=>0};
    a.drops.clear();a.orbs.clear();
    a.survival.mode=GameMode::Survival;
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_BRUSH,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_SPIDER_EYE,4));
    a.survival.inventory.selected=0;
    assert!(a.ordinary_armadillo_world()&&a.ordinary_armadillo_active(index(&a,901)));
    let initial=a.held_stack().unwrap();let counter=a.survival.use_counter;
    let fixture_drop=DroppedItem::new(ItemStack::new(&a.items,ITEM_ARMADILLO_SCUTE,1),adult,Vec3::ZERO);
    a.drops=vec![fixture_drop;DROP_ARCHIVE_LIMIT];let full=a.drops.clone();
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert_eq!(a.drops,full);assert_eq!(a.survival.use_counter,counter);
    a.drops.clear();a.drops.push(DroppedItem{age:f32::NAN,..fixture_drop});
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert!(a.drops[0].age.is_nan());assert_eq!(a.survival.use_counter,counter);
    a.drops.clear();
    // Rolled adult remains brushable; no change to legacy threat radius.
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);assert!(a.mobs[index(&a,901)].armadillo_rolled());
    a.use_right(true);a.use_right(true);
    assert_eq!(a.held_stack().unwrap().durability,Some(32));assert_eq!(count(&a),2);
    a.player.sprinting=false;for _ in 0..80{a.update_armadillo_threats_qa(0.05);}
    assert!(!a.mobs[index(&a,901)].armadillo_rolled());
    aim(&mut a,child,0.2);a.survival.inventory.selected=1;
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,3);assert_eq!(remaining(&a,903),21600);
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(remaining(&a,903),19440);
    assert_eq!(remaining(&a,905),24000);
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);assert!(a.mobs[index(&a,903)].armadillo_rolled());
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(remaining(&a,903),19440);
    a.player.sprinting=false;for _ in 0..80{a.update_armadillo_threats_qa(0.05);}
    a.survival.inventory.selected=0;
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(g.world.armadillo_records().len(),3);
    assert_eq!(g.world.armadillo_records().iter().find(|r|r.id==903).unwrap().juvenile_ticks,19440);
    assert_eq!(g.world.armadillo_records().iter().find(|r|r.id==905).unwrap().juvenile_ticks,24000);
    assert_eq!(g.world.drop_records().iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).map(|d|u32::from(d.stack.count)).sum::<u32>(),2);
    assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[0].unwrap().durability,Some(32));
    assert_ne!(g.versao,u32::from_le_bytes(*b"ASC1"));
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_ORDINARY_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
    setup(&mut a);
    assert!(a.ordinary_armadillo_world());assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Armadillo).count(),3);
    assert_eq!(count(&a),2);assert_eq!(remaining(&a,903),19440);assert_eq!(remaining(&a,905),24000);
    assert_eq!(a.survival.inventory.slots[1].unwrap().count,2);
    assert_eq!(a.survival.inventory.slots[0].unwrap().durability,Some(32));
    // Existing ARD2 cold body is admitted without transient room selection.
    let pos=a.mobs[index(&a,903)].pos;aim(&mut a,pos,0.2);a.survival.inventory.selected=1;
    let stage=entry.dir.join("armadillo-growth-cena.cfg");
    std::fs::write(&stage,b"disposable scope refusal witness").map_err(|e|e.to_string())?;
    assert!(!a.ordinary_armadillo_world());a.use_right(true);
    assert_eq!(a.held_stack().unwrap().count,2);assert_eq!(remaining(&a,903),19440);
    std::fs::remove_file(&stage).map_err(|e|e.to_string())?;
    assert!(a.ordinary_armadillo_world());
    let ix=index(&a,903);a.mobs[ix].breeding=AnimalAge::Juvenile{until:a.farm_clock+199};
    a.use_right(true);assert_eq!(a.held_stack().unwrap().count,1);assert_eq!(remaining(&a,903),199);
    a.mobs[ix].breeding=AnimalAge::Juvenile{until:a.farm_clock+200};
    a.use_right(true);assert!(a.held_stack().is_none());assert_eq!(remaining(&a,903),180);
    let pos=a.mobs[index(&a,901)].pos;aim(&mut a,pos,0.35);a.survival.inventory.selected=0;
    a.use_right(true);assert_eq!(a.held_stack().unwrap().durability,Some(16));
    a.use_right(true);assert!(a.held_stack().is_none());assert_eq!(count(&a),4);
    a.use_right(true);assert_eq!(count(&a),4);
    a.survival.mode=GameMode::Creative;a.survival.inventory.slots[0]=Some(initial);
    a.use_right(true);assert_eq!(a.held_stack(),Some(initial));assert_eq!(count(&a),5);
    println!("ARMADILLO_ORDINARY_INTERACTION_OK real_ray=1 archive_full_refused=1 malformed_refused=1 rollback_exact=1 rolled_brush=1 juvenile_24000_21600_19440=1 rolled_feed_refused=1 control_24000=1 cold_exact=1 stage_refused=1 round199_200=1 brush_break_once=1 creative_no_wear=1 normal_scheduler_off=1");
    Ok(())
}

#[cfg(all(test,not(feature="qa-armadillo-ordinary-interactions")))]
#[test]
fn armadillo_ordinary_previous_reader_keeps_ard2_witness(){
    use crate::item::{ITEM_ARMADILLO_SCUTE,ITEM_BRUSH,ITEM_SPIDER_EYE};
    let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_ORDINARY_WITNESS")else{return;};
    let bytes=std::fs::read(path).unwrap();let g=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(g.world.armadillo_records().len(),3);
    for (id,remaining) in [(901,0),(903,19440),(905,24000)]{
        assert_eq!(g.world.armadillo_records().iter().find(|r|r.id==id).unwrap().juvenile_ticks,remaining);
    }
    assert_eq!(g.world.drop_records().iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).map(|d|u32::from(d.stack.count)).sum::<u32>(),2);
    let inv=g.player.unwrap().survival.inventory;
    assert_eq!(inv.slots[0].unwrap().item,ITEM_BRUSH);assert_eq!(inv.slots[0].unwrap().durability,Some(32));
    assert_eq!(inv.slots[1].unwrap().item,ITEM_SPIDER_EYE);assert_eq!(inv.slots[1].unwrap().count,2);
    println!("ARMADILLO_ORDINARY_G57_READER_COMPAT_OK existing_ARD2=1 ground_count=2 durability=32 juvenile_ticks=19440 no_new_version=1");
}

#[cfg(feature="qa-armadillo-ordinary-shell-melee-proof")]
pub fn armadillo_ordinary_shell_melee_process_proof()->Result<(),String>{
    use crate::item::ITEM_STONE_SWORD;
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-armadillo-shell-melee-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT ARMADILLO ORDINARY SHELL MELEE DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-shell-melee-proof-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary armadillo shell melee",207,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    let cp=ChunkPos::new(0,0);a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{crate::block::GRASS}else{crate::block::AIR});
    }}}
    a.world.relight_area(cp);
    let p=Vec3::new(5.5,250.,5.5);let q=Vec3::new(14.5,250.,5.5);
    let aim=|a:&mut App,pos:Vec3|{
        a.player=Player::new(pos+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
        let d=pos+Vec3::new(0.,0.35,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    aim(&mut a,p);setup(&mut a);
    a.mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(MobKind::Armadillo,q,903)];
    a.drops.clear();a.orbs.clear();
    a.survival.mode=GameMode::Survival;
    let index=|a:&App,id:u64|a.mobs.iter().position(|m|m.id==id).unwrap();
    assert!(a.ordinary_armadillo_world()&&a.ordinary_armadillo_active(index(&a,901)));
    // Existing threat simulation produces the rolled state. No source
    // timings/tag or signed selection are changed in this proof.
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);
    assert!(a.mobs[index(&a,901)].armadillo_rolled());assert!(!a.mobs[index(&a,903)].armadillo_rolled());
    a.player.sprinting=false;
    let hp=a.mobs[index(&a,901)].health;
    a.survival.inventory.selected=8;a.survival.inventory.slots[8]=None;
    assert_eq!(crate::item::attack_damage(a.held_stack(),&a.items),1.);
    assert!(a.attack_tick());assert_eq!(a.mobs[index(&a,901)].health,hp);
    assert!(a.drops.is_empty()&&a.mobs.len()==2);
    let sword=ItemStack::new(&a.items,ITEM_STONE_SWORD,1);
    let dur=sword.durability.unwrap();a.survival.inventory.slots[0]=Some(sword);a.survival.inventory.selected=0;
    a.attack_cooldown=0.;assert_eq!(crate::item::attack_damage(a.held_stack(),&a.items),5.);
    assert!(a.attack_tick());assert_eq!(a.mobs[index(&a,901)].health,hp-2.);
    assert_eq!(a.held_stack().unwrap().durability,Some(dur-1));
    let control_hp=a.mobs[index(&a,903)].health;
    aim(&mut a,q);a.attack_cooldown=0.;a.survival.inventory.selected=8;
    assert!(a.attack_tick());assert_eq!(a.mobs[index(&a,903)].health,control_hp-1.);
    assert!(a.drops.is_empty()&&a.mobs.len()==2);
    a.survival.inventory.selected=0;
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    let rolled=g.world.armadillo_records().iter().find(|r|r.id==901).unwrap();
    assert_eq!(rolled.health,hp-2.);assert!(rolled.roll_left>0.);
    let unrolled=g.world.armadillo_records().iter().find(|r|r.id==903).unwrap();
    assert_eq!(unrolled.health,control_hp-1.);assert_eq!(unrolled.roll_left,0.);
    assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[0].unwrap().durability,Some(dur-1));
    assert!(g.world.drop_records().is_empty());assert_ne!(g.versao,u32::from_le_bytes(*b"ASC1"));
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_SHELL_MELEE_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert!(a.ordinary_armadillo_world());assert!(a.mobs[index(&a,901)].armadillo_rolled());
    let pos=a.mobs[index(&a,901)].pos;aim(&mut a,pos);
    a.survival.inventory.selected=0;a.attack_cooldown=0.;
    assert!(a.attack_tick());assert_eq!(a.mobs[index(&a,901)].health,hp-4.);
    assert_eq!(a.held_stack().unwrap().durability,Some(dur-2));
    // No marker can broaden this ordinary behavior onto a signed scene.
    let foreign=entry.dir.join("armadillo-growth-cena.cfg");
    std::fs::write(&foreign,b"disposable foreign scope witness").map_err(|e|e.to_string())?;
    assert!(!a.ordinary_armadillo_world());a.survival.inventory.selected=8;a.attack_cooldown=0.;
    assert!(a.attack_tick());assert_eq!(a.mobs[index(&a,901)].health,hp-5.);
    std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    assert!(a.ordinary_armadillo_world());assert!(a.drops.is_empty()&&a.mobs.len()==2);
    // Creative's existing synthetic 100-HP attack is not modified.
    a.survival.mode=GameMode::Creative;a.attack_cooldown=0.;
    assert!(a.attack_tick());assert!(!a.mobs.iter().any(|m|m.id==901));
    println!("ARMADILLO_ORDINARY_SHELL_MELEE_OK actual_ray=1 hand_raw1_zero=1 stone_raw5_two=1 wear_once=1 unrolled_control=1 cold_rolled_two=1 foreign_scope_legacy=1 creative_unchanged=1 no_new_archive=1 other_sources_unmodified=1");
    Ok(())
}

#[cfg(all(test,not(feature="qa-armadillo-ordinary-shell-melee")))]
#[test]
fn armadillo_ordinary_shell_melee_previous_reader_accepts(){
    use crate::item::{ITEM_STONE_SWORD,ItemRegistry,ItemStack};
    let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_SHELL_MELEE_WITNESS")else{return;};
    let g=save::load_game(Path::new(&path)).unwrap();
    let rolled=g.world.armadillo_records().iter().find(|r|r.id==901).unwrap();
    let unrolled=g.world.armadillo_records().iter().find(|r|r.id==903).unwrap();
    assert_eq!(rolled.health,crate::armadillo::HEALTH-2.);assert!(rolled.roll_left>0.);
    assert_eq!(unrolled.health,crate::armadillo::HEALTH-1.);assert_eq!(unrolled.roll_left,0.);
    let sword=ItemStack::new(&ItemRegistry::new(),ITEM_STONE_SWORD,1);
    assert_eq!(g.player.unwrap().survival.inventory.slots[0].unwrap().durability,Some(sword.durability.unwrap()-1));
    assert!(g.world.drop_records().is_empty());
    println!("ARMADILLO_ORDINARY_SHELL_MELEE_PREVIOUS_READER_OK health10_11=1 rolled_exact=1 wear1=1 no_new_format=1");
}

#[cfg(feature="qa-armadillo-ordinary-leash-proof")]
pub fn armadillo_ordinary_leash_process_proof()->Result<(),String>{
    use crate::{item::ITEM_LEAD,vela_corda::LeashAnchor};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-armadillo-ordinary-leash-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT ARMADILLO ORDINARY LEASH DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-ordinary-leash-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary armadillo leash",207,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    let cp=ChunkPos::new(0,0);a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{crate::block::GRASS}else{crate::block::AIR});
    }}}
    a.world.relight_area(cp);
    let p=Vec3::new(5.5,250.,5.5);let fence=IVec3::new(10,250,5);
    a.world.set_block_quiet(fence,crate::block::OAK_FENCE);
    let aim=|a:&mut App,pos:Vec3,h:f32|{
        a.player=Player::new(pos+Vec3::new(0.,0.,2.5));a.player.on_ground=true;
        let d=pos+Vec3::new(0.,h,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    };
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    let index=|a:&App|a.mobs.iter().position(|m|m.id==901).unwrap();
    let sprint_tick=|a:&mut App|{
        a.keys.insert(KeyCode::ShiftLeft);a.keys.insert(KeyCode::KeyW);
        a.update(0.05);a.keys.clear();
    };
    let lead_drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_LEAD).map(|d|u32::from(d.stack.count)).sum::<u32>();
    aim(&mut a,p,0.35);setup(&mut a);
    a.mobs=vec![Mob::new(MobKind::Armadillo,p,901)];a.drops.clear();a.orbs.clear();
    a.survival.mode=GameMode::Survival;a.survival.inventory.slots.fill(None);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_LEAD,1));a.survival.inventory.selected=0;
    assert!(a.ordinary_armadillo_world()&&a.ordinary_armadillo_active(index(&a)));
    // Existing actual sprint threat, no new radius or source list.
    sprint_tick(&mut a);assert!(a.mobs[index(&a)].armadillo_rolled());
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.35);a.use_right(true);
    assert_eq!(a.mobs[index(&a)].leash,Some(LeashAnchor::Player));
    assert_eq!(a.survival.inventory.count_item(ITEM_LEAD),0);
    sprint_tick(&mut a);assert!(!a.mobs[index(&a)].armadillo_rolled());
    sprint_tick(&mut a);assert!(!a.mobs[index(&a)].armadillo_rolled());
    assert!(a.armadillo_ordinary_leash_scope.as_ref().is_some_and(|(p,allowed)|p==&entry.save_path&&*allowed));
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(g.world.armadillo_records().len(),1);assert_eq!(g.world.armadillo_records()[0].roll_left,0.);
    assert_eq!(g.world.leash_archive().len(),1);assert_eq!(g.world.leash_archive()[0].mob_id,901);
    assert_eq!(g.world.leash_archive()[0].anchor,LeashAnchor::Player);
    assert_eq!(g.player.as_ref().unwrap().survival.inventory.count_item(ITEM_LEAD),0);
    assert!(g.world.drop_records().is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_LEASH_PLAYER_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    // A stage marker is never a normal-world capability (even cold).
    let foreign=entry.dir.join("armadillo-growth-cena.cfg");
    std::fs::write(&foreign,b"disposable foreign scope witness").map_err(|e|e.to_string())?;
    #[cfg(feature="qa-general81-ordinary-composite")]
    let foreign={
        // The composite really owns the known signed growth marker.
        // Its invalid signature must refuse cold load, not fall through.
        let before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
        let mut refused=build();refused.current_world=Some(entry.clone());
        assert!(refused.load_save_from(&entry.save_path).is_err());
        assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,before);
        drop(refused);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
        // An unclaimed scene marker still excludes ordinary admission,
        // while the already valid native save can exercise legacy behavior.
        let foreign=entry.dir.join("foreign-ordinary-cena.cfg");
        std::fs::write(&foreign,b"disposable foreign scope witness").map_err(|e|e.to_string())?;
        foreign
    };
    #[cfg(feature="qa-general81-ordinary-composite")]
    let foreign_before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    let mut legacy=build();legacy.current_world=Some(entry.clone());legacy.load_save_from(&entry.save_path)?;setup(&mut legacy);
    let pos=legacy.mobs[index(&legacy)].pos;aim(&mut legacy,pos,0.35);
    assert!(!legacy.ordinary_armadillo_leash_allowed());
    sprint_tick(&mut legacy);
    assert!(legacy.mobs[index(&legacy)].armadillo_rolled(),"foreign world keeps legacy threat behavior");
    assert_eq!(legacy.mobs[index(&legacy)].leash,Some(LeashAnchor::Player));drop(legacy);
    std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-general81-ordinary-composite")]
    assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,foreign_before);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.35);
    assert!(a.ordinary_armadillo_leash_allowed());
    assert_eq!(a.mobs.iter().filter(|m|m.id==901&&m.kind==MobKind::Armadillo).count(),1);
    assert_eq!(a.mobs[index(&a)].leash,Some(LeashAnchor::Player));
    sprint_tick(&mut a);assert!(!a.mobs[index(&a)].armadillo_rolled());
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.35);
    a.survival.inventory.selected=8;a.survival.inventory.slots[8]=None;
    a.use_right(true);assert!(a.mobs[index(&a)].leash.is_none());
    assert_eq!(a.survival.inventory.count_item(ITEM_LEAD),1);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_LEAD),1);
    sprint_tick(&mut a);assert!(a.mobs[index(&a)].armadillo_rolled(),"released body resumes existing roll rules");
    // Real reattach, then move the same lead onto a fence by ray.
    a.survival.inventory.selected=a.survival.inventory.slots.iter().position(|s|s.is_some_and(|x|x.item==ITEM_LEAD)).unwrap();
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.35);a.use_right(true);
    assert_eq!(a.mobs[index(&a)].leash,Some(LeashAnchor::Player));assert_eq!(a.survival.inventory.count_item(ITEM_LEAD),0);
    aim(&mut a,Vec3::new(fence.x as f32+0.5,fence.y as f32,fence.z as f32+0.5),0.75);
    a.use_right(true);assert_eq!(a.mobs[index(&a)].leash,Some(LeashAnchor::Fence(fence)));
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);
    assert!(!a.mobs[index(&a)].armadillo_rolled());
    a.player.sprinting=false;
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(g.world.leash_archive().len(),1);assert_eq!(g.world.leash_archive()[0].anchor,LeashAnchor::Fence(fence));
    assert_eq!(g.world.armadillo_records().len(),1);assert_eq!(g.world.armadillo_records()[0].roll_left,0.);
    assert_eq!(g.player.as_ref().unwrap().survival.inventory.count_item(ITEM_LEAD),0);assert!(g.world.drop_records().is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_LEASH_FENCE_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert_eq!(a.mobs[index(&a)].leash,Some(LeashAnchor::Fence(fence)));
    a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);assert!(!a.mobs[index(&a)].armadillo_rolled());a.player.sprinting=false;
    aim(&mut a,Vec3::new(fence.x as f32+0.5,fence.y as f32,fence.z as f32+0.5),0.75);
    a.use_right(true);assert!(a.mobs[index(&a)].leash.is_none());assert_eq!(lead_drops(&a),1);
    a.use_right(true);assert_eq!(lead_drops(&a),1);
    let pos=a.mobs[index(&a)].pos;aim(&mut a,pos,0.35);a.player.sprinting=true;a.update_armadillo_threats_qa(0.05);
    assert!(a.mobs[index(&a)].armadillo_rolled());
    println!("ARMADILLO_ORDINARY_LEASH_OK actual_ray=1 actual_completed_update=1 player_anchor=1 cold_player=1 foreign_legacy=1 release_once=1 existing_threat_resumes=1 fence_anchor=1 cold_fence=1 fence_drop_once=1 cached_path=1 no_new_format=1 numeric_range_unchanged=1");
    Ok(())
}

#[cfg(all(test,not(feature="qa-armadillo-ordinary-leash")))]
#[test]
fn armadillo_ordinary_leash_previous_reader_accepts(){
    use crate::{item::ITEM_LEAD,vela_corda::LeashAnchor};
    let cases=[("TECHCRAFT_ARMADILLO_LEASH_PLAYER_WITNESS",LeashAnchor::Player),
        ("TECHCRAFT_ARMADILLO_LEASH_FENCE_WITNESS",LeashAnchor::Fence(IVec3::new(10,250,5)))];
    let mut checked=0;
    for (key,anchor) in cases{
        let Some(path)=std::env::var_os(key)else{continue;};
        let g=save::load_game(Path::new(&path)).unwrap();
        assert_eq!(g.world.armadillo_records().len(),1);
        assert_eq!(g.world.armadillo_records()[0].id,901);
        assert_eq!(g.world.armadillo_records()[0].roll_left,0.);
        assert_eq!(g.world.leash_archive().len(),1);
        assert_eq!(g.world.leash_archive()[0].mob_id,901);assert_eq!(g.world.leash_archive()[0].anchor,anchor);
        assert_eq!(g.player.unwrap().survival.inventory.count_item(ITEM_LEAD),0);
        assert!(g.world.drop_records().is_empty());checked+=1;
    }
    if checked>0{assert_eq!(checked,2);println!("ARMADILLO_ORDINARY_LEASH_PREVIOUS_READER_OK player_fence=2 ARD_and_VELA_CORDA_exact=1 no_new_format=1");}
}

#[cfg(feature="qa-armadillo-ordinary-undead-proof")]
pub fn armadillo_ordinary_undead_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-armadillo-ordinary-undead-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT ARMADILLO ORDINARY UNDEAD DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("arm-ordinary-undead-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary armadillo undead",207,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    let cp=ChunkPos::new(0,0);a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{crate::block::GRASS}else{crate::block::AIR});
    }}}
    a.world.relight_area(cp);
    let p=Vec3::new(5.5,250.,5.5);let near=Vec3::new(9.5,250.,5.5);
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.settings.difficulty=crate::shell::Difficulty::Normal;
        a.player=Player::new(p+Vec3::new(0.,0.,4.5));a.player.on_ground=true;a.keys.clear();
        a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    let index=|a:&App|a.mobs.iter().position(|m|m.id==901).unwrap();
    let spawn=|a:&mut App,kind:MobKind,pos:Vec3|{
        a.player=Player::new(p+Vec3::new(0.,0.,4.5));a.player.on_ground=true;a.keys.clear();
        a.mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(kind,pos,903)];
        a.drops.clear();a.orbs.clear();
    };
    setup(&mut a);
    assert!(a.ordinary_armadillo_world());
    for kind in [MobKind::Husk,MobKind::Drowned,MobKind::ZombieVillager,MobKind::Stray,MobKind::Bogged,MobKind::Zoglin]{
        spawn(&mut a,kind,near);assert!(!a.mobs[index(&a)].armadillo_rolled());
        assert!(a.ordinary_armadillo_active(index(&a)));
        // Exercise the actual live update path, not a selected scene or direct flag.
        a.update(0.05);
        assert!(a.mobs[index(&a)].armadillo_rolled(),"ordinary mapped undead {kind:?}");
    }
    for kind in [MobKind::Creeper,MobKind::Spider,MobKind::CaveSpider,MobKind::Piglin,MobKind::Cow]{
        spawn(&mut a,kind,near);
        a.update(0.05);
        assert!(!a.mobs[index(&a)].armadillo_rolled(),"excluded body {kind:?}");
    }
    spawn(&mut a,MobKind::Husk,Vec3::new(5.5,250.,22.5));
    a.update_armadillo_threats_qa(0.05);assert!(!a.mobs[index(&a)].armadillo_rolled());
    // Existing ordinary body scope stays unchanged, legacy zombie positive.
    spawn(&mut a,MobKind::Zombie,near);
    a.update(0.05);assert!(a.mobs[index(&a)].armadillo_rolled());
    spawn(&mut a,MobKind::Husk,near);
    a.update(0.05);assert!(a.mobs[index(&a)].armadillo_rolled());
    // Remove the source before save; the existing ARD row alone carries roll state.
    a.mobs.retain(|m|m.id==901);
    a.drops.clear();a.orbs.clear();
    a.update_armadillo_threats_qa(0.05);
    assert!(a.save_game(),"{}",a.error_message);
    let g=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(g.world.armadillo_records().len(),1);
    let row=g.world.armadillo_records()[0];assert_eq!(row.id,901);
    assert!(row.roll_left>0.&&row.roll_left<=crate::armadillo::CLEAR_SECS);
    assert!(g.world.drop_records().is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_UNDEAD_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(g);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert_eq!(a.mobs[index(&a)].armadillo_record(a.farm_clock).unwrap(),row);
    spawn(&mut a,MobKind::Husk,near);a.update(0.05);assert!(a.mobs[index(&a)].armadillo_rolled());
    drop(a);
    // Foreign signed marker must not acquire this ordinary admission.
    let foreign=entry.dir.join("armadillo-growth-cena.cfg");
    std::fs::write(&foreign,b"disposable foreign scope witness").map_err(|e|e.to_string())?;
    #[cfg(feature="qa-general81-ordinary-composite")]
    let foreign={
        // The composite really owns the known signed growth marker.
        // Its invalid signature must refuse cold load, not fall through.
        let before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
        let mut refused=build();refused.current_world=Some(entry.clone());
        assert!(refused.load_save_from(&entry.save_path).is_err());
        assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,before);
        drop(refused);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
        // An unclaimed scene marker still excludes ordinary admission,
        // while the already valid native save can exercise legacy behavior.
        let foreign=entry.dir.join("foreign-ordinary-cena.cfg");
        std::fs::write(&foreign,b"disposable foreign scope witness").map_err(|e|e.to_string())?;
        foreign
    };
    #[cfg(feature="qa-general81-ordinary-composite")]
    let foreign_before=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    let mut legacy=build();legacy.current_world=Some(entry.clone());legacy.load_save_from(&entry.save_path)?;setup(&mut legacy);
    assert!(!legacy.ordinary_armadillo_leash_allowed());
    spawn(&mut legacy,MobKind::Husk,near);legacy.update_armadillo_threats_qa(0.05);
    assert!(!legacy.mobs[index(&legacy)].armadillo_rolled());
    spawn(&mut legacy,MobKind::Zombie,near);legacy.update_armadillo_threats_qa(0.05);
    assert!(legacy.mobs[index(&legacy)].armadillo_rolled());
    drop(legacy);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-general81-ordinary-composite")]
    assert_eq!(std::fs::read(&entry.save_path).map_err(|e|e.to_string())?,foreign_before);
    println!("ARMADILLO_ORDINARY_UNDEAD_OK actual_completed_update=1 additions=6 excluded=5 distant_negative=1 legacy_zombie=1 cold_ard=1 foreign_legacy=1 no_new_format=1 numeric_range_unchanged=1");
    Ok(())
}
#[cfg(all(test,not(feature="qa-armadillo-ordinary-undead")))]
#[test]
fn armadillo_ordinary_undead_previous_reader_accepts(){
    let Some(path)=std::env::var_os("TECHCRAFT_ARMADILLO_UNDEAD_WITNESS")else{return;};
    let g=save::load_game(Path::new(&path)).unwrap();
    assert_eq!(g.world.armadillo_records().len(),1);
    let row=g.world.armadillo_records()[0];
    assert_eq!(row.id,901);assert!(row.roll_left>0.&&row.roll_left<=crate::armadillo::CLEAR_SECS);
    assert!(g.world.drop_records().is_empty());
    println!("ARMADILLO_ORDINARY_UNDEAD_PREVIOUS_READER_OK ARD_exact=1 no_new_format=1");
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
